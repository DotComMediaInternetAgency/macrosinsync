import { FormEvent, ReactNode, useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Check,
  Copy,
  KeyRound,
  Lock,
  LockOpen,
  LogIn,
  LogOut,
  Type,
  Users,
  X,
  Zap,
} from "lucide-react";
import { Bars, Range } from "./DashboardView";
import { Modal } from "./Modal";

export interface SharingStatus {
  encrypted: boolean;
  key_missing: boolean;
  locked: number;
  team: { name: string; share_names: boolean; folder: string; problem: string | null } | null;
}

interface TeamDay {
  runs: number;
  failures: number;
  chars: number;
  macros: Record<string, number>;
}

interface TeamReport {
  entries: { own: boolean; name: string; updated_at_ms: number; days: Record<string, TeamDay> }[];
  locked: number;
}

const DAY_MS = 86_400_000;
const NO_SHARING: SharingStatus = { encrypted: false, key_missing: false, locked: 0, team: null };

/** Reloads when this computer's counts change, and now and then for other computers'. */
function useLive<T>(command: string, empty: T): [T, () => void] {
  const [value, setValue] = useState<T>(empty);
  const load = useCallback(() => {
    if (isTauri()) void invoke<T>(command).then(setValue).catch(console.error);
  }, [command]);
  useEffect(() => {
    load();
    if (!isTauri()) return;
    const timer = window.setInterval(load, 15_000);
    const stop = listen("stats-updated", load);
    return () => {
      window.clearInterval(timer);
      void stop.then((unlisten) => unlisten());
    };
  }, [load]);
  return [value, load];
}

export function useSharing() {
  return useLive<SharingStatus>("get_sharing", NO_SHARING);
}

/** A pop-up form that stays open, with the reason, when the command fails. */
function ActionModal({
  title,
  submit,
  icon,
  disabled,
  danger,
  onSubmit,
  onClose,
  children,
}: {
  title: string;
  submit: string;
  icon: ReactNode;
  disabled?: boolean;
  danger?: boolean;
  onSubmit: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
}) {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onSubmit();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal title={title} onClose={onClose}>
      <form className="dialog-form" onSubmit={(event) => void run(event)}>
        {children}
        {error && (
          <p className="dialog-error" role="alert">
            {error}
          </p>
        )}
        <div className="alert-actions" style={{ justifyContent: "flex-end" }}>
          <button type="button" className="secondary" onClick={onClose}>
            <X size={14} aria-hidden="true" />
            Cancel
          </button>
          <button type="submit" className={danger ? "danger-btn" : "primary"} disabled={disabled || busy}>
            {icon}
            {submit}
          </button>
        </div>
      </form>
    </Modal>
  );
}

function CodeModal({ title, detail, code, onClose }: { title: string; detail: string; code: string; onClose: () => void }) {
  const [copied, setCopied] = useState(false);
  return (
    <Modal title={title} onClose={onClose}>
      <p className="dialog-text">{detail}</p>
      <label className="field">
        <span>Code</span>
        <input readOnly value={code} onFocus={(event) => event.target.select()} />
      </label>
      <div className="alert-actions" style={{ justifyContent: "flex-end" }}>
        <button
          type="button"
          className="secondary"
          onClick={() => void navigator.clipboard.writeText(code).then(() => setCopied(true))}
        >
          <Copy size={14} aria-hidden="true" />
          {copied ? "Copied" : "Copy"}
        </button>
        <button type="button" className="primary" onClick={onClose}>
          <Check size={14} aria-hidden="true" />
          Done
        </button>
      </div>
    </Modal>
  );
}

const STATS_DETAIL =
  "Enter this key on each of your other computers, under Settings → Sync. Keep it private; it is not a team invite.";
const TEAM_DETAIL =
  "Send this to the people you want in your team, and share the team folder with them. Anyone with both can see the team's statistics.";

