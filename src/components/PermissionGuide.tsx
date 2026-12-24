import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { CheckCircle2 } from "lucide-react";

interface GuideContext {
  accessibility: boolean;
  systemSettingsOpen: boolean;
  authPromptVisible: boolean;
}

const STEPS = [
  "Find MacrosInSync in the list. If it is missing, click + below the list and choose it from Applications",
  "Turn on MacrosInSync, or click Override System Protections",
  "Read and click OK for each prompt, then click Allow Override",
  "Use Touch ID, or click Use Password..., enter your password and click Modify Settings",
];

export function PermissionGuide() {
  const [context, setContext] = useState<GuideContext>({
    accessibility: false,
    systemSettingsOpen: true,
    authPromptVisible: false,
  });
  const [step, setStep] = useState(0);
  const reported = useRef(false);

  useEffect(() => {
    const poll = () => {
      void invoke<GuideContext>("get_permission_guide_context").then((next) => {
        setContext(next);
        if (next.authPromptVisible) setStep(STEPS.length - 1);
        // Tell the main window once, so its status updates by itself.
        if (next.accessibility && !reported.current) void emit("macros-updated");
        reported.current = next.accessibility;
      });
    };
    poll();
    const timer = window.setInterval(poll, 550);
    return () => window.clearInterval(timer);
  }, []);

  return (
    <main className="permission-guide">
      <h1>Allow Accessibility</h1>
      {context.accessibility ? (
        <p className="permission-guide-done">
          <CheckCircle2 size={18} /> Accessibility is on. MacrosInSync can now type your macros.
        </p>
      ) : (
        <ol>
          {STEPS.map((text, index) => (
            <li key={text}>
              <button type="button" className={index === step ? "active" : ""} onClick={() => setStep(index)}>
                <span>{index + 1}</span>
                {text}
              </button>
            </li>
          ))}
        </ol>
      )}
      <footer>
        {!context.accessibility && (
          <button type="button" onClick={() => void invoke("open_permission_guide")}>
            {context.systemSettingsOpen ? "Show the pane again" : "Open System Settings"}
          </button>
        )}
        <button type="button" onClick={() => void invoke("close_permission_guide")}>
          {context.accessibility ? "Done" : "Close"}
        </button>
      </footer>
    </main>
  );
}
