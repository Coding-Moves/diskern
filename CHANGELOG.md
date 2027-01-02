# Changelog

All notable changes to Diskern are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.4.0] — 2027-01-02

### Added

<!-- fragment: 154-category-badges-on-result-rows.added.md sha256=9d78707fcf0a70a7bfe47fc51de91c84e5b5aef5fa5de5e9c7f204beb5267790 -->
- Display small, readable category badges on finding result rows so users can
  scan and identify result categories faster.

<!-- fragment: 155-pnpm-yarn-cache-rules.added.md sha256=6c491b2aedaa13f146d207b1e8ffb48be6cf8564da18cdec72a1e0a9394f8311 -->
- Add safe rules for the pnpm package store and the Yarn download caches
  (Yarn 1 global cache, Yarn Berry per-project and global caches),
  classified as regenerable package-manager cache.

<!-- fragment: 156-sr-announcements.added.md sha256=07e0524f59b60e5ca1b4f9c0776d3d164d4a34ffcae08c6a1445ad67310d2bfb -->
- The desktop app's scan panel now announces each new scan stage to screen
  readers through a polite, visually-hidden live region — including when a
  scan is stopping — while the rapidly updating file and byte counters stay
  silent instead of chattering on every progress tick.

<!-- fragment: 157-desktop-report-export.added.md sha256=5353fc5688448df03c1dfb39036219a5ab8d80907a07b5449417174239320043 -->
- Add an `Export report` action, folder rescan shortcut, and instant findings
  filter for completed scans in the desktop app, plus live download progress in
  the auto-update toast.

<!-- fragment: 158-top-categories-summary.added.md sha256=6502e87ad42f127fd9c7387a8f8fe5b427c4caaeeb7f3d134048600d89c3e33b -->
- Show a compact top-categories summary card above detailed scan results
  ranking space by reclaimable bytes for both preview and final reports.

<!-- fragment: 166-json-output-file.added.md sha256=5207b86923f98eee6a20bfbe97d01c59d8e15c4d0b38f8e140cea4afe57f77a5 -->
- Add `diskern scan <dir> --json --output <file>` to write the JSON scan
  report to a file instead of printing it to stdout.

<!-- fragment: 167-website-download-and-safety-polish.added.md sha256=b89188626071b932f7bd233e9cdeda5d7aa73e5f0c479013c21aacb6f839c962 -->
- Add interactive download feedback animations and safe first-run guidance on
  the website, and align the "How it works" copy with Diskern's reversible
  manifest-backed quarantine.

<!-- fragment: 182-trust-safety.added.md sha256=b71cc1d0d0a94edd4418cd000921419ef65e3e5ffa725e421ed6ef9874d46bcd -->
- The site homepage now explains Diskern's scan, review, and quarantine safety flow.

<!-- fragment: 282-copy-path.added.md sha256=8a2dd25096adf1394ddbe083d6df93c29b78dcd9620d0c78cb2f750ea7be9b1b -->
- Adds a quiet Copy path button to finding, duplicate and quarantine rows. It
  copies the exact path, says Copied for a moment, and shows a short note next
  to the row if the clipboard refuses.

- Long result lists in the desktop app now mount a first page instead of
  every row: each findings category shows 100 rows, the duplicates panel
  100 sets, and each duplicate set 25 paths, with a Show more / Show less
  toggle revealing or re-capping the rest — large scans no longer push
  thousands of rows into the DOM, so scrolling and expanding stay smooth
- Desktop scans now stream provisional finding rows while the walk is still
  running, then replace them with the final graph- and duplicate-checked report
  before any quarantine action is offered
- The CLI now exposes the deterministic AI narration seam with `diskern scan
  --explain`, summarising the finished report without changing verdicts or actions
- The CLI now supports `diskern scan --exclude <dir>` to skip extra
  directories alongside the platform defaults
- Structured `tracing` logging is now initialized in both the CLI and the
  desktop app (`RUST_LOG`)
- Desktop scans now show which stage is running after the file walk, so
  long impact-graph, classification, and duplicate checks no longer look frozen
- npm download caches are now classified as safe package-manager cache files
- The desktop app now honours the `prefers-reduced-motion` OS/browser
  setting, so the scan progress bar and any future animations or
  transitions settle instead of sweeping or looping when reduced motion
  is requested
