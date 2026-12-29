import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Award,
  Cloud,
  Download,
  FolderPlus,
  HelpCircle,
  Keyboard,
  Plus,
  RefreshCw,
  UserPlus,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { LibrariesView } from "./components/LibrariesView";
import { MacroEditorModal } from "./components/MacroEditorModal";
import { MacroWorkspace } from "./components/MacroWorkspace";
import { ShortcutTesterModal } from "./components/ShortcutTesterModal";
import { OnboardingModal } from "./components/OnboardingModal";
import { SettingsPage, SettingsView } from "./components/SettingsView";
import { DashboardView, Range, RangeTabs } from "./components/DashboardView";
import { Sidebar } from "./components/Sidebar";
import { Modal, useDiscardGuard } from "./components/Modal";
import { CommunityView, TeamDialog } from "./components/Community";
import { AchievementsView } from "./components/Achievements";
import { useSharing } from "./components/Sharing";
import { applyTheme } from "./themes";
import { UpdateBanner, useUpdateStatus } from "./components/UpdateBanner";
import {
  Action,
  ImportPreview,
  LibraryInfo,
  MacroDef,
  MacroRunEvent,
  NavTab,
  Snapshot,
  withLocal,
} from "./types";

const isTauri = () =>
  !!(window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;

const demoLibraries: LibraryInfo[] = [
  {
    schema_version: 1,
    id: "starter",
    name: "Getting started",
    source: "local",
    macros: [
      {
        id: "signoff",
        name: "Email sign-off",
        description: "Types a closing line for an email.",
        hotkey: "Ctrl+Alt+S",
        tags: ["email"],
        actions: [{ kind: "type_text", text: "Best regards," }],
      },
      {
        id: "window-max",
        name: "Maximize active window",
        description: "Expand the active window to fill its current display.",
        hotkey: "Ctrl+Alt+M",
        tags: ["window"],
        actions: [{ kind: "window_action", action: "maximize" }],
      },
      {
        id: "window-next",
        name: "Move to next display",
        description: "Move the active window onto the next connected monitor.",
        hotkey: "Ctrl+Alt+Right",
        tags: ["window", "display"],
        actions: [{ kind: "window_action", action: "move_next_monitor" }],
      },
    ],
  },
];

const initialSnapshot: Snapshot = {
  libraries: demoLibraries,
  local: {},
  providers: [],
  selected_provider: null,
  sync_path: null,
  sync_path_available: false,
  sync_error: null,
  last_sync_ms: null,
  conflicts: [],
  load_issues: [],
  permissions: {
    host_os: "preview",
    accessibility: true,
    input_monitoring: true,
    window_control_supported: false,
    guidance: "Open in the desktop application to check OS permissions.",
  },
  status: "Loading libraries",
  launch_at_login: "off",
  unbound_shortcuts: 0,
  shortcuts_paused: false,
  theme: "keycap",
  notifications_enabled: true,
  notification_permission: "unavailable",
  achievement_notifications: true,
  check_updates: true,
  install_updates: true,
  tray_icon: "still",
};

const ONBOARDING_STORAGE_KEY = "macros-in-sync-onboarding-v1";

const TAB_HEADERS: Record<
  NavTab,
  { title: string; subtitle: string }
> = {
  Dashboard: {
    title: "Dashboard",
    subtitle: "How your macros are used, on this computer and your others.",
  },
  "My Macros": {
    title: "My Macros",
    subtitle: "Shortcuts that type and control windows, on all your computers.",
  },
  Community: {
    title: "Community",
    subtitle: "Your team's encrypted statistics.",
  },
  Achievements: {
    title: "Achievements",
    subtitle: "What you and your team have unlocked, and what is next.",
  },
  Libraries: {
    title: "Libraries",
    subtitle:
      "Your sets of macros. Import, export, rename or delete them here.",
  },
  Settings: {
    title: "Settings",
    subtitle:
      "Startup, appearance, sync, permissions and updates.",
  },
};

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot>(initialSnapshot);
  const [tab, setTab] = useState<NavTab>("Dashboard");
  const [settingsPage, setSettingsPage] = useState<SettingsPage>("general");
  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(
    null,
  );
  // Kept apart from the toast, which the run that earned it would replace.
  const [achievement, setAchievement] = useState<string | null>(null);
  const [lastRunError, setLastRunError] = useState<string | null>(null);
  const update = useUpdateStatus();
  const [syncing, setSyncing] = useState(false);
  const [days, setDays] = useState<Range>(30);
  const [sharing, reloadSharing] = useSharing();
  const [teamDialog, setTeamDialog] = useState<TeamDialog | null>(null);
  const [importPreview, setImportPreview] = useState<ImportPreview | null>(null);

  // Open when set; a macro id also runs that macro inside the pop-up.
  const [tester, setTester] = useState<{ macroId: string | null } | null>(null);
  const [editorState, setEditorState] = useState<{
    open: boolean;
    libraryId: string;
    macro: MacroDef | null;
  }>({ open: false, libraryId: "starter", macro: null });

  const [showNewLibrary, setShowNewLibrary] = useState(false);
  const [newLibraryName, setNewLibraryName] = useState("");
  const [showOnboarding, setShowOnboarding] = useState(() => {
    try {
      return window.localStorage.getItem(ONBOARDING_STORAGE_KEY) !== "seen";
    } catch {
      return true;
    }
  });

  const closeOnboarding = useCallback(() => {
    setShowOnboarding(false);
    try {
      window.localStorage.setItem(ONBOARDING_STORAGE_KEY, "seen");
    } catch {
      // Ignore storage failures in restricted contexts.
    }
  }, []);

  const newLibrary = useDiscardGuard(Boolean(newLibraryName.trim()), () => {
    setNewLibraryName("");
    setShowNewLibrary(false);
  });

  const notify = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
  }, []);

  const refresh = useCallback(async () => {
    if (!isTauri()) {
      setSnapshot((s) => ({
        ...s,
        status: "Preview mode · open in desktop app",
      }));
      return;
    }
    try {
      const next = await invoke<Snapshot>("get_snapshot");
      setSnapshot(next);
    } catch (e) {
      notify(String(e), true);
    }
  }, [notify]);

  useEffect(() => {
    // The starting snapshot is a placeholder; wait for the saved choice.
    if (snapshot !== initialSnapshot) applyTheme(snapshot.theme);
  }, [snapshot]);

  useEffect(() => {
    void refresh();
    if (!isTauri()) return;
    let unlistenUpdate: (() => void) | undefined;
    let unlistenRun: (() => void) | undefined;
    let unlistenTab: (() => void) | undefined;
    let unlistenSync: (() => void) | undefined;
    let syncTimer: number | undefined;

    // A pass takes milliseconds, so it is held long enough to be seen.
    void listen("sync-started", () => {
      setSyncing(true);
      window.clearTimeout(syncTimer);
      syncTimer = window.setTimeout(() => setSyncing(false), 1500);
    }).then((fn) => {
      unlistenSync = fn;
    });

    let unlistenAchievement: (() => void) | undefined;
    let achievementTimer: number | undefined;
    void listen<string>("achievement-unlocked", (event) => {
      setAchievement(event.payload);
      window.clearTimeout(achievementTimer);
      achievementTimer = window.setTimeout(() => setAchievement(null), 8000);
    }).then((fn) => {
      unlistenAchievement = fn;
    });
    void listen("macros-updated", () => void refresh()).then((fn) => {
      unlistenUpdate = fn;
    });
    // The tray's "Check for Updates" asks for that page of Settings.
    void listen<NavTab | "Updates">("navigate-tab", (event) => {
      if (event.payload === "Updates") setSettingsPage("updates");
      setTab(event.payload === "Updates" ? "Settings" : event.payload);
    }).then((fn) => {
      unlistenTab = fn;
    });
    void listen<MacroRunEvent>("macro-executed", (event) => {
      if (event.payload.ok) {
        setLastRunError(null);
        notify(event.payload.message, false);
      } else {
        setLastRunError(event.payload.message);
        notify(event.payload.message, true);
      }
    }).then((fn) => {
      unlistenRun = fn;
    });

    const onFocus = () => {
      void invoke<Snapshot>("refresh_permissions")
        .then(setSnapshot)
        .catch(() => {});
    };
    window.addEventListener("focus", onFocus);

    return () => {
      unlistenUpdate?.();
      unlistenRun?.();
      unlistenTab?.();
      unlistenSync?.();
      unlistenAchievement?.();
      window.clearTimeout(achievementTimer);
      window.clearTimeout(syncTimer);
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh, notify]);

  async function runCommand<T>(
    command: string,
    args?: Record<string, unknown>,
    successMessage?: string,
  ): Promise<T | null> {
    if (!isTauri()) {
      notify("This works in the desktop app only.", true);
      return null;
    }
    try {
      const result = await invoke<T>(command, args);
      if (result && typeof result === "object" && "libraries" in result) {
        setSnapshot(result as unknown as Snapshot);
      }
      if (successMessage) {
        notify(successMessage, false);
      }
      return result;
    } catch (e) {
      const msg = String(e);
      notify(msg, true);
      return null;
    }
  }

  async function handleSaveMacro(payload: {
    libraryId: string;
    macroId: string | null;
    name: string;
    description: string;
    hotkey: string;
    localHotkey: string | null;
    tags: string[];
    actions: Action[];
  }) {
    if (!isTauri()) {
      throw new Error("Saving works in the desktop app only.");
    }
    const next = await invoke<Snapshot>("save_macro", {
      libraryId: payload.libraryId,
      macroId: payload.macroId,
      name: payload.name,
      description: payload.description,
      hotkey: payload.hotkey,
      localHotkey: payload.localHotkey,
      tags: payload.tags,
      actions: payload.actions,
    });
    setSnapshot(next);
    notify(payload.macroId ? "Macro updated" : "Macro created");
  }

  async function handleInspectImport() {
    const preview = await runCommand<ImportPreview | null>("inspect_import_file");
    if (preview) {
      setImportPreview(preview);
      setTab("Libraries");
    }
  }

  async function handleConfirmImport(
    filePath: string,
    stripConflictingHotkeys: boolean,
  ) {
    const next = await runCommand<Snapshot>(
      "confirm_import_library",
      { filePath, stripConflictingHotkeys },
      "Library imported",
    );
    if (next) {
      setImportPreview(null);
    }
  }

  const headerMeta = TAB_HEADERS[tab];
  const here = useMemo(
    () => withLocal(snapshot.libraries, snapshot.local),
    [snapshot.libraries, snapshot.local],
  );
  const statusTone =
    snapshot.permissions.host_os === "macos" && !snapshot.permissions.accessibility
      ? "error"
      : snapshot.conflicts.length > 0 || snapshot.load_issues.length > 0
        ? "warning"
        : "";


  return (
    <main className="shell">
      <Sidebar
        activeTab={tab}
        onSelectTab={setTab}
        syncPath={snapshot.sync_path}
        syncAvailable={snapshot.sync_path_available}
        syncing={syncing}
        lastSyncMs={snapshot.last_sync_ms}
        issueCount={snapshot.load_issues.length}
        conflictCount={snapshot.conflicts.length}
        onConnectSync={() => void runCommand("choose_sync_folder", undefined, "Sync folder updated")}
      />

      <section className="workspace">
        <header className="topbar">
          <div className="crumb">
            <strong>{tab}</strong>
          </div>

          <div className="top-actions">
            <div className={`status-pill ${statusTone}`}>
              <span className="status-dot" aria-hidden="true" />
              <span>{snapshot.status}</span>
            </div>
            <button
              type="button"
              className="secondary"
              onClick={() => setShowOnboarding(true)}
            >
              <HelpCircle size={13} /> Guide
            </button>
          </div>
        </header>

        <div className="content">
          <div className="page-heading">
            <div>
              <h1>{headerMeta.title}</h1>
              <p>{headerMeta.subtitle}</p>
            </div>

            <div className="heading-actions">
              {tab === "Dashboard" && <RangeTabs days={days} onChange={setDays} />}
              {tab === "My Macros" && (
                <>
                  <button type="button" className="secondary" onClick={() => setTester({ macroId: null })}>
                    <Keyboard size={15} /> Test
                  </button>
                  <button type="button" className="secondary" onClick={() => setShowNewLibrary(true)}>
                    <FolderPlus size={15} /> New library
                  </button>
                  <button
                    type="button"
                    className="primary"
                    onClick={() =>
                      setEditorState({
                        open: true,
                        libraryId: snapshot.libraries[0]?.id ?? "personal",
                        macro: null,
                      })
                    }
                  >
                    <Plus size={15} /> New macro
                  </button>
                </>
              )}
              {tab === "Community" && sharing.team && (
                <>
                  <RangeTabs days={days} onChange={setDays} />
                  <button type="button" className="primary" onClick={() => setTeamDialog("invite")}>
                    <UserPlus size={15} /> Invite
                  </button>
                </>
              )}
              {tab === "Libraries" && (
                <>
                  <button type="button" className="secondary" onClick={() => void handleInspectImport()}>
                    <Download size={15} /> Import library
                  </button>
                  <button type="button" className="primary" onClick={() => setShowNewLibrary(true)}>
                    <FolderPlus size={15} /> New library
                  </button>
                </>
              )}
              {tab === "Settings" && settingsPage === "sync" && (
                <button
                  type="button"
                  className="primary"
                  disabled={!snapshot.sync_path}
                  onClick={() => void runCommand("sync_now", undefined, "Sync complete")}
                >
                  <Cloud size={15} /> Sync now
                </button>
              )}
              {tab === "Settings" && settingsPage === "permissions" && (
                <button
                  type="button"
                  className="secondary"
                  onClick={() =>
                    void runCommand("refresh_permissions", undefined, "Permissions refreshed")
                  }
                >
                  <RefreshCw size={15} /> Recheck OS status
                </button>
              )}
              {tab === "Settings" && settingsPage === "updates" && (
                <button
                  type="button"
                  className="secondary"
                  disabled={update?.stage === "checking" || update?.stage === "downloading"}
                  onClick={() => void runCommand("check_for_updates")}
                >
                  <RefreshCw size={15} /> Check now
                </button>
              )}
            </div>
          </div>

          <UpdateBanner status={update} />

          {tab === "Dashboard" && (
            <DashboardView
              days={days}
              libraries={snapshot.libraries}
              synced={Boolean(snapshot.sync_path)}
              onOpenAchievements={() => setTab("Achievements")}
              inTeam={Boolean(sharing.team)}
            />
          )}

          {tab === "Achievements" && <AchievementsView />}

          {tab === "Community" && (
            <CommunityView
              status={sharing}
              reloadStatus={reloadSharing}
              synced={Boolean(snapshot.sync_path)}
              days={days}
              dialog={teamDialog}
              onDialog={setTeamDialog}
            />
          )}

          {tab === "My Macros" && (
            <MacroWorkspace
              libraries={here}
              shortcutsPaused={snapshot.shortcuts_paused}
              onResumeShortcuts={() =>
                void runCommand("set_shortcuts_paused", { paused: false }, "Shortcuts resumed")
              }
              onNewMacro={() =>
                setEditorState({
                  open: true,
                  libraryId: snapshot.libraries[0]?.id ?? "personal",
                  macro: null,
                })
              }
              onEditMacro={(macro, libraryId) =>
                // The editor works on the synced macro, with this computer's choices beside it.
                setEditorState({
                  open: true,
                  libraryId,
                  macro:
                    snapshot.libraries
                      .flatMap((library) => library.macros)
                      .find((m) => m.id === macro.id) ?? macro,
                })
              }
              onDeleteMacro={(macroId) =>
                void runCommand("delete_macro", { macroId }, "Macro deleted")
              }
              onRunMacro={(macroId) => setTester({ macroId })}
              onExportMacro={(macroId) =>
                void runCommand("export_macro", { macroId }, "Macro exported")
              }
              onDuplicateMacro={(macroId) =>
                void runCommand("duplicate_macro", { macroId }, "Macro duplicated")
              }
              onSetMacroEnabled={(macroId, enabled) =>
                void runCommand("set_macro_enabled", { macroId, enabled })
              }
              onImportLibrary={() => void handleInspectImport()}
              permissions={snapshot.permissions}
              onOpenPermissionSettings={(kind) =>
                void runCommand("open_permission_settings", { kind })
              }
              onRefreshPermissions={() =>
                void runCommand("refresh_permissions", undefined, "Permissions refreshed")
              }
              lastRunError={lastRunError}
              onClearRunError={() => setLastRunError(null)}
              syncError={snapshot.sync_error}
              loadIssues={snapshot.load_issues}
            />
          )}

          {tab === "Libraries" && (
            <LibrariesView
              libraries={snapshot.libraries}
              conflicts={snapshot.conflicts}
              onRenameLibrary={(libraryId, name, fileName) =>
                void runCommand("rename_library", { libraryId, name, fileName }, "Library renamed")
              }
              preview={importPreview}
              onConfirmImport={(filePath, stripConflictingHotkeys) =>
                void handleConfirmImport(filePath, stripConflictingHotkeys)
              }
              onDiscardPreview={() => setImportPreview(null)}
              onDeleteLibrary={(libraryId) =>
                void runCommand("delete_library", { libraryId }, "Library removed")
              }
              onExportLibrary={(libraryId) =>
                void runCommand("export_library", { libraryId }, "Library exported")
              }
              onResolveConflict={(localId, incomingId, strategy) =>
                void runCommand(
                  "resolve_sync_conflict",
                  { localId, incomingId, strategy },
                  "Sync conflict resolved",
                )
              }
            />
          )}

          {tab === "Settings" && (
            <SettingsView
              page={settingsPage}
              onSelectPage={setSettingsPage}
              hostOs={snapshot.permissions.host_os}
              launchAtLogin={snapshot.launch_at_login}
              shortcutsPaused={snapshot.shortcuts_paused}
              theme={snapshot.theme}
              onSetTheme={(theme) => void runCommand("set_theme", { theme })}
              notificationsEnabled={snapshot.notifications_enabled}
              notificationPermission={snapshot.notification_permission}
              achievementNotifications={snapshot.achievement_notifications}
              onSetAchievementNotifications={(enabled) =>
                void runCommand("set_achievement_notifications", { enabled })
              }
              trayIcon={snapshot.tray_icon}
              onSetTrayIcon={(style) => void runCommand("set_tray_icon", { style })}
              checkUpdates={snapshot.check_updates}
              installUpdates={snapshot.install_updates}
              update={update}
              onSetLaunchAtLogin={(enabled) =>
                void runCommand("set_launch_at_login", { enabled })
              }
              onOpenLoginItems={() => void runCommand("open_login_items")}
              onSetShortcutsPaused={(paused) =>
                void runCommand("set_shortcuts_paused", { paused })
              }
              onSetNotifications={(enabled) =>
                void runCommand("set_notifications_enabled", { enabled })
              }
              onSetUpdateSettings={(check, install) =>
                void runCommand("set_update_settings", { check, install })
              }
              providers={snapshot.providers}
              selectedProvider={snapshot.selected_provider}
              syncPath={snapshot.sync_path}
              lastSyncMs={snapshot.last_sync_ms}
              permissions={snapshot.permissions}
              onSelectProvider={(providerId) =>
                void runCommand(
                  "select_sync_provider",
                  { providerId },
                  "Connected provider folder",
                )
              }
              onChooseSyncFolder={() =>
                void runCommand(
                  "choose_sync_folder",
                  undefined,
                  "Sync folder connected",
                )
              }
              onClearSyncFolder={() =>
                void runCommand("clear_sync_folder", undefined, "Sync folder disconnected")
              }
              onRequestPermission={(kind) =>
                void runCommand("request_permission", { kind })
              }
              onOpenPermissionSettings={(kind) =>
                void runCommand("open_permission_settings", { kind })
              }
            />
          )}
        </div>
      </section>

      {tester && (
        <ShortcutTesterModal
          libraries={here}
          paused={snapshot.shortcuts_paused}
          onResume={() =>
            void runCommand("set_shortcuts_paused", { paused: false }, "Shortcuts resumed")
          }
          onClose={() => setTester(null)}
          runMacroId={tester.macroId}
        />
      )}

      <MacroEditorModal
        open={editorState.open}
        libraries={snapshot.libraries}
        initialLibraryId={editorState.libraryId}
        initialMacro={editorState.macro}
        local={snapshot.local}
        synced={Boolean(snapshot.sync_path)}
        onDelete={(macroId) => void runCommand("delete_macro", { macroId }, "Macro deleted")}
          onExport={(macroId) => void runCommand("export_macro", { macroId }, "Macro exported")}
          onClose={() => setEditorState((s) => ({ ...s, open: false }))}
        onSave={handleSaveMacro}
      />

      <OnboardingModal
        open={showOnboarding}
        permissions={snapshot.permissions}
        syncPath={snapshot.sync_path}
        onClose={closeOnboarding}
        onNavigateTab={setTab}
        onCreateMacro={() =>
          setEditorState({
            open: true,
            libraryId: snapshot.libraries[0]?.id ?? "personal",
            macro: null,
          })
        }
        onRequestPermission={(kind) =>
          void runCommand("request_permission", { kind })
        }
      />

      {showNewLibrary && (
        <Modal title="Create a library" onClose={newLibrary.requestClose}>
          <form
            className="dialog-form"
            onSubmit={(e) => {
              e.preventDefault();
              if (!newLibraryName.trim()) return;
              void runCommand(
                "create_library",
                { name: newLibraryName.trim() },
                `Created '${newLibraryName.trim()}'`,
              );
              setNewLibraryName("");
              setShowNewLibrary(false);
            }}
          >
            <label className="field">
              <span>Library name</span>
              <input
                autoFocus
                value={newLibraryName}
                onChange={(e) => setNewLibraryName(e.target.value)}
                placeholder="e.g. Engineering workflows"
              />
            </label>
            <div className="alert-actions" style={{ justifyContent: "flex-end" }}>
              <button
                type="button"
                className="secondary"
                onClick={newLibrary.requestClose}
              >
                <X size={14} aria-hidden="true" />
                Cancel
              </button>
              <button
                type="submit"
                className="primary"
                disabled={!newLibraryName.trim()}
              >
                <FolderPlus size={14} aria-hidden="true" />
                Create library
              </button>
            </div>
          </form>
        </Modal>
      )}
      {newLibrary.prompt}

      {achievement && (
        <div className="toast achievement" role="status" aria-live="polite">
          <Award size={16} aria-hidden="true" />
          <span>{achievement}</span>
          <button type="button" aria-label="Dismiss achievement" onClick={() => setAchievement(null)}>
            <X size={15} />
          </button>
        </div>
      )}
      {toast && (
        <div
          className={`toast ${toast.isError ? "error" : ""}`}
          role="status"
          aria-live="polite"
        >
          <span>{toast.text}</span>
          <button
            type="button"
            aria-label="Dismiss notification"
            onClick={() => setToast(null)}
          >
            <X size={15} />
          </button>
        </div>
      )}
    </main>
  );
}
