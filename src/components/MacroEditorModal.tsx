import {
  AlertTriangle,
  AppWindow,
  ArrowDown,
  ArrowUp,
  Clock,
  Keyboard,
  Plus,
  ShieldCheck,
  Trash2,
  Upload,
  Type,
  X,
  Check,
  Eraser,
  Monitor,
  MonitorSmartphone,
  Undo2,
} from "lucide-react";
import {
  type FormEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  useEffect,
  useMemo,
  useState,
} from "react";
import { Action, LibraryInfo, LocalMacros, MacroDef, showKeys, WindowActionKind, withLocal } from "../types";
import { ConfirmDelete, useDiscardGuard } from "./Modal";

interface MacroEditorModalProps {
  open: boolean;
  libraries: LibraryInfo[];
  initialLibraryId: string;
  initialMacro: MacroDef | null;
  local: LocalMacros;
  synced: boolean;
  onClose: () => void;
  onDelete: (macroId: string) => void;
  onExport: (macroId: string) => void;
  onSave: (payload: {
    libraryId: string;
    macroId: string | null;
    name: string;
    description: string;
    hotkey: string;
    localHotkey: string | null;
    tags: string[];
    actions: Action[];
  }) => Promise<void>;
}

function keyEventToChord(e: ReactKeyboardEvent): string | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) {
    return null;
  }
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Cmd");

  let keyName = e.key;
  if (keyName === " ") keyName = "Space";
  else if (keyName === "ArrowUp") keyName = "Up";
  else if (keyName === "ArrowDown") keyName = "Down";
  else if (keyName === "ArrowLeft") keyName = "Left";
  else if (keyName === "ArrowRight") keyName = "Right";
  else if (keyName.length === 1) keyName = keyName.toUpperCase();
  // The numpad is its own set of keys, and Alt or Shift can change what a key writes.
  if (e.code.startsWith("Numpad")) keyName = e.code;
  else if (/^(Key|Digit)/.test(e.code) && !/^[A-Z0-9]$/.test(keyName)) {
    keyName = e.code.replace(/^(Key|Digit)/, "");
  }

  if (parts.length === 0 && !/^F\d{1,2}$/i.test(keyName)) {
    return null;
  }
  parts.push(keyName);
  return parts.join("+");
}

