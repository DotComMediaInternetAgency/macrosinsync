import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ArrowLeft, ArrowRight, ChevronDown, ChevronRight, CircleCheck, List, Lock, User, Users } from "lucide-react";
import { Achievement, AchievementReport } from "../types";
import { AchievementBadge } from "./AchievementBadge";

/** Reloads when something is earned or counted, and now and then for other computers. */
export function useAchievements() {
  const [report, setReport] = useState<AchievementReport>({ personal: [], team: null, style: null });
  useEffect(() => {
    if (!isTauri()) return;
    const load = () => void invoke<AchievementReport>("get_achievements").then(setReport).catch(console.error);
    load();
    const timer = window.setInterval(load, 30_000);
    const stops = ["achievements-updated", "stats-updated"].map((event) => listen(event, load));
    return () => {
      window.clearInterval(timer);
      for (const stop of stops) void stop.then((unlisten) => unlisten());
    };
  }, []);
  return report;
}

const share = (item: Achievement) => Math.min(1, item.progress / item.target);

/** Whole units reached, to one decimal for hours, never past the target. */
function amount(item: Achievement) {
  if (item.secret) return "Secret";
  if (item.target === item.per_unit) return "Not yet";
  const value = Math.min(item.progress, item.target) / item.per_unit;
  return `${(Math.floor(value * 10) / 10).toLocaleString()} of ${(item.target / item.per_unit).toLocaleString()}`;
}

function status(item: Achievement) {
  if (!item.unlocked) return amount(item);
  return item.unlocked_at_ms ? `Earned ${new Date(item.unlocked_at_ms).toLocaleDateString()}` : "Earned";
}

const earnedOf = (items: Achievement[]) => items.filter((item) => item.unlocked);
const latestOf = (items: Achievement[]) =>
  earnedOf(items).sort((a, b) => (b.unlocked_at_ms ?? 0) - (a.unlocked_at_ms ?? 0));
/** The locked ones closest to being earned. Secrets give nothing away. */
const closestOf = (items: Achievement[]) =>
  items.filter((item) => !item.unlocked && !item.secret).sort((a, b) => share(b) - share(a));

export function AchievementList({ items }: { items: Achievement[] }) {
  return (
    <ul className="achievements">
      {items.map((item) => (
        <li key={item.id} className={item.unlocked ? "unlocked" : ""}>
          <AchievementBadge item={item} />
          <div>
            <b>{item.title}</b>
            <small>{item.detail}</small>
            {!item.unlocked && (
              <span className="bar-track" aria-hidden="true">
                <i style={{ width: `${share(item) * 100}%` }} />
              </span>
            )}
            <small>{status(item)}</small>
          </div>
        </li>
      ))}
    </ul>
  );
}

const SHOWN = [
  ["all", "All", List],
  ["unlocked", "Unlocked", CircleCheck],
  ["locked", "Locked", Lock],
] as const;

/** Hundreds of badges, so they open one group at a time. */
function Browser({ items }: { items: Achievement[] }) {
  const [shown, setShown] = useState<(typeof SHOWN)[number][0]>("all");
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const groups = [...new Set(items.map((item) => item.group))];
  const earned = earnedOf(items).length;
  // Without dates, as for a teammate, there is no telling which came last.
  const latest = latestOf(items.filter((item) => item.unlocked_at_ms)).slice(0, 4);
  const closest = closestOf(items).slice(0, 4);
  const toggle = (group: string) =>
    setOpen((was) => {
      const next = new Set(was);
      if (!next.delete(group)) next.add(group);
      return next;
    });

  return (
    <>
      <section className="card-panel" aria-label="Progress">
        <h2 className="panel-title">
          {earned} of {items.length} unlocked
        </h2>
        <span className="bar-track achievement-total" aria-hidden="true">
          <i style={{ width: `${(earned / items.length) * 100}%` }} />
        </span>
      </section>
      {closest.length > 0 && (
        <section className="card-panel" aria-label="Almost there">
          <h2 className="panel-title">Almost there</h2>
          <AchievementList items={closest} />
        </section>
      )}
      {latest.length > 0 && (
        <section className="card-panel" aria-label="Latest unlocked">
          <h2 className="panel-title">Latest unlocked</h2>
          <AchievementList items={latest} />
        </section>
      )}

      <div className="segmented" role="group" aria-label="Which to show">
        {SHOWN.map(([id, title, Icon]) => (
          <button key={id} type="button" aria-pressed={shown === id} onClick={() => setShown(id)}>
            <Icon size={14} aria-hidden="true" />
            {title}
          </button>
        ))}
      </div>
      {groups.map((group) => {
        const all = items.filter((item) => item.group === group);
        const listed = all.filter((item) => shown === "all" || item.unlocked === (shown === "unlocked"));
        if (listed.length === 0) return null;
        const Chevron = open.has(group) ? ChevronDown : ChevronRight;
        return (
          <section className="card-panel" key={group} aria-label={group}>
            <button
              type="button"
              className="achievement-group"
              aria-expanded={open.has(group)}
              onClick={() => toggle(group)}
            >
              <Chevron size={16} aria-hidden="true" />
              <span>{group}</span>
              <small>
                {earnedOf(all).length} of {all.length}
              </small>
            </button>
            {open.has(group) && <AchievementList items={listed} />}
          </section>
        );
      })}
    </>
  );
}

