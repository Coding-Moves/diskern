//! Deterministic rules database — the safety authority.
//!
//! Rules are data, not code: shipped as JSON, versioned, embedded at build
//! time, updatable independently of the binary later. A rule matches path
//! patterns and yields a Category + base Verdict. The risk module may
//! DOWNGRADE a verdict (Safe -> Review) based on evidence; it may never
//! upgrade one (Risky -> Safe). Protected is final.
//!
//! Patterns are globs, matched against the normalized path (lowercased,
//! `\` rewritten to `/`) with `*` stopping at a path separator. That
//! anchoring is the point: a plain substring test made `/tmp/` fire on
//! `/home/user/tmp/tax-return.pdf`, which is user data, not scratch space.

use crate::{Category, GenomeError, Result, Verdict};
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    /// Globs matched against the normalized path. `*` matches within one
    /// path component, `**` spans components, so `**/node_modules/**`
    /// reaches any depth while `/tmp/**` stays at the filesystem root.
    pub patterns: Vec<String>,
    pub category: Category,
    pub verdict: Verdict,
    /// Shown to the user as evidence.
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RulesDb {
    pub version: u32,
    pub rules: Vec<Rule>,
    /// Single combined automaton across all rules, plus a pattern-index ->
    /// rule-index table. Built on the first `classify` and reused after: a
    /// home directory is millions of entries, and matching one combined
    /// `GlobSet` beats testing 17 separate `GlobSet`s sequentially for every
    /// unmatched user file.
    ///
    /// Skipped by serde and rebuilt on demand, so a db that arrives over
    /// the wire behaves exactly like one built here.
    #[serde(skip)]
    compiled: OnceLock<CompiledRules>,
}

#[derive(Debug)]
struct CompiledRules {
    set: GlobSet,
    pattern_to_rule: Vec<usize>,
}

/// Hand-written because `OnceLock` isn't `Clone`. A clone starts with an
/// empty cache rather than sharing one — the rules are the value, the
/// compiled form is an optimization.
impl Clone for RulesDb {
    fn clone(&self) -> Self {
        Self {
            version: self.version,
            rules: self.rules.clone(),
            compiled: OnceLock::new(),
        }
    }
}

impl RulesDb {
    /// Starter rules embedded from rules/base.json. Deliberately tiny —
    /// growing this database (per-platform, per-app) IS the product work.
    pub fn embedded() -> Self {
        serde_json::from_str(include_str!("../rules/base.json"))
            .expect("embedded rules db must parse")
    }

    /// Build a db from rules held in memory (tests, future remote rule
    /// updates). Same matching path as [`RulesDb::embedded`].
    pub fn new(version: u32, rules: Vec<Rule>) -> Self {
        Self {
            version,
            rules,
            compiled: OnceLock::new(),
        }
    }

    /// Reject malformed patterns before an externally supplied database is
    /// used. `compile` remains tolerant for the embedded matcher path, but a
    /// caller loading rules from outside the binary must not report success
    /// for a rule that can never match.
    pub fn validate(&self) -> Result<()> {
        for rule in &self.rules {
            // An empty pattern list compiles cleanly into a GlobSet that
            // matches nothing, so it fails the same way a bad glob does —
            // silently, and only for the rule the author cared about.
            if rule.patterns.is_empty() {
                return Err(GenomeError::Rules(format!(
                    "rule '{}' has no patterns, so it can never match",
                    rule.id
                )));
            }
            for pattern in &rule.patterns {
                build_glob(pattern).map_err(|error| {
                    GenomeError::Rules(format!(
                        "rule '{}' has invalid glob pattern '{}': {error}",
                        rule.id, pattern
                    ))
                })?;
            }
        }
        Ok(())
    }

    /// Put the embedded protected rules ahead of an externally supplied
    /// database. First-match-wins makes this ordering a safety boundary:
    /// custom rules may add coverage, but cannot shadow the system-critical
    /// rules shipped with the application.
    pub fn with_embedded_protected_rules(self) -> Self {
        let mut rules = RulesDb::embedded()
            .rules
            .into_iter()
            .filter(|rule| rule.verdict == Verdict::Protected)
            .collect::<Vec<_>>();
        rules.extend(self.rules);
        Self::new(self.version, rules)
    }

