//! Backups of `fill.json` and `reference.json` in the folder `backups` of the data folder,
//! and in a second folder when one is set. After a save the file is copied when its newest
//! backup is more than 10 minutes old; each folder keeps the newest 50 backups of a file and
//! the last of each older day. A restore keeps the file it replaces as `<file>.broken-<time>`.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fill::FillStore;
use crate::json_file;
use crate::reference::ReferenceStore;

pub const FOLDER: &str = "backups";
const INTERVAL_MINUTES: i64 = 10;
const KEEP: usize = 50;
const NAME_TIME: &str = "%Y-%m-%d_%H%M%S";
/// How times show in results: UTC, to the second.
pub const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M:%SZ";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Fill,
    Reference,
}

impl Kind {
    const ALL: [Kind; 2] = [Kind::Fill, Kind::Reference];

    fn prefix(self) -> &'static str {
        match self {
            Kind::Fill => "fill",
            Kind::Reference => "reference",
        }
    }

    /// The file in the data folder that this kind backs up.
    pub fn file(self) -> &'static str {
        match self {
            Kind::Fill => "fill.json",
            Kind::Reference => "reference.json",
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub name: String,
    pub kind: Kind,
    /// UTC, the time in the name.
    pub saved_at: String,
    /// Customers in a fill backup, sources in a reference backup.
    pub customers: u64,
    /// Decisions and assessments in a fill backup, assessments in a reference backup.
    pub decisions: u64,
}

/// What a save did about the backup.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    NotDue,
    Made(String),
    /// One sentence on what failed; the backups that worked are kept.
    Failed(String),
}

pub fn name(kind: Kind, at: DateTime<Utc>) -> String {
    format!("{}_{}.json", kind.prefix(), at.format(NAME_TIME))
}

/// The kind and time of a backup's name; None for any other file name.
fn parse_name(name: &str) -> Option<(Kind, NaiveDateTime)> {
    let stem = name.strip_suffix(".json")?;
    Kind::ALL.into_iter().find_map(|kind| {
        let time = stem.strip_prefix(kind.prefix())?.strip_prefix('_')?;
        NaiveDateTime::parse_from_str(time, NAME_TIME).ok().map(|time| (kind, time))
    })
}

/// The backups in `folder`, of `kind` or all, newest first; none when the folder can't be read.
fn names(folder: &Path, kind: Option<Kind>) -> Vec<(String, Kind, NaiveDateTime)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, Kind, NaiveDateTime)> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| parse_name(&name).map(|(found, time)| (name, found, time)))
        .filter(|(_, found, _)| kind.is_none_or(|kind| kind == *found))
        .collect();
    found.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    found
}

fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join(FOLDER)
}

/// The newest backup of `kind` in the data folder, with its time.
pub fn newest(data_dir: &Path, kind: Kind) -> Option<(String, NaiveDateTime)> {
    names(&folder(data_dir), Some(kind))
        .into_iter()
        .next()
        .map(|(name, _, time)| (name, time))
}

/// When the newest backup of either file was saved, UTC.
pub fn last_backup_at(data_dir: &Path) -> Option<String> {
    names(&folder(data_dir), None)
        .first()
        .map(|(_, _, time)| time.format(TIME_FORMAT).to_string())
}

/// What `json_file::load` tells about a file that isn't valid JSON.
pub(crate) fn advice_for(path: &Path) -> String {
    let file = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.file() == file) else {
        return "Correct the file, or move it out of the data folder to start with an empty one.".to_owned();
    };
    match newest(path.parent().unwrap_or(Path::new("")), kind) {
        Some((name, time)) => format!(
            "The newest backup is {name}, saved on {} at {} UTC. Restore it to go on; matchduck keeps the broken \
             file next to it.",
            time.format("%Y-%m-%d"),
            time.format("%H:%M:%S")
        ),
        None => "There is no backup of it yet. Correct the file, or move it out of the data folder to start with \
                 an empty one."
            .to_owned(),
    }
}

