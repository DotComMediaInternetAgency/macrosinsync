import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, Calendar, CalendarDays, CalendarRange, Clock, Type, User, Users, Zap } from "lucide-react";
import { LibraryInfo, StatsReport } from "../types";
import { AchievementsCard } from "./Achievements";
import { TeamTotals } from "./Community";

const RANGES = [7, 30, 90] as const;
const RANGE_ICONS = { 7: CalendarDays, 30: CalendarRange, 90: Calendar };
/** About 40 words a minute, for the "time saved" estimate. */
const CHARS_PER_MINUTE = 200;

interface Row {
  label: string;
  value: number;
  note?: string;
}

function dayKey(date: Date) {
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
}

function shortDay(date: Date) {
  return date.toLocaleDateString([], { month: "short", day: "numeric" });
}

export function timeSaved(chars: number) {
  const minutes = Math.round(chars / CHARS_PER_MINUTE);
  return minutes < 60 ? `${minutes} min` : `${(minutes / 60).toFixed(1)} h`;
}

/** Totals the hourly counts of every computer over the last `days` local days. */
export function summarize(report: StatsReport, days: number, now = new Date()) {
  const daily = Array.from({ length: days }, (_, index) => {
    const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (days - 1 - index));
    return { date, runs: 0, byDevice: new Map<string, number>() };
  });
  const byDay = new Map(daily.map((day) => [dayKey(day.date), day]));
  const macros = new Map<string, Row>();
  const devices = new Map<string, Row>();
  let runs = 0;
  let failures = 0;
  let chars = 0;

  for (const device of report.devices) {
    const name = device.device_id === report.device_id ? `${device.device_name} (this computer)` : device.device_name;
    for (const [hour, counts] of Object.entries(device.hours)) {
      const day = byDay.get(dayKey(new Date(Number(hour) * 3_600_000)));
      if (!day) continue;
      for (const [id, count] of Object.entries(counts)) {
        runs += count.runs;
        failures += count.failures;
        chars += count.chars;
        day.runs += count.runs;
        day.byDevice.set(name, (day.byDevice.get(name) ?? 0) + count.runs);
        const macro = macros.get(id) ?? { label: device.names[id] ?? id, value: 0 };
        macro.value += count.runs;
        macros.set(id, macro);
        const row = devices.get(device.device_id) ?? { label: name, value: 0 };
        row.value += count.runs;
        devices.set(device.device_id, row);
      }
    }
  }

  const ranked = (rows: Map<string, Row>) =>
    [...rows.values()].filter((row) => row.value > 0).sort((a, b) => b.value - a.value);
  return { daily, runs, failures, chars, macros: ranked(macros).slice(0, 8), devices: ranked(devices) };
}

export function Bars({ rows, unit, empty }: { rows: Row[]; unit: string; empty: string }) {
  if (rows.length === 0) return <p className="chart-empty">{empty}</p>;
  const max = Math.max(...rows.map((row) => row.value));
  return (
    <ul className="bar-rows">
      {rows.map((row, index) => (
        <li key={`${row.label}-${index}`} title={`${row.label}: ${row.value} ${unit}`}>
          <span className="bar-label">{row.label}</span>
          <span className="bar-track">
            <i style={{ width: `${(row.value / max) * 100}%` }} />
          </span>
          <b>{row.value.toLocaleString()}</b>
        </li>
      ))}
    </ul>
  );
}

export type Range = (typeof RANGES)[number];

/** The Dashboard's period switch, shown with the page's header actions. */
export function RangeTabs({ days, onChange }: { days: Range; onChange: (days: Range) => void }) {
  return (
    <div className="segmented" role="group" aria-label="Time range">
      {RANGES.map((range) => {
        const Icon = RANGE_ICONS[range];
        return (
          <button key={range} type="button" aria-pressed={days === range} onClick={() => onChange(range)}>
            <Icon size={14} aria-hidden="true" />
            {range} days
          </button>
        );
      })}
    </div>
  );
}

interface DashboardProps {
  libraries: LibraryInfo[];
  synced: boolean;
  days: Range;
  onOpenAchievements: () => void;
  inTeam: boolean;
}

export function DashboardView(props: DashboardProps) {
  const [scope, setScope] = useState<"mine" | "team">("mine");
  const team = props.inTeam && scope === "team";
  return (
    <div className="stats">
      {props.inTeam && (
        <div className="segmented" role="group" aria-label="Whose statistics">
          <button type="button" aria-pressed={!team} onClick={() => setScope("mine")}>
            <User size={14} aria-hidden="true" />
            Mine
          </button>
          <button type="button" aria-pressed={team} onClick={() => setScope("team")}>
            <Users size={14} aria-hidden="true" />
            Team
          </button>
        </div>
      )}
      {team ? <TeamTotals days={props.days} /> : <MyTotals {...props} />}
    </div>
  );
}

