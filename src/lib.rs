//! SigmaOS immutable system generations.
//!
//! NixOS-generation-inspired model: every system state change produces
//! a new immutable `Generation` recording a label, a state hash, and a
//! timestamp. Activation is atomic (a single `active` pointer swap);
//! rollback is activating an older generation; garbage collection
//! keeps the active generation plus `max_keep` newest others.
//!
//! Persistence is a single JSON document written atomically
//! (tmp file + rename) so a crash mid-write cannot corrupt the
//! generation list.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Default number of non-active generations retained by `gc`.
pub const DEFAULT_MAX_KEEP: usize = 10;

/// One immutable system generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Generation {
    /// Monotonic generation number (1-based, never reused).
    pub number: u64,
    /// Human label (e.g. "weekly-update", "kernel-6.6").
    pub label: String,
    /// Hash/ID of the system state this generation points at.
    pub state_hash: String,
    /// Unix timestamp (seconds) of creation.
    pub created_unix: u64,
    /// Optional free-form note.
    #[serde(default)]
    pub note: String,
}

/// Errors from generation operations.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GenError {
    #[error("io error: {0}")]
    Io(String),
    #[error("json error: {0}")]
    Json(String),
    #[error("generation {0} not found")]
    NotFound(u64),
    #[error("generation {0} is active; activate another before removing")]
    Active(u64),
    #[error("label must not be empty")]
    EmptyLabel,
}

/// The generation database.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationDb {
    /// All generations, keyed by number.
    #[serde(default)]
    pub generations: BTreeMap<u64, Generation>,
    /// Currently active generation number (0 = none).
    #[serde(default)]
    pub active: u64,
    /// How many non-active generations `gc` retains.
    #[serde(default = "default_max_keep")]
    pub max_keep: usize,
    /// Highest number ever issued (survives removals).
    #[serde(default)]
    pub next_number: u64,
}

fn default_max_keep() -> usize {
    DEFAULT_MAX_KEEP
}

impl Default for GenerationDb {
    fn default() -> Self {
        Self {
            generations: BTreeMap::new(),
            active: 0,
            max_keep: DEFAULT_MAX_KEEP,
            next_number: 1,
        }
    }
}

impl GenerationDb {
    /// Create a new generation. Returns its number.
    pub fn create(
        &mut self,
        label: &str,
        state_hash: &str,
        created_unix: u64,
    ) -> Result<u64, GenError> {
        if label.trim().is_empty() {
            return Err(GenError::EmptyLabel);
        }
        let n = self.next_number;
        self.next_number += 1;
        self.generations.insert(
            n,
            Generation {
                number: n,
                label: label.to_string(),
                state_hash: state_hash.to_string(),
                created_unix,
                note: String::new(),
            },
        );
        // First generation auto-activates (NixOS first-boot behaviour).
        if self.active == 0 {
            self.active = n;
        }
        Ok(n)
    }

    /// Activate generation `n` atomically. Errors if missing.
    pub fn activate(&mut self, n: u64) -> Result<(), GenError> {
        if !self.generations.contains_key(&n) {
            return Err(GenError::NotFound(n));
        }
        self.active = n;
        Ok(())
    }

    /// Remove non-active generation `n`.
    pub fn remove(&mut self, n: u64) -> Result<(), GenError> {
        if n == self.active {
            return Err(GenError::Active(n));
        }
        self.generations
            .remove(&n)
            .map(|_| ())
            .ok_or(GenError::NotFound(n))
    }

    /// Garbage-collect: keep the active generation plus the
    /// `max_keep` newest non-active ones. Returns removed numbers.
    pub fn gc(&mut self) -> Vec<u64> {
        let mut others: Vec<u64> = self
            .generations
            .keys()
            .copied()
            .filter(|n| *n != self.active)
            .collect();
        others.sort_unstable();
        let excess = others.len().saturating_sub(self.max_keep);
        let mut removed = Vec::new();
        for n in others.into_iter().take(excess) {
            self.generations.remove(&n);
            removed.push(n);
        }
        removed
    }

    /// The active generation, if any.
    pub fn active_generation(&self) -> Option<&Generation> {
        self.generations.get(&self.active)
    }

    /// Generations sorted newest-first (for `list`).
    pub fn list(&self) -> Vec<&Generation> {
        self.generations.values().rev().collect()
    }

