import {
  Cloud,
  FolderOpen,
  Monitor,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Unlink,
} from "lucide-react";
import {
  PermissionsStatus,
  Provider,
  Snapshot,
  UpdateStatus,
  formatRelativeTime,
} from "../types";
import { THEMES, ThemeId } from "../themes";
import { describeUpdate } from "./UpdateBanner";

const PAGES = [
  ["general", "General"],
  ["appearance", "Appearance"],
  ["sync", "Sync"],
  ["permissions", "Permissions"],
  ["updates", "Updates"],
] as const;

export type SettingsPage = (typeof PAGES)[number][0];

interface SettingsViewProps {
  page: SettingsPage;
  onSelectPage: (page: SettingsPage) => void;
  providers: Provider[];
  selectedProvider: string | null;
  syncPath: string | null;
  lastSyncMs: number | null;
  permissions: PermissionsStatus;
  onSelectProvider: (providerId: string) => void;
  onChooseSyncFolder: () => void;
  onClearSyncFolder: () => void;
  onSyncNow: () => void;
  onRequestPermission: (kind: string) => void;
  onOpenPermissionSettings: (kind: string) => void;
  onRefreshPermissions: () => void;
  hostOs: string;
  theme: ThemeId;
  onSetTheme: (theme: ThemeId) => void;
  launchAtLogin: Snapshot["launch_at_login"];
  shortcutsPaused: boolean;
  notificationsEnabled: boolean;
  notificationPermission: Snapshot["notification_permission"];
  checkUpdates: boolean;
  installUpdates: boolean;
  update: UpdateStatus | null;
  onSetLaunchAtLogin: (enabled: boolean) => void;
  onOpenLoginItems: () => void;
  onSetShortcutsPaused: (paused: boolean) => void;
  onSetNotifications: (enabled: boolean) => void;
  onSetUpdateSettings: (check: boolean, install: boolean) => void;
  onCheckForUpdates: () => void;
}

