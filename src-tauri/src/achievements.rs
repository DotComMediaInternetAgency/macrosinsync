//! Personal and team achievements. Progress is worked out from the statistics
//! already kept; only what has been earned, and when, is stored, on this
//! computer. Titles are fixed text, never a macro's name or its content.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::model::now_millis;
use crate::stats::DeviceStats;
use crate::team::local_day;
use crate::team::Member;
use crate::{notify, sharing, sync, AppState};

mod catalog;

const HOUR_SECS: i64 = 3_600;
const DAY_SECS: i64 = 86_400;
/// The Dashboard's "time saved" estimate: 200 characters a minute.
const CHARS_PER_HOUR: u64 = 200 * 60;

/// What an achievement counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metric {
    Runs,
    /// Characters, shown as hours of typing.
    Saved,
    /// Characters, shown as characters.
    Typed,
    ActiveDays,
    ActiveWeeks,
    ActiveMonths,
    /// Weekdays in a row with a run. Weekends neither count nor break it.
    Streak,
    /// Different macros run.
    Variety,
    /// Macros in your libraries, and those with a shortcut.
    Built,
    Shortcuts,
    BestHour,
    BestDay,
    BestWeek,
    BestMonth,
    OneMacro,
    /// Days of ten or more runs, none failed.
    SpotlessDays,
    Failures,
    EarlyDays,
    OfficeDays,
    LunchDays,
    LateDays,
    SmallHourDays,
    Mondays,
    FridayEvenings,
    WeekendDays,
    /// Returns after 14 days without a run.
    Comebacks,
    TwoComputerDays,
    /// Hours from a day's first run to its last.
    LongestShift,
    HoursSeen,
    FullWeeks,
    /// Days with a run on this weekday; 0 is Sunday.
    Weekday(i64),
    Hour(i64),
    Month(i64),
    Date(i64, i64),
    Friday13,
    Members,
    /// Members who ran a macro in the last seven days, against all members.
    Everyone,
}

struct Rule {
    id: String,
    art: &'static str,
    title: &'static str,
    detail: String,
    /// The group it is listed in.
    group: &'static str,
    metric: Metric,
    target: u64,
    /// Position in its family, and how many the family has.
    level: usize,
    levels: usize,
    /// Not named until earned.
    secret: bool,
}

/// Raised when rules are added, so that what was already earned is announced
/// once as a number.
const CATALOG: u32 = 3;

/// Characters in an hour are counted, so hour targets are scaled up.
fn scaled(metric: Metric, target: u64) -> u64 {
    if metric == Metric::Saved {
        target * CHARS_PER_HOUR
    } else {
        target
    }
}

fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

fn climbing(families: &[catalog::Family]) -> impl Iterator<Item = Rule> + '_ {
    families.iter().flat_map(|family| {
        family
            .steps
            .iter()
            .enumerate()
            .map(move |(level, &(target, art, title))| Rule {
                id: catalog::LEGACY
                    .iter()
                    .find(|(key, step, _)| *key == family.key && *step == target)
                    .map_or_else(
                        || format!("{}-{target}", family.key),
                        |(_, _, id)| (*id).into(),
                    ),
                art,
                title,
                detail: family.detail.replace("{}", &grouped(target)),
                group: family.title,
                metric: family.metric,
                target: scaled(family.metric, target),
                level,
                levels: family.steps.len(),
                secret: family.secret,
            })
    })
}

static PERSONAL: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let singles = catalog::SINGLES.iter().flat_map(|(group, singles)| {
        singles.iter().map(move |single| Rule {
            id: single.id.into(),
            art: single.art,
            title: single.title,
            detail: single.detail.into(),
            group,
            metric: single.metric,
            target: single.target,
            level: 0,
            levels: 1,
            secret: single.secret,
        })
    });
    climbing(catalog::PERSONAL).chain(singles).collect()
});

static TEAM: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let everyone = Rule {
        id: "team-everyone".into(),
        art: "🙌",
        title: "All aboard",
        detail: "Every member ran a macro in the same seven days.".into(),
        group: "Participation",
        metric: Metric::Everyone,
        target: 2,
        level: 0,
        levels: 1,
        secret: false,
    };
    climbing(catalog::TEAM)
        .chain(std::iter::once(everyone))
        .collect()
});

