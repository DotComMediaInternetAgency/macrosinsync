//! Usage counts, kept per device so that computers never write the same file.
//! Only macro ids, names and counts are recorded, never the text a macro types.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{now_millis, Action, MacroDef};

const HOUR_MS: u64 = 3_600_000;
/// A little over a year of history.
const KEPT_HOURS: u64 = 400 * 24;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Count {
    pub runs: u64,
    pub failures: u64,
    /// Characters typed by successful runs.
    pub chars: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceStats {
    pub device_id: String,
    pub device_name: String,
    pub updated_at_ms: u64,
    /// Hours since the Unix epoch, so that each reader can group by its own days.
    pub hours: BTreeMap<u64, BTreeMap<String, Count>>,
    pub names: BTreeMap<String, String>,
    /// All-time counts per macro, which outlive the hourly history.
    pub totals: BTreeMap<String, Count>,
}

impl DeviceStats {
    pub fn record(&mut self, m: &MacroDef, ok: bool, at_ms: u64) {
        let hour = at_ms / HOUR_MS;
        let chars = typed_chars(m);
        for count in [
            self.hours
                .entry(hour)
                .or_default()
                .entry(m.id.clone())
                .or_default(),
            self.totals.entry(m.id.clone()).or_default(),
        ] {
            if ok {
                count.runs += 1;
                count.chars += chars;
            } else {
                count.failures += 1;
            }
        }
        self.names.insert(m.id.clone(), m.name.clone());
        self.hours = self.hours.split_off(&hour.saturating_sub(KEPT_HOURS));
        self.updated_at_ms = at_ms;
    }
}

fn typed_chars(m: &MacroDef) -> u64 {
    m.actions
        .iter()
        .map(|action| match action {
            Action::TypeText { text } => text.chars().count() as u64,
            _ => 0,
        })
        .sum()
}

/// Files written before totals were kept start from their hourly history.
pub fn fill_totals(stats: &mut DeviceStats) {
    if !stats.totals.is_empty() {
        return;
    }
    for counts in stats.hours.values() {
        for (id, count) in counts {
            let total = stats.totals.entry(id.clone()).or_default();
            total.runs += count.runs;
            total.failures += count.failures;
            total.chars += count.chars;
        }
    }
}

fn path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("stats.json")
}

/// This computer's counts, with a lasting id and its current name.
pub fn load(root: &Path, device_name: &str) -> DeviceStats {
    let mut stats: DeviceStats = fs::read(path(root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let new = stats.device_id.is_empty();
    if new {
        stats.device_id = format!("device-{:x}-{:x}", now_millis(), std::process::id());
    }
    stats.device_name = device_name.to_string();
    fill_totals(&mut stats);
    // The id names this computer's file in the sync folder, so it must last.
    if new {
        if let Err(error) = save(root, &stats) {
            eprintln!("MacrosInSync: could not save statistics: {error}");
        }
    }
    stats
}

pub fn save(root: &Path, stats: &DeviceStats) -> Result<(), String> {
    write_atomically(&path(root), stats)
}

pub fn write_atomically(path: &Path, stats: &DeviceStats) -> Result<(), String> {
    let temporary = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec(stats).map_err(|e| e.to_string())?;
    fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    fs::rename(temporary, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_computer_keeps_its_id_between_launches() {
        let dir = std::env::temp_dir().join(format!("misy-id-{}", std::process::id()));
        let root = dir.join("libraries");
        fs::create_dir_all(&root).unwrap();
        let first = load(&root, "Mac").device_id;
        assert_eq!(load(&root, "Mac").device_id, first);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn counts_runs_failures_and_typed_characters_and_drops_old_hours() {
        let m = MacroDef {
            disabled: false,
            id: "a".into(),
            name: "A".into(),
            actions: vec![Action::TypeText {
                text: "héllo".into(),
            }],
            ..Default::default()
        };
        let mut stats = DeviceStats::default();
        stats.record(&m, true, 0);
        let now = (KEPT_HOURS + 10) * HOUR_MS;
        stats.record(&m, true, now);
        stats.record(&m, false, now);
        assert_eq!(stats.hours.len(), 1);
        // The first run has left the hourly history but not the total.
        assert_eq!(stats.totals["a"].runs, 2);
        assert_eq!(
            stats.hours[&(now / HOUR_MS)]["a"],
            Count {
                runs: 1,
                failures: 1,
                chars: 5
            }
        );
    }
}
