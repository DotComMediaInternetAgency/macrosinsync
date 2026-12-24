import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { X, Check, Eraser, Play } from "lucide-react";
import { LibraryInfo, MacroDef, MacroRunEvent, showKeys } from "../types";

interface Props {
  libraries: LibraryInfo[];
  /** A macro to run as soon as the pop-up opens. */
  runMacroId?: string | null;
  paused: boolean;
  onResume: () => void;
  onClose: () => void;
}

interface Entry {
  id: number;
  ok: boolean;
  text: string;
}

/** A place to press shortcuts safely and see which macro answered. */
export function ShortcutTesterModal({ libraries, runMacroId, paused, onResume, onClose }: Props) {
  const [text, setText] = useState("");
  const [log, setLog] = useState<Entry[]>([]);
  const field = useRef<HTMLTextAreaElement>(null);
  const macros: MacroDef[] = libraries
    .filter((l) => !l.id.endsWith("-incoming"))
    .flatMap((l) => l.macros);

  const add = (ok: boolean, message: string) =>
    setLog((entries) => [{ id: Date.now() + Math.random(), ok, text: message }, ...entries].slice(0, 8));

  useEffect(() => {
    field.current?.focus();
    if (!isTauri()) return;
    const stop = listen<MacroRunEvent>("macro-executed", ({ payload }) =>
      add(payload.ok, payload.ok ? `Detected: ${payload.message}` : `${payload.name}: ${payload.message}`),
    );
    return () => void stop.then((unlisten) => unlisten());
  }, []);

  const run = (macro: MacroDef) => {
    // The text goes wherever the cursor is, so it has to be back in the field.
    field.current?.focus();
    if (!isTauri()) {
      add(false, "Running needs the desktop app.");
      return;
    }
    invoke("run_macro", { macroId: macro.id })
      .then(() => add(true, `Ran '${macro.name}' from this window`))
      .catch((error) => add(false, `${macro.name}: ${String(error)}`));
  };

  // Delayed so the field has the cursor first, and so it runs only once.
  useEffect(() => {
    const macro = macros.find((m) => m.id === runMacroId);
    if (!macro) return;
    const timer = window.setTimeout(() => run(macro), 250);
    return () => window.clearTimeout(timer);
  }, [runMacroId]);

  // A registered shortcut is taken by the system, so one that arrives here has
  // no macro listening for it.
  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape") {
      onClose();
      return;
    }
    const modifiers = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.metaKey && "Cmd"].filter(Boolean);
    if (!modifiers.length || ["Control", "Alt", "Meta", "Shift"].includes(event.key)) return;
    event.preventDefault();
    const key = event.code.replace(/^(Key|Digit)/, "");
    const combo = [...modifiers, event.shiftKey && "Shift", key].filter(Boolean).join("+");
    add(false, `${showKeys(combo)} reached this window: no active macro shortcut uses it.`);
  };

  return (
    <div className="overlay" onClick={onClose} role="dialog" aria-modal="true" aria-labelledby="tester-title">
      <div className="dialog" onClick={(e) => e.stopPropagation()} onKeyDown={onKeyDown}>
        <div className="dialog-head">
          <div>
            <h2 id="tester-title">Press a shortcut or click one</h2>
          </div>
          <button type="button" className="icon-button" aria-label="Close dialog" onClick={onClose}>
            <X size={17} />
          </button>
        </div>

        {paused && (
          <div className="alert-banner warning" role="alert">
            <div>
              <strong>Shortcuts are paused</strong>
              <p>Pressing one does nothing until they are resumed. Clicking still works.</p>
            </div>
            <div className="alert-actions">
              <button type="button" className="primary" onClick={onResume}>
                <Play size={14} aria-hidden="true" />
                Resume shortcuts
              </button>
            </div>
          </div>
        )}

        <div className="tester-keys">
          {macros.map((m) => (
            <button key={m.id} type="button" className="secondary" onClick={() => run(m)}>
              <kbd>{m.disabled ? "Off" : showKeys(m.hotkey) || "No shortcut"}</kbd> {m.name}
            </button>
          ))}
        </div>

        <textarea
          ref={field}
          className="tester-field"
          rows={5}
          aria-label="Text written by the macro"
          placeholder="The macro's text appears here"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />

        <ul className="tester-log" aria-live="polite">
          {log.length === 0 && <li className="chart-empty">Nothing detected yet.</li>}
          {log.map((entry) => (
            <li key={entry.id} className={entry.ok ? "ok" : "warn"}>
              {entry.text}
            </li>
          ))}
        </ul>

        <div className="alert-actions">
          <button
            type="button"
            className="secondary"
            onClick={() => {
              setText("");
              setLog([]);
              field.current?.focus();
            }}
          >
            <Eraser size={14} aria-hidden="true" />
            Clear
          </button>
          <button type="button" className="primary" onClick={onClose}>
            <Check size={14} aria-hidden="true" />
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