#[derive(Debug, Default)]
pub struct Progress(BTreeMap<Metric, u64>);

impl Progress {
    fn get(&self, metric: Metric) -> u64 {
        // Both count the same characters.
        let metric = if metric == Metric::Saved {
            Metric::Typed
        } else {
            metric
        };
        self.0.get(&metric).copied().unwrap_or(0)
    }

    fn add(&mut self, metric: Metric, amount: u64) {
        *self.0.entry(metric).or_default() += amount;
    }

    fn best(&mut self, metric: Metric, value: u64) {
        let best = self.0.entry(metric).or_default();
        *best = (*best).max(value);
    }

    /// What has been reached and what is needed.
    fn of(&self, rule: &Rule) -> (u64, u64) {
        match rule.metric {
            // One person alone is not a team.
            Metric::Everyone => (
                self.get(Metric::Everyone),
                self.get(Metric::Members).max(rule.target),
            ),
            metric => (self.get(metric), rule.target),
        }
    }
}

const MONDAY: i64 = 1;
const FRIDAY: i64 = 5;

/// 0 is Sunday; day 0 of the epoch was a Thursday.
fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

/// Weeks start on Monday.
fn week(day: i64) -> i64 {
    (day + 3).div_euclid(7)
}

fn weekend(day: i64) -> bool {
    matches!(weekday(day), 0 | 6)
}

/// Year, month and day of the month, in the Gregorian calendar.
fn date(day: i64) -> (i64, i64, i64) {
    let shifted = day + 719_468;
    let of_era = shifted.rem_euclid(146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    // Counted from March, so that a leap day comes last.
    let month = (5 * of_year + 2) / 153;
    let of_month = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + shifted.div_euclid(146_097) * 400 + i64::from(month <= 2);
    (year, month, of_month)
}

fn next_weekday(day: i64) -> i64 {
    let mut next = day + 1;
    while weekend(next) {
        next += 1;
    }
    next
}

fn longest_streak(days: impl Iterator<Item = i64>) -> u64 {
    let (mut best, mut current, mut previous) = (0, 0, None);
    for day in days.filter(|day| !weekend(*day)) {
        current = match previous {
            Some(last) if next_weekday(last) == day => current + 1,
            _ => 1,
        };
        best = best.max(current);
        previous = Some(day);
    }
    best
}

/// The local day and hour of day of an hour since the epoch.
fn local(hour: u64, utc_offset: i64) -> (i64, i64) {
    let seconds = hour as i64 * HOUR_SECS + utc_offset;
    (
        seconds.div_euclid(DAY_SECS),
        seconds.rem_euclid(DAY_SECS) / HOUR_SECS,
    )
}

/// What one day held.
#[derive(Default)]
struct DayTally<'a> {
    runs: u64,
    failures: u64,
    hours: BTreeSet<i64>,
    computers: BTreeSet<&'a str>,
}

/// What follows from the days alone, for one person or a team.
fn calendar(progress: &mut Progress, days: &BTreeMap<i64, DayTally>) {
    let mut weeks: BTreeMap<i64, (u64, u64)> = BTreeMap::new();
    let mut months: BTreeMap<(i64, i64), u64> = BTreeMap::new();
    for (&day, tally) in days {
        let (year, month, of_month) = date(day);
        let week = weeks.entry(week(day)).or_default();
        week.0 += tally.runs;
        week.1 += 1;
        *months.entry((year, month)).or_default() += tally.runs;
        progress.add(Metric::ActiveDays, 1);
        progress.add(Metric::Weekday(weekday(day)), 1);
        progress.add(Metric::Month(month), 1);
        progress.add(Metric::Date(month, of_month), 1);
        progress.add(Metric::WeekendDays, u64::from(weekend(day)));
        let thirteenth = of_month == 13 && weekday(day) == FRIDAY;
        progress.add(Metric::Friday13, u64::from(thirteenth));
        progress.best(Metric::BestDay, tally.runs);
    }
    for (runs, active) in weeks.values() {
        progress.add(Metric::ActiveWeeks, 1);
        progress.add(Metric::FullWeeks, u64::from(*active == 7));
        progress.best(Metric::BestWeek, *runs);
    }
    for runs in months.values() {
        progress.add(Metric::ActiveMonths, 1);
        progress.best(Metric::BestMonth, *runs);
    }
    progress.best(Metric::Streak, longest_streak(days.keys().copied()));
}