/// The backups in the data folder, newest first, with what each holds. A backup that isn't
/// valid JSON is left out: it can't be restored.
pub fn list(data_dir: &Path) -> Vec<Backup> {
    names(&folder(data_dir), None)
        .into_iter()
        .filter_map(|(name, kind, time)| {
            let (customers, decisions) = counts(&folder(data_dir).join(&name), kind).ok()?;
            Some(Backup {
                name,
                kind,
                saved_at: time.format(TIME_FORMAT).to_string(),
                customers,
                decisions,
            })
        })
        .collect()
}

fn counts(path: &Path, kind: Kind) -> Result<(u64, u64)> {
    Ok(match kind {
        Kind::Fill => {
            let store: FillStore = json_file::load(path)?;
            let decisions = store
                .customers
                .iter()
                .map(|customer| customer.decisions.len() + customer.assessments.len())
                .sum::<usize>();
            (store.customers.len() as u64, decisions as u64)
        }
        Kind::Reference => {
            let store: ReferenceStore = json_file::load(path)?;
            (store.sources.len() as u64, store.assessments.len() as u64)
        }
    })
}

/// After a save of the file of `kind`: copies it into the backups folder, and into `second`
/// when set, if its newest backup is more than 10 minutes old, then prunes both.
pub fn after_save(data_dir: &Path, second: Option<&Path>, kind: Kind, now: DateTime<Utc>) -> Outcome {
    let due = match newest(data_dir, kind) {
        Some((_, time)) => {
            let age = now.naive_utc().signed_duration_since(time);
            age > chrono::Duration::minutes(INTERVAL_MINUTES) || age < chrono::Duration::zero()
        }
        None => true,
    };
    if !due {
        return Outcome::NotDue;
    }
    make(data_dir, second, kind, now)
}

/// Copies the file of `kind` into the backups folder, and into `second` when set, whatever the
/// age of the newest backup, then prunes both.
pub fn make(data_dir: &Path, second: Option<&Path>, kind: Kind, now: DateTime<Utc>) -> Outcome {
    let primary = folder(data_dir);
    let name = name(kind, now);
    let failure = |target: &Path, reason: String| {
        Outcome::Failed(format!(
            "The backup to {} failed at {} UTC: {reason}.",
            target.display(),
            now.format("%H:%M")
        ))
    };
    let bytes = match fs::read(data_dir.join(kind.file())) {
        Ok(bytes) => bytes,
        Err(error) => return failure(&primary, format!("matchduck couldn't read {}: {error}", kind.file())),
    };
    if let Err(error) = fs::create_dir_all(&primary).and_then(|()| json_file::write_atomic(&primary.join(&name), &bytes))
    {
        return failure(&primary, reason(&error));
    }
    prune(&primary, kind);
    if let Some(second) = second {
        if !second.is_dir() {
            return failure(second, "the folder isn't there".to_owned());
        }
        if let Err(error) = json_file::write_atomic(&second.join(&name), &bytes) {
            return failure(second, reason(&error));
        }
        prune(second, kind);
    }
    Outcome::Made(name)
}

fn reason(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "the folder isn't there".to_owned(),
        std::io::ErrorKind::PermissionDenied => "matchduck may not write there".to_owned(),
        _ => error.to_string(),
    }
}

/// Keeps the newest [`KEEP`] backups of `kind` and, of the older ones, the last of each day.
fn prune(folder: &Path, kind: Kind) {
    let mut days_kept = Vec::new();
    for (name, _, time) in names(folder, Some(kind)).into_iter().skip(KEEP) {
        if days_kept.contains(&time.date()) {
            fs::remove_file(folder.join(name)).ok();
        } else {
            days_kept.push(time.date());
        }
    }
}

