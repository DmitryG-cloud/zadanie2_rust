//! Crash-safe JSON persistence layer.
//!
//! Writes are performed atomically: data is first written to a temporary file
//! and then renamed over the target, ensuring no partial writes on crash.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::TaskManagerError;
use crate::model::{Task, User};

/// Serializable snapshot of the entire application state.
#[derive(Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub tasks: HashMap<Uuid, Task>,
    pub users: HashMap<u64, User>,
    pub next_user_id: u64,
}

/// Handles reading and writing state to a JSON file on disk.
pub struct JsonPersistence {
    path: PathBuf,
}

impl JsonPersistence {
    /// Create a new persistence layer targeting `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Load state from disk. Returns a default snapshot if the file does not exist.
    pub fn load(&self) -> Result<Snapshot, TaskManagerError> {
        if !self.path.exists() {
            return Ok(Snapshot::default());
        }
        let data = fs::read_to_string(&self.path)?;
        let snapshot: Snapshot = serde_json::from_str(&data)?;
        Ok(snapshot)
    }

    /// Persist the given state to disk atomically.
    ///
    /// Writes to a temporary file first, then renames it over the target
    /// to guarantee crash safety (no partial writes).
    pub fn save(&self, snapshot: &Snapshot) -> Result<(), TaskManagerError> {
        let data = serde_json::to_string_pretty(snapshot)?;
        let tmp_path = self.tmp_path();
        fs::write(&tmp_path, data)?;
        fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }

    /// Return the path used for the persistence file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn tmp_path(&self) -> PathBuf {
        let mut p = self.path.clone();
        p.set_extension("tmp");
        p
    }
}
