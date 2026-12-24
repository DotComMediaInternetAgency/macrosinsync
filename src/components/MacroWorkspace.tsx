import {
  AlertTriangle,
  Command,
  Copy,
  Edit3,
  Layers,
  Monitor,
  Play,
  Plus,
  Search,
  Tag,
  ShieldAlert,
  Trash2,
  Upload,
} from "lucide-react";
import { useMemo, useState } from "react";
import {
  LibraryInfo,
  LoadIssue,
  MacroDef,
  PermissionsStatus,
  actionTitle,
} from "../types";

interface MacroWorkspaceProps {
  libraries: LibraryInfo[];
  onNewMacro: () => void;
  shortcutsPaused: boolean;
  onResumeShortcuts: () => void;
  onEditMacro: (macro: MacroDef, libraryId: string) => void;
  onDeleteMacro: (macroId: string) => void;
  onRunMacro: (macroId: string) => void;
  onExportMacro: (macroId: string) => void;
  onDuplicateMacro: (macroId: string) => void;
  onSetMacroEnabled: (macroId: string, enabled: boolean) => void;
  onImportLibrary: () => void;
  permissions: PermissionsStatus;
  onOpenPermissionSettings: (kind: string) => void;
  onRefreshPermissions: () => void;
  lastRunError: string | null;
  onClearRunError: () => void;
  syncError: string | null;
  loadIssues: LoadIssue[];
}

/** The start of what a macro types, or its step names. */
function preview(macro: MacroDef) {
  const text = macro.actions.find((a) => a.kind === "type_text");
  if (text?.kind === "type_text" && text.text.trim()) return text.text;
  return macro.description || macro.actions.map(actionTitle).join(", ");
}

export function MacroWorkspace({
  libraries,
  onNewMacro,
  shortcutsPaused,
  onResumeShortcuts,
  onEditMacro,
  onDeleteMacro,
  onRunMacro,
  onExportMacro,
  onDuplicateMacro,
  onSetMacroEnabled,
  onImportLibrary,
  permissions,
  onOpenPermissionSettings,
  onRefreshPermissions,
  lastRunError,
  onClearRunError,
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

      {shortcutsPaused && (
        <div className="alert-banner warning" role="status">
          <div className="alert-banner-body">
            <AlertTriangle size={18} color="var(--warning)" />
            <div>
              <strong>Shortcuts are paused</strong>
              <p>Pressing a macro's keys types nothing until you resume them.</p>
            </div>
          </div>
          <div className="alert-actions">
            <button type="button" className="primary" onClick={onResumeShortcuts}>
              Resume shortcuts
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
                  {tag === "All" ? <Layers size={13} /> : <Tag size={13} />}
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
                  ? "Create your first keyboard or window macro, or import a library file."
                  : "Try clearing the search query or switching back to All tags."}
              </p>
              <div className="alert-actions">
                <button type="button" className="primary" onClick={onNewMacro}>
                  <Plus size={15} /> New macro
                </button>
                {flatMacros.length === 0 ? (
                  <button type="button" className="secondary" onClick={onImportLibrary}>
                    Import library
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
                  </div>
                  <div className="macro-list">
                    {items.map((m) => {
                      const hasWindowStep = m.actions.some(
                        (a) => a.kind === "window_action",
                      );
                      return (
                        <div key={m.id} className={`macro-row-wrap ${m.disabled ? "off" : ""}`}>
                          <button
                            type="button"
                            className="macro-row"
                            onClick={() => {
                              setConfirmDeleteId(null);
                              onEditMacro(m, library.id);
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
                                  {m.disabled && <span className="pill">Off</span>}
                                </div>
                                <p className="macro-preview">{preview(m)}</p>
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
                          <div className="macro-row-actions">
                            <button
                              type="button"
                              className="icon-button"
                              title={`Run ${m.name}`}
                              aria-label={`Run ${m.name}`}
                              disabled={m.actions.length === 0}
                              onClick={() => onRunMacro(m.id)}
                            >
                              <Play size={15} />
                            </button>
                            <button
                              type="button"
                              className="icon-button"
                              title={`Edit ${m.name}`}
                              aria-label={`Edit ${m.name}`}
                              onClick={() => {
                                setConfirmDeleteId(null);
                                onEditMacro(m, library.id);
                              }}
                            >
                              <Edit3 size={15} />
                            </button>
                            <button
                              type="button"
                              className="icon-button"
                              title={`Duplicate ${m.name}`}
                              aria-label={`Duplicate ${m.name}`}
                              onClick={() => onDuplicateMacro(m.id)}
                            >
                              <Copy size={15} />
                            </button>
                            <button
                              type="button"
                              className="icon-button"
                              title={`Export ${m.name}`}
                              aria-label={`Export ${m.name}`}
                              onClick={() => onExportMacro(m.id)}
                            >
                              <Upload size={15} />
                            </button>
                            <button
                              type="button"
                              className="icon-button danger"
                              title={`Delete ${m.name}`}
                              aria-label={`Delete ${m.name}`}
                              onClick={() => setConfirmDeleteId(m.id)}
                            >
                              <Trash2 size={15} />
                            </button>
                          </div>
                          <button
                            type="button"
                            role="switch"
                            aria-checked={!m.disabled}
                            aria-label={`${m.name} on`}
                            title={m.disabled ? "Off: its shortcut does nothing" : "On"}
                            className="switch"
                            onClick={() => onSetMacroEnabled(m.id, !!m.disabled)}
                          />
                          {confirmDeleteId === m.id && (
                            <div
                              className="alert-banner warning"
                              role="alertdialog"
                              aria-label="Confirm macro deletion"
                            >
                              <div>
                                <strong>Delete "{m.name}"?</strong>
                                <p>This removes the macro and its shortcut.</p>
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
                                    onDeleteMacro(m.id);
                                  }}
                                >
                                  Delete
                                </button>
                              </div>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          )}

        </section>
    </>
  );
}