/** The sidebar's page: every achievement, earned or not, by kind. */
export function AchievementsView() {
  const { personal, team, style } = useAchievements();
  const [whose, setWhose] = useState<"mine" | "team">("mine");
  const items = whose === "mine" ? personal : (team ?? []);

  return (
    <div className="stats">
      <div className="segmented" role="group" aria-label="Whose achievements">
        {(
          [
            ["mine", "Mine", User],
            ["team", "Team", Users],
          ] as const
        ).map(([id, title, Icon]) => (
          <button key={id} type="button" aria-pressed={whose === id} onClick={() => setWhose(id)}>
            <Icon size={14} aria-hidden="true" />
            {title}
          </button>
        ))}
      </div>

      {items.length === 0 ? (
        <p className="chart-empty">
          {whose === "team"
            ? "Team achievements appear once you are in a team (see Community) and its statistics can be read."
            : "Open the desktop app to see your achievements."}
        </p>
      ) : (
        <>
          {whose === "mine" && style && (
            <section className="card-panel" aria-label="Your style">
              <h2 className="panel-title">Your style: {style.title}</h2>
              <p className="dialog-text">{style.detail}</p>
            </section>
          )}
          {whose === "mine" ? <Browser items={items} /> : <TeamAchievements />}
        </>
      )}
    </div>
  );
}

/** The Dashboard's summary: the latest earned and the closest one still to earn. */
export function AchievementsCard({ onOpen }: { onOpen: () => void }) {
  const { personal } = useAchievements();
  if (personal.length === 0) return null;
  const earned = earnedOf(personal);
  const latest = latestOf(personal).slice(0, 2);
  const next = closestOf(personal)[0];

  return (
    <section className="card-panel" aria-label="Achievements">
      <h2 className="panel-title">
        Achievements · {earned.length} of {personal.length}
      </h2>
      <AchievementList items={next ? [...latest, next] : latest} />
      <div className="alert-actions">
        <button type="button" className="secondary" onClick={onOpen}>
          <ArrowRight size={14} aria-hidden="true" /> See all
        </button>
      </div>
    </section>
  );
}

interface MemberReport {
  name: string;
  you: boolean;
  items: Achievement[];
}

const nameOf = (member: MemberReport) => (member.you ? `${member.name} (you)` : member.name);

/** Who has earned what, from the daily counts the team shares. */
function Members() {
  const [members, setMembers] = useState<MemberReport[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    const load = () =>
      void invoke<MemberReport[]>("get_member_achievements").then(setMembers).catch(console.error);
    load();
    const timer = window.setInterval(load, 30_000);
    const stop = listen("stats-updated", load);
    return () => {
      window.clearInterval(timer);
      void stop.then((unlisten) => unlisten());
    };
  }, []);
  const member = members.find((m) => m.name === selected);

  if (member) {
    return (
      <>
        <div className="member-head">
          <button type="button" className="secondary" onClick={() => setSelected(null)}>
            <ArrowLeft size={14} aria-hidden="true" /> All members
          </button>
          <h2>{nameOf(member)}</h2>
        </div>
        <Browser items={member.items} />
      </>
    );
  }

  const ranked = [...members].sort((a, b) => earnedOf(b.items).length - earnedOf(a.items).length);
  return (
    <section className="card-panel" aria-label="Members' achievements">
      <h2 className="panel-title">Who has unlocked what</h2>
      <ul className="member-list">
        {ranked.map((m) => (
          <li key={m.name}>
            <button type="button" className="member-row" onClick={() => setSelected(m.name)}>
              <span>
                <b>{nameOf(m)}</b>
                <small className="member-badges">
                  {earnedOf(m.items)
                    .filter((item) => !item.secret)
                    .slice(-10)
                    .map((item) => item.art)
                    .join(" ") || "Nothing yet"}
                </small>
              </span>
              <span>
                <b>
                  {earnedOf(m.items).length} of {m.items.length}
                </b>
                <small>unlocked</small>
              </span>
            </button>
          </li>
        ))}
      </ul>
      <p className="chart-empty">
        Only what daily counts can show. Times of day and particular macros are not shared, so those badges are left
        out, and history reaches back about 400 days.
      </p>
    </section>
  );
}

export function TeamAchievements() {
  const { team } = useAchievements();
  const [view, setView] = useState<"together" | "members">("together");
  if (!team) return <p className="chart-empty">Team achievements appear once the team's statistics can be read.</p>;
  return (
    <>
      <div className="segmented" role="group" aria-label="Team achievements">
        {(
          [
            ["together", "Together", Users],
            ["members", "By member", User],
          ] as const
        ).map(([id, title, Icon]) => (
          <button key={id} type="button" aria-pressed={view === id} onClick={() => setView(id)}>
            <Icon size={14} aria-hidden="true" />
            {title}
          </button>
        ))}
      </div>
      {view === "together" ? (
        <>
          <Browser items={team} />
          <p className="chart-empty">All time, counting each member from the day they joined.</p>
        </>
      ) : (
        <Members />
      )}
    </>
  );
}
