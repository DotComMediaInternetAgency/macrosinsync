import { AlertTriangle, ShieldCheck, Download, X } from "lucide-react";
import { ImportPreview, actionDetail, actionTitle, showKeys } from "../types";

interface Props {
  preview: ImportPreview;
  onConfirm: (filePath: string, stripConflictingHotkeys: boolean) => void;
  onDiscard: () => void;
}

/** Shows everything a library file holds before it is added. */
export function ImportReview({ preview, onConfirm, onDiscard }: Props) {
  return (
    <section className="community-inspect-card" aria-label="Import inspection">
      <div className="section-head" style={{ marginBottom: 0 }}>
        <div>
          <h2 style={{ margin: "4px 0 0", fontSize: 18 }}>{preview.file_name}</h2>
        </div>
        <span className="pill mint">
          <ShieldCheck size={13} /> Imported macros never run automatically
        </span>
      </div>

      {!preview.valid || !preview.library ? (
        <div className="alert-banner error" role="alert">
          <div className="alert-banner-body">
            <AlertTriangle size={18} color="var(--error)" />
            <div>
              <strong>Could not import {preview.file_name}</strong>
              <p>
                {preview.parse_error ??
                  "File failed validation. Your existing libraries were not modified."}
              </p>
              {preview.unsupported_actions.length > 0 && (
                <p style={{ fontFamily: "var(--mono)", marginTop: 6 }}>
                  {preview.unsupported_actions
                    .map(
                      (u) =>
                        `${u.macro_name} step ${String(u.step_index).padStart(2, "0")}: unsupported kind '${u.kind}'`,
                    )
                    .join(" · ")}
                </p>
              )}
            </div>
          </div>
          <button type="button" className="secondary" onClick={onDiscard}>
            <X size={14} aria-hidden="true" />
            Dismiss
          </button>
        </div>
      ) : (
        <>
          <div className="meta-grid">
            <div>
              <small>Library</small>
              <b>{preview.library.name}</b>
            </div>
            <div>
              <small>Author</small>
              <b>{preview.library.author || "Unspecified"}</b>
            </div>
            <div>
              <small>Version</small>
              <b>{preview.library.version || "1.0.0"}</b>
            </div>
            <div>
              <small>Contains</small>
              <b>
                {preview.library.macros.length} macro
                {preview.library.macros.length === 1 ? "" : "s"}
              </b>
            </div>
          </div>

          <div className="macro-list">
            {preview.library.macros.map((m) => {
              const collision = preview.collisions.find((c) => c.macro_id === m.id);
              return (
                <div
                  key={m.id}
                  className="macro-row"
                  style={{ cursor: "default", alignItems: "flex-start" }}
                >
                  <div className="macro-summary">
                    <div className="macro-title-line">
                      <b>{m.name}</b>
                      {collision ? (
                        <span className="pill warning">
                          Collision: {showKeys(collision.hotkey)} bound to "{collision.existing_macro_name}"
                        </span>
                      ) : m.hotkey ? (
                        <span className="pill mint">No shortcut conflict</span>
                      ) : (
                        <span className="pill">No shortcut</span>
                      )}
                    </div>
                    <p style={{ marginTop: 5, whiteSpace: "normal" }}>
                      {m.actions
                        .map(
                          (a, i) =>
                            `${String(i + 1).padStart(2, "0")} ${actionTitle(a)} (${actionDetail(a)})`,
                        )
                        .join(" → ")}
                    </p>
                  </div>
                  <kbd>{showKeys(m.hotkey) || "Unassigned"}</kbd>
                </div>
              );
            })}
          </div>

          <div className="detail-footer" style={{ marginTop: 0 }}>
            <span style={{ color: "var(--text-muted)" }}>
              {preview.collisions.length > 0
                ? "Conflicting shortcuts will be imported unbound until you assign a new key."
                : "All actions are validated as static data before saving."}
            </span>
            <div className="alert-actions">
              <button
                type="button"
                className="secondary"
                onClick={onDiscard}
              >
                <X size={14} aria-hidden="true" />
                Discard
              </button>
              <button
                type="button"
                className="primary"
                onClick={() =>
                  onConfirm(preview.file_path, preview.collisions.length > 0)
                }
              >
                <Download size={14} aria-hidden="true" />
                Import library (manual run only)
              </button>
            </div>
          </div>
        </>
      )}
    </section>
  );
}
