//! Persistent atomic session management, bookmarking, diff inspection, and cleanup store.

use crate::api::SavedSession;
use gl_core::{diff_puzzle_specs, read_verified_json, write_atomic_json, PuzzleDiff};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Lightweight index entry summarizing a stored workspace session without loading full history blobs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionIndexEntry {
    pub session_id: String,
    pub title: String,
    pub grid_size: usize,
    pub enabled_variants: Vec<String>,
    pub updated_at_epoch_ms: u64,
    pub starred: bool,
    pub tags: Vec<String>,
}

/// Persistent session metadata sidecar stored alongside full JSON session envelopes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionCatalogMetadata {
    pub starred_ids: Vec<String>,
    pub tags_by_id: Vec<(String, Vec<String>)>,
}

/// Manages saved puzzle-lab workspace snapshots atomically under a directory root.
#[derive(Debug, Clone)]
pub struct PersistentSessionStore {
    root_dir: PathBuf,
}

impl PersistentSessionStore {
    /// Creates a store rooted at `root_dir`, initializing the directory if absent.
    pub fn open(root_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(root_dir).map_err(|e| format!("failed to create session store: {e}"))?;
        Ok(Self {
            root_dir: root_dir.to_path_buf(),
        })
    }

    fn session_path(&self, session_id: &str) -> Result<PathBuf, String> {
        let sanitized: String = session_id
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        if sanitized.is_empty() {
            return Err("session_id cannot be empty".into());
        }
        Ok(self.root_dir.join(format!("{sanitized}.session.json")))
    }

    fn metadata_path(&self) -> PathBuf {
        self.root_dir.join("_catalog_meta.json")
    }

    fn load_meta(&self) -> SessionCatalogMetadata {
        let path = self.metadata_path();
        if path.exists() {
            read_verified_json(&path).unwrap_or_default()
        } else {
            SessionCatalogMetadata::default()
        }
    }

    fn save_meta(&self, meta: &SessionCatalogMetadata) -> Result<(), String> {
        write_atomic_json(&self.metadata_path(), meta).map_err(|e| e.to_string())
    }

    /// Writes `session` atomically with integrity framing.
    pub fn upsert(&self, session: &SavedSession) -> Result<SessionIndexEntry, String> {
        let path = self.session_path(&session.session_id)?;
        write_atomic_json(&path, session).map_err(|e| e.to_string())?;
        let meta = self.load_meta();
        Ok(Self::summarize(session, &meta))
    }

    /// Reads back a saved session with SHA-256 verification.
    pub fn load(&self, session_id: &str) -> Result<SavedSession, String> {
        let path = self.session_path(session_id)?;
        read_verified_json(&path).map_err(|e| e.to_string())
    }

    /// Removes a stored session and cleans up its metadata tags.
    pub fn delete(&self, session_id: &str) -> Result<bool, String> {
        let path = self.session_path(session_id)?;
        if !path.exists() {
            return Ok(false);
        }
        fs::remove_file(&path).map_err(|e| e.to_string())?;
        let mut meta = self.load_meta();
        meta.starred_ids.retain(|id| id != session_id);
        meta.tags_by_id.retain(|(id, _)| id != session_id);
        let _ = self.save_meta(&meta);
        Ok(true)
    }

    /// Updates star/bookmark status and optional labels for a session.
    pub fn set_annotations(
        &self,
        session_id: &str,
        starred: bool,
        tags: Vec<String>,
    ) -> Result<(), String> {
        let path = self.session_path(session_id)?;
        if !path.exists() {
            return Err(format!("session '{session_id}' not found"));
        }
        let mut meta = self.load_meta();
        meta.starred_ids.retain(|id| id != session_id);
        if starred {
            meta.starred_ids.push(session_id.to_string());
        }
        meta.tags_by_id.retain(|(id, _)| id != session_id);
        if !tags.is_empty() {
            meta.tags_by_id.push((session_id.to_string(), tags));
        }
        self.save_meta(&meta)
    }