/// All your computers together. `utc_offset` places each hour on a local day.
pub fn personal(devices: &[DeviceStats], utc_offset: i64) -> Progress {
    let mut progress = Progress::default();
    let mut macros: BTreeMap<&str, u64> = BTreeMap::new();
    let mut hours: BTreeMap<u64, u64> = BTreeMap::new();
    let mut days: BTreeMap<i64, DayTally> = BTreeMap::new();
    for device in devices {
        for (id, count) in &device.totals {
            progress.add(Metric::Runs, count.runs);
            progress.add(Metric::Typed, count.chars);
            progress.add(Metric::Failures, count.failures);
            if count.runs > 0 {
                *macros.entry(id.as_str()).or_default() += count.runs;
            }
        }
        for (&hour, counts) in &device.hours {
            let runs: u64 = counts.values().map(|count| count.runs).sum();
            let failures: u64 = counts.values().map(|count| count.failures).sum();
            let (day, of_day) = local(hour, utc_offset);
            if runs == 0 {
                if let Some(tally) = days.get_mut(&day) {
                    tally.failures += failures;
                }
                continue;
            }
            *hours.entry(hour).or_default() += runs;
            let tally = days.entry(day).or_default();
            tally.runs += runs;
            tally.failures += failures;
            tally.hours.insert(of_day);
            tally.computers.insert(&device.device_id);
        }
    }
    progress.add(Metric::Variety, macros.len() as u64);
    progress.best(
        Metric::OneMacro,
        macros.values().copied().max().unwrap_or(0),
    );
    progress.best(Metric::BestHour, hours.values().copied().max().unwrap_or(0));
    calendar(&mut progress, &days);
    let mut previous = None;
    let mut seen = BTreeSet::new();
    for (&day, tally) in &days {
        let any = |from: i64, to: i64| tally.hours.range(from..to).next().is_some();
        for &hour in &tally.hours {
            seen.insert(hour);
            progress.add(Metric::Hour(hour), 1);
        }
        let shift = tally.hours.last().zip(tally.hours.first());
        progress.best(
            Metric::LongestShift,
            shift.map_or(0, |(last, first)| (last - first) as u64),
        );
        let spotless = tally.runs >= 10 && tally.failures == 0;
        progress.add(Metric::SpotlessDays, u64::from(spotless));
        let office = tally.hours.iter().all(|h| (9..17).contains(h));
        progress.add(Metric::OfficeDays, u64::from(office));
        progress.add(Metric::EarlyDays, u64::from(any(5, 8)));
        progress.add(Metric::LunchDays, u64::from(any(12, 13)));
        progress.add(Metric::LateDays, u64::from(any(22, 24)));
        progress.add(Metric::SmallHourDays, u64::from(any(2, 5)));
        let monday = weekday(day) == MONDAY && any(5, 10);
        progress.add(Metric::Mondays, u64::from(monday));
        let friday = weekday(day) == FRIDAY && any(17, 24);
        progress.add(Metric::FridayEvenings, u64::from(friday));
        let two = tally.computers.len() > 1;
        progress.add(Metric::TwoComputerDays, u64::from(two));
        let back = previous.is_some_and(|last| day - last > 14);
        progress.add(Metric::Comebacks, u64::from(back));
        previous = Some(day);
    }
    progress.add(Metric::HoursSeen, seen.len() as u64);
    progress
}

/// Counts the macros in your libraries, leaving out sync copies.
fn built(state: &AppState, progress: &mut Progress) {
    let Ok(libraries) = state.libraries.lock() else {
        return;
    };
    for library in libraries.iter().filter(|l| !l.id.ends_with("-incoming")) {
        for m in &library.macros {
            progress.add(Metric::Built, 1);
            progress.add(Metric::Shortcuts, u64::from(!m.hotkey.is_empty()));
        }
    }
}

/// When you have mostly worked lately. A passing title, not an achievement.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Style {
    title: &'static str,
    detail: String,
}

const STYLE_DAYS: i64 = 30;
const STYLE_RUNS: u64 = 20;

