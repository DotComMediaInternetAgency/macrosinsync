// Stops a running MacrosInSync, so a build never leaves an old copy running.
// Runs before every bundle build (beforeBuildCommand in tauri.conf.json).

import { execFileSync } from "node:child_process";

const name = "MacrosInSync";
const succeeds = (command, argv) => {
  try {
    execFileSync(command, argv, { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
};
const pause = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

if (process.platform === "win32") {
  // Fails harmlessly when the app is not running.
  succeeds("taskkill", ["/IM", `${name}.exe`, "/T", "/F"]);
} else if (process.platform === "darwin") {
  const running = () => succeeds("pgrep", ["-x", name]);
  if (running()) {
    // Ask it to quit first, and force it only if it is still there after 5 seconds.
    succeeds("osascript", ["-e", `tell application "${name}" to quit`]);
    for (let i = 0; i < 20 && running(); i++) pause(250);
    if (running()) succeeds("pkill", ["-KILL", "-x", name]);
    console.log(`stop-app: stopped ${name}.`);
  }
}