/** Encryption of your own statistics in the sync folder. */
export function EncryptionCard({ synced }: { synced: boolean }) {
  const [status, reload] = useSharing();
  const [dialog, setDialog] = useState<"enter" | "off" | null>(null);
  const [code, setCode] = useState("");
  const [shown, setShown] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const needsKey = status.key_missing || status.locked > 0;

  const reveal = (command: "enable_stats_encryption" | "show_stats_key") => {
    setError(null);
    invoke<string>(command)
      .then(setShown)
      .catch((reason) => setError(String(reason)))
      .finally(reload);
  };
  const close = () => {
    setDialog(null);
    setCode("");
  };

  return (
    <section className="card-panel" aria-label="Statistics encryption">
      <h2 style={{ margin: "4px 0 8px", fontSize: 18 }}>Statistics encryption</h2>
      <p className="dialog-text">
        Encrypts the usage statistics your computers share, including macro and computer names. Your libraries are not
        encrypted.{synced ? "" : " It takes effect in the sync folder once one is connected."}
      </p>
      <p className="dialog-text">
        <span className={`pill ${status.encrypted && !status.key_missing ? "mint" : ""}`}>
          {status.encrypted ? (status.key_missing ? "Key needed" : "On") : "Off"}
        </span>
      </p>
      {needsKey && (
        <p className="dialog-error" role="status">
          {status.key_missing
            ? "The key is not in this computer's keychain, so nothing is shared until you enter it."
            : `${status.locked} computer${status.locked === 1 ? " is" : "s are"} encrypted with a key this one does not have.`}
        </p>
      )}
      {error && (
        <p className="dialog-error" role="alert">
          {error}
        </p>
      )}
      <div className="alert-actions">
        {!status.encrypted && (
          <button type="button" className="primary" onClick={() => reveal("enable_stats_encryption")}>
            <Lock size={14} aria-hidden="true" />
            Turn on
          </button>
        )}
        {(!status.encrypted || needsKey) && (
          <button type="button" className="secondary" onClick={() => setDialog("enter")}>
            <KeyRound size={14} aria-hidden="true" />
            Enter key
          </button>
        )}
        {status.encrypted && !status.key_missing && (
          <button type="button" className="secondary" onClick={() => reveal("show_stats_key")}>
            <KeyRound size={14} aria-hidden="true" />
            Show key
          </button>
        )}
        {status.encrypted && (
          <button type="button" className="secondary" onClick={() => setDialog("off")}>
            <LockOpen size={14} aria-hidden="true" />
            Turn off
          </button>
        )}
      </div>

      {shown && (
        <CodeModal title="Your statistics key" detail={STATS_DETAIL} code={shown} onClose={() => setShown(null)} />
      )}
      {dialog === "enter" && (
        <ActionModal
          title="Enter your statistics key"
          submit="Use key"
          icon={<KeyRound size={14} aria-hidden="true" />}
          disabled={!code.trim()}
          onClose={close}
          onSubmit={async () => {
            await invoke("enter_stats_key", { code });
            reload();
            close();
          }}
        >
          <label className="field">
            <span>Key from your other computer</span>
            <input autoFocus value={code} onChange={(event) => setCode(event.target.value)} placeholder="mis-stats-…" />
          </label>
        </ActionModal>
      )}
      {dialog === "off" && (
        <ActionModal
          title="Turn off encryption?"
          submit="Turn off"
          icon={<LockOpen size={14} aria-hidden="true" />}
          onClose={close}
          onSubmit={async () => {
            await invoke("disable_stats_encryption");
            reload();
            close();
          }}
        >
          <p className="dialog-text">
            This computer's statistics are written to the sync folder unencrypted again. Your history is kept.
          </p>
        </ActionModal>
      )}
    </section>
  );
}

export type TeamDialog = "create" | "join" | "invite" | "share" | "leave";

interface CommunityProps {
  status: SharingStatus;
  reloadStatus: () => void;
  synced: boolean;
  days: Range;
  dialog: TeamDialog | null;
  onDialog: (dialog: TeamDialog | null) => void;
}