pub fn style(devices: &[DeviceStats], utc_offset: i64, now_hour: u64) -> Option<Style> {
    let today = local(now_hour, utc_offset).0;
    let mut parts = [
        ("Early Bird", "in the morning", 0),
        ("Daytime Regular", "between noon and 17:00", 0),
        ("Evening Person", "in the evening", 0),
        ("Night Owl", "at night", 0),
    ];
    let (mut all, mut at_weekends) = (0, 0);
    for device in devices {
        for (&hour, counts) in &device.hours {
            let (day, of_day) = local(hour, utc_offset);
            if day <= today - STYLE_DAYS || day > today {
                continue;
            }
            let runs: u64 = counts.values().map(|count| count.runs).sum();
            let part = match of_day {
                5..12 => 0,
                12..17 => 1,
                17..22 => 2,
                _ => 3,
            };
            parts[part].2 += runs;
            all += runs;
            if weekend(day) {
                at_weekends += runs;
            }
        }
    }
    if all < STYLE_RUNS {
        return None;
    }
    let percent = |runs: u64| runs * 100 / all;
    let of_runs = |runs: u64, when: &str| {
        format!(
            "{}% of your runs in the last {STYLE_DAYS} days were {when}.",
            percent(runs)
        )
    };
    if percent(at_weekends) >= 40 {
        return Some(Style {
            title: "Weekender",
            detail: of_runs(at_weekends, "at weekends"),
        });
    }
    Some(match parts.iter().find(|part| percent(part.2) >= 50) {
        Some(&(title, when, runs)) => Style {
            title,
            detail: of_runs(runs, when),
        },
        None => Style {
            title: "All-Rounder",
            detail: format!("Your runs in the last {STYLE_DAYS} days were spread through the day."),
        },
    })
}

/// The whole team, counting each member from the day they joined.
pub fn team(members: &[Member], today: u64) -> Progress {
    let mut progress = Progress::default();
    // The computers that use one name count as one person.
    let mut active: BTreeMap<String, bool> = BTreeMap::new();
    let mut days: BTreeMap<i64, DayTally> = BTreeMap::new();
    for member in members {
        let recent = active
            .entry(member.name.trim().to_lowercase())
            .or_insert(false);
        for (&day, counts) in member.days.range(member.joined_day..) {
            progress.add(Metric::Runs, counts.runs);
            progress.add(Metric::Typed, counts.chars);
            if counts.runs > 0 {
                days.entry(day as i64).or_default().runs += counts.runs;
                *recent |= day + 7 > today;
            }
        }
    }
    calendar(&mut progress, &days);
    progress.add(Metric::Members, active.len() as u64);
    let recent = active.values().filter(|recent| **recent).count();
    progress.add(Metric::Everyone, recent as u64);
    progress
}

/// What the daily counts a team shares can show. Times of day and which
/// macros were run are not among them.
fn told_by_days(metric: Metric) -> bool {
    use Metric::*;
    matches!(
        metric,
        Runs | Saved
            | Typed
            | ActiveDays
            | ActiveWeeks
            | ActiveMonths
            | Streak
            | BestDay
            | BestWeek
            | BestMonth
            | WeekendDays
            | Comebacks
            | FullWeeks
            | Weekday(_)
            | Month(_)
            | Date(..)
            | Friday13
    )
}

/// One person's progress, from all the computers that use their name. Days are
/// UTC days, as shared, and breaks are counted between days with a run.
fn member_progress(computers: &[&Member]) -> Progress {
    let mut progress = Progress::default();
    let mut days: BTreeMap<i64, DayTally> = BTreeMap::new();
    for member in computers {
        for (&day, counts) in &member.days {
            progress.add(Metric::Runs, counts.runs);
            progress.add(Metric::Typed, counts.chars);
            if counts.runs > 0 {
                days.entry(day as i64).or_default().runs += counts.runs;
            }
        }
    }
    calendar(&mut progress, &days);
    let mut previous = None;
    for &day in days.keys() {
        let back = previous.is_some_and(|last| day - last > 14);
        progress.add(Metric::Comebacks, u64::from(back));
        previous = Some(day);
    }
    progress
}

fn without_ids(members: Vec<(String, Member)>) -> Vec<Member> {
    members.into_iter().map(|(_, member)| member).collect()
}

