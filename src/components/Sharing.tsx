import { FormEvent, ReactNode, useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Check,
  Copy,
  KeyRound,
  Lock,
  LockOpen,
  X,
} from "lucide-react";
import { Modal, useDiscardGuard } from "./Modal";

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
          <p className="dialog-error" role="alert">
            {error}
          </p>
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
  "Enter this key on each of your other computers, under Settings → Sync. Keep it private; it is not a team invite.";
export const TEAM_DETAIL =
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
          dirty={Boolean(code.trim())}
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
