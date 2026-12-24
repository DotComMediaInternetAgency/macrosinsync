import {
  AlertTriangle,
  Command,
  Edit3,
  FolderPlus,
  Monitor,
  Play,
  Plus,
  Search,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  Upload,
} from "lucide-react";
import { useMemo, useState } from "react";
import {
  LibraryInfo,
  LoadIssue,
  MacroDef,
  PermissionsStatus,
  actionDetail,
  actionTitle,
} from "../types";

interface MacroWorkspaceProps {
  libraries: LibraryInfo[];
  selectedMacroId: string;
  onSelectMacro: (id: string) => void;
  onNewMacro: () => void;
  onEditMacro: (macro: MacroDef, libraryId: string, focusBuilder?: boolean) => void;
  onDeleteMacro: (macroId: string) => void;
  onRunMacro: (macroId: string) => void;
  onExportMacro: (macroId: string) => void;
  onCreateLibrary: () => void;
  onImportLibrary: () => void;
  permissions: PermissionsStatus;
  onOpenPermissionSettings: (kind: string) => void;
  onRefreshPermissions: () => void;
  lastRunError: string | null;
  onClearRunError: () => void;
  runningMacroId: string | null;
  syncError: string | null;
  loadIssues: LoadIssue[];
}

export function MacroWorkspace({
  libraries,
  selectedMacroId,
  onSelectMacro,
  onNewMacro,
  onEditMacro,
  onDeleteMacro,
  onRunMacro,
  onExportMacro,
  onCreateLibrary,
  onImportLibrary,
  permissions,
  onOpenPermissionSettings,
  onRefreshPermissions,
  lastRunError,
  onClearRunError,
  runningMacroId,
  syncError,
  loadIssues,
}: MacroWorkspaceProps) {
  const [query, setQuery] = useState("");
  const [activeTag, setActiveTag] = useState<string>("All");
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  const flatMacros = useMemo(
    () =>
      libraries.flatMap((lib) =>
        lib.macros.map((macro) => ({
          macro,
          library: lib,
        })),
      ),
    [libraries],
  );

  const allTags = useMemo(() => {
    const counts = new Map<string, number>();
    for (const { macro } of flatMacros) {
      for (const tag of macro.tags) {
        counts.set(tag, (counts.get(tag) ?? 0) + 1);
      }
    }
    return ["All", ...Array.from(counts.keys()).slice(0, 5)];
  }, [flatMacros]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return flatMacros.filter(({ macro, library }) => {
      if (activeTag !== "All" && !macro.tags.includes(activeTag)) {
        return false;
      }
      if (!q) return true;
      return `${macro.name} ${macro.description} ${macro.hotkey} ${macro.tags.join(" ")} ${library.name}`
        .toLowerCase()
        .includes(q);
    });
  }, [flatMacros, activeTag, query]);

  const activeEntry =
    flatMacros.find((entry) => entry.macro.id === selectedMacroId) ??
    filtered[0] ??
    flatMacros[0] ??
    null;

  const grouped = useMemo(() => {
    const map = new Map<string, { library: LibraryInfo; items: MacroDef[] }>();
    for (const { macro, library } of filtered) {
      const existing = map.get(library.id);
      if (existing) {
        existing.items.push(macro);
      } else {
        map.set(library.id, { library, items: [macro] });
      }
    }
    return Array.from(map.values());
  }, [filtered]);

  return (
    <>
      {permissions.host_os === "macos" && !permissions.accessibility && (
        <div className="alert-banner error" role="alert">
          <div className="alert-banner-body">
            <ShieldAlert size={18} color="var(--error)" />
            <div>
              <strong>Accessibility permission needed</strong>
              <p>{permissions.guidance}</p>
            </div>
          </div>
          <div className="alert-actions">
            <button
              type="button"
              className="primary"
              onClick={() => onOpenPermissionSettings("accessibility")}
            >
              Open System Settings
            </button>
            <button type="button" className="secondary" onClick={onRefreshPermissions}>
              Recheck
            </button>
          </div>
        </div>
      )}

      {syncError && (
        <div className="alert-banner warning" role="status">
          <div className="alert-banner-body">
            <AlertTriangle size={18} color="var(--warning)" />
            <div>
              <strong>Cloud sync folder unavailable</strong>
              <p>{syncError}</p>
            </div>
          </div>
        </div>
      )}

      {loadIssues.length > 0 && (
        <div className="alert-banner warning" role="status">
          <div className="alert-banner-body">
            <AlertTriangle size={18} color="var(--warning)" />
            <div>
              <strong>
                {loadIssues.length} library file issue
                {loadIssues.length === 1 ? "" : "s"} (original files preserved)
              </strong>
              <p>
                {loadIssues[0].file_name}: {loadIssues[0].error}
              </p>
            </div>
          </div>
        </div>
      )}

      {lastRunError && (
        <div className="alert-banner error" role="alert">
          <div className="alert-banner-body">
            <AlertTriangle size={18} color="var(--error)" />
            <div>
              <strong>Macro execution stopped</strong>
              <p>{lastRunError}</p>
            </div>
          </div>
          <div className="alert-actions">
            <button type="button" className="secondary" onClick={onClearRunError}>
              Dismiss
            </button>
          </div>
        </div>
      )}

      <div className="dashboard">
        <section className="card-panel" aria-label="Macro library list">
          <div className="section-head">
            <div className="section-title">
              <h2>All macros</h2>
              <span className="count-badge">{filtered.length}</span>
            </div>

            <div className="filter-pills" role="group" aria-label="Filter by tag">
              {allTags.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  className={`chip-btn ${activeTag === tag ? "active" : ""}`}
                  onClick={() => setActiveTag(tag)}
                >
                  {tag}
                </button>
              ))}
            </div>
          </div>

          <div className="search-box">
            <Search size={15} />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search macros by name, tag, or shortcut..."
              aria-label="Search macros"
            />
          </div>

          {grouped.length === 0 ? (
            <div className="empty-card">
              <h3>
                {flatMacros.length === 0
                  ? "No macros in this library yet"
                  : "No macros match your filter"}
              </h3>
              <p>
                {flatMacros.length === 0
                  ? "Create your first keyboard or window macro, or inspect a local .json library file before importing."
                  : "Try clearing the search query or switching back to All tags."}
              </p>
              <div className="alert-actions">
                <button type="button" className="primary" onClick={onNewMacro}>
                  <Plus size={15} /> New macro
                </button>
                {flatMacros.length === 0 ? (
                  <button type="button" className="secondary" onClick={onImportLibrary}>
                    Import .json
                  </button>
                ) : (
                  <button
                    type="button"
                    className="secondary"
                    onClick={() => {
                      setQuery("");
                      setActiveTag("All");
                    }}
                  >
                    Clear filter
                  </button>
                )}
              </div>
            </div>
          ) : (
            <div className="macro-list">
              {grouped.map(({ library, items }) => (
                <div key={library.id}>
                  <div className="library-group-head">
                    <span className="eyebrow" style={{ color: "var(--text-muted)" }}>
                      {library.name}
                      {library.source === "imported" ? " · Imported" : ""}
                    </span>
                    <span className="mono">{library.id}.json</span>
                  </div>
                  <div className="macro-list">
                    {items.map((m) => {
                      const isSelected = activeEntry?.macro.id === m.id;
                      const hasWindowStep = m.actions.some(
                        (a) => a.kind === "window_action",
                      );
                      return (
                        <div key={m.id} className="macro-row-wrap">
                          <button
                            type="button"
                            className={`macro-row ${isSelected ? "selected" : ""}`}
                            onClick={() => {
                              setConfirmDeleteId(null);
                              onSelectMacro(m.id);
                            }}
                          >
                            <div className="macro-row-left">
                              <div className="macro-glyph">
                                {hasWindowStep ? (
                                  <Monitor size={16} />
                                ) : (
                                  <Command size={16} />
                                )}
                              </div>
                              <div className="macro-summary">
                                <div className="macro-title-line">
                                  <b>{m.name}</b>
                                </div>
                                <p>
                                  {m.description ||
                                    `${m.actions.length} step${m.actions.length === 1 ? "" : "s"}`}
                                </p>
                                {m.tags.length > 0 && (
                                  <div className="tags">
                                    {m.tags.map((t) => (
                                      <span key={t} className="tag-chip">
                                        {t}
                                      </span>
                                    ))}
                                  </div>
                                )}
                              </div>
                            </div>
                            <kbd>{m.hotkey || "Unassigned"}</kbd>
                          </button>
                          <button
                            type="button"
                            className="icon-button macro-row-edit"
                            title={`Edit ${m.name}`}
                            aria-label={`Edit ${m.name}`}
                            onClick={() => {
                              setConfirmDeleteId(null);
                              onSelectMacro(m.id);
                              onEditMacro(m, library.id, false);
                            }}
                          >
                            <Edit3 size={15} />
                          </button>
                        </div>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          )}

          <div className="list-footer">
            <span>
              {flatMacros.length} macro{flatMacros.length === 1 ? "" : "s"} across{" "}
              {libraries.length} librar{libraries.length === 1 ? "y" : "ies"}
            </span>
            <button type="button" className="secondary" onClick={onCreateLibrary}>
              <FolderPlus size={14} /> New library
            </button>
          </div>
        </section>

        <aside className="card-panel" aria-label="Macro details inspector">
          {activeEntry ? (
            <>
              <div className="detail-head">
                <div>
                  <span className="eyebrow">Macro details</span>
                  <h2>{activeEntry.macro.name}</h2>
                </div>
                <div className="detail-head-actions">
                  <button
                    type="button"
                    className="icon-button"
                    title="Edit macro"
                    aria-label="Edit macro"
                    onClick={() =>
                      onEditMacro(activeEntry.macro, activeEntry.library.id, false)
                    }
                  >
                    <Edit3 size={15} />
                  </button>
                  <button
                    type="button"
                    className="icon-button danger"
                    title="Delete macro"
                    aria-label="Delete macro"
                    onClick={() => setConfirmDeleteId(activeEntry.macro.id)}
                  >
                    <Trash2 size={15} />
                  </button>
                </div>
              </div>

              {confirmDeleteId === activeEntry.macro.id && (
                <div
                  className="alert-banner warning"
                  style={{ marginTop: 12 }}
                  role="alertdialog"
                  aria-label="Confirm macro deletion"
                >
                  <div>
                    <strong>Delete "{activeEntry.macro.name}"?</strong>
                    <p>This removes its shortcut and updates {activeEntry.library.id}.json.</p>
                  </div>
                  <div className="alert-actions">
                    <button
                      type="button"
                      className="secondary"
                      onClick={() => setConfirmDeleteId(null)}
                    >
                      Cancel
                    </button>
                    <button
                      type="button"
                      className="danger-btn"
                      onClick={() => {
                        setConfirmDeleteId(null);
                        onDeleteMacro(activeEntry.macro.id);
                      }}
                    >
                      Delete
                    </button>
                  </div>
                </div>
              )}

              <p className="detail-desc">
                {activeEntry.macro.description ||
                  "No description provided. Review the action sequence below before running."}
              </p>

              <div className="hotkey-box">
                <div className="hotkey-box-meta">
                  <span>Global shortcut</span>
                  <kbd>{activeEntry.macro.hotkey || "Not set"}</kbd>
                </div>
                <button
                  type="button"
                  className="secondary"
                  onClick={() =>
                    onEditMacro(activeEntry.macro, activeEntry.library.id, false)
                  }
                >
                  Edit
                </button>
              </div>

              <button
                type="button"
                className={`primary run-button ${runningMacroId === activeEntry.macro.id ? "running" : ""}`}
                disabled={
                  activeEntry.macro.actions.length === 0 ||
                  runningMacroId === activeEntry.macro.id
                }
                onClick={() => onRunMacro(activeEntry.macro.id)}
              >
                <Play size={15} fill="currentColor" />
                <span>
                  {runningMacroId === activeEntry.macro.id
                    ? "Running..."
                    : "Run macro"}
                </span>
              </button>

              <div className="steps-head">
                <span className="eyebrow" style={{ color: "var(--text-muted)" }}>
                  Action sequence
                </span>
                <span>
                  {activeEntry.macro.actions.length} step
                  {activeEntry.macro.actions.length === 1 ? "" : "s"}
                </span>
              </div>

              {activeEntry.macro.actions.length === 0 ? (
                <div className="empty-card" style={{ padding: "22px 14px" }}>
                  <p>No actions configured yet. Add a step to make this macro runnable.</p>
                </div>
              ) : (
                <div className="steps-list">
                  {activeEntry.macro.actions.map((step, idx) => (
                    <div className="step-row" key={idx}>
                      <div className="step-index-col">
                        <span className="step-no">
                          {String(idx + 1).padStart(2, "0")}
                        </span>
                        {idx + 1 < activeEntry.macro.actions.length && (
                          <span
                            className={`step-dot ${runningMacroId === activeEntry.macro.id ? "live" : ""}`}
                            aria-hidden="true"
                          />
                        )}
                      </div>
                      <div className="step-body">
                        <div className="step-body-top">
                          <b>{actionTitle(step)}</b>
                          {step.kind === "key_press" && <kbd>{step.key}</kbd>}
                          {step.kind === "delay" && (
                            <span className="pill">{step.milliseconds} ms</span>
                          )}
                          {step.kind === "type_text" && (
                            <span className="pill">UTF-8</span>
                          )}
                          {step.kind === "window_action" && (
                            <span className="pill amber">Native window</span>
                          )}
                        </div>
                        {step.kind === "type_text" && (
                          <div className="step-payload code">{step.text}</div>
                        )}
                        {step.kind !== "type_text" && (
                          <div className="step-payload">{actionDetail(step)}</div>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}

              <button
                type="button"
                className="secondary full-width-btn"
                onClick={() =>
                  onEditMacro(activeEntry.macro, activeEntry.library.id, true)
                }
              >
                <Plus size={14} /> Add or edit actions
              </button>

              <div className="detail-footer">
                <div className="safe-device">
                  <ShieldCheck size={15} />
                  <span>
                    {activeEntry.macro.created_by
                      ? `Made on ${activeEntry.macro.created_by}`
                      : "Runs on this device"}
                    {activeEntry.macro.updated_by && ` · edited on ${activeEntry.macro.updated_by}`}
                  </span>
                </div>
                <button
                  type="button"
                  className="secondary"
                  onClick={() => onExportMacro(activeEntry.macro.id)}
                >
                  <Upload size={13} /> Export
                </button>
              </div>
            </>
          ) : (
            <div className="empty-card">
              <h3>Select a macro</h3>
              <p>Choose any macro from the list to inspect its shortcut and steps.</p>
            </div>
          )}
        </aside>
      </div>
    </>
  );
}