#[derive(Serialize)]
pub struct MemberReport {
    name: String,
    you: bool,
    items: Vec<Item>,
}

/// Each member's own achievements, as far as the shared counts tell. A secret
/// stays unnamed until you have earned it yourself.
#[tauri::command]
pub async fn get_member_achievements(
    state: State<'_, AppState>,
) -> Result<Vec<MemberReport>, String> {
    let Some((own, members)) = sharing::team_members(&state) else {
        return Ok(Vec::new());
    };
    let mine = state
        .achievements
        .lock()
        .map_err(|e| e.to_string())?
        .personal
        .clone()
        .unwrap_or_default();
    // The computers that use one name count as one person.
    let mut people: BTreeMap<String, Vec<&(String, Member)>> = BTreeMap::new();
    for entry in &members {
        let key = entry.1.name.trim().to_lowercase();
        people.entry(key).or_default().push(entry);
    }
    Ok(people
        .into_values()
        .map(|computers| {
            let progress = member_progress(&computers.iter().map(|c| &c.1).collect::<Vec<_>>());
            let you = computers.iter().any(|c| c.0 == own);
            let rules = PERSONAL.iter().filter(|rule| told_by_days(rule.metric));
            let mut items = items(rules, &progress, None);
            if !you {
                for item in &mut items {
                    item.keep_secret(&mine);
                }
            }
            MemberReport {
                name: computers[0].1.name.clone(),
                you,
                items,
            }
        })
        .collect())
}

pub type Unlocked = BTreeMap<String, u64>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TeamRecord {
    /// This computer's membership, so that another team starts afresh.
    id: String,
    unlocked: Unlocked,
}

/// What has been earned. `None` means never checked, so that what was earned
/// before is filled in without announcing each one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// The `CATALOG` last checked against.
    catalog: u32,
    personal: Option<Unlocked>,
    team: Option<TeamRecord>,
}

/// Adds what is newly earned, and returns those titles.
fn unlock(
    rules: &'static [Rule],
    progress: &Progress,
    unlocked: &mut Unlocked,
    at_ms: u64,
) -> Vec<&'static str> {
    let mut new = Vec::new();
    for rule in rules {
        let (value, target) = progress.of(rule);
        if value >= target && !unlocked.contains_key(&rule.id) {
            unlocked.insert(rule.id.clone(), at_ms);
            new.push(rule.title);
        }
    }
    new
}

fn path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("achievements.json")
}

impl Record {
    pub fn load(root: &Path) -> Self {
        let file = path(root);
        let Ok(bytes) = fs::read(&file) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            eprintln!("MacrosInSync: achievements were unreadable and set aside: {error}");
            let _ = fs::rename(
                &file,
                file.with_extension(format!("damaged-{}.json", now_millis())),
            );
            Self::default()
        })
    }

    fn save(&self, root: &Path) -> Result<(), String> {
        let path = path(root);
        let temporary = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
        fs::rename(temporary, path).map_err(|e| e.to_string())
    }
}

/// This computer's counts and those of your device group.
fn devices(state: &AppState) -> Vec<DeviceStats> {
    let Ok(own) = state.stats.lock().map(|stats| stats.clone()) else {
        return Vec::new();
    };
    let folder = state.sync_path.lock().ok().and_then(|path| path.clone());
    let key = state.sharing.stats_key();
    let mut devices = folder.map_or_else(Vec::new, |folder| {
        sync::group_stats(&folder, &own.device_id, key.as_ref())
    });
    devices.push(own);
    devices
}

struct News {
    title: &'static str,
    body: String,
}

fn news(kind: &'static str, several: &str, titles: &[&str]) -> Option<News> {
    match titles {
        [] => None,
        [one] => Some(News {
            title: kind,
            body: (*one).to_string(),
        }),
        many => Some(News {
            title: kind,
            body: format!("{} {several}", many.len()),
        }),
    }
}

