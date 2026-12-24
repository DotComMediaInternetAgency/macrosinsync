import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AppWindow, BarChart3, Keyboard, Monitor, MonitorSmartphone, Power, Settings2 } from "lucide-react";
import { MacroDef, Snapshot, StatsReport } from "../types";
import { applyTheme } from "../themes";
import { summarize } from "./DashboardView";

function Meter({ title, value, share, note }: { title: string; value: string; share: number; note: string }) {
  return (
    <div className="meter">
      <div className="meter-head">
        <b>{title}</b>
        <b>{value}</b>
      </div>
      <span className="meter-track">
        <i style={{ width: `${Math.round(Math.min(1, Math.max(0, share)) * 100)}%` }} />
      </span>
      <small>{note}</small>
    </div>
  );
}

export function TrayPanel() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [report, setReport] = useState<StatsReport>({ device_id: "", devices: [] });
  const [everywhere, setEverywhere] = useState(true);
  const [query, setQuery] = useState("");

  const load = useCallback(() => {
    if (!isTauri()) return;
    void invoke<Snapshot>("get_snapshot").then((next) => {
      setSnapshot(next);
      applyTheme(next.theme);
    });
    void invoke<StatsReport>("get_stats").then(setReport);
  }, []);

  useEffect(() => {
    load();
    if (!isTauri()) return;
    const opened = () => {
      setQuery("");
      load();
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") void invoke("hide_panel");
    };
    window.addEventListener("focus", opened);
    window.addEventListener("keydown", escape);
    const listeners = [listen("stats-updated", load), listen("macros-updated", load)];
    return () => {
      window.removeEventListener("focus", opened);
      window.removeEventListener("keydown", escape);
      listeners.forEach((listener) => void listener.then((stop) => stop()));
    };
  }, [load]);

  const macros: MacroDef[] = useMemo(
    () => (snapshot?.libraries ?? []).filter((l) => !l.id.endsWith("-incoming")).flatMap((l) => l.macros),
    [snapshot],
  );

  const scoped: StatsReport = everywhere
    ? report
    : { ...report, devices: report.devices.filter((d) => d.device_id === report.device_id) };
  const week = summarize(scoped, 7);
  const month = summarize(scoped, 30);
  const allTime = scoped.devices
    .flatMap((device) => Object.values(device.totals ?? {}))
    .reduce((sum, count) => sum + count.runs, 0);

  const paused = snapshot?.shortcuts_paused ?? false;
  const withShortcut = macros.filter((m) => m.hotkey).length;
  const ready = paused ? 0 : Math.max(0, withShortcut - (snapshot?.unbound_shortcuts ?? 0));
  const allowed = snapshot?.permissions.accessibility ?? true;

  const matches = query.trim()
    ? macros.filter((m) =>
        [m.name, m.hotkey, ...m.tags].join(" ").toLowerCase().includes(query.trim().toLowerCase()),
      )
    : macros;

  const run = (id: string) => void invoke("panel_run", { macroId: id });
  const go = (tab: string) => void invoke("panel_navigate", { tab });

  return (
    <main className="tray-panel">
      <header>
        <div>
          <h1>Text Macros</h1>
          <small>{paused ? "Shortcuts paused" : "Global shortcuts active"}</small>
        </div>
        <div>
          <span>
            {ready} of {macros.length} ready
          </span>
          <small className={allowed ? "" : "warn"}>{allowed ? "Typing allowed" : "Needs Accessibility"}</small>
        </div>
      </header>

      <Meter
        title="Shortcuts ready"
        value={`${macros.length ? Math.round((ready / macros.length) * 100) : 0}%`}
        share={macros.length ? ready / macros.length : 0}
        note={`${ready} of ${macros.length} macros have a working shortcut`}
      />

      <div className="segmented" role="group" aria-label="Which computers">
        <button type="button" aria-pressed={everywhere} onClick={() => setEverywhere(true)}>
          <MonitorSmartphone size={14} aria-hidden="true" />
          All computers
        </button>
        <button type="button" aria-pressed={!everywhere} onClick={() => setEverywhere(false)}>
          <Monitor size={14} aria-hidden="true" />
          This computer
        </button>
      </div>

      <Meter
        title="7-day sends"
        value={week.runs.toLocaleString()}
        share={month.runs ? week.runs / month.runs : 0}
        note={`30d: ${month.runs.toLocaleString()} · All time: ${allTime.toLocaleString()}${
          week.macros[0] ? ` · Top: ${week.macros[0].label}` : ""
        }`}
      />

      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (query.trim() && matches[0]) run(matches[0].id);
        }}
      >
        <input
          type="search"
          aria-label="Search macros"
          placeholder="Search macros, Enter to run"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </form>
      <ul className="panel-macros">
        {matches.map((m) => (
          <li key={m.id}>
            <button type="button" onClick={() => run(m.id)} title={`Run ${m.name}`}>
              <span>{m.name}</span>
              {m.hotkey && <kbd>{m.hotkey}</kbd>}
            </button>
          </li>
        ))}
        {matches.length === 0 && <li className="chart-empty">No macro matches.</li>}
      </ul>

      <nav>
        <button type="button" onClick={() => go("Dashboard")}>
          <BarChart3 size={15} /> View usage details
        </button>
        <button type="button" onClick={() => go("My Macros")}>
          <Keyboard size={15} /> Manage macros
        </button>
        <button type="button" onClick={() => go("")}>
          <AppWindow size={15} /> Open MacrosInSync
        </button>
        <button type="button" onClick={() => go("Settings")}>
          <Settings2 size={15} /> Settings…
        </button>
        <button type="button" onClick={() => void invoke("quit_app")}>
          <Power size={15} /> Quit MacrosInSync
        </button>
      </nav>
    </main>
  );
}
