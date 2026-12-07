//! SigmaOS ports tree metadata.
//!
//! BSD-ports-inspired tree index per FUTURE_LINUX_BSD_PLAN: every
//! ported package has a directory keyed by category with metadata
//! equivalent to FreeBSD's `pkg-descr` (description/comments) and
//! `MOVES` (relocation history). This crate is the metadata layer
//! `sigmaos-ports` queries; actual build recipes live in the ports
//! tree itself.
//!
//! Layout model:
//!
//! ```text
//! <category>/<port-name>/
//!   port.toml       — Port record (name, version, deps, license)
//!   pkg-descr       — DESCRIPTION + COMMENT lines
//!   MOVES           — relocation log (old-path -> new-path entries)
//! ```
//!
//! The `PortsTree` index maps `(category, name)` -> `Port` plus the
//! derived helpers BSD tooling relies on: category listing,
//! name search, duplicate-name detection, and move history.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Errors from ports-tree operations.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PortsError {
    #[error("io error: {0}")]
    Io(String),
    #[error("json error: {0}")]
    Json(String),
    #[error("port {0} not found in category {1}")]
    NotFound(String, String),
    #[error("duplicate port name {0} in categories {1} and {2}")]
    Duplicate(String, String, String),
}

/// One port's metadata (the `port.toml` record).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Port {
    /// Port name (directory name).
    pub name: String,
    /// Category directory (e.g. "devel", "www").
    pub category: String,
    /// Upstream version.
    pub version: String,
    /// Short description (pkg-descr DESCRIPTION).
    #[serde(default)]
    pub description: String,
    /// Long comment (pkg-descr COMMENT).
    #[serde(default)]
    pub comment: String,
    /// Runtime dependency port names.
    #[serde(default)]
    pub depends: Vec<String>,
    /// License identifier (e.g. "GPL-3.0", "BSD-2-Clause").
    #[serde(default)]
    pub license: String,
    /// Homepage URL.
    #[serde(default)]
    pub homepage: String,
    /// Maintainer identifier.
    #[serde(default)]
    pub maintainer: String,
}

/// A MOVES entry: the port lived at `from` before moving to `to`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Move {
    pub from: String,
    pub to: String,
    /// Unix timestamp of the move.
    pub unix: u64,
    /// Reason/note.
    #[serde(default)]
    pub note: String,
}

/// The whole-tree index: `(category, name)` -> port, plus per-port
/// move history.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortsTree {
    /// All ports keyed by "category/name".
    #[serde(default)]
    pub ports: BTreeMap<String, Port>,
    /// Move history keyed by "category/name".
    #[serde(default)]
    pub moves: BTreeMap<String, Vec<Move>>,
}

impl PortsTree {
    /// Add a port; errors on duplicate (category, name).
    pub fn add(&mut self, port: Port) -> Result<(), PortsError> {
        let key = format!("{}/{}", port.category, port.name);
        if self.ports.contains_key(&key) {
            return Err(PortsError::Duplicate(
                port.name.clone(),
                port.category.clone(),
                port.category.clone(),
            ));
        }
        self.ports.insert(key, port);
        Ok(())
    }

    /// Record a relocation for a port.
    pub fn record_move(&mut self, category: &str, name: &str, m: Move) -> Result<(), PortsError> {
        let key = format!("{}/{}", category, name);
        if !self.ports.contains_key(&key) {
            return Err(PortsError::NotFound(name.into(), category.into()));
        }
        self.moves.entry(key).or_default().push(m);
        Ok(())
    }

    /// Look up a port.
    pub fn get(&self, category: &str, name: &str) -> Option<&Port> {
        self.ports.get(&format!("{}/{}", category, name))
    }

