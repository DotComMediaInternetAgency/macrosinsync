import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { UpdateStatus } from "../types";
import { Modal } from "./Modal";
import { Notice } from "./Notice";

export function useUpdateStatus() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const sync = () => {
      invoke<UpdateStatus>("get_update_status")
        .then(setStatus)
        .catch(() => {});
    };
    sync();
    const timer = setInterval(sync, 1500);
    return () => clearInterval(timer);
  }, []);
  return status;
}

export function describeUpdate(status: UpdateStatus): string {
  switch (status.stage) {
    case "checking":
      return "Checking for updates…";
    case "up_to_date":
      return status.message ?? "You have the latest version.";
    case "available":
      return `Version ${status.version} is available.`;
    case "downloading":
      return `Downloading version ${status.version}…`;
    case "ready":
      return status.message ?? `Version ${status.version} is ready. Restart to finish.`;
    case "failed":
      return status.message ?? "The update failed.";
    default:
      return "";
  }
}

const install = () => void invoke("install_update").catch(() => {});

/** The button that goes on with a waiting update, or nothing. */
export function updateAction(status: UpdateStatus | null): string | null {
  return status?.stage === "available" ? "Update" : status?.stage === "ready" ? "Restart now" : null;
}

export function UpdateButton({ status }: { status: UpdateStatus | null }) {
  const action = updateAction(status);
  if (!action) return null;
  return (
    <button type="button" className="primary" onClick={install}>
      <RefreshCw size={14} aria-hidden="true" />
      {action}
    </button>
  );
}

const bold = (text: string) =>
  text.replace(/`/g, "").split("**").map((part, index) => (index % 2 ? <strong key={index}>{part}</strong> : part));

/** The changelog's Markdown, as far as the changelog uses it. */
function ReleaseNotes({ notes }: { notes: string }) {
  return (
    <div className="release-notes">
      {notes.split("\n").map((line, index) => {
        if (!line.trim()) return null;
        if (line.startsWith("### ")) return <h3 key={index}>{line.slice(4)}</h3>;
        if (line.startsWith("- ")) {
          return (
            <p key={index} className="release-item">
              {bold(line.slice(2))}
            </p>
          );
        }
        return <p key={index}>{bold(line)}</p>;
      })}
    </div>
  );
}

/**
 * A new version is offered in a pop-up; everything else about updates is a
 * notice. "Later" and "OK" hide it until the next version or stage.
 */
export function UpdateBanner({ status }: { status: UpdateStatus | null }) {
  const [later, setLater] = useState<string | null>(null);
  const [offered, setOffered] = useState<string | null>(null);
  const action = updateAction(status);
  const key = status ? `${status.stage}:${status.version}` : "";

  // Waits for any open pop-up, so that a restart cannot lose what is in one.
  useEffect(() => {
    if (action && offered !== key && !document.querySelector(".overlay")) setOffered(key);
  }, [status, action, key, offered]);

  if (!status || status.stage === "idle" || later === key) return null;

  if (action) {
    if (offered !== key) return null;
    return (
      <Modal title={`Version ${status.version}`} wide onClose={() => setLater(key)}>
        <p className="dialog-text">{describeUpdate(status)}</p>
        {status.notes && <ReleaseNotes notes={status.notes} />}
        <div className="alert-actions dialog-actions">
          <button type="button" className="secondary" onClick={() => setLater(key)}>
            <X size={14} aria-hidden="true" />
            Later
          </button>
          <UpdateButton status={status} />
        </div>
      </Modal>
    );
  }

  const busy = status.stage === "checking" || status.stage === "downloading";
  return (
    <Notice
      tone={status.stage === "failed" ? "error" : status.stage === "up_to_date" && !status.message ? "success" : "info"}
      busy={busy}
      actions={
        busy ? undefined : (
          <button type="button" className="secondary" onClick={() => setLater(key)}>
            <X size={14} aria-hidden="true" />
            OK
          </button>
        )
      }
    >
      {describeUpdate(status)}
    </Notice>
  );
}
