//! Reference/impact graph — the research core of Diskern.
//!
//! Goal: answer "what breaks if I remove X?" with evidence. Nodes are
//! filesystem artifacts (files, dirs, SDKs, projects); edges are typed
//! references (lockfile pins, symlinks, PATH entries, project configs).
//!
//! v0 scope: detect project roots (Cargo.toml, package.json, etc.) and
//! link them to the dependency stores they reference. Everything else
//! (dynamic linking, registry, plists) comes later.

use crate::FileEntry;
use petgraph::graph::{DiGraph, NodeIndex};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// A file whose presence makes the directory holding it a project root,
/// and the stores a project of that kind owns.
///
/// Root-level stores only, in v0. `__pycache__` and nested `node_modules`
/// exist at every depth and belong to whatever encloses them, which is a
/// containment question rather than a reference one.
const PROJECTS: &[(&str, ProjectKind, &[&str])] = &[
    ("cargo.toml", ProjectKind::Cargo, &["target"]),
    ("package.json", ProjectKind::Npm, &["node_modules"]),
    ("pyproject.toml", ProjectKind::Python, &[".venv", "venv"]),
    ("go.mod", ProjectKind::Go, &["vendor"]),
    ("pom.xml", ProjectKind::Maven, &["target"]),
    ("build.gradle", ProjectKind::Gradle, &["build", ".gradle"]),
    (
        "build.gradle.kts",
        ProjectKind::Gradle,
        &["build", ".gradle"],
    ),
    ("gemfile", ProjectKind::Ruby, &["vendor/bundle"]),
    ("composer.json", ProjectKind::Php, &["vendor"]),
    ("pubspec.yaml", ProjectKind::Dart, &[".dart_tool", "build"]),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Node {
    File(PathBuf),
    ProjectRoot { path: PathBuf, kind: ProjectKind },
    DependencyStore(PathBuf), // e.g. a node_modules dir, ~/.cargo/registry
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProjectKind {
    Cargo,
    Npm,
    Python,
    Go,
    Maven,
    Gradle,
    Ruby,
    Php,
    Dart,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Edge {
    /// Project depends on this store/file (from lockfile or config).
    References,
    /// Filesystem containment.
    Contains,
    /// Symlink or hard link.
    LinksTo,
}

#[derive(Default)]
pub struct ImpactGraph {
    pub graph: DiGraph<Node, Edge>,
    index: HashMap<PathBuf, NodeIndex>,
}

impl ImpactGraph {
    /// Build the graph from one pass over the scanned entries.
    ///
    /// Two things come out of that pass: which directories are project
    /// roots (they hold a marker file), and which are dependency stores
    /// (an entry lives under one). A `References` edge is added for each
    /// project to the store it owns.
    ///
    /// A project whose own store wasn't scanned is linked to the nearest
    /// enclosing project's store of the same kind instead. That is not a
    /// guess: npm workspaces hoist dependencies to the repository root and
    /// Cargo workspaces share one `target/`, so the members really do
    /// reference it — and it is where the "referenced by 3 projects"
    /// number comes from rather than always being 1.
    pub fn from_entries(entries: &[FileEntry]) -> Self {
        static NEVER: AtomicBool = AtomicBool::new(false);
        Self::from_entries_cancellable(entries, &NEVER)
            .expect("a run that cannot be cancelled cannot stop early")
    }

    /// [`from_entries`], abandoned as soon as `cancelled` is set.
    ///
    /// This walks every entry's ancestors, which is a second or so per
    /// million entries — long enough that a Cancel arriving during it
    /// would otherwise do nothing until the stage after it started. The
    /// walk and the hashing pass both stop promptly; this has to as well,
    /// or it just moves the dead spot.
    pub fn from_entries_cancellable(entries: &[FileEntry], cancelled: &AtomicBool) -> Option<Self> {
        // A set of kinds per root, not one: a directory holding both a
        // `Cargo.toml` and a `package.json` is both projects, and it is a
        // shape that turns up constantly — any Rust binary with a web
        // front end, this repository's own `app/` among them. Keeping one
        // kind meant whichever marker the walk happened to yield last
        // won, so one of `target/` and `node_modules/` came back
        // unreferenced, and *which* one changed with directory order.
        //
        // Ordered maps, so the graph a given scan produces is the same
        // graph every time. Verdicts are meant to be deterministic, and a
        // reference count feeds straight into one.
        let mut roots: BTreeMap<PathBuf, BTreeSet<ProjectKind>> = BTreeMap::new();
        let mut stores: HashSet<PathBuf> = HashSet::new();
        // Memoize parent-directory store membership across entries: in a
        // `node_modules` or `target` tree, hundreds of files share the same
        // directory, so walking ancestors once per unique directory avoids
        // millions of redundant `Path::ends_with` checks and allocations.
        let mut dir_has_store: HashMap<PathBuf, bool> = HashMap::new();

        for entry in entries {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            let in_store = match entry.path.parent() {
                Some(parent) => {
                    if let Some(&cached) = dir_has_store.get(parent) {
                        cached
                    } else {
                        let entry_stores = enclosing_stores(&entry.path);
                        let has = !entry_stores.is_empty();
                        stores.extend(entry_stores);
                        dir_has_store.insert(parent.to_path_buf(), has);
                        has
                    }
                }
                None => false,
            };

            // A marker inside a dependency store marks nothing: every npm
            // package ships a package.json, and there are tens of
            // thousands of them under one node_modules.
            if in_store {
                continue;
            }
            let Some(kind) = marker_kind(&entry.path) else {
                continue;
            };
            if let Some(dir) = entry.path.parent() {
                roots.entry(dir.to_path_buf()).or_default().insert(kind);
            }
        }

        let mut graph = Self::default();
        for (root, kinds) in &roots {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            for kind in kinds {
                let owned = stores_of(root, *kind, &stores);
                let targets = if owned.is_empty() {
                    shared_store(root, *kind, &roots, &stores)
                } else {
                    owned
                };

                for store in targets {
                    // Keyed by path, so a root that is two kinds is still
                    // one node with one edge per store — and one project
                    // for anything counting references.
                    let from = graph.node(Node::ProjectRoot {
                        path: root.clone(),
                        kind: *kind,
                    });
                    let to = graph.node(Node::DependencyStore(store));
                    if graph.graph.find_edge(from, to).is_none() {
                        graph.graph.add_edge(from, to, Edge::References);
                    }
                }
            }
        }
        Some(graph)
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn node(&mut self, node: Node) -> NodeIndex {
        let key = match &node {
            Node::File(p) | Node::DependencyStore(p) => p.clone(),
            Node::ProjectRoot { path, .. } => path.clone(),
        };
        if let Some(&ix) = self.index.get(&key) {
            return ix;
        }
        let ix = self.graph.add_node(node);
        self.index.insert(key, ix);
        ix
    }

    /// How many project roots reference this path (directly, v0)?
    /// This number feeds risk::downgrade — the "breaks 17 projects" number.
    ///
    /// Answers for the nearest enclosing node as well as for the path
    /// itself, because findings are files and the thing projects reference
    /// is the store above them: nothing points at
    /// `proj/node_modules/react/index.js`, but three projects may well
    /// point at the `proj/node_modules` it sits in.
    pub fn referencing_projects(&self, path: &std::path::Path) -> usize {
        if self.index.is_empty() {
            return 0;
        }
        let mut projects = HashSet::new();
        for ancestor in path.ancestors() {
            let Some(&ix) = self.index.get(ancestor) else {
                continue;
            };
            projects.extend(
                self.graph
                    .neighbors_directed(ix, petgraph::Direction::Incoming)
                    .filter_map(|n| match &self.graph[n] {
                        Node::ProjectRoot { path, .. } => Some(path.as_path()),
                        _ => None,
                    }),
            );
        }
        projects.len()
    }
}

/// Dependency stores this path sits inside, if any.
///
/// This returns every matching store ancestor. That keeps broad stores like
/// PHP's `vendor` visible even when a package path also matches Ruby's more
/// specific `vendor/bundle` store.
fn enclosing_stores(path: &Path) -> Vec<PathBuf> {
    let mut stores = Vec::new();
    let mut current = path.parent();
    while let Some(dir) = current {
        if matching_store_len(dir).is_some() {
            stores.push(dir.to_path_buf());
        }
        current = dir.parent();
    }
    stores
}

fn matching_store_len(path: &Path) -> Option<usize> {
    let leaf = path.file_name()?.to_str()?;
    match leaf {
        "target" | "node_modules" | ".venv" | "venv" | "vendor" | "build" | ".gradle"
        | ".dart_tool" => Some(1),
        "bundle" => path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .filter(|&parent| parent == "vendor")
            .map(|_| 2),
        _ => None,
    }
}

/// Which kind of project a file marks, if it marks one.
fn marker_kind(path: &Path) -> Option<ProjectKind> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    PROJECTS
        .iter()
        .find(|(marker, _, _)| *marker == name)
        .map(|(_, kind, _)| *kind)
}

/// The stores this project owns that the scan actually saw.
fn stores_of(root: &Path, kind: ProjectKind, seen: &HashSet<PathBuf>) -> Vec<PathBuf> {
    PROJECTS
        .iter()
        .filter(|(_, k, _)| *k == kind)
        .flat_map(|(_, _, names)| names.iter())
        .map(|name| root.join(name))
        .filter(|store| seen.contains(store))
        .collect()
}

/// The store an enclosing project of the same kind owns — what a workspace
/// member uses when the dependencies were hoisted above it.
fn shared_store(
    root: &Path,
    kind: ProjectKind,
    roots: &BTreeMap<PathBuf, BTreeSet<ProjectKind>>,
    seen: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    for ancestor in root.ancestors().skip(1) {
        if !roots
            .get(ancestor)
            .is_some_and(|kinds| kinds.contains(&kind))
        {
            continue;
        }
        let stores = stores_of(ancestor, kind, seen);
        if !stores.is_empty() {
            return stores;
        }
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(paths: &[&str]) -> Vec<FileEntry> {
        paths
            .iter()
            .map(|p| FileEntry {
                path: PathBuf::from(p),
                size: 1,
                modified: None,
                accessed: None,
                is_symlink: false,
                identity: None,
                hash: None,
            })
            .collect()
    }

    #[test]
    fn a_project_references_the_store_beside_it() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/home/u/proj/package.json",
            "/home/u/proj/src/index.js",
            "/home/u/proj/node_modules/react/index.js",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/home/u/proj/node_modules/react/index.js")),
            1
        );
        // The project's own source is referenced by nothing.
        assert_eq!(
            graph.referencing_projects(Path::new("/home/u/proj/src/index.js")),
            0
        );
    }

    /// An abandoned store — no project alongside it — is the case this
    /// whole module exists to tell apart from the one above.
    #[test]
    fn an_unreferenced_store_is_referenced_by_nobody() {
        let graph =
            ImpactGraph::from_entries(&entries(&["/home/u/old-thing/node_modules/react/index.js"]));

        assert_eq!(
            graph.referencing_projects(Path::new("/home/u/old-thing/node_modules/react/index.js")),
            0
        );
    }

    /// Every npm package ships a package.json. Treating those as project
    /// roots would make one node_modules look like ten thousand projects.
    #[test]
    fn a_package_json_inside_node_modules_is_not_a_project() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/home/u/proj/package.json",
            "/home/u/proj/node_modules/react/package.json",
            "/home/u/proj/node_modules/react/node_modules/loose/package.json",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/home/u/proj/node_modules/react/package.json")),
            1
        );
    }

    /// The README's headline evidence. npm workspaces hoist dependencies
    /// to the repository root, so all three members really do reference
    /// the one store.
    #[test]
    fn hoisted_workspace_members_all_reference_the_shared_store() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/package.json",
            "/repo/packages/a/package.json",
            "/repo/packages/b/package.json",
            "/repo/node_modules/react/index.js",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/node_modules/react/index.js")),
            3
        );
    }

    /// A member with its own store uses that one, not the root's.
    #[test]
    fn a_member_with_its_own_store_does_not_borrow_the_roots() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/package.json",
            "/repo/packages/a/package.json",
            "/repo/packages/a/node_modules/x/index.js",
            "/repo/node_modules/react/index.js",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/packages/a/node_modules/x/index.js")),
            1
        );
        assert_eq!(
            graph.referencing_projects(Path::new("/repo/node_modules/react/index.js")),
            1
        );
    }

    #[test]
    fn cargo_workspace_members_share_one_target() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/Cargo.toml",
            "/repo/crates/core/Cargo.toml",
            "/repo/crates/cli/Cargo.toml",
            "/repo/target/debug/app",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/target/debug/app")),
            3
        );
    }

    /// A directory can be more than one kind of project, and both of its
    /// stores are then referenced. Keeping a single kind per root meant
    /// whichever marker the walk yielded last won, so one store came back
    /// unreferenced — and which one depended on directory order, which
    /// makes the verdict non-deterministic. Both orders are asserted.
    #[test]
    fn a_root_that_is_two_projects_references_both_of_its_stores() {
        let both = [
            "/proj/Cargo.toml",
            "/proj/package.json",
            "/proj/target/debug/app",
            "/proj/node_modules/react/index.js",
        ];
        let reversed: Vec<&str> = both.iter().copied().rev().collect();

        for order in [both.to_vec(), reversed] {
            let graph = ImpactGraph::from_entries(&entries(&order));
            assert_eq!(
                graph.referencing_projects(Path::new("/proj/target/debug/app")),
                1,
                "target/ in order {order:?}"
            );
            assert_eq!(
                graph.referencing_projects(Path::new("/proj/node_modules/react/index.js")),
                1,
                "node_modules/ in order {order:?}"
            );
        }
    }

    /// A root that is two kinds is still one project, so a store it shares
    /// with siblings must not be counted twice for it.
    #[test]
    fn a_two_kind_root_counts_once_against_a_shared_store() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/Cargo.toml",
            "/repo/package.json",
            "/repo/node_modules/react/index.js",
        ]));
        assert_eq!(
            graph.referencing_projects(Path::new("/repo/node_modules/react/index.js")),
            1
        );
    }

    #[test]
    fn additional_project_markers_reference_their_stores() {
        for (marker, stores) in [
            ("go.mod", vec!["vendor/pkg/mod.go"]),
            ("pom.xml", vec!["target/classes/app.class"]),
            (
                "build.gradle",
                vec!["build/classes/App.class", ".gradle/caches/modules.lock"],
            ),
            (
                "build.gradle.kts",
                vec!["build/classes/App.class", ".gradle/caches/modules.lock"],
            ),
            ("Gemfile", vec!["vendor/bundle/ruby/3.3.0/gems/rack.rb"]),
            (
                "composer.json",
                vec!["vendor/monolog/monolog/src/Logger.php"],
            ),
            (
                "pubspec.yaml",
                vec![".dart_tool/package_config.json", "build/app.dill"],
            ),
        ] {
            for store_file in stores {
                let marker_path = format!("/repo/app/{marker}");
                let store_path = format!("/repo/app/{store_file}");
                let graph = ImpactGraph::from_entries(&entries(&[
                    marker_path.as_str(),
                    store_path.as_str(),
                ]));

                assert_eq!(
                    graph.referencing_projects(Path::new(&store_path)),
                    1,
                    "{marker} should reference {store_file}"
                );
            }
        }
    }

    #[test]
    fn shared_store_names_count_one_root_once() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/Cargo.toml",
            "/repo/pom.xml",
            "/repo/target/debug/app",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/target/debug/app")),
            1
        );
    }

    #[test]
    fn nested_store_names_stay_specific() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/Gemfile",
            "/repo/vendor/bundle/ruby/3.3.0/gems/rack.rb",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/vendor/bundle/ruby/3.3.0/gems/rack.rb")),
            1
        );
    }

    #[test]
    fn broad_vendor_stores_still_cover_bundle_named_packages() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/composer.json",
            "/repo/vendor/bundle/package/src/lib.php",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/vendor/bundle/package/src/lib.php")),
            1
        );
    }

    #[test]
    fn parent_and_child_store_references_count_one_root_once() {
        let graph = ImpactGraph::from_entries(&entries(&[
            "/repo/Gemfile",
            "/repo/composer.json",
            "/repo/vendor/bundle/ruby/3.3.0/gems/rack.rb",
        ]));

        assert_eq!(
            graph.referencing_projects(Path::new("/repo/vendor/bundle/ruby/3.3.0/gems/rack.rb")),
            1
        );
    }

    #[test]
    fn a_cancelled_build_stops_instead_of_finishing() {
        let cancelled = AtomicBool::new(true);
        assert!(ImpactGraph::from_entries_cancellable(
            &entries(&["/repo/package.json", "/repo/node_modules/react/index.js"]),
            &cancelled,
        )
        .is_none());
    }
}