- Result sections and file actions in the desktop app now transition
  smoothly: sections animate open and closed instead of appearing
  instantly, quarantine/restore/purge controls fade between their idle,
  confirm and working states, and working labels show a small spinner —
  all covered by the reduced-motion setting above
- The desktop app's scanning state is now a branded panel: a shield mark
  pulses gently beside "Scanning safely… nothing is being changed", the
  live file and byte counters keep ticking underneath, the indeterminate
  sweep animates on transforms so it cannot shift layout, and cancelling
  settles into a dimmed, motionless state — all covered by the same
  reduced-motion setting
- The desktop app has one reusable brand mark: the shield-check SVG now
  lives in a `BrandMark` component (stroke-only, `currentColor`, always
  decorative) shared by the header and the scanning panel, so future
  empty or update states reuse the same asset instead of copying markup
- The desktop updater now shows a small status toast instead of jumping
  straight to the confirm dialog: checking, downloading, ready and
  installing each get a quiet line, an update deferred by running work
  waits and says so — then prompts once the app goes quiet — and a failed
  download or install reads "Update failed — you can keep using Diskern"
  rather than looking like the app froze

### Fixed

<!-- fragment: 152-keyboard-focus.fixed.md sha256=7814d05f5da3f0251041d9fdac5e7a3977345a58eabbc7ee2d7471376966162d -->
- Shows a clear keyboard focus ring around interactive controls without adding it for ordinary mouse clicks.

<!-- fragment: 153-fix-empty-state-copy.fixed.md sha256=6001d93bf2f68c54b378f1ddb8485676099e3f1f5c2d154a7a05b2eab2d86f4b -->
- Make the first scan empty state more helpful

<!-- fragment: 165-audit-safety-language.fixed.md sha256=c871a57c96e82660a561e0c27c8a9b1805335f477d0b3d705bf35feac6e17b7b -->
- Rename 'Safe to remove' to 'Safe to quarantine'

<!-- fragment: 192-purge-failure-details.fixed.md sha256=2954a673fb8c2a642b25203f7ab5bfbe9b3fee1d5c8c3bda4ba718b818d49ec6 -->
- Show which quarantined files a purge could not remove, and why, instead
  of only a count.

<!-- fragment: 193-quarantine-pagination.fixed.md sha256=0c9adf3e214f9cdd3c645499d93065f4a1f1cce913f922c4633007e887cc68b2 -->
- Show large quarantine histories in 50-row pages while preserving access to
  every record, restore actions, and full-history purge confirmation.

<!-- fragment: 194-atomic-json-reports.fixed.md sha256=844ace96952a3623f75cfbdb05bd3783d439c4a223f6848d5ff219692cbe8017 -->
- Write CLI JSON reports atomically so failed exports preserve existing reports
  and leave no partial output at new destinations.