function shortDay(day: number) {
  return new Date(day * DAY_MS).toLocaleDateString([], { month: "short", day: "numeric", timeZone: "UTC" });
}

/** Totals per person over the last `days`; computers using one name count together. */
function summarizeTeam(report: TeamReport, days: number) {
  const today = Math.floor(Date.now() / DAY_MS);
  const daily = Array.from({ length: days }, (_, index) => ({ day: today - (days - 1 - index), runs: 0 }));
  const members = new Map<string, { label: string; value: number; chars: number }>();
  const macros = new Map<string, number>();
  for (const entry of report.entries) {
    const key = entry.name.trim().toLowerCase();
    const member = members.get(key) ?? { label: entry.name, value: 0, chars: 0 };
    if (entry.own && !member.label.endsWith("(you)")) member.label = `${member.label} (you)`;
    members.set(key, member);
    for (const slot of daily) {
      const counts = entry.days[String(slot.day)];
      if (!counts) continue;
      slot.runs += counts.runs;
      member.value += counts.runs;
      member.chars += counts.chars;
      for (const [name, runs] of Object.entries(counts.macros)) macros.set(name, (macros.get(name) ?? 0) + runs);
    }
  }
  const rows = [...members.values()].sort((a, b) => b.value - a.value);
  return {
    daily,
    members: rows,
    runs: rows.reduce((sum, row) => sum + row.value, 0),
    chars: rows.reduce((sum, row) => sum + row.chars, 0),
    macros: [...macros]
      .map(([label, value]) => ({ label, value }))
      .filter((row) => row.value > 0)
      .sort((a, b) => b.value - a.value)
      .slice(0, 8),
  };
}

