import { FormEvent, ReactNode, useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Check, Copy, KeyRound, Lock, LockOpen, X, RefreshCw } from "lucide-react";
import { StatsReport } from "../types";
import { Modal, useDiscardGuard } from "./Modal";
import { Notice } from "./Notice";

export interface SharingStatus {
  encrypted: boolean;
  key_missing: boolean;
  locked: number;
  default_name: string;
  team: {
    name: string;
    team_name: string;
    creator: boolean;
    state: "ok" | "new_code" | "closed" | "unavailable";
    share_names: boolean;
    folder: string;
    problem: string | null;
  } | null;
}

const NO_SHARING: SharingStatus = { encrypted: false, key_missing: false, locked: 0, team: null, default_name: "" };

/** Reloads when this computer's counts change, and now and then for other computers'. */
export function useLive<T>(command: string, empty: T): [T, () => void] {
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
export function ActionModal({
  title,
  submit,
  icon,
  disabled,
  danger,
  dirty = false,
  onSubmit,
  onClose,
  children,
}: {
  title: string;
  submit: string;
  icon: ReactNode;
  disabled?: boolean;
  danger?: boolean;
  /** Something was entered that closing would lose. */
  dirty?: boolean;
  onSubmit: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
}) {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { requestClose, prompt } = useDiscardGuard(dirty, onClose);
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
    <>
    <Modal title={title} onClose={requestClose}>
      <form className="dialog-form" onSubmit={(event) => void run(event)}>
        {children}
        {error && (
          <Notice tone="error">
            {error}
          </Notice>
        )}
        <div className="alert-actions" style={{ justifyContent: "flex-end" }}>
          <button type="button" className="secondary" onClick={requestClose}>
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
    {prompt}
    </>
  );
}

export function CodeModal({ title, detail, code, onClose }: { title: string; detail: string; code: string; onClose: () => void }) {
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
  "On each of your other computers, open Settings → Sync and choose Add this computer. Anyone with this code counts as you, so keep it private. It is not a team invite.";
export const TEAM_DETAIL =
  "Send this to the people you want in your team, and share the team folder with them. Anyone with both can see the team's statistics.";

/** Your own computers, which share one code that also encrypts their statistics. */
export function DeviceGroupCard({ synced }: { synced: boolean }) {
  const [status, reload] = useSharing();
  const [dialog, setDialog] = useState<"enter" | "off" | "new" | null>(null);
  const [code, setCode] = useState("");
  const [shown, setShown] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const joined = status.encrypted && !status.key_missing;
  const [report] = useLive<StatsReport>("get_stats", { device_id: "", devices: [] });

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
    <section className="card-panel" aria-label="My devices">
      <h2 style={{ margin: "4px 0 8px", fontSize: 18 }}>My devices</h2>
      <p className="dialog-text">
        The computers that count as yours on the Dashboard, the tray panel and in your achievements. A computer joins
        only when the group's code is entered on it. The code also encrypts your usage statistics; libraries are not
        encrypted.{synced ? "" : " Connect a sync folder to see your other computers."}
      </p>
      <p className="dialog-text">
        <span className={`pill ${joined ? "mint" : ""}`}>
          {status.encrypted ? (status.key_missing ? "Code needed" : "In a group") : "This computer only"}
        </span>
      </p>
      {joined && (
        <ul className="member-list">
          {report.devices.map((d) => (
            <li key={d.device_id}>
              {d.device_name}
              {d.device_id === report.device_id ? " (this computer)" : ""}
            </li>
          ))}
        </ul>
      )}
      {(status.key_missing || status.locked > 0) && (
        <Notice tone="warning">
          {status.key_missing
            ? "The device code is no longer on this computer, so nothing is shared until you enter it."
            : `${status.locked} computer${status.locked === 1 ? " in the sync folder is" : "s in the sync folder are"} not in your group.`}
        </Notice>
      )}
      {error && (
        <Notice tone="error">
          {error}
        </Notice>
      )}
      <div className="alert-actions">
        {!status.encrypted && (
          <button type="button" className="primary" onClick={() => reveal("enable_stats_encryption")}>
            <Lock size={14} aria-hidden="true" />
            Create device group
          </button>
        )}
        {!joined && (
          <button type="button" className="secondary" onClick={() => setDialog("enter")}>
            <KeyRound size={14} aria-hidden="true" />
            Add this computer
          </button>
        )}
        {joined && (
          <>
            <button type="button" className="secondary" onClick={() => reveal("show_stats_key")}>
              <KeyRound size={14} aria-hidden="true" />
              Show code
            </button>
            <button type="button" className="secondary" onClick={() => setDialog("new")}>
              <RefreshCw size={14} aria-hidden="true" />
              New code
            </button>
          </>
        )}
        {status.encrypted && (
          <button type="button" className="secondary" onClick={() => setDialog("off")}>
            <LockOpen size={14} aria-hidden="true" />
            Leave group
          </button>
        )}
      </div>

      {shown && (
        <CodeModal title="Your device code" detail={STATS_DETAIL} code={shown} onClose={() => setShown(null)} />
      )}
      {dialog === "enter" && (
        <ActionModal
          title="Add this computer to my devices"
          submit="Add"
          icon={<KeyRound size={14} aria-hidden="true" />}
          disabled={!code.trim()}
          dirty={Boolean(code.trim())}
          onClose={close}
          onSubmit={async () => {
            await invoke("enter_stats_key", { code });
            reload();
            close();
          }}
        >
          <label className="field">
            <span>Code from your other computer</span>
            <input autoFocus value={code} onChange={(event) => setCode(event.target.value)} placeholder="mis-stats-…" />
          </label>
        </ActionModal>
      )}
      {dialog === "new" && (
        <ActionModal
          title="Make a new code?"
          submit="New code"
          icon={<RefreshCw size={14} aria-hidden="true" />}
          onClose={close}
          onSubmit={async () => {
            setShown(await invoke<string>("new_stats_key"));
            reload();
            close();
          }}
        >
          <p className="dialog-text">
            Use this to remove a computer. Every other computer stops counting as yours until you enter the new code on
            it.
          </p>
        </ActionModal>
      )}
      {dialog === "off" && (
        <ActionModal
          title="Leave your device group?"
          submit="Leave"
          icon={<LockOpen size={14} aria-hidden="true" />}
          onClose={close}
          onSubmit={async () => {
            await invoke("disable_stats_encryption");
            reload();
            close();
          }}
        >
          <p className="dialog-text">
            This computer stops counting your other computers, and they stop counting it. Its statistics are written to the sync folder unencrypted again. Your history is kept.
          </p>
        </ActionModal>
      )}
    </section>
  );
}