/// Records what is newly earned. `own_run` is set when a run here prompted the
/// check: personal achievements that arrive from your other computers are
/// recorded quietly, because they were announced there.
fn check(app: &AppHandle, own_run: bool) {
    let state = app.state::<AppState>();
    let mut mine = personal(&devices(&state), state.driver.utc_offset_secs());
    built(&state, &mut mine);
    let now = now_millis();
    let shared = sharing::team_members(&state).map(|(id, members)| {
        (
            id,
            team(
                &without_ids(members),
                local_day(now / 1_000, state.driver.utc_offset_secs()),
            ),
        )
    });

    let announcements = {
        let Ok(mut record) = state.achievements.lock() else {
            return;
        };
        let mut next = record.clone();
        let mut announcements = Vec::new();

        let grown = next.catalog < CATALOG;
        let first = next.personal.is_none() || grown;
        next.catalog = CATALOG;
        let titles = unlock(
            &PERSONAL,
            &mine,
            next.personal.get_or_insert_with(Unlocked::new),
            now,
        );
        let mut changed = first || grown || !titles.is_empty();
        if first && !titles.is_empty() {
            announcements.push(News {
                title: "Achievements",
                body: format!(
                    "{} already earned. See them on the Dashboard.",
                    titles.len()
                ),
            });
        } else if own_run {
            announcements.extend(news("Achievement unlocked", "new achievements", &titles));
        }

        if let Some((id, progress)) = shared {
            let joined = next.team.as_ref().is_none_or(|team| team.id != id);
            if joined {
                next.team = Some(TeamRecord {
                    id,
                    unlocked: Unlocked::new(),
                });
            }
            if let Some(record) = next.team.as_mut() {
                let titles = unlock(&TEAM, &progress, &mut record.unlocked, now);
                changed |= joined || !titles.is_empty();
                if (joined || grown) && !titles.is_empty() {
                    announcements.push(News {
                        title: "Team achievements",
                        body: format!("{} already earned. See them under Community.", titles.len()),
                    });
                } else {
                    announcements.extend(news(
                        "Team achievement unlocked",
                        "new team achievements",
                        &titles,
                    ));
                }
            }
        }

        if !changed {
            return;
        }
        // Unsaved unlocks stay unannounced, so they are not repeated forever.
        if let Err(error) = next.save(&state.root) {
            eprintln!("MacrosInSync: could not save achievements: {error}");
            return;
        }
        *record = next;
        announcements
    };

    let _ = app.emit("achievements-updated", ());
    for item in announcements {
        announce(app, &item);
    }
}

/// In the window when it is in front, otherwise as a system notification, and
/// only when one is already allowed: an achievement never asks for permission.
fn announce(app: &AppHandle, item: &News) {
    let in_view = app
        .get_webview_window("main")
        .is_some_and(|window| window.is_focused().unwrap_or(false));
    let preferences = crate::preferences(&app.state::<AppState>());
    if !preferences.achievement_notifications {
        return;
    }
    if in_view {
        let _ = app.emit(
            "achievement-unlocked",
            format!("{}: {}", item.title, item.body),
        );
    } else if preferences.notifications_enabled {
        notify::send_if_allowed(app, item.title, &item.body);
    }
}

/// Checks away from the caller, which may be about to type or answer the UI.
pub fn check_later(app: &AppHandle, own_run: bool) {
    let app = app.clone();
    std::thread::spawn(move || check(&app, own_run));
}

#[derive(Serialize)]
pub struct Item {
    id: &'static str,
    art: &'static str,
    title: &'static str,
    detail: &'static str,
    group: &'static str,
    level: usize,
    levels: usize,
    /// Still unnamed.
    secret: bool,
    progress: u64,
    target: u64,
    /// What one displayed unit is worth: characters in an hour, otherwise 1.
    per_unit: u64,
    unlocked: bool,
    unlocked_at_ms: Option<u64>,
}

impl Item {
    /// Hides what a teammate found but you have not.
    fn keep_secret(&mut self, mine: &Unlocked) {
        let secret = PERSONAL.iter().any(|r| r.id == self.id && r.secret);
        if secret && self.unlocked && !mine.contains_key(self.id) {
            self.art = "❓";
            self.title = "???";
            self.detail = "A secret they found.";
            self.secret = true;
        }
    }
}

