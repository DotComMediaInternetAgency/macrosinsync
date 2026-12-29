//! A team's encrypted statistics. Each computer writes only its own file in the
//! team folder, holding a chosen name and counts per day. Never macro text.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::stats::DeviceStats;
use crate::vault::{self, Key};

const EXTENSION: &str = "mis";
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_NAME_CHARS: usize = 40;
const INFO_FILE: &str = "team.info";
const INFO_CONTEXT: &str = "team/info";

/// The team's name, and whether its creator has closed it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub name: String,
    pub closed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InfoState {
    /// Teams made before the file existed, or not yet downloaded.
    Missing,
    Open(Info),
    /// Sealed with another key: the creator issued a new code.
    Locked,
}

pub fn info(folder: &Path, key: &Key) -> InfoState {
    let path = folder.join(INFO_FILE);
    let Ok(bytes) = fs::read(path) else {
        return InfoState::Missing;
    };
    vault::open(key, INFO_CONTEXT, &bytes)
        .ok()
        .and_then(|plain| serde_json::from_slice::<Info>(&plain).ok())
        .map_or(InfoState::Locked, |mut info| {
            info.name = info.name.chars().take(MAX_NAME_CHARS).collect();
            InfoState::Open(info)
        })
}

pub fn write_info(folder: &Path, key: &Key, info: &Info) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let plain = serde_json::to_vec(info).map_err(|e| e.to_string())?;
    let temporary = folder.join("team.tmp");
    fs::write(&temporary, vault::seal(key, INFO_CONTEXT, &plain)?).map_err(|e| e.to_string())?;
    fs::rename(temporary, folder.join(INFO_FILE)).map_err(|e| e.to_string())
}

/// Marks the team closed, for members to see, and removes their statistics.
pub fn close(folder: &Path, key: &Key, name: &str) -> Result<(), String> {
    write_info(
        folder,
        key,
        &Info {
            name: name.into(),
            closed: true,
        },
    )?;
    for (id, _) in member_files(folder) {
        leave(folder, &id)?;
    }
    Ok(())
}

/// Whether a team is running in this folder, whatever its key.
pub fn occupied(folder: &Path) -> bool {
    !member_files(folder).is_empty()
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub runs: u64,
    pub failures: u64,
    pub chars: u64,
    /// Runs by macro name; empty unless the member shares names.
    pub macros: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub updated_at_ms: u64,
    /// Team achievements count from this day; 0 counts everything.
    pub joined_day: u64,
    /// Days since the Unix epoch on the member's own calendar. Hours would show
    /// when someone works.
    pub days: BTreeMap<u64, Day>,
}

/// The day, counted since the Unix epoch, on a clock `utc_offset` ahead of UTC.
pub fn local_day(seconds: u64, utc_offset: i64) -> u64 {
    (seconds as i64 + utc_offset).div_euclid(86_400).max(0) as u64
}

/// What this computer tells the team.
pub fn summary(stats: &DeviceStats, name: &str, share_names: bool, utc_offset: i64) -> Member {
    let mut days: BTreeMap<u64, Day> = BTreeMap::new();
    for (hour, counts) in &stats.hours {
        let day = days.entry(local_day(hour * 3_600, utc_offset)).or_default();
        for (id, count) in counts {
            day.runs += count.runs;
            day.failures += count.failures;
            day.chars += count.chars;
            if let Some(macro_name) = stats.names.get(id).filter(|_| share_names) {
                *day.macros.entry(macro_name.clone()).or_default() += count.runs;
            }
        }
    }
    Member {
        name: name.into(),
        updated_at_ms: stats.updated_at_ms,
        joined_day: 0,
        days,
    }
}

fn file(folder: &Path, id: &str) -> PathBuf {
    folder.join(format!("{id}.{EXTENSION}"))
}

fn context(id: &str) -> String {
    format!("team/{id}")
}