export function SettingsView({
  page,
  onSelectPage,
  providers,
  selectedProvider,
  syncPath,
  lastSyncMs,
  permissions,
  onSelectProvider,
  onChooseSyncFolder,
  onClearSyncFolder,
  onSyncNow,
  onRequestPermission,
  onOpenPermissionSettings,
  onRefreshPermissions,
  hostOs,
  theme,
  onSetTheme,
  launchAtLogin,
  shortcutsPaused,
  notificationsEnabled,
  notificationPermission,
  checkUpdates,
  installUpdates,
  update,
  onSetLaunchAtLogin,
  onOpenLoginItems,
  onSetShortcutsPaused,
  onSetNotifications,
  onSetUpdateSettings,
  onCheckForUpdates,
}: SettingsViewProps) {
  const isMac = permissions.host_os === "macos";

  return (
    <div className="settings-layout">
      <nav className="settings-nav" aria-label="Settings pages">
        {PAGES.map(([id, label]) => (
          <button
            key={id}
            type="button"
            className={`nav-item ${page === id ? "active" : ""}`}
            aria-current={page === id ? "page" : undefined}
            onClick={() => onSelectPage(id)}
          >
            {label}
          </button>
        ))}
      </nav>
      <div className="settings-page">

        {page === "sync" && (
        <section className="card-panel" aria-label="Cloud folder mirroring">
          <span className="eyebrow">Cloud folder</span>
          <h2 style={{ margin: "4px 0 8px", fontSize: 18 }}>Local Folder Mirroring</h2>
          <p style={{ margin: 0, fontSize: 12, color: "var(--text-secondary)", lineHeight: 1.55 }}>
            Mirrors library JSON files into a local folder maintained by your desktop cloud client. MacrosInSync never stores provider credentials.
          </p>

          <div className="provider-list">
            {providers.map((p) => {
              const inUse = selectedProvider === p.id;
              return (
                <div className="provider-row" key={p.id}>
                  <div className={`provider-dot ${p.exists ? "found" : ""}`} />
                  <div className="provider-meta">
                    <div className="provider-meta-top">
                      <strong style={{ fontSize: 13 }}>{p.label}</strong>
                      <span className={`pill ${p.exists ? "mint" : ""}`}>
                        {p.exists ? "Detected" : "Not found"}
                      </span>
                      {p.running && <span className="pill mint">Client running</span>}
                      {p.exists && !p.writable && (
                        <span className="pill warning">Read-only</span>
                      )}
                    </div>
                    <small>{p.path ?? `No local ${p.label} directory detected`}</small>
                  </div>
                  {p.exists &&
                    (inUse ? (
                      <span className="pill amber">In use</span>
                    ) : (
                      <button
                        type="button"
                        className="secondary"
                        onClick={() => onSelectProvider(p.id)}
                      >
                        Use folder
                      </button>
                    ))}
                </div>
              );
            })}
          </div>

          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 10,
              flexWrap: "wrap",
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
              <button type="button" className="secondary" onClick={onChooseSyncFolder}>
                <FolderOpen size={14} /> Choose another folder
              </button>
              {syncPath && (
                <button type="button" className="secondary" onClick={onClearSyncFolder}>
                  <Unlink size={14} /> Disconnect
                </button>
              )}
            </div>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                {syncPath ? `Synced ${formatRelativeTime(lastSyncMs)}` : "Local only"}
              </span>
              <button
                type="button"
                className="primary"
                disabled={!syncPath}
                onClick={onSyncNow}
              >
                <Cloud size={14} /> Sync now
              </button>
            </div>
          </div>
        </section>
        )}

        {page === "permissions" && (
        <section className="card-panel" aria-label="Permissions and safety">
          <span className="eyebrow">Permissions & safety</span>
          <h2 style={{ margin: "4px 0 8px", fontSize: 18 }}>
            OS Input & Safety Invariants
          </h2>
          <p style={{ margin: 0, fontSize: 12, color: "var(--text-secondary)", lineHeight: 1.55 }}>
            Global shortcuts, text playback, and active-window controls rely on native OS permissions.
          </p>

          {isMac ? (
            <>
              <div className="perm-card">
                <div>
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <strong style={{ fontSize: 13 }}>macOS Accessibility</strong>
                    <span
                      className={`pill ${permissions.accessibility ? "mint" : "error"}`}
                    >
                      {permissions.accessibility ? "Granted" : "Required"}
                    </span>
                  </div>
                  <p style={{ margin: "4px 0 0", fontSize: 11, color: "var(--text-muted)" }}>
                    Required for CGEvent keyboard injection and window management.
                  </p>
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <button
                    type="button"
                    className={permissions.accessibility ? "secondary" : "primary"}
                    onClick={() => onRequestPermission("accessibility")}
                  >
                    {permissions.accessibility ? "Open Settings" : "Grant Access"}
                  </button>
                </div>
              </div>

              <div className="perm-card">
                <div>
                  <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <strong style={{ fontSize: 13 }}>Input Monitoring</strong>
                    <span
                      className={`pill ${permissions.input_monitoring ? "mint" : "amber"}`}
                    >
                      {permissions.input_monitoring ? "Granted" : "Optional"}
                    </span>
                  </div>
                  <p style={{ margin: "4px 0 0", fontSize: 11, color: "var(--text-muted)" }}>
                    Helps macOS route low-level shortcut listeners across protected apps.
                  </p>
                </div>
                <button
                  type="button"
                  className="secondary"
                  onClick={() => onOpenPermissionSettings("input_monitoring")}
                >
                  Open Settings
                </button>
              </div>
            </>
          ) : (
            <div className="perm-card">
              <div>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <strong style={{ fontSize: 13 }}>Windows SendInput & Window Control</strong>
                  <span className="pill mint">Active</span>
                </div>
                <p style={{ margin: "4px 0 0", fontSize: 11, color: "var(--text-muted)" }}>
                  {permissions.guidance}
                </p>
              </div>
            </div>
          )}

          <div
            style={{
              marginTop: 10,
              display: "flex",
              justifyContent: "flex-end",
            }}
          >
            <button
              type="button"
              className="secondary"
              onClick={onRefreshPermissions}
            >
              <RefreshCw size={13} /> Recheck OS status
            </button>
          </div>

          <div className="invariant-box">
            <span className="eyebrow" style={{ color: "var(--text-muted)" }}>
              Safety invariants
            </span>
            <div className="invariant-row">
              <ShieldCheck size={15} />
              <span>Imported macros are inspectable JSON data, not executable scripts.</span>
            </div>
            <div className="invariant-row">
              <ShieldAlert size={15} />
              <span>Arbitrary shell command execution is disabled by design.</span>
            </div>
            <div className="invariant-row">
              <Monitor size={15} />
              <span>
                Window controls use native {isMac ? "CGDisplay / Accessibility" : "Win32 ShowWindow / SetWindowPos"} adapters.
              </span>
            </div>
          </div>
        </section>
        )}

        {page === "appearance" && (
        <section className="card-panel" aria-label="Appearance">
          <span className="eyebrow">Appearance</span>
          <h2 className="panel-title">Theme</h2>
          <div className="theme-grid" role="radiogroup" aria-label="Theme">
            {THEMES.map((option) => (
              <button
                key={option.id}
                type="button"
                role="radio"
                aria-checked={theme === option.id}
                className={`theme-card ${theme === option.id ? "active" : ""}`}
                onClick={() => onSetTheme(option.id)}
              >
                <span className="theme-swatch" aria-hidden="true">
                  {option.swatch.map((color) => (
                    <i key={color} style={{ background: color }} />
                  ))}
                </span>
                <strong>{option.label}</strong>
                <small>{option.note}</small>
              </button>
            ))}
          </div>
        </section>
        )}

        {page === "general" && (
        <section className="card-panel" aria-label="Startup and background">
          <span className="eyebrow">General</span>
          <h2 style={{ margin: "4px 0 8px", fontSize: 18 }}>Startup & Background</h2>

          <label className="setting-row">
            <span>
              <strong>Launch at login</strong>
              <small>Starts hidden in the menu bar or notification area.</small>
            </span>
            <input
              type="checkbox"
              checked={launchAtLogin === "on"}
              onChange={(event) => onSetLaunchAtLogin(event.target.checked)}
            />
          </label>
          {launchAtLogin === "needs_approval" && (
            <div className="perm-card">
              <span>Switched off in system settings.</span>
              <button type="button" className="secondary" onClick={onOpenLoginItems}>
                Open Settings
              </button>
            </div>
          )}

          <label className="setting-row">
            <span>
              <strong>Pause shortcuts</strong>
              <small>Releases every global shortcut until you resume.</small>
            </span>
            <input
              type="checkbox"
              checked={shortcutsPaused}
              onChange={(event) => onSetShortcutsPaused(event.target.checked)}
            />
          </label>

          <label className="setting-row">
            <span>
              <strong>Notifications</strong>
              <small>
                {notificationPermission === "denied"
                  ? "Blocked in system settings."
                  : hostOs === "windows"
                    ? "Failed macros and sync conflicts. Also controlled in Windows Settings."
                    : "Failed macros, lost permission and sync conflicts."}
              </small>
            </span>
            <input
              type="checkbox"
              checked={notificationsEnabled}
              onChange={(event) => onSetNotifications(event.target.checked)}
            />
          </label>
        </section>
        )}

        {page === "updates" && (
        <section className="card-panel" aria-label="Updates">
          <span className="eyebrow">Updates</span>
          <h2 style={{ margin: "4px 0 8px", fontSize: 18 }}>
            {update ? `Version ${update.current}` : "Updates"}
          </h2>

          <label className="setting-row">
            <span>
              <strong>Check for updates</strong>
              <small>Shortly after launch and every 6 hours.</small>
            </span>
            <input
              type="checkbox"
              checked={checkUpdates}
              onChange={(event) => onSetUpdateSettings(event.target.checked, installUpdates)}
            />
          </label>
          <label className="setting-row">
            <span>
              <strong>Install automatically</strong>
              <small>Downloads and verifies in the background.</small>
            </span>
            <input
              type="checkbox"
              checked={installUpdates}
              onChange={(event) => onSetUpdateSettings(checkUpdates, event.target.checked)}
            />
          </label>

          <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
            <button
              type="button"
              className="secondary"
              disabled={update?.stage === "checking" || update?.stage === "downloading"}
              onClick={onCheckForUpdates}
            >
              <RefreshCw size={13} /> Check now
            </button>
            <span role="status" style={{ fontSize: 11, color: "var(--text-muted)" }}>
              {update ? describeUpdate(update) : ""}
            </span>
          </div>
        </section>
        )}
      </div>
    </div>
  );
}