    /// All ports in a category, sorted by name.
    pub fn category(&self, category: &str) -> Vec<&Port> {
        let prefix = format!("{}/", category);
        self.ports
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(_, p)| p)
            .collect()
    }

    /// All category names present in the tree.
    pub fn categories(&self) -> Vec<String> {
        let mut cats: Vec<String> = self
            .ports
            .keys()
            .filter_map(|k| k.split('/').next().map(str::to_string))
            .collect();
        cats.sort();
        cats.dedup();
        cats
    }

    /// Case-insensitive search over name + description + comment.
    pub fn search(&self, query: &str) -> Vec<&Port> {
        let q = query.to_lowercase();
        self.ports
            .values()
            .filter(|p| {
                p.name.to_lowercase().contains(&q)
                    || p.description.to_lowercase().contains(&q)
                    || p.comment.to_lowercase().contains(&q)
            })
            .collect()
    }

    /// Port names that exist in more than one category — BSD's
    /// `ports-moved`/duplicate check analogue.
    pub fn duplicates(&self) -> BTreeMap<String, Vec<String>> {
        let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in self.ports.values() {
            by_name
                .entry(p.name.clone())
                .or_default()
                .push(p.category.clone());
        }
        by_name
            .into_iter()
            .filter(|(_, cats)| {
                let mut u = cats.clone();
                u.sort();
                u.dedup();
                u.len() > 1
            })
            .collect()
    }

    /// Move history for a port (oldest first).
    pub fn history(&self, category: &str, name: &str) -> Vec<&Move> {
        self.moves
            .get(&format!("{}/{}", category, name))
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    /// Save index JSON atomically.
    pub fn save(&self, path: &Path) -> Result<(), PortsError> {
        let tmp = path.with_extension("tmp");
        let text =
            serde_json::to_string_pretty(self).map_err(|e| PortsError::Json(e.to_string()))?;
        std::fs::write(&tmp, text).map_err(|e| PortsError::Io(e.to_string()))?;
        std::fs::rename(&tmp, path).map_err(|e| PortsError::Io(e.to_string()))?;
        Ok(())
    }

    /// Load index; missing file yields empty tree.
    pub fn load(path: &Path) -> Result<Self, PortsError> {
        match std::fs::read_to_string(path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| PortsError::Json(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(PortsError::Io(e.to_string())),
        }
    }

    /// Default index path.
    pub fn default_path() -> Option<PathBuf> {
        std::env::var("SIGMAOS_PORTS_TREE")
            .ok()
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var("XDG_DATA_HOME")
                    .ok()
                    .map(|d| PathBuf::from(d).join("sigmaos/ports-tree.json"))
                    .or_else(|| {
                        std::env::var("HOME")
                            .ok()
                            .map(|h| PathBuf::from(h).join(".local/share/sigmaos/ports-tree.json"))
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(cat: &str, name: &str) -> Port {
        Port {
            name: name.into(),
            category: cat.into(),
            version: "1.0".into(),
            description: format!("{} tool", name),
            comment: String::new(),
            depends: vec![],
            license: "BSD-2-Clause".into(),
            homepage: String::new(),
            maintainer: String::new(),
        }
    }

    #[test]
    fn add_and_get() {
        let mut t = PortsTree::default();
        t.add(port("devel", "gcc")).unwrap();
        assert!(t.get("devel", "gcc").is_some());
        assert!(t.get("www", "gcc").is_none());
    }

    #[test]
    fn duplicate_rejected() {
        let mut t = PortsTree::default();
        t.add(port("devel", "foo")).unwrap();
        assert!(matches!(
            t.add(port("devel", "foo")),
            Err(PortsError::Duplicate(..))
        ));
        // same name different category is allowed (tracked separately)
        t.add(port("net", "foo")).unwrap();
    }

    #[test]
    fn categories_and_category_list() {
        let mut t = PortsTree::default();
        t.add(port("devel", "a")).unwrap();
        t.add(port("devel", "b")).unwrap();
        t.add(port("www", "c")).unwrap();
        assert_eq!(t.categories(), vec!["devel", "www"]);
        assert_eq!(t.category("devel").len(), 2);
    }

    #[test]
    fn search_matches_description() {
        let mut t = PortsTree::default();
        let mut p = port("net", "curl");
        p.description = "transfer URLs".into();
        t.add(p).unwrap();
        t.add(port("devel", "gcc")).unwrap();
        let r = t.search("transfer");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].name, "curl");
    }

    #[test]
    fn duplicates_detected_across_categories() {
        let mut t = PortsTree::default();
        t.add(port("devel", "foo")).unwrap();
        t.add(port("net", "foo")).unwrap();
        let d = t.duplicates();
        assert!(d.contains_key("foo"));
        assert_eq!(d["foo"].len(), 2);
    }

    #[test]
    fn moves_recorded() {
        let mut t = PortsTree::default();
        t.add(port("devel", "foo")).unwrap();
        t.record_move(
            "devel",
            "foo",
            Move {
                from: "old/foo".into(),
                to: "devel/foo".into(),
                unix: 42,
                note: "category reorg".into(),
            },
        )
        .unwrap();
        let h = t.history("devel", "foo");
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].from, "old/foo");
        // move for unknown port errors
        assert!(t
            .record_move(
                "devel",
                "bar",
                Move {
                    from: "x".into(),
                    to: "y".into(),
                    unix: 0,
                    note: String::new(),
                }
            )
            .is_err());
    }

    #[test]
    fn save_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tree.json");
        let mut t = PortsTree::default();
        t.add(port("devel", "gcc")).unwrap();
        t.save(&path).unwrap();
        let loaded = PortsTree::load(&path).unwrap();
        assert_eq!(loaded.ports.len(), 1);
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn default_path_returns_xdg_path() {
        let path = PortsTree::default_path();
        assert!(path.is_some());
        let p = path.unwrap();
        assert!(p.to_string_lossy().contains("ports"));
    }

    #[test]
    fn add_duplicate_port_fails() {
        let mut t = PortsTree::default();
        t.add(port("devel", "gcc")).unwrap();
        assert!(matches!(
            t.add(port("devel", "gcc")),
            Err(PortsError::Duplicate(_, _, _))
        ));
        // Same name in different category is OK
        assert!(t.add(port("net", "gcc")).is_ok());
    }

    #[test]
    fn get_nonexistent_port_returns_none() {
        let t = PortsTree::default();
        assert!(t.get("devel", "nonexistent").is_none());
        assert!(t.get("nonexistent", "gcc").is_none());
    }

    #[test]
    fn category_with_no_ports_returns_empty() {
        let t = PortsTree::default();
        assert!(t.category("nonexistent").is_empty());
    }

    #[test]
    fn empty_tree_operations() {
        let t = PortsTree::default();
        assert!(t.ports.is_empty());
        assert!(t.categories().is_empty());
        assert!(t.search("anything").is_empty());
        assert!(t.duplicates().is_empty());
        assert!(t.history("devel", "gcc").is_empty());
    }

    #[test]
    fn search_empty_query_matches_all() {
        let mut t = PortsTree::default();
        t.add(port("devel", "gcc")).unwrap();
        t.add(port("net", "curl")).unwrap();
        let results = t.search("");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn search_case_insensitive() {
        let mut t = PortsTree::default();
        let mut p = port("devel", "GCC");
        p.description = "GNU Compiler Collection".into();
        t.add(p).unwrap();
        // Search should be case-insensitive
        assert_eq!(t.search("gcc").len(), 1);
        assert_eq!(t.search("GCC").len(), 1);
        assert_eq!(t.search("gnu").len(), 1);
    }

    #[test]
    fn multiple_moves_same_port() {
        let mut t = PortsTree::default();
        t.add(port("devel", "foo")).unwrap();
        t.record_move(
            "devel",
            "foo",
            Move {
                from: "old/foo".into(),
                to: "devel/foo".into(),
                unix: 1,
                note: "first move".into(),
            },
        )
        .unwrap();
        t.record_move(
            "devel",
            "foo",
            Move {
                from: "devel/foo".into(),
                to: "devel/foo2".into(),
                unix: 2,
                note: "second move".into(),
            },
        )
        .unwrap();
        let history = t.history("devel", "foo");
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].unix, 1);
        assert_eq!(history[1].unix, 2);
    }

    #[test]
    fn port_metadata_fields() {
        let mut t = PortsTree::default();
        let p = Port {
            name: "test-port".into(),
            category: "devel".into(),
            version: "1.2.3".into(),
            description: "A test port".into(),
            comment: "Long description".into(),
            depends: vec!["dep1".into(), "dep2".into()],
            license: "MIT".into(),
            homepage: "https://example.com".into(),
            maintainer: "testuser".into(),
        };
        t.add(p).unwrap();
        let retrieved = t.get("devel", "test-port").unwrap();
        assert_eq!(retrieved.version, "1.2.3");
        assert_eq!(retrieved.description, "A test port");
        assert_eq!(retrieved.depends.len(), 2);
        assert_eq!(retrieved.license, "MIT");
        assert_eq!(retrieved.homepage, "https://example.com");
        assert_eq!(retrieved.maintainer, "testuser");
    }

    #[test]
    fn duplicates_same_category_not_flagged() {
        let mut t = PortsTree::default();
        // Two ports with same name in same category should fail on add
        t.add(port("devel", "foo")).unwrap();
        // Can't add duplicate in same category
        assert!(t.add(port("devel", "foo")).is_err());
        // But same name in different category creates duplicate entry
        t.add(port("net", "foo")).unwrap();
        let d = t.duplicates();
        assert!(d.contains_key("foo"));
    }

    #[test]
    fn load_corrupt_json_fails() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("corrupt.json");
        std::fs::write(&path, "{ invalid json").unwrap();
        assert!(matches!(PortsTree::load(&path), Err(PortsError::Json(_))));
    }

    #[test]
    fn load_missing_file_returns_empty() {
        let path = PathBuf::from("/nonexistent/path/tree.json");
        let t = PortsTree::load(&path).unwrap();
        assert!(t.ports.is_empty());
        assert!(t.moves.is_empty());
    }
}