fn read_member(path: &Path, id: &str, key: &Key) -> Option<Member> {
    if fs::metadata(path).ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    let plain = vault::open(key, &context(id), &fs::read(path).ok()?).ok()?;
    let mut member: Member = serde_json::from_slice(&plain).ok()?;
    member.name = member.name.chars().take(MAX_NAME_CHARS).collect();
    Some(member)
}

/// Leaves the file alone when nothing changed, so the cloud app is not busied.
pub fn publish(folder: &Path, id: &str, key: &Key, member: &Member) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = file(folder, id);
    if read_member(&path, id, key).as_ref() == Some(member) {
        return Ok(());
    }
    let plain = serde_json::to_vec(member).map_err(|e| e.to_string())?;
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, vault::seal(key, &context(id), &plain)?).map_err(|e| e.to_string())?;
    fs::rename(temporary, path).map_err(|e| e.to_string())
}

fn member_files(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|path| Some((path.file_stem()?.to_str()?.to_string(), path)))
        .collect()
}

/// The members this key opens, and how many files it does not.
pub fn read(folder: &Path, key: &Key) -> (Vec<(String, Member)>, usize) {
    let files = member_files(folder);
    let total = files.len();
    let members: Vec<_> = files
        .into_iter()
        .filter_map(|(id, path)| read_member(&path, &id, key).map(|member| (id, member)))
        .collect();
    let locked = total - members.len();
    (members, locked)
}

/// Removes one member's file: this computer's own, or one the creator removes.
pub fn leave(folder: &Path, id: &str) -> Result<(), String> {
    match fs::remove_file(file(folder, id)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MacroDef;

    #[test]
    fn a_new_code_and_a_closed_team_are_noticed() {
        let folder = std::env::temp_dir().join(format!("mis-info-{}", std::process::id()));
        let (old, new) = (vault::new_key(), vault::new_key());
        assert_eq!(info(&folder, &old), InfoState::Missing);
        let desk = Info {
            name: "Desk".into(),
            closed: false,
        };
        write_info(&folder, &old, &desk).unwrap();
        publish(&folder, "one", &old, &Member::default()).unwrap();
        write_info(&folder, &new, &desk).unwrap();
        assert_eq!(info(&folder, &old), InfoState::Locked);

        close(&folder, &new, "Desk").unwrap();
        assert!(!occupied(&folder));
        assert!(matches!(info(&folder, &new), InfoState::Open(i) if i.closed));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_team_sees_counts_and_names_only_when_shared() {
        let folder = std::env::temp_dir().join(format!("mis-team-{}", std::process::id()));
        let mut stats = DeviceStats::default();
        let m = MacroDef {
            id: "a".into(),
            name: "Client greeting".into(),
            ..MacroDef::default()
        };
        stats.record(&m, true, 90_000_000);
        let key = vault::new_key();

        let private = summary(&stats, "Sam", false, 0);
        assert!(private.days.values().all(|day| day.macros.is_empty()));
        publish(&folder, "one", &key, &private).unwrap();
        let written = fs::read(file(&folder, "one")).unwrap();
        publish(&folder, "one", &key, &private).unwrap();
        assert_eq!(fs::read(file(&folder, "one")).unwrap(), written);

        publish(&folder, "one", &key, &summary(&stats, "Sam", true, 0)).unwrap();
        let (members, locked) = read(&folder, &key);
        assert_eq!(locked, 0);
        assert_eq!(members[0].1.days[&1].macros["Client greeting"], 1);
        // 90,000,000 is in hour 25 of the epoch: day 1 in UTC, day 0 five hours west.
        assert!(summary(&stats, "Sam", false, -5 * 3_600)
            .days
            .contains_key(&0));

        assert_eq!(read(&folder, &vault::new_key()).1, 1);
        leave(&folder, "one").unwrap();
        assert!(!occupied(&folder));
        fs::remove_dir_all(folder).unwrap();
    }
}