    /// Lists all valid sessions sorted newest-first, with starred entries prioritized optionally.
    pub fn list_index(&self, starred_first: bool) -> Result<Vec<SessionIndexEntry>, String> {
        let meta = self.load_meta();
        let mut out = Vec::new();
        let entries = fs::read_dir(&self.root_dir).map_err(|e| e.to_string())?;
        for entry in entries.flatten() {
            let p = entry.path();
            let is_sess = p
                .file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.ends_with(".session.json"))
                .unwrap_or(false);
            if !is_sess {
                continue;
            }
            if let Ok(sess) = read_verified_json::<SavedSession>(&p) {
                out.push(Self::summarize(&sess, &meta));
            }
        }
        out.sort_by(|a, b| {
            if starred_first && a.starred != b.starred {
                b.starred.cmp(&a.starred)
            } else {
                b.updated_at_epoch_ms.cmp(&a.updated_at_epoch_ms)
            }
        });
        Ok(out)
    }

    /// Computes a structural spec diff between two stored sessions.
    pub fn diff_sessions(&self, left_id: &str, right_id: &str) -> Result<PuzzleDiff, String> {
        let left = self.load(left_id)?;
        let right = self.load(right_id)?;
        Ok(diff_puzzle_specs(&left.spec, &right.spec))
    }

    /// Prunes unstarred sessions older than `keep_most_recent` entries.
    pub fn prune_unstarred(&self, keep_most_recent: usize) -> Result<usize, String> {
        let list = self.list_index(false)?;
        let unstarred: Vec<SessionIndexEntry> = list.into_iter().filter(|e| !e.starred).collect();
        let mut deleted = 0usize;
        for entry in unstarred.into_iter().skip(keep_most_recent) {
            if self.delete(&entry.session_id)? {
                deleted += 1;
            }
        }
        Ok(deleted)
    }

    fn summarize(sess: &SavedSession, meta: &SessionCatalogMetadata) -> SessionIndexEntry {
        let starred = meta.starred_ids.contains(&sess.session_id);
        let tags = meta
            .tags_by_id
            .iter()
            .find(|(id, _)| id == &sess.session_id)
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        SessionIndexEntry {
            session_id: sess.session_id.clone(),
            title: sess.title.clone(),
            grid_size: sess.spec.dims.size,
            enabled_variants: sess
                .spec
                .variants
                .enabled_names()
                .into_iter()
                .map(|s| s.to_string())
                .collect(),
            updated_at_epoch_ms: sess.updated_at_epoch_ms,
            starred,
            tags,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gl_core::{GridDims, PuzzleSpec};

    #[test]
    fn persistent_session_store_crud_diff_and_prune() {
        let dir = std::env::temp_dir().join("gl_session_store_unit_test");
        let _ = fs::remove_dir_all(&dir);
        let store = PersistentSessionStore::open(&dir).unwrap();

        let s1 = SavedSession {
            session_id: "sess-alpha".into(),
            title: "Alpha".into(),
            updated_at_epoch_ms: 1000,
            spec: PuzzleSpec::new_classic(GridDims::classic_9x9()),
            history_nodes: serde_json::json!({}),
            active_node_id: "root".into(),
        };
        let mut spec2 = PuzzleSpec::new_classic(GridDims::classic_9x9());
        spec2.givens[0] = 9;
        let s2 = SavedSession {
            session_id: "sess-beta".into(),
            title: "Beta".into(),
            updated_at_epoch_ms: 2000,
            spec: spec2,
            history_nodes: serde_json::json!({}),
            active_node_id: "root".into(),
        };

        store.upsert(&s1).unwrap();
        store.upsert(&s2).unwrap();
        store
            .set_annotations("sess-alpha", true, vec!["favorite".into()])
            .unwrap();

        let idx = store.list_index(true).unwrap();
        assert_eq!(idx.len(), 2);
        assert_eq!(idx[0].session_id, "sess-alpha");
        assert!(idx[0].starred);

        let diff = store.diff_sessions("sess-alpha", "sess-beta").unwrap();
        assert_eq!(diff.changed_givens.len(), 1);

        let pruned = store.prune_unstarred(0).unwrap();
        assert_eq!(pruned, 1);
        assert_eq!(store.list_index(true).unwrap().len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
