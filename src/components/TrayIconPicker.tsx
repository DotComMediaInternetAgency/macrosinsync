import { useEffect, useState } from "react";
import stillMac from "../../brand/concepts/keycap-monogram/menubar-template-44.png";
import stillWindows from "../../brand/concepts/keycap-monogram/tray-windows-32.png";

const FRAMES = import.meta.glob<string>("../../brand/tray-animations/*/*.png", {
  eager: true,
  import: "default",
});
const FRAME_COUNT = 8;

/** Ids match the Rust frame table written by brand/tray-animations/generate.py. */
const STYLES = [
  ["still", "Still keycap", "The usual icon, no movement"],
  ["keycap-tap", "Keycap tap", "Pressed like a real key"],
  ["keycap-legs", "Keycap on the run", "Grows legs and legs it"],
  ["runner", "Running man", "Sprints while your macro types"],
  ["dancer", "Dancing man", "A victory dance"],
  ["cat", "Keyboard cat", "Hammers the keys for you"],
  ["hamster", "Hamster wheel", "The engine behind every macro"],
  ["ghost", "Ghost writer", "Text appears. Nobody typed it."],
  ["robot", "Desk robot", "No coffee breaks"],
  ["octopus", "Octo-typist", "More arms, fewer typos"],
  ["rocket", "Rocket", "For very long snippets"],
] as const;

interface TrayIconPickerProps {
  isMac: boolean;
  selected: string;
  onSelect: (style: string) => void;
}

export function TrayIconPicker({ isMac, selected, onSelect }: TrayIconPickerProps) {
  const [frame, setFrame] = useState(0);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const timer = window.setInterval(() => setFrame((n) => (n + 1) % FRAME_COUNT), 100);
    return () => window.clearInterval(timer);
  }, []);

  const picture = (id: string, pose: string) =>
    FRAMES[`../../brand/tray-animations/${id}/${isMac ? "mac" : "win"}-${pose}.png`];

  return (
    <section className="card-panel" aria-label={isMac ? "Menu bar icon" : "Tray icon"}>
      <h2 className="panel-title">{isMac ? "Menu bar icon" : "Tray icon"}</h2>
      <p style={{ margin: 0, fontSize: 12, color: "var(--text-secondary)" }}>
        Each card shows the normal state, then how it moves while a macro runs. Click one to see it play in the {isMac ? "menu bar" : "notification area"}.
      </p>
      <div className="theme-grid" role="radiogroup" aria-label={isMac ? "Menu bar icon" : "Tray icon"}>
        {STYLES.map(([id, label, note]) => (
          <button
            key={id}
            type="button"
            role="radio"
            aria-checked={selected === id}
            className={`theme-card ${selected === id ? "active" : ""}`}
            onClick={() => onSelect(id)}
          >
            <span className={`tray-preview ${isMac ? "template" : ""}`} aria-hidden="true">
              {id === "still" ? (
                <img src={isMac ? stillMac : stillWindows} alt="" />
              ) : (
                <>
                  <img src={picture(id, "rest")} alt="" />
                  <img src={picture(id, String(frame))} alt="" />
                </>
              )}
            </span>
            <strong>{label}</strong>
            <small>{note}</small>
          </button>
        ))}
      </div>
    </section>
  );
}
