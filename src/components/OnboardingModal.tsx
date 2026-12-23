import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Cloud,
  Command,
  Play,
  Plus,
  Share2,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import keycapMonogram from "../../brand/concepts/keycap-monogram/app-icon.iconset/icon_128x128.png";
import macroSequence from "../../brand/concepts/macro-sequence/app-icon.iconset/icon_128x128.png";
import shortcutGrid from "../../brand/concepts/shortcut-grid/app-icon.iconset/icon_128x128.png";
import { NavTab, PermissionsStatus } from "../types";

interface OnboardingModalProps {
  open: boolean;
  permissions: PermissionsStatus;
  syncPath: string | null;
  onClose: () => void;
  onNavigateTab: (tab: NavTab) => void;
  onCreateMacro: () => void;
  onRequestPermission: (kind: string) => void;
}

const TOTAL_STEPS = 5;

export function OnboardingModal({
  open,
  permissions,
  syncPath,
  onClose,
  onNavigateTab,
  onCreateMacro,
  onRequestPermission,
}: OnboardingModalProps) {
  const [step, setStep] = useState(0);

  useEffect(() => {
    if (!open) return;
    setStep(0);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      } else if (e.key === "ArrowRight") {
        setStep((s) => Math.min(TOTAL_STEPS - 1, s + 1));
      } else if (e.key === "ArrowLeft") {
        setStep((s) => Math.max(0, s - 1));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const isMac = permissions.host_os === "macos";

  return (
    <div
      className="overlay"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
    >
      <div
        className="dialog onboarding-dialog"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="dialog-head">
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <span className="pill amber">
              <Sparkles size={12} /> Guided tour · {step + 1} / {TOTAL_STEPS}
            </span>
          </div>
          <button
            type="button"
            className="icon-button"
            aria-label="Close tutorial"
            onClick={onClose}
          >
            <X size={17} />
          </button>
        </div>

        <div key={step} className="onboarding-stage">
          {step === 0 && (
            <div className="onboarding-hero">
              <div className="onboarding-art-frame">
                <img src={keycapMonogram} alt="Keycap Monogram brand mark" />
                <span className="onboarding-art-glow" aria-hidden="true" />
              </div>
              <div className="onboarding-copy">
                <span className="eyebrow">Welcome to Macros in Sync</span>
                <h2 id="onboarding-title">A calm, local-first automation desk</h2>
                <p>
                  Build readable keyboard and window workflows that stay under your control on macOS and Windows. Every macro is stored as inspectable JSON—no hidden background daemons or arbitrary shell scripts.
                </p>
                <div className="onboarding-chips">
                  <span className="pill mint">
                    <ShieldCheck size={12} /> Local execution only
                  </span>
                  <span className="pill">
                    <Command size={12} /> Global shortcuts
                  </span>
                  <span className="pill">
                    <Cloud size={12} /> Folder-based sync
                  </span>
                </div>
              </div>
            </div>
          )}

          {step === 1 && (
            <div className="onboarding-hero">
              <div className="onboarding-art-frame">
                <img src={macroSequence} alt="Macro Sequence keycaps" />
              </div>
              <div className="onboarding-copy">
                <span className="eyebrow">Step 02 · Action sequences & shortcuts</span>
                <h2 id="onboarding-title">Compose sequences, inspect every step</h2>
                <p>
                  Click <strong>+ New macro</strong> anytime to record a modifier shortcut (press <code>Escape</code> to cancel) and stack clear sequential steps. Duplicate shortcuts are flagged before saving.
                </p>
                <div className="onboarding-demo-steps">
                  <div className="onboarding-demo-row">
                    <span className="step-no">01</span>
                    <span>Press key</span>
                    <kbd>Cmd+Shift+F</kbd>
                  </div>
                  <div className="onboarding-demo-row">
                    <span className="step-no">02</span>
                    <span>Wait</span>
                    <span className="pill">150 ms</span>
                  </div>
                  <div className="onboarding-demo-row">
                    <span className="step-no">03</span>
                    <span>Type text / Window control</span>
                    <span className="pill mint">Sequential</span>
                  </div>
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="onboarding-hero">
              <div className="onboarding-art-frame">
                <img src={shortcutGrid} alt="Shortcut Grid keycaps" />
              </div>
              <div className="onboarding-copy">
                <span className="eyebrow">Step 03 · Native OS compatibility</span>
                <h2 id="onboarding-title">Permissions & multi-display window actions</h2>
                <p>
                  {isMac
                    ? "On macOS, simulated typing, global shortcuts, and window controls use native CoreGraphics & Accessibility APIs. Enable Macros in Sync under Privacy & Security → Accessibility."
                    : "On Windows, Macros in Sync uses native Win32 SendInput, EnumDisplayMonitors, ShowWindow, and SetWindowPos—subject to Windows UIPI elevation boundaries."}
                </p>
                <div className="perm-card" style={{ marginTop: 4 }}>
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    {permissions.accessibility ? (
                      <CheckCircle2 size={16} color="var(--mint)" />
                    ) : (
                      <ShieldAlert size={16} color="var(--error)" />
                    )}
                    <span style={{ fontSize: 12 }}>
                      {isMac
                        ? permissions.accessibility
                          ? "macOS Accessibility: Granted"
                          : "macOS Accessibility: Action needed"
                        : "Windows Input & Window Adapter: Ready"}
                    </span>
                  </div>
                  {isMac && !permissions.accessibility && (
                    <button
                      type="button"
                      className="primary"
                      style={{ padding: "6px 10px", fontSize: 11 }}
                      onClick={() => onRequestPermission("accessibility")}
                    >
                      Grant Access
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="onboarding-hero">
              <div className="onboarding-art-frame">
                <img src={keycapMonogram} alt="Keycap Monogram sync mark" />
              </div>
              <div className="onboarding-copy">
                <span className="eyebrow">Step 04 · Cloud folder & conflict safety</span>
                <h2 id="onboarding-title">Sync through your own cloud folder</h2>
                <p>
                  Pick OneDrive, Dropbox, Google Drive, MEGA, or any local folder in <strong>Settings</strong>. Local writes mirror atomically without storing credentials. If two devices edit the same library, both are preserved as a <strong>(sync copy)</strong> with timestamped backups in <strong>Libraries</strong>.
                </p>
                <div className="perm-card" style={{ marginTop: 4 }}>
                  <span style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                    {syncPath
                      ? `Connected folder: ${syncPath}`
                      : "Currently local-only (connect a folder anytime in Settings)."}
                  </span>
                  <button
                    type="button"
                    className="secondary"
                    style={{ padding: "6px 10px", fontSize: 11 }}
                    onClick={() => {
                      onNavigateTab("Settings");
                      onClose();
                    }}
                  >
                    Open Settings
                  </button>
                </div>
              </div>
            </div>
          )}

          {step === 4 && (
            <div className="onboarding-hero">
              <div className="onboarding-art-frame">
                <img src={macroSequence} alt="Macro Sequence run mark" />
              </div>
              <div className="onboarding-copy">
                <span className="eyebrow">Step 05 · Inspect before running</span>
                <h2 id="onboarding-title">Share libraries safely & get started</h2>
                <p>
                  In <strong>Community</strong>, you can export your libraries or inspect shared <code>.json</code> files—seeing author metadata, every action step, and shortcut collisions—before importing. Imported macros never run automatically.
                </p>
                <div className="onboarding-quick-actions">
                  <button
                    type="button"
                    className="primary"
                    onClick={() => {
                      onClose();
                      onCreateMacro();
                    }}
                  >
                    <Plus size={14} /> Create your first macro
                  </button>
                  <button
                    type="button"
                    className="secondary"
                    onClick={() => {
                      onNavigateTab("Community");
                      onClose();
                    }}
                  >
                    <Share2 size={14} /> Inspect a library file
                  </button>
                  <button
                    type="button"
                    className="secondary"
                    onClick={() => {
                      onNavigateTab("My Macros");
                      onClose();
                    }}
                  >
                    <Play size={14} /> Browse starter macros
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        <div className="onboarding-footer">
          <div className="onboarding-dots" role="tablist" aria-label="Tutorial steps">
            {Array.from({ length: TOTAL_STEPS }).map((_, idx) => (
              <button
                key={idx}
                type="button"
                role="tab"
                aria-selected={step === idx}
                aria-label={`Step ${idx + 1}`}
                className={`onboarding-dot ${step === idx ? "active" : ""}`}
                onClick={() => setStep(idx)}
              />
            ))}
          </div>

          <div className="alert-actions">
            <button type="button" className="secondary" onClick={onClose}>
              Skip
            </button>
            {step > 0 && (
              <button
                type="button"
                className="secondary"
                onClick={() => setStep((s) => Math.max(0, s - 1))}
              >
                <ArrowLeft size={14} /> Back
              </button>
            )}
            {step + 1 < TOTAL_STEPS ? (
              <button
                type="button"
                className="primary"
                onClick={() => setStep((s) => Math.min(TOTAL_STEPS - 1, s + 1))}
              >
                Next <ArrowRight size={14} />
              </button>
            ) : (
              <button type="button" className="primary" onClick={onClose}>
                Done
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