export function CommunityView({ status, reloadStatus, synced, days, dialog, onDialog }: CommunityProps) {
  const [report, reloadReport] = useLive<TeamReport>("get_team", { entries: [], locked: 0 });
  const [name, setName] = useState("");
  const [shareNames, setShareNames] = useState(false);
  const [code, setCode] = useState("");
  const [invite, setInvite] = useState<string | null>(null);
  const team = status.team;

  useEffect(() => {
    if (dialog === "share" && team) {
      setName(team.name);
      setShareNames(team.share_names);
    }
    if (dialog === "invite") {
      void invoke<string>("show_team_code")
        .then(setInvite)
        .catch((reason) => {
          console.error(reason);
          onDialog(null);
        });
    }
  }, [dialog]);

  const done = () => {
    reloadStatus();
    reloadReport();
    setCode("");
    onDialog(null);
  };

  const summary = summarizeTeam(report, days);
  const max = Math.max(1, ...summary.daily.map((slot) => slot.runs));
  const myDetails = (
    <>
      <label className="field">
        <span>Your name in the team</span>
        <input autoFocus value={name} maxLength={40} onChange={(event) => setName(event.target.value)} />
      </label>
      <label className="check-row">
        <input type="checkbox" checked={shareNames} onChange={(event) => setShareNames(event.target.checked)} />
        <span>Share macro names (they may reveal clients or projects)</span>
      </label>
      <p className="dialog-text">
        Your team sees this name and runs, failures and characters typed per day. Macro text is never shared.
      </p>
    </>
  );

  return (
    <div className="stats">
      {team?.problem && (
        <div className="alert-banner warning" role="status">
          <div className="alert-banner-body">
            <AlertTriangle size={18} color="var(--warning)" />
            <p>{team.problem}</p>
          </div>
        </div>
      )}

      {!team ? (
        <div className="empty-card">
          <h3>See your team's statistics</h3>
          <p>
            Statistics are encrypted and kept in a <code>team</code> folder you can share on its own. Do not share your
            whole sync folder: anyone who has it can read and change your macros.
            {synced ? "" : " To create a team, connect a sync folder first."}
          </p>
          <div className="alert-actions">
            <button type="button" className="primary" disabled={!synced} onClick={() => onDialog("create")}>
              <Users size={15} /> Create team
            </button>
            <button type="button" className="secondary" onClick={() => onDialog("join")}>
              <LogIn size={15} /> Join team
            </button>
          </div>
        </div>
      ) : (
        <>
          <div className="stat-tiles">
            {(
              [
                ["Team runs", summary.runs.toLocaleString(), Zap],
                ["Characters typed", summary.chars.toLocaleString(), Type],
                ["Members", summary.members.length.toLocaleString(), Users],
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

          <section className="card-panel" aria-label="Team runs per day">
            <h2 className="panel-title">Runs per day</h2>
            <div className="columns">
              {summary.daily.map((slot) => (
                <button
                  type="button"
                  key={slot.day}
                  className="column"
                  title={`${shortDay(slot.day)}: ${slot.runs} runs`}
                  aria-label={`${shortDay(slot.day)}: ${slot.runs} runs`}
                >
                  <i style={{ height: `${(slot.runs / max) * 100}%` }} />
                </button>
              ))}
            </div>
            <div className="column-axis">
              <span>{shortDay(summary.daily[0].day)}</span>
              <span>Today</span>
            </div>
          </section>

          <div className="stat-pair">
            <section className="card-panel" aria-label="Runs by member">
              <h2 className="panel-title">Members</h2>
              <Bars rows={summary.members} unit="runs" empty="No one has shared statistics yet." />
            </section>
            {summary.macros.length > 0 && (
              <section className="card-panel" aria-label="Team's most used macros">
                <h2 className="panel-title">Most used macros</h2>
                <Bars rows={summary.macros} unit="runs" empty="" />
              </section>
            )}
          </div>
          {report.locked > 0 && (
            <p className="chart-empty">
              {report.locked} file{report.locked === 1 ? "" : "s"} in the team folder could not be read.
            </p>
          )}
        </>
      )}

      {dialog === "create" && (
        <ActionModal
          title="Create a team"
          submit="Create team"
          icon={<Users size={14} aria-hidden="true" />}
          disabled={!name.trim()}
          onClose={() => onDialog(null)}
          onSubmit={async () => {
            const created = await invoke<string>("create_team", { name, shareNames });
            done();
            setInvite(created);
          }}
        >
          {myDetails}
        </ActionModal>
      )}
      {dialog === "join" && (
        <ActionModal
          title="Join a team"
          submit="Join team"
          icon={<LogIn size={14} aria-hidden="true" />}
          disabled={!name.trim() || !code.trim()}
          onClose={() => onDialog(null)}
          onSubmit={async () => {
            // False when the folder picker was cancelled.
            if (await invoke<boolean>("join_team", { code, name, shareNames })) done();
          }}
        >
          <label className="field">
            <span>Invite code</span>
            <input value={code} onChange={(event) => setCode(event.target.value)} placeholder="mis-team-…" />
          </label>
          {myDetails}
        </ActionModal>
      )}
      {dialog === "share" && (
        <ActionModal
          title="What you share"
          submit="Save"
          icon={<Check size={14} aria-hidden="true" />}
          disabled={!name.trim()}
          onClose={() => onDialog(null)}
          onSubmit={async () => {
            await invoke("update_team", { name, shareNames });
            done();
          }}
        >
          {myDetails}
        </ActionModal>
      )}
      {dialog === "leave" && (
        <ActionModal
          title="Leave the team?"
          submit="Leave team"
          danger
          icon={<LogOut size={14} aria-hidden="true" />}
          onClose={() => onDialog(null)}
          onSubmit={async () => {
            await invoke("leave_team");
            done();
          }}
        >
          <p className="dialog-text">
            Your statistics file is removed from the team folder and you stop seeing the team. Your own statistics are
            kept.
          </p>
        </ActionModal>
      )}
      {invite && (
        <CodeModal
          title="Team invite code"
          detail={TEAM_DETAIL}
          code={invite}
          onClose={() => {
            setInvite(null);
            if (dialog === "invite") onDialog(null);
          }}
        />
      )}
    </div>
  );
}
