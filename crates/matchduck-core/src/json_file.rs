//! The app's own JSON files in the data folder. A missing file reads as the default; a save
//! writes `<file>.tmp` and renames it over the file, so a crash never leaves half a file.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::backup;
use crate::error::{Error, Result};

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|source| Error::InvalidJsonFile {
            path: path.to_path_buf(),
            source,
            advice: backup::advice_for(path),
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(Error::io(format!("reading {}", path.display()))(error)),
    }
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(Error::Serialize)?;
    write_atomic(path, (text + "\n").as_bytes()).map_err(Error::io(format!("writing {}", path.display())))
}

/// A command replaces one JSON file as its last step before DuckDB commits.
/// Keep the exact old bytes (including a missing or damaged file) until commit succeeds.
#[derive(Default)]
pub(crate) struct Replacement {
    original: Option<(PathBuf, Option<Vec<u8>>)>,
}

impl Replacement {
    pub fn replace(&mut self, path: &Path, write: impl FnOnce() -> Result<()>) -> Result<()> {
        if self.original.is_some() {
            return Err(Error::Match("A transaction can replace only one settings file.".into()));
        }
        let bytes = match fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(Error::io(format!("reading {}", path.display()))(error)),
        };
        write()?;
        self.original = Some((path.to_owned(), bytes));
        Ok(())
    }

    pub fn finish<T>(self, result: Result<T>) -> Result<T> {
        if let (Err(error), Some((path, original))) = (&result, self.original) {
            let restored = match original {
                Some(bytes) => write_atomic(&path, &bytes),
                None => fs::remove_file(&path),
            };
            if let Err(failure) = restored {
                return Err(Error::Match(format!(
                    "{error}. Restoring {} also failed ({failure}). Check the file before continuing.",
                    path.display()
                )));
            }
        }
        result
    }
}

/// Writes `<file>.tmp` in the same folder, flushes it to disk, and renames it over `path`.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = temporary_path(path);
    let written = fs::File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        fs::remove_file(&temporary).ok();
    }
    written
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn a_save_replaces_the_file_and_leaves_no_temporary_file() {
        let dir = std::env::temp_dir().join(format!("matchduck-json-file-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fill.json");
        save(&path, &json!({ "customers": ["TOBIS", "Kinopolis"] })).unwrap();

        save(&path, &json!({ "customers": ["TOBIS"] })).unwrap();

        let saved: Value = load(&path).unwrap();
        assert_eq!(saved, json!({ "customers": ["TOBIS"] }));
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["fill.json"]);
        fs::remove_dir_all(dir).ok();
    }
}
