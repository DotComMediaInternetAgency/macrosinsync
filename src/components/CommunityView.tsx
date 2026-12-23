import {
  AlertTriangle,
  Download,
  Share2,
  ShieldCheck,
  Upload,
} from "lucide-react";
import { useState } from "react";
import { ImportPreview, LibraryInfo, actionDetail, actionTitle } from "../types";

interface CommunityViewProps {
  libraries: LibraryInfo[];
  preview: ImportPreview | null;
  onExportLibrary: (libraryId: string) => void;
  onInspectImport: () => void;
  onConfirmImport: (filePath: string, stripConflictingHotkeys: boolean) => void;
  onDiscardPreview: () => void;
}

export function CommunityView({
  libraries,
  preview,
  onExportLibrary,
  onInspectImport,
  onConfirmImport,
  onDiscardPreview,
}: CommunityViewProps) {
  const [exportLibId, setExportLibId] = useState(libraries[0]?.id ?? "");
  const effectiveExportId =
    libraries.find((l) => l.id === exportLibId)?.id ?? libraries[0]?.id ?? "";

  return (
    <>
      <div className="card-panel" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 16, flexWrap: "wrap" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <span className="pill amber">Preview</span>
          <span style={{ fontSize: 13, color: "var(--text-secondary)" }}>
            Online catalog discovery requires a future hosted service. Today, share and inspect portable <code>.json</code> macro libraries directly with people you trust.
          </span>
        </div>

        <div className="alert-actions">
          <select
            aria-label="Library to export"
            value={effectiveExportId}
            onChange={(e) => setExportLibId(e.target.value)}
            style={{
              background: "var(--surface-inset)",
              border: "1px solid var(--border-strong)",
              borderRadius: 7,
              padding: "8px 10px",
              color: "var(--text)",
              fontSize: 12,
            }}
          >
            {libraries.map((lib) => (
              <option key={lib.id} value={lib.id}>
                {lib.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            className="secondary"
            disabled={!effectiveExportId}
            onClick={() => effectiveExportId && onExportLibrary(effectiveExportId)}
          >
            <Upload size={14} /> Export library
          </button>
          <button type="button" className="primary" onClick={onInspectImport}>
            <Download size={14} /> Import a library file
          </button>
        </div>
      </div>

      {preview ? (
        <section className="community-inspect-card" aria-label="Import inspection">
          <div className="section-head" style={{ marginBottom: 0 }}>
            <div>
              <span className="eyebrow">Inspect before importing</span>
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
              <button type="button" className="secondary" onClick={onDiscardPreview}>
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
                  <small>Format & count</small>
                  <b>
                    v{preview.library.schema_version ?? 1} · {preview.library.macros.length} macro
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
                              Collision: {collision.hotkey} bound to "{collision.existing_macro_name}"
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
                      <kbd>{m.hotkey || "Unassigned"}</kbd>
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
                    onClick={onDiscardPreview}
                  >
                    Discard
                  </button>
                  <button
                    type="button"
                    className="primary"
                    onClick={() =>
                      onConfirmImport(preview.file_path, preview.collisions.length > 0)
                    }
                  >
                    Import library (manual run only)
                  </button>
                </div>
              </div>
            </>
          )}
        </section>
      ) : (
        <div className="card-panel">
          <div className="empty-card">
            <Share2 size={26} color="var(--amber)" />
            <h3>Inspect a shared macro library</h3>
            <p>
              Select a <code>.json</code> macro library file to review its author metadata, macro steps, and shortcut collisions before adding it to your workspace.
            </p>
            <button type="button" className="primary" onClick={onInspectImport}>
              <Download size={14} /> Choose library file to inspect
            </button>
          </div>
        </div>
      )}
    </>
  );
}