- Concurrent quarantine operations now serialize destination selection, movement
  and manifest updates; quarantine and restore refuse to overwrite existing
  destinations, including during cross-filesystem copies (#195)

- The CLI scan report now shows a risky finding's real size on its row
  instead of "0 B"; the risky section's totals are labelled "reclaimable"
  so the zero still reads as nothing on offer, never as the file's size
- The impact graph now recognises Go, Maven, Gradle, Ruby, PHP, and Dart
  project stores, so live build output is not treated like abandoned data
- The desktop duplicate panel now hides quarantined paths and recalculates
  wasted bytes after quarantine or restore actions
- Desktop updates now wait while scan, quarantine, restore, or purge operations
  are running, and new file operations are blocked once update installation
  starts
- The desktop app prints sizes in the unit that fits — B, KB, MB, GB or
  TB — instead of always GB, so small findings no longer read "0.00 GB"
  and multi-GB rows are no longer four-digit MB numbers. Matches the
  CLI's `human_bytes`, including the carry that prints 999 999 bytes as
  "1.0 MB" rather than "1000.0 KB"
- The CLI scan summary now says "1 file" instead of "1 files" when a
  scan sees exactly one file
- Shortened flattened quarantine filenames and bounded path components so
  deeply nested paths still move cleanly on Windows (`MAX_PATH`)
- Removed unused finding categories for duplicate files and empty folders,
  since duplicates already have their own report section and empty folders are
  not produced by the scanner

### Changed

<!-- fragment: 161-faster-scans-and-dedup-progress.changed.md sha256=b90604e0f59bbc8e32867b35cb1559aee4f55b0faa949a08c8cb5d60c92faf75 -->
- Speed up disk scanning by up to 6.6x with parallel directory metadata
  prefetching, a combined single-pass rules automaton, a 4 KiB head/tail
  duplicate pre-hash filter, and live duplicate-candidate hashing progress.

<!-- fragment: 170-concurrent-prs.changed.md sha256=e69ac81a3418fa85b5a4e3d005a42d3254c466b204edb8050f90b23a5b78b194 -->
- Prepare concurrent pull requests for GitHub's merge queue with a required
  CI gate, reviewed branch rules, and an installation/recovery procedure.
  Separate desktop component tests and collect release notes from individual
  change fragments to reduce repeated merge conflicts.

### Contributors

Special thanks and a warm welcome to the 7 first-time contributors who shipped
their first pull requests in this release, alongside returning contributors:

- [@LouisDeconinck](https://github.com/LouisDeconinck) *(first-time contributor)* —
  `prefers-reduced-motion` support, smooth section and row-action transitions,
  branded scanning panel and shared `BrandMark`, updater progress toast, capped
  result lists, polite screen-reader scan announcements, fitting byte units, CLI
  `--output` flag and end-to-end binary tests, pnpm and Yarn cache rules,
  canonical rule tests, real file sizes on risky CLI rows, singular one-file
  summaries, and `dashmap` cleanup
- [@AkashGowdaNC](https://github.com/AkashGowdaNC) *(first-time contributor)* —
  clearer "Safe to quarantine" wording and practical scan examples in the empty
  state
- [@littfed](https://github.com/littfed) *(first-time contributor)* — category
  badges on finding rows and the compact top-categories summary card
- [@Codex4607](https://github.com/Codex4607) *(first-time contributor)* — Trust
  & Safety section on the landing page
- [@masukai](https://github.com/masukai) *(first-time contributor)* — expandable
  per-file failure details when a quarantine purge cannot remove specific files
- [@jay23606](https://github.com/jay23606) *(first-time contributor)* — visible
  `:focus-visible` keyboard focus rings across desktop controls
- [@PhysBY](https://github.com/PhysBY) *(first-time contributor)* — zero-shift
  `Copy path` button across finding, duplicate, and quarantine rows
- [@Muawiya-contact](https://github.com/Muawiya-contact) — 6.6x faster parallel
  scanning and cancellable streaming BLAKE3 dedup, live preview streaming and
  scan phase progress, instant findings filter and JSON/Markdown report export,
  50-row quarantine pagination, concurrent quarantine overwrite protection,
  multi-ecosystem impact graph, CLI `--explain` and `--exclude` flags, atomic
  JSON exports, npm cache rule, merge-queue safeguards, first-run and
  sponsorship docs, and landing-page download progress UX
- [@vhmns14](https://github.com/vhmns14) — `tracing` subscriber initialization in
  the CLI and desktop app
- [@dependabot](https://github.com/apps/dependabot) and
  [@github-actions](https://github.com/apps/github-actions) — automated Cargo,
  npm, and GitHub Actions dependency updates

## [0.3.0] — 2026-09-12

### Changed

- Desktop quarantine now uses the exact finding from the completed backend
  report, with graph-aware verdicts, generation-scoped report authority and
  fail-closed stale-finding checks; frontend verdict values are never trusted
- CI now runs the desktop backend tests in the Tauri app job, making release
  checks catch shared engine/app regressions on every supported platform

### Fixed

- The landing-page Windows installer label now matches the selected MSI or
  EXE release asset
- Scans now report missing or unreadable roots from the shared engine, so the
  desktop app and CLI both fail clearly instead of returning an empty report
- Repeated and nested scan roots are only counted once, so selecting a parent
  directory and one of its children no longer doubles file counts or bytes
- The CLI preserves scan-root context in OS-specific invalid-root errors,
  including Windows cases where a child path sits under a regular file
- The CLI scan summary now uses singular wording for one finding or one
  duplicate set
- The landing page now applies its theme to the document root, preventing
  light scrollbars, white overscroll areas, and a white flash before React loads
- The landing page package lockfile name now matches `package.json`, keeping
  npm install and Pages builds aligned
- The system temp rule no longer reaches user and project `var/tmp` directories
- Chrome caches under macOS `~/Library/Caches` now appear in scan reports
- A relative scan root no longer hides every finding a root-anchored rule
  would have made. `diskern scan tmp` from `/var` reported nothing to
  clean; roots are resolved to absolute paths before the walk
- Scanning a root inside an excluded directory says so, instead of walking
  it to an empty report that reads like a clean disk

### Contributors

- [@Muawiya-contact](https://github.com/Muawiya-contact) — release readiness,
  scan-root accounting, shared root-error handling, absolute-root fixes,
  docs, CI cleanup, and site/package maintenance
- [@Akimbo92i](https://github.com/Akimbo92i) — Windows installer download
  label fix and regression tests
- [@alexsmolya](https://github.com/alexsmolya) — report-backed quarantine
  authority and stale-finding safety
- [@be-student](https://github.com/be-student) — invalid scan-root handling,
  macOS Chrome cache coverage, and safer system temp matching
- [@uchiha-suraj](https://github.com/uchiha-suraj) — landing-page theme
  root fix
- [@vhmns14](https://github.com/vhmns14) — singular CLI summary wording,
  AI-feature CI coverage, and desktop backend test coverage
- [@github-actions](https://github.com/apps/github-actions) — automated Rust
  dependency refresh

## [0.2.0] — 2026-09-07

### Added

- `diskern scan --rules <file>` to test scans with an external rules
  database. Patterns are validated before the scan starts, and the
  embedded `protected` rules stay in front of the supplied ones, so a
  rules file can add coverage but never shadow a system-critical path
- Cancel a running scan from the desktop app
- `diskern scan` prints the findings themselves — grouped by verdict and
  category, with `--top` to cap each group and `--verdict` to filter
- Rules for logs and installers, so both categories are reachable, with the
  Windows Installer cache explicitly protected from them
- CI type-checks the Tauri crate whenever the app or the engine changes,
  instead of leaving app breakage to surface at release time
- Automated RUSTSEC auditing: a weekly `cargo audit` that files and closes
  a labelled tracking issue, and an auto-fix workflow that opens a
  dependency-update PR when an advisory lands
- Community docs: contributing guide, code of conduct, security policy
- Per-section READMEs and an architecture overview
- Quarantine keeps a manifest, so a quarantined file can be restored
  after the app is closed. The desktop app gained a Quarantine panel with
  per-file restore and an explicit purge
- The impact graph reaches the report: a dependency store a live project
  depends on is now marked more cautiously than an abandoned one, with
  "referenced by N projects" as the evidence

### Changed

- Licensed under MIT
- Rule patterns are globs rather than substrings, so a rule stays inside
  the directory it names. The Firefox rule covers `cache2` rather than
  the whole profile, and `/tmp` no longer matches `~/tmp`
- Excludes are matched on whole path components after normalization, so
  `/run` stops excluding `/runtime-data` and a differently-cased Windows
  root still matches
- `min_file_size` moved from `ScanOptions` to `ReportOptions` as
  `dedup_min_size`: it is a dedup knob and was hiding small files from
  the whole report
- The reclaimable headline no longer counts the same bytes twice, and no
  longer counts bytes on files the app refuses to act on
- `cargo audit` ignores seventeen unfixable transitive advisories from
  Tauri's Linux GTK3 stack, listed with a reason each in
  `.cargo/audit.toml`

### Fixed

- Restoring a quarantined file across filesystems no longer fails with
  `EXDEV`
- Restore refuses when something is already at the original path, rather
  than overwriting it — quarantine a cache, keep using the app, change
  your mind, and the file the app rebuilt survives
- A file whose path can't be recorded in the manifest is not moved at
  all, instead of being moved and then losing its record
- The scan progress ticker thread stops from a guard, so a panicking or
  cancelled scan can't leave it emitting for the rest of the process
- Two files that flatten to the same quarantine name no longer overwrite
  each other
- Purging an empty quarantine is a no-op rather than an error
- A directory holding two project markers (`Cargo.toml` and
  `package.json`, say) is recognised as both kinds rather than whichever
  the walk happened to see last, which had made the verdict on its build
  output depend on walk order

## [0.1.0]

Initial development version.

- `diskern-core`: parallel scanner, BLAKE3 dedup, deterministic rules
  database, evidence-based risk scoring, quarantine-only actions
- `diskern-cli`: `diskern scan <dir>` with summary and `--json` output
- Desktop app: Tauri v2 + React with live scan progress and signed
  auto-updates