    /// First matching rule wins; order in the db is priority order.
    /// Protected rules are listed first for exactly that reason.
    pub fn classify(&self, path: &std::path::Path) -> (Category, Verdict, Option<&Rule>) {
        thread_local! {
            static MATCHES_SCRATCH: std::cell::RefCell<Vec<usize>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        let p = normalize(path);
        let compiled = self.compiled();
        let best_rule = MATCHES_SCRATCH.with(|cell| {
            let mut matches = cell.borrow_mut();
            compiled.set.matches_into(p.as_ref(), &mut matches);
            matches
                .iter()
                .filter_map(|&pat_ix| compiled.pattern_to_rule.get(pat_ix).copied())
                .min()
        });
        if let Some(rule_ix) = best_rule {
            let rule = &self.rules[rule_ix];
            return (rule.category, rule.verdict, Some(rule));
        }
        (Category::Unknown, Verdict::Review, None)
    }

    fn compiled(&self) -> &CompiledRules {
        self.compiled.get_or_init(|| compile_all(&self.rules))
    }
}

/// Lowercase, `/`-separated. Windows hands us `C:\Users\...`; the rules
/// are written once, in one shape, and the path is bent to fit them.
/// Fast-path avoids intermediate allocations when no backslash or uppercase
/// ASCII/Unicode appears.
pub(crate) fn normalize(path: &std::path::Path) -> std::borrow::Cow<'_, str> {
    let raw = path.to_string_lossy();
    if !raw
        .bytes()
        .any(|b| b == b'\\' || b.is_ascii_uppercase() || !b.is_ascii())
    {
        return raw;
    }
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch == '\\' {
            out.push('/');
        } else if ch.is_ascii() {
            out.push(ch.to_ascii_lowercase());
        } else {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        }
    }
    std::borrow::Cow::Owned(out)
}

/// `literal_separator` is the whole reason this module compiles globs at
/// all: without it `*` swallows `/`, and `**/target/*/**` would reach back
/// across directories the rule never named.
fn build_glob(pattern: &str) -> std::result::Result<Glob, globset::Error> {
    GlobBuilder::new(pattern).literal_separator(true).build()
}