    /// Atomic save: write to `path.tmp` then rename over `path`.
    pub fn save(&self, path: &Path) -> Result<(), GenError> {
        let tmp = path.with_extension("tmp");
        let text = serde_json::to_string_pretty(self).map_err(|e| GenError::Json(e.to_string()))?;
        std::fs::write(&tmp, text).map_err(|e| GenError::Io(e.to_string()))?;
        std::fs::rename(&tmp, path).map_err(|e| GenError::Io(e.to_string()))?;
        Ok(())
    }

    /// Load from `path`; a missing file yields an empty database.
    pub fn load(path: &Path) -> Result<Self, GenError> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| GenError::Json(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(GenError::Io(e.to_string())),
        }
    }

    /// Default on-disk location (XDG data dir).
    pub fn default_path() -> Option<PathBuf> {
        std::env::var("XDG_DATA_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join(".local/share"))
            })
            .map(|d| d.join("sigmaos/generations.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> GenerationDb {
        GenerationDb::default()
    }

    #[test]
    fn create_assigns_increasing_numbers() {
        let mut d = db();
        assert_eq!(d.create("a", "h1", 100).unwrap(), 1);
        assert_eq!(d.create("b", "h2", 200).unwrap(), 2);
        assert_eq!(d.create("c", "h3", 300).unwrap(), 3);
    }

    #[test]
    fn first_generation_auto_activates() {
        let mut d = db();
        d.create("init", "h0", 1).unwrap();
        assert_eq!(d.active, 1);
        d.create("next", "h1", 2).unwrap();
        assert_eq!(d.active, 1); // unchanged
    }

    #[test]
    fn activate_switches_pointer() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        d.activate(2).unwrap();
        assert_eq!(d.active, 2);
        assert_eq!(d.active_generation().unwrap().label, "b");
    }

    #[test]
    fn activate_missing_errors() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        assert_eq!(d.activate(99), Err(GenError::NotFound(99)));
    }

    #[test]
    fn cannot_remove_active() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        assert_eq!(d.remove(1), Err(GenError::Active(1)));
    }

    #[test]
    fn remove_frees_slot_but_not_number() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        d.activate(1).unwrap();
        d.remove(2).unwrap();
        assert_eq!(d.create("c", "h3", 3).unwrap(), 3); // no reuse
    }

    #[test]
    fn gc_keeps_active_and_max_keep() {
        let mut d = db();
        d.max_keep = 2;
        for i in 0..6 {
            d.create(&format!("g{}", i), &format!("h{}", i), i).unwrap();
        }
        d.activate(1).unwrap();
        let removed = d.gc();
        // non-active gens are 2..=6 (5 of them); keep newest 2 -> 4,5,6? wait newest are 6,5
        assert_eq!(removed, vec![2, 3, 4]);
        assert!(d.generations.contains_key(&1));
        assert!(d.generations.contains_key(&5));
        assert!(d.generations.contains_key(&6));
    }

    #[test]
    fn empty_label_rejected() {
        let mut d = db();
        assert_eq!(d.create("  ", "h", 1), Err(GenError::EmptyLabel));
    }

    #[test]
    fn save_load_roundtrip_and_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("generations.json");
        let mut d = db();
        d.create("a", "h1", 42).unwrap();
        d.create("b", "h2", 43).unwrap();
        d.activate(2).unwrap();
        d.save(&path).unwrap();
        let loaded = GenerationDb::load(&path).unwrap();
        assert_eq!(loaded.active, 2);
        assert_eq!(loaded.generations.len(), 2);
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn load_missing_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let d = GenerationDb::load(&dir.path().join("nope.json")).unwrap();
        assert!(d.generations.is_empty());
    }

    #[test]
    fn list_returns_all_generations() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        d.create("c", "h3", 3).unwrap();
        let list = d.list();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].number, 3); // newest first
        assert_eq!(list[1].number, 2);
        assert_eq!(list[2].number, 1);
    }

    #[test]
    fn default_path_returns_xdg_path() {
        let path = GenerationDb::default_path();
        assert!(path.is_some());
        let p = path.unwrap();
        assert!(p.to_string_lossy().contains("generations"));
    }

    #[test]
    fn remove_nonexistent_errors() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        assert_eq!(d.remove(99), Err(GenError::NotFound(99)));
    }

    #[test]
    fn remove_non_active_succeeds() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        d.activate(2).unwrap();
        d.remove(1).unwrap();
        assert!(!d.generations.contains_key(&1));
        assert!(d.generations.contains_key(&2));
    }

    #[test]
    fn numbers_not_reused_after_remove() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        d.activate(2).unwrap();
        d.remove(1).unwrap();
        // Next create gets number 3, not reusing 1
        assert_eq!(d.create("c", "h3", 3).unwrap(), 3);
    }

    #[test]
    fn next_number_survives_save_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gen.json");
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        d.save(&path).unwrap();
        let mut loaded = GenerationDb::load(&path).unwrap();
        assert_eq!(loaded.create("c", "h3", 3).unwrap(), 3);
    }

    #[test]
    fn gc_empty_db_returns_empty() {
        let mut d = db();
        assert!(d.gc().is_empty());
    }

    #[test]
    fn gc_keeps_active_regardless_of_age() {
        let mut d = db();
        d.max_keep = 0;
        d.create("old", "h1", 1).unwrap(); // gen 1, auto-active
        d.create("new1", "h2", 2).unwrap();
        d.create("new2", "h3", 3).unwrap();
        // Activate the OLDEST generation
        d.activate(1).unwrap();
        let removed = d.gc();
        // Active (1) kept; non-active 2,3 removed since max_keep=0
        assert_eq!(removed, vec![2, 3]);
        assert!(d.generations.contains_key(&1));
    }

    #[test]
    fn gc_max_keep_zero_removes_all_non_active() {
        let mut d = db();
        d.max_keep = 0;
        d.create("a", "h1", 1).unwrap();
        d.create("b", "h2", 2).unwrap();
        let removed = d.gc();
        assert_eq!(removed, vec![2]);
        assert_eq!(d.generations.len(), 1);
    }

    #[test]
    fn create_stores_all_fields() {
        let mut d = db();
        let n = d.create("weekly", "sha256:abc", 1700000000).unwrap();
        let g = &d.generations[&n];
        assert_eq!(g.number, n);
        assert_eq!(g.label, "weekly");
        assert_eq!(g.state_hash, "sha256:abc");
        assert_eq!(g.created_unix, 1700000000);
        assert_eq!(g.note, "");
    }

    #[test]
    fn create_trims_label_check() {
        let mut d = db();
        // Whitespace-only label rejected
        assert_eq!(d.create("   ", "h", 1), Err(GenError::EmptyLabel));
        // Label with surrounding whitespace is stored as-is (only emptiness checked)
        assert!(d.create("  ok  ", "h", 1).is_ok());
    }

    #[test]
    fn activate_zero_errors() {
        let mut d = db();
        d.create("a", "h1", 1).unwrap();
        // Generation 0 never exists
        assert_eq!(d.activate(0), Err(GenError::NotFound(0)));
    }

    #[test]
    fn active_generation_none_when_no_generations() {
        let d = db();
        assert!(d.active_generation().is_none());
        assert!(d.list().is_empty());
    }

    #[test]
    fn load_corrupt_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        std::fs::write(&path, "{not valid json").unwrap();
        assert!(matches!(
            GenerationDb::load(&path),
            Err(GenError::Json(_))
        ));
    }

    #[test]
    fn load_preserves_custom_max_keep() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gen.json");
        let mut d = db();
        d.max_keep = 10;
        d.create("a", "h1", 1).unwrap();
        d.save(&path).unwrap();
        let loaded = GenerationDb::load(&path).unwrap();
        assert_eq!(loaded.max_keep, 10);
    }

    #[test]
    fn remove_then_gc_does_not_affect_count() {
        let mut d = db();
        d.max_keep = 5;
        for i in 0..5 {
            d.create(&format!("g{}", i), &format!("h{}", i), i).unwrap();
        }
        d.activate(3).unwrap();
        d.remove(1).unwrap();
        d.remove(2).unwrap();
        // 3 non-active remain (4 gens - active - 2 removed = wait: gens 1-5? no, 0-4)
        // generations: 1,2,3,4,5 with active=3, removed 1,2 -> remaining non-active: 4,5
        let removed = d.gc();
        assert!(removed.is_empty()); // only 2 non-active, under max_keep
        assert_eq!(d.generations.len(), 3);
    }
}
