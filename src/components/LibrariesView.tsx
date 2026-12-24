import {
  AlertTriangle,
  Edit3,
  ShieldCheck,
  Trash2,
  Upload,
  Check,
  CloudDownload,
  Copy,
  HardDrive,
  X,
} from "lucide-react";
import { useState } from "react";
import { ImportPreview, LibraryInfo, SyncConflict, formatRelativeTime } from "../types";
import { ImportReview } from "./ImportReview";
import { ConfirmDelete, Modal, useDiscardGuard } from "./Modal";

interface LibrariesViewProps {
  libraries: LibraryInfo[];
  conflicts: SyncConflict[];
  onDeleteLibrary: (libraryId: string) => void;
  onRenameLibrary: (libraryId: string, name: string, fileName: string) => void;
  preview: ImportPreview | null;
  onConfirmImport: (filePath: string, stripConflictingHotkeys: boolean) => void;
  onDiscardPreview: () => void;
  onExportLibrary: (libraryId: string) => void;
  onResolveConflict: (
    localId: string,
    incomingId: string,
    strategy: "keep_local" | "promote_sync_copy" | "keep_both",
  ) => void;
}

export function LibrariesView({
  libraries,
  conflicts,
  onDeleteLibrary,
  onRenameLibrary,
  preview,
  onConfirmImport,
  onDiscardPreview,
  onExportLibrary,
  onResolveConflict,
}: LibrariesViewProps) {
  const [renaming, setRenaming] = useState<{ id: string; name: string; file: string } | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const original = libraries.find((lib) => lib.id === renaming?.id);
  const rename = useDiscardGuard(
    Boolean(renaming && original) && (renaming?.name !== original?.name || renaming?.file !== original?.id),
    () => setRenaming(null),
  );
  const deleting = libraries.find((lib) => lib.id === deletingId);

  const saveName = () => {
    const name = renaming?.name.trim();
    const file = renaming?.file.trim();
    if (!renaming || !name || !file) return;
    onRenameLibrary(renaming.id, name, file);
    setRenaming(null);
  };

  return (
    <>
      {preview && (
        <Modal title="Import library" wide onClose={onDiscardPreview}>
          <ImportReview preview={preview} onConfirm={onConfirmImport} onDiscard={onDiscardPreview} />
        </Modal>
      )}

      {renaming && (
        <Modal title="Rename library" onClose={rename.requestClose}>
          <form
            className="dialog-form"
            onSubmit={(e) => {
              e.preventDefault();
              saveName();
            }}
          >
            <label className="field">
              <span>Library name</span>
              <input
                autoFocus
                value={renaming.name}
                onChange={(e) => setRenaming({ ...renaming, name: e.target.value })}
              />
            </label>
            <label className="field">
              <span>File name (.json)</span>
              <input
                className="mono"
                spellCheck={false}
                value={renaming.file}
                onChange={(e) => setRenaming({ ...renaming, file: e.target.value })}
              />
            </label>
            <div className="alert-actions dialog-actions">
              <button type="button" className="secondary" onClick={rename.requestClose}>
                <X size={14} aria-hidden="true" />
                Cancel
              </button>
              <button
                type="submit"
                className="primary"
                disabled={!renaming.name.trim() || !renaming.file.trim()}
              >
                <Check size={14} aria-hidden="true" />
                Save
              </button>
            </div>
          </form>
        </Modal>
      )}

      {rename.prompt}

      {deleting && (
        <ConfirmDelete
          name={deleting.name}
          detail={`Its ${deleting.macros.length} macro${deleting.macros.length === 1 ? "" : "s"} are removed on every synced computer. A backup stays on this one.`}
          onCancel={() => setDeletingId(null)}
          onDelete={() => {
            setDeletingId(null);
            onDeleteLibrary(deleting.id);
          }}
        />
      )}

      <div className="section-head" style={{ marginBottom: 0 }}>
        <div className="section-title">
          <h2>Your libraries</h2>
          <span className="count-badge">{libraries.length}</span>
        </div>
      </div>

      <div className="libraries-grid">
        {libraries.map((lib) => {
          const isConflict = lib.id.endsWith("-incoming");
          const isImported = lib.source === "imported" && !isConflict;
          return (
            <article
              key={lib.id}
              className={`lib-card ${isConflict ? "conflict" : ""}`}
            >
              <div className="lib-card-top">
                <h3>{lib.name}</h3>
                {isConflict ? (
                  <span className="pill warning">Conflict</span>
                ) : isImported ? (
                  <span className="pill">Imported</span>
                ) : (
                  <span className="pill mint">Local</span>
                )}
              </div>

              <div className="lib-file">{lib.id}.json</div>

              <div className="lib-card-foot">
                <span>
                  {lib.macros.length} macro{lib.macros.length === 1 ? "" : "s"} ·{" "}
                  {formatRelativeTime(lib.updated_at_ms)}
                </span>
                <div style={{ display: "flex", gap: 6 }}>
                  {!isConflict && (
                    <button
                      type="button"
                      className="icon-button"
                      title="Rename library or its file"
                      aria-label={`Rename ${lib.name}`}
                      onClick={() => setRenaming({ id: lib.id, name: lib.name, file: lib.id })}
                    >
                      <Edit3 size={14} />
                    </button>
                  )}
                  <button
                    type="button"
                    className="icon-button"
                    title="Export library"
                    aria-label={`Export ${lib.name}`}
                    onClick={() => onExportLibrary(lib.id)}
                  >
                    <Upload size={14} />
                  </button>
                  {!isConflict && (
                    <button
                      type="button"
                      className="icon-button danger"
                      title="Delete library"
                      aria-label={`Delete ${lib.name}`}
                      onClick={() => setDeletingId(lib.id)}
                    >
                      <Trash2 size={14} />
                    </button>
                  )}
                </div>
              </div>
            </article>
          );
        })}
      </div>

      {conflicts.length > 0 && (
        conflicts.map((conflict) => {
          const diffCount = conflict.differences.filter(
            (d) => d.status !== "unchanged",
          ).length;
          return (
            <section
              key={conflict.incoming_id}
              className="conflict-panel"
              aria-label={`Sync conflict review for ${conflict.library_name}`}
            >
              <div className="section-head" style={{ marginBottom: 0 }}>
                <div>
                  <h2 style={{ margin: "4px 0 4px", fontSize: 18 }}>
                    {conflict.library_name} — Local vs. Sync Copy
                  </h2>
                  <p style={{ margin: 0, fontSize: 12, color: "var(--text-secondary)" }}>
                    Both files share library ID <code>{conflict.local_id}</code>. Choose a
                    safe resolution; neither file is overwritten silently.
                  </p>
                </div>
                <span className="pill warning">
                  <AlertTriangle size={13} />
                  {diffCount} difference{diffCount === 1 ? "" : "s"} detected
                </span>
              </div>

              <div className="conflict-columns">
                <div className="conflict-col">
                  <div className="section-head" style={{ marginBottom: 4 }}>
                    <strong style={{ fontSize: 13 }}>Local file</strong>
                    <span className="lib-file">
                      {conflict.local_macro_count} macros ·{" "}
                      {formatRelativeTime(conflict.local_updated_at_ms)}
                    </span>
                  </div>
                  {conflict.differences.map((d) => (
                    <div
                      key={`loc-${d.macro_id}`}
                      className={`conflict-diff-row ${
                        d.status === "only_in_local" ? "modified" : ""
                      }`}
                    >
                      <div>
                        <strong style={{ fontSize: 12 }}>{d.name}</strong>
                        <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                          {d.local_summary}
                        </div>
                      </div>
                      <span className="pill">
                        {d.status === "unchanged"
                          ? "Unchanged"
                          : d.status === "only_in_local"
                            ? "Local only"
                            : d.status === "modified"
                              ? "Local copy"
                              : "Missing"}
                      </span>
                    </div>
                  ))}
                </div>

                <div className="conflict-col">
                  <div className="section-head" style={{ marginBottom: 4 }}>
                    <strong style={{ fontSize: 13, color: "var(--amber-text)" }}>
                      Sync copy
                    </strong>
                    <span className="lib-file">
                      {conflict.incoming_macro_count} macros ·{" "}
                      {formatRelativeTime(conflict.incoming_updated_at_ms)}
                    </span>
                  </div>
                  {conflict.differences.map((d) => (
                    <div
                      key={`inc-${d.macro_id}`}
                      className={`conflict-diff-row ${
                        d.status === "modified"
                          ? "modified"
                          : d.status === "added_in_sync"
                            ? "added"
                            : ""
                      }`}
                    >
                      <div>
                        <strong style={{ fontSize: 12 }}>{d.name}</strong>
                        <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                          {d.incoming_summary}
                        </div>
                      </div>
                      <span
                        className={`pill ${
                          d.status === "modified"
                            ? "warning"
                            : d.status === "added_in_sync"
                              ? "mint"
                              : ""
                        }`}
                      >
                        {d.status === "unchanged"
                          ? "Unchanged"
                          : d.status === "modified"
                            ? "Modified"
                            : d.status === "added_in_sync"
                              ? "New macro"
                              : "Not in sync"}
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              <div className="detail-footer" style={{ marginTop: 0 }}>
                <div className="safe-device">
                  <ShieldCheck size={15} />
                  <span>
                    Timestamped backups of both files are saved locally before applying any choice.
                  </span>
                </div>
                <div className="alert-actions">
                  <button
                    type="button"
                    className="secondary"
                    onClick={() =>
                      onResolveConflict(
                        conflict.local_id,
                        conflict.incoming_id,
                        "keep_local",
                      )
                    }
                  >
                    <HardDrive size={14} aria-hidden="true" />
                    Keep local
                  </button>
                  <button
                    type="button"
                    className="secondary"
                    onClick={() =>
                      onResolveConflict(
                        conflict.local_id,
                        conflict.incoming_id,
                        "promote_sync_copy",
                      )
                    }
                  >
                    <CloudDownload size={14} aria-hidden="true" />
                    Promote sync copy
                  </button>
                  <button
                    type="button"
                    className="primary"
                    onClick={() =>
                      onResolveConflict(
                        conflict.local_id,
                        conflict.incoming_id,
                        "keep_both",
                      )
                    }
                  >
                    <Copy size={14} aria-hidden="true" />
                    Keep both
                  </button>
                </div>
              </div>
            </section>
          );
        })
      )}
    </>
  );
}