/// Validate before touching either the current file or the database.
pub fn read_backup(data_dir: &Path, name: &str) -> Result<(Kind, Vec<u8>)> {
    let refused = || {
        Error::Match(format!(
            "{name} isn't the name of a backup. Choose a backup from the list, such as fill_2026-12-11_143205.json."
        ))
    };
    if name.contains(['/', '\\']) {
        return Err(refused());
    }
    let (kind, _) = parse_name(name).ok_or_else(refused)?;
    let path = folder(data_dir).join(name);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(Error::Match(format!(
                "There is no backup {name} any more. Choose one from the list again."
            )));
        }
        Err(error) => return Err(Error::io(format!("reading {}", path.display()))(error)),
    };
    let valid = match kind {
        Kind::Fill => serde_json::from_slice::<FillStore>(&bytes).map(|_| ()),
        Kind::Reference => serde_json::from_slice::<ReferenceStore>(&bytes).map(|_| ()),
    };
    if let Err(error) = valid {
        return Err(Error::Match(format!(
            "The backup {name} isn't valid JSON either ({error}). Choose an older backup."
        )));
    }
    Ok((kind, bytes))
}

/// Preserve the original even when installing the replacement fails.
pub fn install(target: &Path, bytes: &[u8], now: DateTime<Utc>) -> Result<()> {
    if target.exists() {
        let broken = broken_path(target, now);
        fs::copy(target, &broken).map_err(Error::io(format!("copying {} aside", target.display())))?;
    }
    json_file::write_atomic(target, bytes).map_err(Error::io(format!("writing {}", target.display())))
}

/// `<file>.broken-<time>`, with a counter when that exists already, so no broken file is overwritten.
fn broken_path(target: &Path, now: DateTime<Utc>) -> PathBuf {
    let base = format!("{}.broken-{}", target.display(), now.format(NAME_TIME));
    let mut candidate = PathBuf::from(&base);
    let mut counter = 2;
    while candidate.exists() {
        candidate = PathBuf::from(format!("{base}-{counter}"));
        counter += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("matchduck-backup-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap()
    }

    #[test]
    fn a_save_is_backed_up_when_the_newest_backup_is_more_than_ten_minutes_old() {
        let dir = scratch_dir("interval");
        fs::write(dir.join("fill.json"), "{ \"customers\": [] }\n").unwrap();

        let outcomes = [at(11, 14, 0), at(11, 14, 9), at(11, 14, 11)]
            .map(|now| after_save(&dir, None, Kind::Fill, now));

        assert_eq!(
            outcomes,
            [
                Outcome::Made("fill_2026-12-11_140000.json".into()),
                Outcome::NotDue,
                Outcome::Made("fill_2026-12-11_141100.json".into()),
            ]
        );
        assert_eq!(newest(&dir, Kind::Reference), None);
        assert_eq!(last_backup_at(&dir).as_deref(), Some("2026-12-11T14:11:00Z"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pruning_keeps_the_newest_fifty_and_the_last_of_each_older_day() {
        let dir = scratch_dir("prune");
        for day in 9..12 {
            for minute in 0..20 {
                fs::write(dir.join(name(Kind::Fill, at(day, 8, minute * 2))), "{}").unwrap();
            }
        }
        fs::write(dir.join("reference_2026-12-01_080000.json"), "{}").unwrap();

        prune(&dir, Kind::Fill);

        let kept = names(&dir, Some(Kind::Fill));
        assert_eq!(kept.len(), 51);
        assert_eq!(kept[49].0, "fill_2026-12-09_082000.json");
        assert_eq!(kept[50].0, "fill_2026-12-09_081800.json");
        assert_eq!(names(&dir, Some(Kind::Reference)).len(), 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn names_of_other_files_are_not_backups() {
        assert_eq!(parse_name("fill_2026-12-11_143205.json").map(|(kind, _)| kind), Some(Kind::Fill));
        for name in ["fill.json", "fill_2026-12-11.json", "fill_2026-12-11_143205.json.tmp", "relations_2026-12-11_143205.json"]
        {
            assert_eq!(parse_name(name), None, "{name}");
        }
    }
}