export function MacroEditorModal({
  open,
  libraries,
  initialLibraryId,
  initialMacro,
  local,
  synced,
  onClose,
  onDelete,
  onExport,
  onSave,
}: MacroEditorModalProps) {
  const [libraryId, setLibraryId] = useState(initialLibraryId);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [hotkey, setHotkey] = useState("");
  // This computer's own shortcut; null follows the shared one.
  const [ownHotkey, setOwnHotkey] = useState<string | null>(null);
  const [onlyHere, setOnlyHere] = useState(false);
  const [tagsText, setTagsText] = useState("");
  const [actions, setActions] = useState<Action[]>([]);
  const [recording, setRecording] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  // What the form held when opened, to tell whether anything was changed.
  const [opened, setOpened] = useState("");

  useEffect(() => {
    if (!open) return;
    const start = {
      libraryId: initialLibraryId || libraries[0]?.id || "personal",
      name: initialMacro?.name ?? "",
      description: initialMacro?.description ?? "",
      hotkey: initialMacro?.hotkey ?? "",
      tagsText: initialMacro?.tags.join(", ") ?? "",
      actions: initialMacro?.actions.length
        ? initialMacro.actions.map((a) => ({ ...a }))
        : [{ kind: "type_text", text: "" } as Action],
    };
    setLibraryId(start.libraryId);
    setName(start.name);
    setDescription(start.description);
    setHotkey(start.hotkey);
    const own = initialMacro ? (local[initialMacro.id]?.hotkey ?? null) : null;
    setOwnHotkey(own);
    setOnlyHere(Boolean(initialMacro) && (synced || own !== null));
    setTagsText(start.tagsText);
    setActions(start.actions);
    setOpened(JSON.stringify({ ...start, ownHotkey: own }));
    setRecording(false);
    setError(null);
    setConfirmingDelete(false);
    // Not on `libraries`: a sync in the background must not reset the form.
  }, [open, initialLibraryId, initialMacro]);

  // The same order of keys as `start` above, so that equal forms compare equal.
  const dirty =
    open &&
    JSON.stringify({ libraryId, name, description, hotkey, tagsText, actions, ownHotkey }) !== opened;
  const { requestClose, prompt } = useDiscardGuard(dirty, onClose);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !recording) {
        requestClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, recording, requestClose]);

  const scoped = Boolean(initialMacro) && (synced || ownHotkey !== null);
  const shown = onlyHere ? (ownHotkey ?? hotkey) : hotkey;
  const record = (keys: string) => {
    if (onlyHere) setOwnHotkey(keys === hotkey ? null : keys);
    else setHotkey(keys);
  };

  const duplicateMacro = useMemo(() => {
    const clean = shown.trim().toLowerCase();
    if (!clean) return null;
    for (const lib of onlyHere ? withLocal(libraries, local) : libraries) {
      for (const m of lib.macros) {
        if (initialMacro && m.id === initialMacro.id) continue;
        if (m.hotkey.trim().toLowerCase() === clean) return m;
      }
    }
    return null;
  }, [shown, onlyHere, libraries, local, initialMacro]);

  if (!open) return null;

  const updateAction = (index: number, next: Action) => {
    setActions((prev) => prev.map((a, i) => (i === index ? next : a)));
  };

  const moveAction = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= actions.length) return;
    setActions((prev) => {
      const copy = [...prev];
      [copy[index], copy[target]] = [copy[target], copy[index]];
      return copy;
    });
  };

  const removeAction = (index: number) => {
    setActions((prev) => prev.filter((_, i) => i !== index));
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setError("Macro name is required.");
      return;
    }
    if (duplicateMacro) {
      setError(
        `Shortcut '${showKeys(shown)}' is already bound to "${duplicateMacro.name}".`,
      );
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await onSave({
        libraryId,
        macroId: initialMacro?.id ?? null,
        name: name.trim(),
        description: description.trim(),
        hotkey: hotkey.trim(),
        localHotkey: ownHotkey,
        tags: tagsText
          .split(",")
          .map((t) => t.trim())
          .filter(Boolean),
        actions,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="overlay"
      role="dialog"
      aria-modal="true"
      aria-labelledby="macro-editor-title"
    >
      {prompt}
      <form
        className="dialog"
        onClick={(e) => e.stopPropagation()}
        onSubmit={(e) => void handleSubmit(e)}
      >
        <div className="dialog-head">
          <div>
            <h2 id="macro-editor-title">
              {initialMacro ? `Edit ${initialMacro.name}` : "Create a macro"}
            </h2>
          </div>
          <button
            type="button"
            className="icon-button"
            aria-label="Close dialog"
            onClick={requestClose}
          >
            <X size={17} />
          </button>
        </div>

        <div className="form-grid">
          <label className="field">
            <span>Macro name</span>
            <input
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Quick Bug Triage"
            />
          </label>

          <label className="field">
            <span>Library</span>
            <select
              value={libraryId}
              onChange={(e) => setLibraryId(e.target.value)}
            >
              {libraries.map((lib) => (
                <option key={lib.id} value={lib.id}>
                  {lib.name}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="form-grid">
          <label className="field">
            <span>Description</span>
            <input
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="What does this macro do when triggered?"
            />
          </label>

          <label className="field">
            <span>Tags (comma-separated)</span>
            <input
              value={tagsText}
              onChange={(e) => setTagsText(e.target.value)}
              placeholder="workflow, focus, window"
            />
          </label>
        </div>

        <div
          className={`recorder-box ${recording ? "recording" : ""}`}
          tabIndex={0}
          onKeyDown={(e) => {
            if (!recording) return;
            e.preventDefault();
            e.stopPropagation();
            if (e.key === "Escape") {
              setRecording(false);
              return;
            }
            if (e.key === "Backspace" && !e.ctrlKey && !e.metaKey && !e.altKey) {
              record("");
              setRecording(false);
              return;
            }
            const chord = keyEventToChord(e);
            if (chord) {
              record(chord);
              setRecording(false);
            }
          }}
        >
          <div className="recorder-top">
            <span className="eyebrow" style={{ color: "var(--text-muted)" }}>
              Shortcut
            </span>
            <span>
              {recording
                ? "Press the keys · Escape to cancel"
                : "Modifier + key (e.g. Ctrl+Alt+F)"}
            </span>
          </div>

          <div className="recorder-row">
            <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
              <button
                type="button"
                className={recording ? "primary" : "secondary"}
                onClick={() => setRecording((v) => !v)}
              >
                <Keyboard size={14} />
                <span>{recording ? "Listening..." : "Record shortcut"}</span>
              </button>
              <kbd>{showKeys(shown) || "Unassigned"}</kbd>
              {shown && (
                <button
                  type="button"
                  className="chip-btn"
                  onClick={() => record("")}
                >
                  <Eraser size={14} aria-hidden="true" />
                  Clear
                </button>
              )}
            </div>

            {duplicateMacro && (
              <span className="pill warning">
                <AlertTriangle size={13} />
                Conflicts with "{duplicateMacro.name}"
              </span>
            )}
          </div>

          {scoped && (
            <div className="recorder-scope">
              <div className="segmented" role="group" aria-label="Who the shortcut is for">
                <button type="button" aria-pressed={onlyHere} onClick={() => setOnlyHere(true)}>
                  <Monitor size={14} aria-hidden="true" />
                  This computer
                </button>
                <button type="button" aria-pressed={!onlyHere} onClick={() => setOnlyHere(false)}>
                  <MonitorSmartphone size={14} aria-hidden="true" />
                  Everyone
                </button>
              </div>
              {ownHotkey !== null && (
                <>
                  <span>
                    {onlyHere
                      ? `Everyone else: ${showKeys(hotkey) || "none"}`
                      : `This computer uses ${showKeys(ownHotkey) || "none"}`}
                  </span>
                  <button type="button" className="chip-btn" onClick={() => setOwnHotkey(null)}>
                    <Undo2 size={14} aria-hidden="true" />
                    Use shared shortcut
                  </button>
                </>
              )}
            </div>
          )}
        </div>

        <div>
          <div className="section-head" style={{ marginBottom: 8 }}>
            <span className="eyebrow" style={{ color: "var(--text-muted)" }}>
              Steps ({actions.length} step{actions.length === 1 ? "" : "s"})
            </span>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <button
                type="button"
                className="chip-btn"
                onClick={() =>
                  setActions((prev) => [...prev, { kind: "type_text", text: "" }])
                }
              >
                <Type size={13} /> Type text
              </button>
              <button
                type="button"
                className="chip-btn"
                onClick={() =>
                  setActions((prev) => [...prev, { kind: "key_press", key: "Return" }])
                }
              >
                <Keyboard size={13} /> Press key
              </button>
              <button
                type="button"
                className="chip-btn"
                onClick={() =>
                  setActions((prev) => [...prev, { kind: "delay", milliseconds: 150 }])
                }
              >
                <Clock size={13} /> Wait
              </button>
              <button
                type="button"
                className="chip-btn"
                onClick={() =>
                  setActions((prev) => [
                    ...prev,
                    { kind: "window_action", action: "maximize" },
                  ])
                }
              >
                <AppWindow size={13} /> Window control
              </button>
            </div>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {actions.map((step, idx) => (
              <div className="builder-step" key={idx}>
                <div className="builder-step-head">
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <span className="step-no">{String(idx + 1).padStart(2, "0")}</span>
                    <strong style={{ fontSize: 12 }}>
                      {step.kind === "type_text"
                        ? "Type text"
                        : step.kind === "key_press"
                          ? "Press key"
                          : step.kind === "delay"
                            ? "Wait (ms)"
                            : "Window control"}
                    </strong>
                  </div>
                  <div style={{ display: "flex", gap: 4 }}>
                    <button
                      type="button"
                      className="icon-button"
                      aria-label="Move step up"
                      disabled={idx === 0}
                      onClick={() => moveAction(idx, -1)}
                    >
                      <ArrowUp size={13} />
                    </button>
                    <button
                      type="button"
                      className="icon-button"
                      aria-label="Move step down"
                      disabled={idx + 1 === actions.length}
                      onClick={() => moveAction(idx, 1)}
                    >
                      <ArrowDown size={13} />
                    </button>
                    <button
                      type="button"
                      className="icon-button danger"
                      aria-label="Remove step"
                      onClick={() => removeAction(idx)}
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </div>

                {step.kind === "type_text" && (
                  <label className="field">
                    <textarea
                      value={step.text}
                      onChange={(e) =>
                        updateAction(idx, { kind: "type_text", text: e.target.value })
                      }
                      placeholder="The text to type where your cursor is..."
                    />
                  </label>
                )}

                {step.kind === "key_press" && (
                  <label className="field">
                    <input
                      value={step.key}
                      onChange={(e) =>
                        updateAction(idx, { kind: "key_press", key: e.target.value })
                      }
                      placeholder="e.g. Return, Tab, Cmd+Shift+F, Ctrl+Alt+Right"
                    />
                  </label>
                )}

                {step.kind === "delay" && (
                  <label className="field">
                    <input
                      type="number"
                      min={1}
                      max={30000}
                      value={step.milliseconds}
                      onChange={(e) =>
                        updateAction(idx, {
                          kind: "delay",
                          milliseconds: Math.max(1, Number(e.target.value) || 1),
                        })
                      }
                    />
                  </label>
                )}

                {step.kind === "window_action" && (
                  <label className="field">
                    <select
                      value={step.action}
                      onChange={(e) =>
                        updateAction(idx, {
                          kind: "window_action",
                          action: e.target.value as WindowActionKind,
                        })
                      }
                    >
                      <option value="maximize">Maximize active window</option>
                      <option value="restore">Restore active window</option>
                      <option value="move_next_monitor">Move to next monitor</option>
                    </select>
                  </label>
                )}
              </div>
            ))}

            {actions.length === 0 && (
              <button
                type="button"
                className="secondary"
                onClick={() => setActions([{ kind: "type_text", text: "" }])}
              >
                <Plus size={14} /> Add first action
              </button>
            )}
          </div>
        </div>

        {error && (
          <div className="alert-banner error" role="alert">
            <div className="alert-banner-body">
              <AlertTriangle size={16} color="var(--error)" />
              <span>{error}</span>
            </div>
          </div>
        )}

        {initialMacro?.created_by && (
          <div className="safe-device">
            <ShieldCheck size={15} />
            <span>
              Made on {initialMacro.created_by}
              {initialMacro.updated_by && ` · edited on ${initialMacro.updated_by}`}
            </span>
          </div>
        )}

        <div className="detail-footer" style={{ marginTop: 0 }}>
          <div className="alert-actions">
            {initialMacro && (
              <>
                <button
                  type="button"
                  className="danger-btn"
                  onClick={() => setConfirmingDelete(true)}
                >
                  <Trash2 size={14} /> Delete
                </button>
                <button type="button" className="secondary" onClick={() => onExport(initialMacro.id)}>
                  <Upload size={14} /> Export
                </button>
              </>
            )}
          </div>
          <div className="alert-actions">
            <button type="button" className="secondary" onClick={requestClose}>
              <X size={14} aria-hidden="true" />
              Cancel
            </button>
            <button
              type="submit"
              className="primary"
              disabled={saving || !!duplicateMacro}
            >
              <Check size={14} aria-hidden="true" />
              {saving ? "Saving..." : initialMacro ? "Save changes" : "Create macro"}
            </button>
          </div>
        </div>
      </form>

      {confirmingDelete && initialMacro && (
        <ConfirmDelete
          name={initialMacro.name}
          detail="This removes the macro and its shortcut."
          onCancel={() => setConfirmingDelete(false)}
          onDelete={() => {
            onDelete(initialMacro.id);
            onClose();
          }}
        />
      )}
    </div>
  );
}