fn items(
    rules: impl Iterator<Item = &'static Rule>,
    progress: &Progress,
    unlocked: Option<&Unlocked>,
) -> Vec<Item> {
    rules
        .map(|rule| {
            let (value, target) = progress.of(rule);
            let at = unlocked.and_then(|unlocked| unlocked.get(&rule.id).copied());
            let earned = at.is_some() || value >= target;
            let hidden = rule.secret && !earned;
            Item {
                id: &rule.id,
                art: if hidden { "❓" } else { rule.art },
                title: if hidden { "???" } else { rule.title },
                detail: if hidden {
                    "A secret. It names itself once earned."
                } else {
                    &rule.detail
                },
                group: rule.group,
                level: rule.level,
                levels: rule.levels,
                secret: hidden,
                progress: if hidden { 0 } else { value },
                target,
                per_unit: scaled(rule.metric, 1),
                unlocked: earned,
                unlocked_at_ms: at,
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct Report {
    personal: Vec<Item>,
    /// Absent outside a team, or while its statistics cannot be read.
    team: Option<Vec<Item>>,
    /// Absent until there are enough recent runs to tell.
    style: Option<Style>,
}

#[tauri::command]
pub async fn get_achievements(state: State<'_, AppState>) -> Result<Report, String> {
    let devices = devices(&state);
    let offset = state.driver.utc_offset_secs();
    let mut mine = personal(&devices, offset);
    built(&state, &mut mine);
    let style = style(&devices, offset, now_millis() / 3_600_000);
    let shared = sharing::team_members(&state);
    let record = state.achievements.lock().map_err(|e| e.to_string())?;
    Ok(Report {
        personal: items(PERSONAL.iter(), &mine, record.personal.as_ref()),
        team: shared.map(|(id, members)| {
            let unlocked = record
                .team
                .as_ref()
                .filter(|team| team.id == id)
                .map(|team| &team.unlocked);
            let progress = team(
                &without_ids(members),
                local_day(now_millis() / 1_000, offset),
            );
            items(TEAM.iter(), &progress, unlocked)
        }),
        style,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Count;
    use crate::team::Day;

    fn device(hours: &[u64], runs: u64, chars: u64) -> DeviceStats {
        let count = Count {
            runs,
            failures: 0,
            chars,
        };
        let mut stats = DeviceStats::default();
        stats.totals.insert("a".into(), count.clone());
        for hour in hours {
            stats
                .hours
                .entry(*hour)
                .or_default()
                .insert("a".into(), count.clone());
        }
        stats
    }

    #[test]
    fn computers_add_up_and_a_weekend_does_not_break_a_streak() {
        // Day 4 was Monday 5 January 1970; days 9 and 10 the weekend.
        let noon = |day: u64| day * 24 + 12;
        let desk = device(&[noon(7), noon(8), noon(11)], 60, 6_000);
        let laptop = device(&[noon(12)], 40, 6_000);
        let progress = personal(&[desk, laptop], 0);
        assert_eq!(progress.get(Metric::Runs), 100);
        assert_eq!(progress.get(Metric::Saved), CHARS_PER_HOUR);
        assert_eq!(progress.get(Metric::Streak), 4);
        assert_eq!(progress.get(Metric::Variety), 1);
        assert_eq!(progress.get(Metric::ActiveWeeks), 2);
    }

    #[test]
    fn the_local_offset_decides_the_day() {
        // 23:00 on Monday and on Tuesday.
        let late = device(&[4 * 24 + 23, 5 * 24 + 23], 1, 0);
        let progress = personal(std::slice::from_ref(&late), 0);
        assert_eq!(progress.get(Metric::Streak), 2);
        // Friday 23:00 becomes Saturday.
        let friday = device(&[8 * 24 + 23], 1, 0);
        assert_eq!(personal(&[friday], HOUR_SECS).get(Metric::Streak), 0);
    }

    #[test]
    fn a_team_counts_from_joining_and_a_person_once() {
        let member = |name: &str, joined_day, day| Member {
            name: name.into(),
            joined_day,
            days: BTreeMap::from([(
                day,
                Day {
                    runs: 5,
                    ..Day::default()
                },
            )]),
            ..Member::default()
        };
        let progress = team(
            &[
                member("Sam", 0, 100),
                member("sam ", 0, 50),
                member("Alex", 90, 80),
            ],
            101,
        );
        assert_eq!(progress.get(Metric::Runs), 10);
        assert_eq!(progress.get(Metric::Members), 2);
        assert_eq!(progress.get(Metric::Everyone), 1);
    }

    #[test]
    fn hours_and_dates_earn_the_playful_ones() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(43), (1970, 2, 13));
        assert_eq!(date(789), (1972, 2, 29));
        // Thursday 1 January at 3:00, Friday 13 February at 18:00, then
        // Monday 16 March at 6:00 on another computer.
        let mut desk = device(&[3, 43 * 24 + 18], 1, 0);
        desk.device_id = "desk".into();
        let mut laptop = device(&[43 * 24 + 12, 74 * 24 + 6], 1, 0);
        laptop.device_id = "laptop".into();
        let progress = personal(&[desk, laptop], 0);
        for once in [
            Metric::Date(1, 1),
            Metric::SmallHourDays,
            Metric::Friday13,
            Metric::FridayEvenings,
            Metric::Mondays,
            Metric::EarlyDays,
            Metric::LunchDays,
            Metric::TwoComputerDays,
            Metric::Hour(18),
        ] {
            assert_eq!(progress.get(once), 1, "{once:?}");
        }
        assert_eq!(progress.get(Metric::Comebacks), 2);
        assert_eq!(progress.get(Metric::OfficeDays), 0);
        assert_eq!(progress.get(Metric::ActiveMonths), 3);
    }

    #[test]
    fn the_style_follows_recent_hours() {
        let mornings = device(&[99 * 24 + 7], 20, 0);
        let now = 100 * 24;
        assert_eq!(
            style(std::slice::from_ref(&mornings), 0, now).map(|s| s.title),
            Some("Early Bird")
        );
        assert_eq!(style(&[mornings], 0, now + 60 * 24), None);
    }

    #[test]
    fn the_catalog_is_large_unique_and_keeps_old_ids() {
        assert!(PERSONAL.len() >= 320, "{}", PERSONAL.len());
        assert!(TEAM.len() >= 90, "{}", TEAM.len());
        let ids: BTreeSet<&str> = PERSONAL
            .iter()
            .chain(TEAM.iter())
            .map(|rule| rule.id.as_str())
            .collect();
        assert_eq!(ids.len(), PERSONAL.len() + TEAM.len());
        for (_, _, id) in catalog::LEGACY {
            assert!(ids.contains(id), "{id}");
        }
        for id in [
            "runs-1",
            "runs-50000",
            "saved-50",
            "streak-20",
            "variety-10",
            "fun-newyear",
            "fun-friday13",
            "team-runs-100000",
            "team-saved-500",
            "team-everyone",
        ] {
            assert!(ids.contains(id), "{id}");
        }
        for family in catalog::PERSONAL.iter().chain(catalog::TEAM) {
            assert!(
                family.steps.windows(2).all(|pair| pair[0].0 < pair[1].0),
                "{}",
                family.key
            );
        }
    }

    #[test]
    fn a_secret_stays_unnamed_until_earned() {
        let hidden = items(PERSONAL.iter(), &Progress::default(), None);
        let vampire = hidden.iter().find(|i| i.id == "fun-vampire").unwrap();
        assert_eq!((vampire.title, vampire.secret), ("???", true));
    }

    #[test]
    fn a_member_earns_what_their_days_show() {
        let computer = |day, runs| Member {
            days: BTreeMap::from([(
                day,
                Day {
                    runs,
                    ..Day::default()
                },
            )]),
            ..Member::default()
        };
        let (desk, laptop) = (computer(0, 6), computer(20, 4));
        let progress = member_progress(&[&desk, &laptop]);
        assert_eq!(progress.get(Metric::Runs), 10);
        assert_eq!(progress.get(Metric::ActiveDays), 2);
        assert_eq!(progress.get(Metric::Comebacks), 1);
        assert_eq!(progress.get(Metric::Date(1, 1)), 1);
        assert!(!told_by_days(Metric::LateDays));
    }

    #[test]
    fn an_achievement_unlocks_once() {
        let mut unlocked = Unlocked::new();
        let progress = personal(&[device(&[], 10, 0)], 0);
        assert_eq!(
            unlock(&PERSONAL, &progress, &mut unlocked, 1),
            ["First run", "Hatchling", "Crush"]
        );
        assert!(unlock(&PERSONAL, &progress, &mut unlocked, 2).is_empty());
        assert_eq!(unlocked["runs-1"], 1);
    }
}
