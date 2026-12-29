import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  ArrowLeft,
  Award,
  BarChart3,
  Check,
  Clock,
  KeyRound,
  LogIn,
  LogOut,
  Pencil,
  Settings2,
  Trash2,
  Type,
  UserMinus,
  UserPlus,
  Users,
  Zap,
} from "lucide-react";
import { Bars, Range, timeSaved } from "./DashboardView";
import { ActionModal, CodeModal, SharingStatus, TEAM_DETAIL, useLive } from "./Sharing";
import { Notice } from "./Notice";
import { TeamAchievements } from "./Achievements";

export type TeamDialog = "create" | "join" | "invite" | "share" | "rename" | "rekey" | "newcode" | "close" | "leave";
type Page = "overview" | "members" | "achievements" | "manage";

interface TeamDay {
  runs: number;
  failures: number;
  chars: number;
  macros: Record<string, number>;
}

interface TeamEntry {
  id: string;
  own: boolean;
  name: string;
  updated_at_ms: number;
  days: Record<string, TeamDay>;
}

interface TeamReport {
  entries: TeamEntry[];
  locked: number;
}

const DAY_MS = 86_400_000;
const PAGES = [
  ["overview", "Overview", BarChart3],
  ["members", "Members", Users],
  ["achievements", "Achievements", Award],
  ["manage", "Manage", Settings2],
] as const;

function shortDay(day: number) {
  return new Date(day * DAY_MS).toLocaleDateString([], { month: "short", day: "numeric", timeZone: "UTC" });
}

/** The computers that use one name count as one person. */
function people(entries: TeamEntry[]) {
  const byName = new Map<string, TeamEntry[]>();
  for (const entry of entries) {
    const key = entry.name.trim().toLowerCase();
    byName.set(key, [...(byName.get(key) ?? []), entry]);
  }
  return [...byName].map(([key, computers]) => ({
    key,
    name: computers[0].name,
    you: computers.some((c) => c.own),
    computers,
    updated: Math.max(...computers.map((c) => c.updated_at_ms)),
  }));
}

/** Counts over the last `days`, for one person or the whole team. */
function totals(entries: TeamEntry[], days: number) {
  const now = new Date();
  const today = Math.floor((now.getTime() - now.getTimezoneOffset() * 60_000) / DAY_MS);
  const daily = Array.from({ length: days }, (_, index) => ({ day: today - (days - 1 - index), runs: 0 }));
  const macros = new Map<string, number>();
  let runs = 0;
  let chars = 0;
  let failures = 0;
  for (const entry of entries) {
    for (const slot of daily) {
      const counts = entry.days[String(slot.day)];
      if (!counts) continue;
      slot.runs += counts.runs;
      runs += counts.runs;
      chars += counts.chars;
      failures += counts.failures;
      for (const [name, count] of Object.entries(counts.macros)) macros.set(name, (macros.get(name) ?? 0) + count);
    }
  }
  const top = [...macros]
    .map(([label, value]) => ({ label, value }))
    .filter((row) => row.value > 0)
    .sort((a, b) => b.value - a.value)
    .slice(0, 8);
  return { daily, runs, chars, failures, macros: top };
}

function Tiles({ rows }: { rows: (readonly [string, number | string, typeof Zap])[] }) {
  return (
    <div className="stat-tiles">
      {rows.map(([label, value, Icon]) => (
        <div className="card-panel stat-tile" key={label}>
          <span className="stat-icon" aria-hidden="true">
            <Icon size={18} />
          </span>
          <div>
            <span>{label}</span>
            <strong>{value.toLocaleString()}</strong>
          </div>
        </div>
      ))}
    </div>
  );
}

