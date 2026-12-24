import { invoke } from "@tauri-apps/api/core";
import { Download, LoaderCircle, RefreshCw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { UpdateStatus } from "../types";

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
      return "You have the latest version.";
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

/** The update prompt. "Later" hides it until the next version or stage. */
export function UpdateBanner({ status }: { status: UpdateStatus | null }) {
  const [later, setLater] = useState<string | null>(null);
  if (!status || status.stage === "idle") return null;
  const key = `${status.stage}:${status.version}`;
  if (later === key) return null;
  const action =
    status.stage === "available" ? "Update" : status.stage === "ready" ? "Restart now" : null;
  const busy = status.stage === "checking" || status.stage === "downloading";
  const Icon = busy ? LoaderCircle : Download;

  return (
    <section role="status" className="update-banner">
      <p className="update-banner-text">
        <Icon size={15} className={busy ? "spin" : undefined} aria-hidden="true" />
        {describeUpdate(status)}
      </p>
      {action && status.notes && <p className="update-banner-notes">{status.notes}</p>}
      {!busy && (
        <div className="update-banner-actions">
          <button type="button" className="secondary" onClick={() => setLater(key)}>
            <X size={14} aria-hidden="true" />
            {action ? "Later" : "OK"}
          </button>
          {action && (
            <button
              type="button"
              className="primary"
              onClick={() => void invoke("install_update").catch(() => {})}
            >
              <RefreshCw size={14} aria-hidden="true" />
              {action}
            </button>
          )}
        </div>
      )}
    </section>
  );
}