/// A pattern that doesn't compile is dropped, not fatal. The alternative —
/// panicking inside `classify` — would take the whole scan down over one
/// bad line in a rules file that may not even be ours. `patterns_compile`
/// below keeps the shipped db honest.
fn compile_all(rules: &[Rule]) -> CompiledRules {
    let mut builder = GlobSetBuilder::new();
    let mut pattern_to_rule = Vec::new();
    for (rule_ix, rule) in rules.iter().enumerate() {
        for pattern in &rule.patterns {
            match build_glob(pattern) {
                Ok(glob) => {
                    builder.add(glob);
                    pattern_to_rule.push(rule_ix);
                }
                Err(e) => tracing::warn!(
                    rule = %rule.id,
                    pattern = %pattern,
                    "ignoring rule pattern that is not a valid glob: {e}"
                ),
            }
        }
    }
    let set = builder.build().unwrap_or_else(|e| {
        tracing::warn!("rules database compiled to empty matcher: {e}");
        GlobSet::empty()
    });
    CompiledRules {
        set,
        pattern_to_rule,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_db_parses_and_protects_driverstore() {
        let db = RulesDb::embedded();
        let (cat, verdict, _) = db.classify(std::path::Path::new(
            "C:/Windows/System32/DriverStore/x.inf",
        ));
        assert_eq!(cat, Category::SystemCritical);
        assert_eq!(verdict, Verdict::Protected);
    }

    #[test]
    fn unknown_paths_default_to_review_not_safe() {
        let db = RulesDb::embedded();
        let (_, verdict, _) = db.classify(std::path::Path::new("/home/user/mystery.bin"));
        assert_eq!(verdict, Verdict::Review);
    }

    #[test]
    fn logs_are_reachable() {
        let db = RulesDb::embedded();
        for path in [
            "/var/log/syslog.1",
            "/Users/x/Library/Logs/SomeApp/app.log",
            "C:\\Users\\x\\AppData\\Local\\CrashDumps\\a.dmp",
        ] {
            let (cat, verdict, _) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::Log, "{path}");
            assert_eq!(verdict, Verdict::Review, "{path}");
        }
    }

    #[test]
    fn installers_are_reachable() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/Downloads/Diskern_0.1.0_amd64.dmg",
            "/home/u/Downloads/node-v22.msi",
            "/home/u/Downloads/tool.pkg",
        ] {
            let (cat, verdict, _) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::Installer, "{path}");
            assert_eq!(verdict, Verdict::Review, "{path}");
        }
    }

    /// The installer patterns are bare extensions, so they match anywhere in
    /// a path. First-match-wins is the only thing keeping them from
    /// classifying an OS component as a reclaimable download — which makes
    /// rule order a safety property, not a stylistic one.
    ///
    /// The installer-cache entries are the ones that bite hardest: `review`
    /// is an actionable verdict in the UI, so without a protected rule above
    /// `installer-packages` the app would offer to quarantine the files
    /// Windows needs to uninstall or repair installed software.
    #[test]
    fn protected_rules_still_win_over_installer_patterns() {
        let db = RulesDb::embedded();
        for path in [
            "C:/Windows/System32/DriverStore/setup.exe",
            "C:/Windows/WinSxS/component.msi",
            "C:/Windows/Installer/1a2b3c.msi",
            "C:/Windows/Installer/$PatchCache$/Managed/x.msi",
            "C:/ProgramData/Package Cache/{guid}/vs_setup.exe",
            "C:/Users/x/AppData/Local/Package Cache/{guid}/dotnet.msi",
        ] {
            let (cat, verdict, _) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::SystemCritical, "{path}");
            assert_eq!(verdict, Verdict::Protected, "{path}");
        }
    }

    /// Every shipped pattern has to compile, because `compile` drops the
    /// ones that don't. A protected rule that silently matches nothing is
    /// the worst failure this module has.
    #[test]
    fn every_shipped_pattern_is_a_valid_glob() {
        for rule in &RulesDb::embedded().rules {
            for pattern in &rule.patterns {
                assert!(
                    build_glob(pattern).is_ok(),
                    "{}: {pattern} is not a valid glob",
                    rule.id
                );
            }
        }
    }

    #[test]
    fn invalid_patterns_are_rejected_before_external_use() {
        let db = RulesDb::new(
            1,
            vec![Rule {
                id: "broken".into(),
                patterns: vec!["[".into()],
                category: Category::Unknown,
                verdict: Verdict::Review,
                description: "invalid test rule".into(),
            }],
        );

        let error = db
            .validate()
            .expect_err("invalid glob must fail validation");
        assert!(error.to_string().contains("broken"));
        assert!(error.to_string().contains("invalid glob pattern"));
    }

    #[test]
    fn rules_without_patterns_are_rejected() {
        let db = RulesDb::new(
            1,
            vec![Rule {
                id: "empty".into(),
                patterns: vec![],
                category: Category::Unknown,
                verdict: Verdict::Review,
                description: "rule with no patterns".into(),
            }],
        );

        let error = db
            .validate()
            .expect_err("a rule with no patterns must fail validation");
        assert!(error.to_string().contains("empty"));
        assert!(error.to_string().contains("can never match"));
    }

    #[test]
    fn embedded_protected_rules_precede_external_rules() {
        let external = RulesDb::new(
            1,
            vec![Rule {
                id: "unsafe-override".into(),
                patterns: vec!["**/*.msi".into()],
                category: Category::Installer,
                verdict: Verdict::Safe,
                description: "must not shadow protected rules".into(),
            }],
        )
        .with_embedded_protected_rules();

        let (category, verdict, rule) =
            external.classify(std::path::Path::new("/tmp/windows/installer/setup.msi"));
        assert_eq!(category, Category::SystemCritical);
        assert_eq!(verdict, Verdict::Protected);
        assert_eq!(
            rule.map(|rule| rule.id.as_str()),
            Some("windows-installer-cache")
        );
    }

    /// Issue #41. Under substring matching every one of these matched a
    /// rule written for somewhere else on the disk, and `review` is an
    /// actionable verdict — the app offered to move them.
    #[test]
    fn rules_do_not_reach_outside_the_paths_they_name() {
        let db = RulesDb::embedded();
        for path in [
            "/home/user/tmp/tax-return.pdf", // not /tmp
            "/home/user/var/log/notes.txt",  // not /var/log
            "/home/user/var/tmp/notes.txt",  // not /var/tmp
            "/home/user/project/var/tmp/session.dat",
            "/opt/homebrew/var/tmp/formula.lock",
            "/home/user/Downloads/holiday.dmgx", // not a .dmg
            "/home/user/mytmp/scratch.bin",
        ] {
            let (cat, _, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::Unknown, "{path} matched {rule:?}");
        }
    }

    /// The same rules still have to fire where they were meant to.
    #[test]
    fn rules_still_reach_the_paths_they_do_name() {
        let db = RulesDb::embedded();
        for (path, expected) in [
            ("/tmp/build-9a2f/out.o", Category::TempFile),
            ("/var/tmp/systemd-private/x", Category::TempFile),
            ("/private/var/tmp/com.apple.launchd/x", Category::TempFile),
            (
                "C:\\Users\\x\\AppData\\Local\\Temp\\a.tmp",
                Category::TempFile,
            ),
            (
                "/home/u/proj/node_modules/react/index.js",
                Category::BuildArtifact,
            ),
            ("/home/u/proj/target/debug/app", Category::BuildArtifact),
            (
                "/home/u/.cache/pip/wheels/a.whl",
                Category::PackageManagerCache,
            ),
        ] {
            let (cat, _, _) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, expected, "{path}");
        }
    }

    #[test]
    fn chrome_cache_is_safe_to_remove_on_each_platform() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/.cache/google-chrome/Default/Cache/data_0",
            "C:\\Users\\x\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache\\data_0",
            "/Users/x/Library/Caches/Google/Chrome/Default/Cache/data_0",
            "/Users/x/Library/Caches/Google/Chrome/Default/Code Cache/js/index",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::BrowserCache, "{path} matched {rule:?}");
            assert_eq!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    #[test]
    fn chrome_profile_data_is_not_safe_to_remove() {
        let db = RulesDb::embedded();
        let path = "/Users/x/Library/Application Support/Google/Chrome/Default/History";
        let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
        assert_eq!(cat, Category::Unknown, "{path} matched {rule:?}");
        assert_ne!(verdict, Verdict::Safe, "{path} matched {rule:?}");
    }

    /// Issue #40. `/mozilla/firefox/profiles` covered the whole profile
    /// directory, so bookmarks, history, logins and cookies were listed
    /// under "Safe to remove" and `quarantine_finding` accepted them.
    /// Only cache2 is cache; everything else in the profile is user data.
    #[test]
    fn firefox_profile_data_is_not_safe_to_remove() {
        let db = RulesDb::embedded();
        for path in [
            "C:\\Users\\x\\AppData\\Roaming\\Mozilla\\Firefox\\Profiles\\ab12.default\\logins.json",
            "C:\\Users\\x\\AppData\\Roaming\\Mozilla\\Firefox\\Profiles\\ab12.default\\places.sqlite",
            "C:\\Users\\x\\AppData\\Roaming\\Mozilla\\Firefox\\Profiles\\ab12.default\\cookies.sqlite",
            "/home/u/.mozilla/firefox/ab12.default/key4.db",
        ] {
            let (_, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_ne!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    /// The cache the rule is actually named after still classifies.
    #[test]
    fn firefox_cache_is_still_safe_to_remove() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/.cache/mozilla/firefox/ab12.default/cache2/entries/A1B2",
            "C:\\Users\\x\\AppData\\Local\\Mozilla\\Firefox\\Profiles\\ab12.default\\cache2\\entries\\A1B2",
            "/Users/x/Library/Caches/Firefox/Profiles/ab12.default/cache2/entries/A1B2",
        ] {
            let (cat, verdict, _) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::BrowserCache, "{path}");
            assert_eq!(verdict, Verdict::Safe, "{path}");
        }
    }

    #[test]
    fn npm_cache_is_safe_to_remove() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/.npm/_cacache/content-v2/sha512/aa/package",
            "/Users/u/.npm/_cacache/index-v5/ab/cd",
            "C:\\Users\\u\\AppData\\Local\\npm-cache\\_cacache\\content-v2\\sha512\\aa\\package",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(
                cat,
                Category::PackageManagerCache,
                "{path} matched {rule:?}"
            );
            assert_eq!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    #[test]
    fn npm_state_outside_the_download_cache_is_not_marked_safe() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/.npmrc",
            "/home/u/.npm/_logs/2026-09-12-debug.log",
            "C:\\Users\\u\\AppData\\Roaming\\npm\\npmrc",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::Unknown, "{path} matched {rule:?}");
            assert_ne!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    #[test]
    fn pnpm_store_is_safe_to_remove() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/.local/share/pnpm/store/v3/files/aa/bb",
            "/Users/u/Library/pnpm/store/v3/files/aa/bb",
            "C:\\Users\\u\\AppData\\Local\\pnpm\\store\\v3\\files\\aa\\bb",
            "/home/u/.pnpm-store/v3/files/aa/bb",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(
                cat,
                Category::PackageManagerCache,
                "{path} matched {rule:?}"
            );
            assert_eq!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    /// The pnpm home directory holds the store, but also the pnpm binary
    /// itself and globally installed packages — neither is a download
    /// cache.
    #[test]
    fn pnpm_home_outside_the_store_is_not_marked_safe() {
        let db = RulesDb::embedded();
        for path in [
            "/Users/u/Library/pnpm/pnpm",
            "/home/u/.local/share/pnpm/global/5/.npmrc",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::Unknown, "{path} matched {rule:?}");
            assert_ne!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    #[test]
    fn yarn_cache_is_safe_to_remove() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/.cache/yarn/v6/npm-react-18.2.0.zip",
            "/Users/u/Library/Caches/Yarn/v6/npm-react-18.2.0.zip",
            "C:\\Users\\u\\AppData\\Local\\Yarn\\Cache\\v6\\npm-react-18.2.0.zip",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(
                cat,
                Category::PackageManagerCache,
                "{path} matched {rule:?}"
            );
            assert_eq!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    /// Yarn Berry's Plug'n'Play loader reads packages straight out of the
    /// cache archives — a project's `.yarn/cache` or the global `.yarn/berry/cache`
    /// — so these paths are `review`, not `safe`: quarantining them breaks
    /// imports until `yarn install` restores the cache.
    #[test]
    fn yarn_pnp_caches_are_review_not_safe() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/proj/.yarn/cache/react-npm-18.2.0.zip",
            "/home/u/.yarn/berry/cache/react-npm-18.2.0.zip",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(
                cat,
                Category::PackageManagerCache,
                "{path} matched {rule:?}"
            );
            assert_eq!(verdict, Verdict::Review, "{path} matched {rule:?}");
        }
    }

    /// A project's `.yarn` directory keeps the Yarn release binary,
    /// plugins and editor SDKs next to `cache` — only `cache` is
    /// re-downloaded packages.
    #[test]
    fn yarn_support_files_outside_the_cache_are_not_marked_safe() {
        let db = RulesDb::embedded();
        for path in [
            "/home/u/proj/.yarn/releases/yarn-4.5.0.cjs",
            "/home/u/proj/.yarn/sdks/typescript/bin/tsc",
            "/home/u/proj/.yarnrc.yml",
        ] {
            let (cat, verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(cat, Category::Unknown, "{path} matched {rule:?}");
            assert_ne!(verdict, Verdict::Safe, "{path} matched {rule:?}");
        }
    }

    /// An installed application's own repair binary is not a reclaimable
    /// download. `unknown` is the right answer: report::build drops those,
    /// so it never reaches the user as an actionable row.
    #[test]
    fn installed_application_binaries_are_not_installers() {
        let db = RulesDb::embedded();
        let (cat, _, rule) =
            db.classify(std::path::Path::new("C:/Program Files/SomeApp/setup.exe"));
        assert_eq!(cat, Category::Unknown);
        assert!(rule.is_none());
    }

    /// Issue #159. One common path per embedded rule, in base.json order —
    /// the fixture that fails loudly when a rules edit stops a rule matching
    /// where it used to. Asserting the rule id (not just the category)
    /// proves the named rule fired rather than some other pattern that
    /// happens to produce the same verdict.
    ///
    /// The paths are chosen to reach only their own rule: the WinSxS and
    /// Installer-cache fixtures use extensions the installer rule doesn't
    /// claim, so they can't pass through `installer-packages` by accident.
    const EMBEDDED_RULE_FIXTURES: &[(&str, &str, Category, Verdict)] = &[
        (
            "C:/Windows/System32/DriverStore/FileRepository/nv_dispi.inf",
            "windows-driverstore",
            Category::SystemCritical,
            Verdict::Protected,
        ),
        (
            "C:/Windows/WinSxS/amd64_microsoft-windows-netfx/component.dll",
            "windows-winsxs",
            Category::SystemCritical,
            Verdict::Protected,
        ),
        (
            "C:/Windows/Installer/9f3ab2.msp",
            "windows-installer-cache",
            Category::SystemCritical,
            Verdict::Protected,
        ),
        (
            "/home/u/.cache/google-chrome/Default/Cache/f_000001",
            "chrome-cache",
            Category::BrowserCache,
            Verdict::Safe,
        ),
        (
            "/home/u/.cache/mozilla/firefox/ab12.default/cache2/entries/9F3AB",
            "firefox-cache",
            Category::BrowserCache,
            Verdict::Safe,
        ),
        (
            "/home/u/proj/target/release/diskern",
            "rust-target",
            Category::BuildArtifact,
            Verdict::Review,
        ),
        (
            "/home/u/proj/node_modules/react/index.js",
            "node-modules",
            Category::BuildArtifact,
            Verdict::Review,
        ),
        (
            "C:/Users/u/AppData/Local/pip/cache/wheels/aa/pkg.whl",
            "pip-cache",
            Category::PackageManagerCache,
            Verdict::Safe,
        ),
        (
            "/home/u/.npm/_cacache/index-v5/ab/cd/entry",
            "npm-cache",
            Category::PackageManagerCache,
            Verdict::Safe,
        ),
        (
            "/home/u/.local/share/pnpm/store/v3/files/aa/bb",
            "pnpm-store",
            Category::PackageManagerCache,
            Verdict::Safe,
        ),
        (
            "/Users/u/Library/Caches/Yarn/v6/npm-react-18.2.0.zip",
            "yarn-cache",
            Category::PackageManagerCache,
            Verdict::Safe,
        ),
        (
            "/home/u/proj/.yarn/cache/react-npm-18.2.0.zip",
            "yarn-pnp-cache",
            Category::PackageManagerCache,
            Verdict::Review,
        ),
        (
            "/var/log/apt/history.log",
            "unix-system-logs",
            Category::Log,
            Verdict::Review,
        ),
        (
            "/Users/u/Library/Logs/SomeApp/app.log",
            "macos-user-logs",
            Category::Log,
            Verdict::Review,
        ),
        (
            "C:/Users/u/AppData/Local/Microsoft/Windows/WER/ReportQueue/x.wer",
            "windows-crash-logs",
            Category::Log,
            Verdict::Review,
        ),
        (
            "/home/u/Downloads/Diskern_0.1.0_amd64.dmg",
            "installer-packages",
            Category::Installer,
            Verdict::Review,
        ),
        (
            "C:/Users/u/AppData/Local/Temp/scratch.tmp",
            "temp-dirs",
            Category::TempFile,
            Verdict::Review,
        ),
    ];

    #[test]
    fn each_embedded_rule_classifies_a_common_path() {
        let db = RulesDb::embedded();
        for &(path, id, category, verdict) in EMBEDDED_RULE_FIXTURES {
            let (cat, actual_verdict, rule) = db.classify(std::path::Path::new(path));
            assert_eq!(rule.map(|rule| rule.id.as_str()), Some(id), "{path}");
            assert_eq!(cat, category, "{path}");
            assert_eq!(actual_verdict, verdict, "{path}");
        }
    }

    /// The fixture table only protects the rules it names: a rule added to
    /// base.json without a row here is coverage that silently doesn't exist.
    #[test]
    fn every_embedded_rule_has_a_fixture() {
        for rule in &RulesDb::embedded().rules {
            assert!(
                EMBEDDED_RULE_FIXTURES
                    .iter()
                    .any(|(_, id, _, _)| *id == rule.id),
                "no fixture path for rule {}",
                rule.id
            );
        }
    }
}