function DailyRuns({ daily }: { daily: { day: number; runs: number }[] }) {
  const max = Math.max(1, ...daily.map((slot) => slot.runs));
  return (
    <section className="card-panel" aria-label="Runs per day">
      <h2 className="panel-title">Runs per day</h2>
      <div className="columns">
        {daily.map((slot) => (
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
        <span>{shortDay(daily[0].day)}</span>
        <span>Today</span>
      </div>
    </section>
  );
}

const label = (m: { name: string; you: boolean }) => (m.you ? `${m.name} (you)` : m.name);

function ranked(entries: TeamEntry[], days: number) {
  return people(entries)
    .map((person) => ({ ...person, ...totals(person.computers, days) }))
    .sort((a, b) => b.runs - a.runs);
}

/** The whole team's figures, on Community and on the Dashboard's Team tab. */
function TeamOverview({ entries, days }: { entries: TeamEntry[]; days: Range }) {
  const members = ranked(entries, days);
  const all = totals(entries, days);
  return (
    <>
      <Tiles
        rows={[
          ["Team runs", all.runs, Zap],
          ["Characters typed", all.chars, Type],
          ["Time saved (estimate)", timeSaved(all.chars), Clock],
          ["Failed runs", all.failures, AlertTriangle],
        ]}
      />
      <DailyRuns daily={all.daily} />
      <div className="stat-pair">
        <section className="card-panel" aria-label="Runs by member">
          <h2 className="panel-title">Runs by member · {members.length}</h2>
          <Bars
            rows={members.map((m) => ({ label: label(m), value: m.runs }))}
            unit="runs"
            empty="No one has shared statistics yet."
          />
        </section>
        {all.macros.length > 0 && (
          <section className="card-panel" aria-label="Team's most used macros">
            <h2 className="panel-title">Most used macros</h2>
            <Bars rows={all.macros} unit="runs" empty="" />
          </section>
        )}
      </div>
    </>
  );
}

export function TeamTotals({ days }: { days: Range }) {
  const [report] = useLive<TeamReport>("get_team", { entries: [], locked: 0 });
  return <TeamOverview entries={report.entries} days={days} />;
}

interface CommunityProps {
  status: SharingStatus;
  reloadStatus: () => void;
  synced: boolean;
  days: Range;
  dialog: TeamDialog | null;
  onDialog: (dialog: TeamDialog | null) => void;
}

export function CommunityView({ status, reloadStatus, synced, days, dialog, onDialog }: CommunityProps) {
  const [report, reloadReport] = useLive<TeamReport>("get_team", { entries: [], locked: 0 });
  const [page, setPage] = useState<Page>("overview");
  const [selected, setSelected] = useState<string | null>(null);
  const [removing, setRemoving] = useState<{ name: string; ids: string[] } | null>(null);
  const [name, setName] = useState("");
  const [teamName, setTeamName] = useState("");
  const [shareNames, setShareNames] = useState(false);
  const [code, setCode] = useState("");
  const [shown, setShown] = useState<string | null>(null);
  const team = status.team;

  useEffect(() => {
    if (dialog === "create" || dialog === "join") {
      setName(status.default_name);
      setTeamName("");
      setShareNames(false);
      setCode("");
    }
    if (!team) return;
    if (dialog === "share") {
      setName(team.name);
      setShareNames(team.share_names);
    }
    if (dialog === "rename") setTeamName(team.team_name);
    if (dialog === "invite") {
      void invoke<string>("show_team_code")
        .then(setShown)
        .catch((reason) => {
          console.error(reason);
          onDialog(null);
        });
    }
  }, [dialog]);

  const close = () => {
    setCode("");
    setRemoving(null);
    onDialog(null);
  };
  const done = () => {
    reloadStatus();
    reloadReport();
    close();
  };

  const members = ranked(report.entries, days);
  const person = members.find((m) => m.key === selected);
  const canRemove = (m: { you: boolean }) => Boolean(team?.creator) && !m.you;

  const newDetails = Boolean(teamName || code || shareNames) || name !== status.default_name;
  const myChanges = Boolean(team) && (name !== team?.name || shareNames !== team?.share_names);

  const myDetails = (
    <>
      <label className="field">
        <span>Your name in the team</span>
        <input value={name} maxLength={40} onChange={(event) => setName(event.target.value)} />
      </label>
      <label className="check-row">
        <input type="checkbox" checked={shareNames} onChange={(event) => setShareNames(event.target.checked)} />
        <span>Share macro names (they may reveal clients or projects)</span>
      </label>
      <p className="dialog-text">
        Your team sees this name, the day you joined, and runs, failures and characters typed per day. Macro text is
        never shared.
      </p>
    </>
  );
  const codeField = (
    <label className="field">
      <span>Invite code</span>
      <input autoFocus value={code} onChange={(event) => setCode(event.target.value)} placeholder="mis-team-…" />
    </label>
  );

  return (
    <div className="stats">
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
          <div className="segmented" role="group" aria-label="Community pages">
            {PAGES.map(([id, title, Icon]) => (
              <button
                key={id}
                type="button"
                aria-pressed={page === id}
                onClick={() => {
                  setPage(id);
                  setSelected(null);
                }}
              >
                <Icon size={14} aria-hidden="true" />
                {title}
              </button>
            ))}
          </div>

          {team.problem && (
            <Notice
              tone="warning"
              actions={
                team.state === "new_code" ? (
                  <button type="button" className="primary" onClick={() => onDialog("rekey")}>
                    <KeyRound size={14} aria-hidden="true" /> Enter new code
                  </button>
                ) : team.state === "closed" ? (
                  <button type="button" className="primary" onClick={() => onDialog("leave")}>
                    <LogOut size={14} aria-hidden="true" /> Leave team
                  </button>
                ) : undefined
              }
            >
              {team.problem}
            </Notice>
          )}

          {page === "overview" && <TeamOverview entries={report.entries} days={days} />}

          {page === "members" && !person && (
            <section className="card-panel" aria-label="Team members">
              <h2 className="panel-title">Members</h2>
              {members.length === 0 && <p className="chart-empty">No one has shared statistics yet.</p>}
              <ul className="member-list">
                {members.map((m) => (
                  <li key={m.key}>
                    <button type="button" className="member-row" onClick={() => setSelected(m.key)}>
                      <span>
                        <b>{label(m)}</b>
                        <small>
                          {m.computers.length} computer{m.computers.length === 1 ? "" : "s"}
                          {m.updated ? ` · last run ${new Date(m.updated).toLocaleDateString()}` : " · no runs yet"}
                        </small>
                      </span>
                      <span>
                        <b>{m.runs.toLocaleString()} runs</b>
                        <small>{m.chars.toLocaleString()} characters</small>
                      </span>
                    </button>
                    {m.you && (
                      <button
                        type="button"
                        className="icon-button"
                        title="Change your name"
                        aria-label="Change your name"
                        onClick={() => onDialog("share")}
                      >
                        <Pencil size={15} />
                      </button>
                    )}
                    {canRemove(m) && (
                      <button
                        type="button"
                        className="icon-button danger"
                        title={`Remove ${m.name}`}
                        aria-label={`Remove ${m.name}`}
                        onClick={() => setRemoving({ name: m.name, ids: m.computers.map((c) => c.id) })}
                      >
                        <UserMinus size={15} />
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            </section>
          )}

          {page === "members" && person && (
            <>
              <div className="member-head">
                <button type="button" className="secondary" onClick={() => setSelected(null)}>
                  <ArrowLeft size={14} aria-hidden="true" /> All members
                </button>
                <h2>{label(person)}</h2>
                {canRemove(person) && (
                  <button
                    type="button"
                    className="secondary"
                    onClick={() => setRemoving({ name: person.name, ids: person.computers.map((c) => c.id) })}
                  >
                    <UserMinus size={14} aria-hidden="true" /> Remove
                  </button>
                )}
              </div>
              <Tiles
                rows={[
                  ["Macro runs", person.runs, Zap],
                  ["Characters typed", person.chars, Type],
                  ["Failed runs", person.failures, AlertTriangle],
                ]}
              />
              <DailyRuns daily={person.daily} />
              <section className="card-panel" aria-label="Most used macros">
                <h2 className="panel-title">Most used macros</h2>
                <Bars rows={person.macros} unit="runs" empty="No macro names shared for this period." />
              </section>
            </>
          )}

          {page === "achievements" && <TeamAchievements />}

          {page === "manage" && (
            <>
              <section className="card-panel" aria-label="Team">
                <h2 className="panel-title">{team.team_name}</h2>
                <p className="dialog-text">
                  {team.creator
                    ? "You created this team. A new invite code shuts out everyone who does not receive it."
                    : "The computer that created the team manages its name and members."}
                </p>
                <div className="alert-actions">
                  {team.creator ? (
                    <>
                      <button type="button" className="secondary" onClick={() => onDialog("rename")}>
                        <Pencil size={14} aria-hidden="true" /> Rename
                      </button>
                      <button type="button" className="secondary" onClick={() => onDialog("newcode")}>
                        <KeyRound size={14} aria-hidden="true" /> New invite code
                      </button>
                      <button type="button" className="secondary" onClick={() => onDialog("close")}>
                        <Trash2 size={14} aria-hidden="true" /> Delete team
                      </button>
                    </>
                  ) : (
                    <>
                      <button type="button" className="secondary" onClick={() => onDialog("rekey")}>
                        <KeyRound size={14} aria-hidden="true" /> Enter new code
                      </button>
                      <button type="button" className="secondary" onClick={() => onDialog("leave")}>
                        <LogOut size={14} aria-hidden="true" /> Leave team
                      </button>
                    </>
                  )}
                </div>
              </section>
              <section className="card-panel" aria-label="What you share">
                <h2 className="panel-title">What you share</h2>
                <p className="dialog-text">
                  As “{team.name}”: daily counts, {team.share_names ? "with macro names" : "without macro names"}.
                </p>
                <div className="alert-actions">
                  <button type="button" className="secondary" onClick={() => onDialog("share")}>
                    <Pencil size={14} aria-hidden="true" /> Change name or sharing
                  </button>
                </div>
              </section>
              <section className="card-panel" aria-label="Team folder">
                <h2 className="panel-title">Team folder</h2>
                <p className="dialog-text">{team.folder.replace(/^\/Users\/[^/]+/, "~")}</p>
                <p className="dialog-text">Share only this folder with your team, using your cloud app.</p>
              </section>
            </>
          )}

          {report.locked > 0 && team.state === "ok" && (
            <Notice tone="warning">
              {report.locked} file{report.locked === 1 ? "" : "s"} can't be read yet, usually a member who has not
              entered the new code.
            </Notice>
          )}
        </>
      )}

      {dialog === "create" && (
        <ActionModal
          title="Create a team"
          submit="Create team"
          icon={<Users size={14} aria-hidden="true" />}
          disabled={!teamName.trim() || !name.trim()}
          dirty={newDetails}
          onClose={close}
          onSubmit={async () => {
            const created = await invoke<string>("create_team", { teamName, name, shareNames });
            done();
            setShown(created);
          }}
        >
          <label className="field">
            <span>Team name</span>
            <input autoFocus value={teamName} maxLength={40} onChange={(event) => setTeamName(event.target.value)} />
          </label>
          {myDetails}
        </ActionModal>
      )}
      {dialog === "join" && (
        <ActionModal
          title="Join a team"
          submit="Join team"
          icon={<LogIn size={14} aria-hidden="true" />}
          disabled={!name.trim() || !code.trim()}
          dirty={newDetails}
          onClose={close}
          onSubmit={async () => {
            // False when the folder picker was cancelled.
            if (await invoke<boolean>("join_team", { code, name, shareNames })) done();
          }}
        >
          {codeField}
          {myDetails}
        </ActionModal>
      )}
      {dialog === "share" && (
        <ActionModal
          title="What you share"
          submit="Save"
          icon={<Check size={14} aria-hidden="true" />}
          disabled={!name.trim()}
          dirty={myChanges}
          onClose={close}
          onSubmit={async () => {
            await invoke("update_team", { name, shareNames });
            done();
          }}
        >
          {myDetails}
        </ActionModal>
      )}
      {dialog === "rename" && (
        <ActionModal
          title="Rename the team"
          submit="Save"
          icon={<Check size={14} aria-hidden="true" />}
          disabled={!teamName.trim()}
          dirty={teamName !== team?.team_name}
          onClose={close}
          onSubmit={async () => {
            await invoke("rename_team", { teamName });
            done();
          }}
        >
          <label className="field">
            <span>Team name</span>
            <input autoFocus value={teamName} maxLength={40} onChange={(event) => setTeamName(event.target.value)} />
          </label>
        </ActionModal>
      )}
      {dialog === "rekey" && (
        <ActionModal
          title="Enter the new invite code"
          submit="Use code"
          icon={<KeyRound size={14} aria-hidden="true" />}
          disabled={!code.trim()}
          dirty={Boolean(code.trim())}
          onClose={close}
          onSubmit={async () => {
            await invoke("enter_team_code", { code });
            done();
          }}
        >
          {codeField}
        </ActionModal>
      )}
      {(dialog === "newcode" || removing) && (
        <ActionModal
          title={removing ? `Remove ${removing.name}?` : "Make a new invite code?"}
          submit={removing ? "Remove" : "New code"}
          danger={Boolean(removing)}
          icon={<UserPlus size={14} aria-hidden="true" />}
          onClose={close}
          onSubmit={async () => {
            const next = await invoke<string>("new_team_code", { remove: removing?.ids ?? [] });
            done();
            setSelected(null);
            setShown(next);
          }}
        >
          <p className="dialog-text">
            {removing
              ? "Their statistics are removed from the team, and a new invite code is made so they cannot read or add more. "
              : "The old code stops working. "}
            Send the new code to everyone who stays; they disappear from the figures until they enter it.
            {removing ? " Also stop sharing the folder with them in your cloud app." : ""}
          </p>
        </ActionModal>
      )}
      {dialog === "close" && (
        <ActionModal
          title="Delete the team?"
          submit="Delete team"
          danger
          icon={<Trash2 size={14} aria-hidden="true" />}
          onClose={close}
          onSubmit={async () => {
            await invoke("close_team");
            done();
          }}
        >
          <p className="dialog-text">
            The team ends for everyone and all members' statistics are removed from the team folder. Each person keeps
            their own history.
          </p>
        </ActionModal>
      )}
      {dialog === "leave" && (
        <ActionModal
          title="Leave the team?"
          submit="Leave team"
          danger
          icon={<LogOut size={14} aria-hidden="true" />}
          onClose={close}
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
      {shown && (
        <CodeModal
          title="Team invite code"
          detail={TEAM_DETAIL}
          code={shown}
          onClose={() => {
            setShown(null);
            if (dialog === "invite") onDialog(null);
          }}
        />
      )}
    </div>
  );
}