function MyTotals({ libraries, synced, days, onOpenAchievements }: DashboardProps) {
  const [report, setReport] = useState<StatsReport>({ device_id: "", devices: [] });
  const [hover, setHover] = useState<number | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    const load = () => void invoke<StatsReport>("get_stats").then(setReport).catch(console.error);
    load();
    // Other computers' files arrive through the cloud client without an event.
    const timer = window.setInterval(load, 30_000);
    const unlisten = listen("stats-updated", load);
    const unlistenLibraries = listen("macros-updated", load);
    return () => {
      window.clearInterval(timer);
      void unlisten.then((stop) => stop());
      void unlistenLibraries.then((stop) => stop());
    };
  }, [synced]);

  const summary = summarize(report, days);
  const max = Math.max(1, ...summary.daily.map((day) => day.runs));

  const made = new Map<string, number>();
  for (const library of libraries) {
    if (library.id.endsWith("-incoming")) continue;
    for (const macro of library.macros) {
      const device = macro.created_by ?? "Not recorded";
      made.set(device, (made.get(device) ?? 0) + 1);
    }
  }
  const madeRows = [...made].map(([label, value]) => ({ label, value })).sort((a, b) => b.value - a.value);
  const hovered = hover === null ? null : summary.daily[hover];

  return (
    <>
      <div className="stat-tiles">
        {(
          [
            ["Macro runs", summary.runs.toLocaleString(), Zap],
            ["Characters typed", summary.chars.toLocaleString(), Type],
            ["Time saved (estimate)", timeSaved(summary.chars), Clock],
            ["Failed runs", summary.failures.toLocaleString(), AlertTriangle],
          ] as const
        ).map(([label, value, Icon]) => (
          <div className="card-panel stat-tile" key={label}>
            <span className="stat-icon" aria-hidden="true">
              <Icon size={18} />
            </span>
            <div>
              <span>{label}</span>
              <strong>{value}</strong>
            </div>
          </div>
        ))}
      </div>

      <AchievementsCard onOpen={onOpenAchievements} />

      <section className="card-panel" aria-label="Runs per day">
        <h2 className="panel-title">Runs per day</h2>
        <p className="chart-readout" aria-live="polite">
          {hovered
            ? `${shortDay(hovered.date)}: ${hovered.runs} runs${[...hovered.byDevice]
                .map(([device, runs]) => ` · ${device} ${runs}`)
                .join("")}`
            : summary.runs === 0
              ? "No runs yet in this period."
              : `Busiest day: ${max} runs. Point at a bar for details.`}
        </p>
        <div className="columns" onMouseLeave={() => setHover(null)}>
          {summary.daily.map((day, index) => (
            <button
              type="button"
              key={day.date.getTime()}
              className="column"
              aria-label={`${shortDay(day.date)}: ${day.runs} runs`}
              onMouseEnter={() => setHover(index)}
              onFocus={() => setHover(index)}
            >
              <i style={{ height: `${(day.runs / max) * 100}%` }} />
            </button>
          ))}
        </div>
        <div className="column-axis">
          <span>{shortDay(summary.daily[0].date)}</span>
          <span>Today</span>
        </div>
        <details>
          <summary>Show as table</summary>
          <table>
            <thead>
              <tr>
                <th>Day</th>
                <th>Runs</th>
              </tr>
            </thead>
            <tbody>
              {summary.daily
                .filter((day) => day.runs > 0)
                .reverse()
                .map((day) => (
                  <tr key={day.date.getTime()}>
                    <td>{shortDay(day.date)}</td>
                    <td>{day.runs}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </details>
      </section>

      <div className="stat-pair">
        <section className="card-panel" aria-label="Most used macros">
          <h2 className="panel-title">Most used macros</h2>
          <Bars rows={summary.macros} unit="runs" empty="Run a macro to see it here." />
        </section>
        {/* Comparing computers only says something once there are two. */}
        {summary.devices.length > 1 && (
          <section className="card-panel" aria-label="Runs by computer">
            <h2 className="panel-title">Runs by computer</h2>
            <Bars rows={summary.devices} unit="runs" empty="No runs yet in this period." />
          </section>
        )}
        {madeRows.filter((row) => row.label !== "Not recorded").length > 1 && (
          <section className="card-panel" aria-label="Macros by computer they were made on">
            <h2 className="panel-title">Macros made on</h2>
            <Bars rows={madeRows} unit="macros" empty="No macros yet." />
          </section>
        )}
      </div>

      <p className="chart-empty">
        {synced
          ? "Your other computers count once they join this one under Settings → Sync → My devices. Macro text is never recorded."
          : "Connect a sync folder to include your other computers. Macro text is never recorded."}
      </p>
    </>
  );
}
