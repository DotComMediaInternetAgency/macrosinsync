import { AlertTriangle, CheckCircle2, Edit3, FolderPlus, ShieldCheck, Trash2, Upload } from "lucide-react";
import { useState } from "react";
import { LibraryInfo, SyncConflict, formatRelativeTime } from "../types";

interface LibrariesViewProps {
  libraries: LibraryInfo[];
  conflicts: SyncConflict[];
  onCreateLibrary: (name: string) => void;
  onDeleteLibrary: (libraryId: string) => void;
  onRenameLibrary: (libraryId: string, name: string) => void;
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
  onCreateLibrary,
  onDeleteLibrary,
  onRenameLibrary,
  onExportLibrary,
  onResolveConflict,
}: LibrariesViewProps) {
  const [newName, setNewName] = useState("");
  const [showCreate, setShowCreate] = useState(false);
  const [renaming, setRenaming] = useState<{ id: string; name: string } | null>(null);

  const saveName = () => {
    const name = renaming?.name.trim();
    if (!renaming || !name) return;
    onRenameLibrary(renaming.id, name);
    setRenaming(null);
  };

  return (
    <>
      {showCreate && (
        <div className="card-panel" style={{ display: "flex", gap: 10, alignItems: "flex-end" }}>
          <label className="field" style={{ flex: 1 }}>
            <span>New local library name</span>
            <input
              autoFocus
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="e.g. Engineering workflows"
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  setShowCreate(false);
                } else if (e.key === "Enter" && newName.trim()) {
                  onCreateLibrary(newName.trim());
                  setNewName("");
                  setShowCreate(false);
                }
              }}
            />
          </label>
          <button
            type="button"
            className="secondary"
            onClick={() => setShowCreate(false)}
          >
            Cancel
          </button>
          <button
            type="button"
            className="primary"
            disabled={!newName.trim()}
            onClick={() => {
              onCreateLibrary(newName.trim());
              setNewName("");
              setShowCreate(false);
            }}
          >
            Create library
          </button>
        </div>
      )}

      <div className="section-head" style={{ marginBottom: 0 }}>
        <div className="section-title">
          <h2>Local & mirrored libraries</h2>
          <span className="count-badge">{libraries.length}</span>
        </div>
        <button
          type="button"
          className="secondary"
          onClick={() => setShowCreate((v) => !v)}
        >
          <FolderPlus size={14} /> New library
        </button>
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
                {renaming?.id === lib.id ? (
                  <form
                    className="rename-library"
                    onSubmit={(e) => {
                      e.preventDefault();
                      saveName();
                    }}
                  >
                    <input
                      autoFocus
                      aria-label={`New name for ${lib.name}`}
                      value={renaming.name}
                      onChange={(e) => setRenaming({ id: lib.id, name: e.target.value })}
                      onKeyDown={(e) => {
                        if (e.key === "Escape") setRenaming(null);
                      }}
                    />
                    <button type="submit" className="primary" disabled={!renaming.name.trim()}>
                      Save
                    </button>
                    <button type="button" className="secondary" onClick={() => setRenaming(null)}>
                      Cancel
                    </button>
                  </form>
                ) : (
                  <h3>{lib.name}</h3>
                )}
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
                      title="Rename library"
                      aria-label={`Rename ${lib.name}`}
                      onClick={() => setRenaming({ id: lib.id, name: lib.name })}
                    >
                      <Edit3 size={14} />
                    </button>
                  )}
                  <button
                    type="button"
                    className="icon-button"
                    title="Export library JSON"
                    aria-label={`Export ${lib.name}`}
                    onClick={() => onExportLibrary(lib.id)}
                  >
                    <Upload size={14} />
                  </button>
                  {libraries.length > 1 && !isConflict && (
                    <button
                      type="button"
                      className="icon-button danger"
                      title="Delete library"
                      aria-label={`Delete ${lib.name}`}
                      onClick={() => onDeleteLibrary(lib.id)}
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

      {conflicts.length === 0 ? (
        <div className="card-panel" style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <CheckCircle2 size={18} color="var(--mint)" />
          <span style={{ fontSize: 13, color: "var(--text-secondary)" }}>
            No sync conflicts detected across your libraries. Conflicting edits from a synced folder appear here as a retained “(sync copy)” for review.
          </span>
        </div>
      ) : (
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
                  <span className="eyebrow">Sync conflict review</span>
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
