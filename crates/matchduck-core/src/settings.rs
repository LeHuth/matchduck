//! `settings.json` in the data folder. Missing keys take their defaults, so older files keep working.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Open the database file only while a command runs, so other tools such as
    /// Beekeeper can open it in between.
    pub share_database: bool,
    /// Suggested for the next import when its files come from different folders.
    pub last_source_prefix: String,
    /// A second folder, such as a network share, that gets a copy of every backup.
    pub backup_folder: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            share_database: true,
            last_source_prefix: String::new(),
            backup_folder: None,
        }
    }
}
