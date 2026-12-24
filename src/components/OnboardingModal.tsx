import {
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Cloud,
  Command,
  Play,
  Plus,
  Download,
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
                <img src={keycapMonogram} alt="MacrosInSync keycap" />
                <span className="onboarding-art-glow" aria-hidden="true" />
              </div>
              <div className="onboarding-copy">
                <h2 id="onboarding-title">Your macros, on every computer</h2>
                <p>
                  Press a shortcut to type text or move windows, on macOS and Windows. Everything stays on your computers, and a macro can never run programs or scripts.
                </p>
                <div className="onboarding-chips">
                  <span className="pill mint">
                    <ShieldCheck size={12} /> Stays on your computer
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
                <h2 id="onboarding-title">Build a macro step by step</h2>
                <p>
                  Click <strong>New macro</strong>, record a shortcut (<code>Escape</code> cancels) and add steps. They run from top to bottom, and you are warned if a shortcut is already taken.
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
                    <span className="pill mint">In order</span>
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
                <h2 id="onboarding-title">Permission to type and move windows</h2>
                <p>
                  {isMac
                    ? "macOS asks for your permission before an app can type or move windows. Turn on MacrosInSync under Privacy & Security → Accessibility."
                    : "On Windows no setup is needed. Macros cannot type into apps running as administrator."}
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
                        : "Ready to use on Windows"}
                    </span>
                  </div>
                  {isMac && !permissions.accessibility && (
                    <button
                      type="button"
                      className="primary"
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
                <img src={keycapMonogram} alt="MacrosInSync keycap" />
              </div>
              <div className="onboarding-copy">
                <h2 id="onboarding-title">Sync through your own cloud folder</h2>
                <p>
                  Pick OneDrive, Dropbox, Google Drive, MEGA, or any local folder in <strong>Settings</strong>. No account or password is needed. If two computers change the same library, both versions are kept and you choose one in <strong>Libraries</strong>.
                </p>
                <div className="perm-card" style={{ marginTop: 4 }}>
                  <span style={{ fontSize: 12, color: "var(--text-secondary)" }}>
                    {syncPath
                      ? `Connected folder: ${syncPath}`
                      : "Not syncing yet. You can choose a folder any time in Settings."}
                  </span>
                  <button
                    type="button"
                    className="secondary"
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
                <h2 id="onboarding-title">Share libraries safely & get started</h2>
                <p>
                  In <strong>Libraries</strong>, you can export your libraries or import shared <code>.json</code> files, seeing every macro step and shortcut collision first. Imported macros never run automatically.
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
                      onNavigateTab("Libraries");
                      onClose();
                    }}
                  >
                    <Download size={14} /> Import a library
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
