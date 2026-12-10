//! `settings.json` in the data folder. Missing keys take their defaults, so older files keep working.

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Open the database file only while a command runs, so other tools such as
    /// Beekeeper can open it in between.
    pub share_database: bool,
    /// Suggested for the next import when its files come from different folders.
    pub last_source_prefix: String,
    /// Show the assistant tokens in place of FFA numbers, in every MCP tool.
    pub hide_ffa_numbers: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            share_database: true,
            last_source_prefix: String::new(),
            hide_ffa_numbers: false,
        }
    }
}
