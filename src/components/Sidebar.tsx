import {
  AlertTriangle,
  BarChart3,
  CheckCircle2,
  Cloud,
  CloudOff,
  Command,
  Library,
  RefreshCw,
  Settings2,
  FolderOpen,
  Trophy,
  Users,
} from "lucide-react";
import logoMark from "../../brand/logo-mark-dark.png";
import { NavTab, formatRelativeTime } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  syncPath: string | null;
  syncAvailable: boolean;
  syncing: boolean;
  lastSyncMs: number | null;
  issueCount: number;
  conflictCount: number;
  onConnectSync: () => void;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  syncPath,
  syncAvailable,
  syncing,
  lastSyncMs,
  issueCount,
  conflictCount,
  onConnectSync,
}: SidebarProps) {
  const [SyncIcon, syncLabel, tone] = !syncPath
    ? [Cloud, "Not syncing", "idle"]
    : syncing
      ? [RefreshCw, "Syncing…", "busy"]
      : !syncAvailable
        ? [CloudOff, "Folder offline", "warn"]
        : conflictCount > 0 || issueCount > 0
          ? [AlertTriangle, "Needs attention", "warn"]
          : [CheckCircle2, "In Sync", "ok"];
  const folderName = syncPath?.split(/[\\/]/).filter(Boolean).pop();

  return (
    <aside className="sidebar" aria-label="Main navigation">
      <div>
        <div className="brand">
          <div className="brand-mark">
            <img src={logoMark} alt="MacrosInSync logo" />
          </div>
          <div>
            <b>MacrosInSync</b>
            <small>Personal automation</small>
          </div>
        </div>

        <nav className="nav-list">
          <button
            type="button"
            className={`nav-item ${activeTab === "Dashboard" ? "active" : ""}`}
            onClick={() => onSelectTab("Dashboard")}
            aria-current={activeTab === "Dashboard" ? "page" : undefined}
          >
            <BarChart3 />
            <span>Dashboard</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "My Macros" ? "active" : ""}`}
            onClick={() => onSelectTab("My Macros")}
            aria-current={activeTab === "My Macros" ? "page" : undefined}
          >
            <Command />
            <span>My Macros</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "Community" ? "active" : ""}`}
            onClick={() => onSelectTab("Community")}
            aria-current={activeTab === "Community" ? "page" : undefined}
          >
            <Users />
            <span>Community</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "Achievements" ? "active" : ""}`}
            onClick={() => onSelectTab("Achievements")}
            aria-current={activeTab === "Achievements" ? "page" : undefined}
          >
            <Trophy />
            <span>Achievements</span>
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "Libraries" ? "active" : ""}`}
            onClick={() => onSelectTab("Libraries")}
            aria-current={activeTab === "Libraries" ? "page" : undefined}
          >
            <Library />
            <span>Libraries</span>
            {conflictCount > 0 && (
              <span className="nav-pill warn" title="Sync conflicts need review">
                {conflictCount}
              </span>
            )}
          </button>

          <button
            type="button"
            className={`nav-item ${activeTab === "Settings" ? "active" : ""}`}
            onClick={() => onSelectTab("Settings")}
            aria-current={activeTab === "Settings" ? "page" : undefined}
          >
            <Settings2 />
            <span>Settings</span>
          </button>
        </nav>
      </div>

      <div className="side-bottom">
        <div className="sync-card">
          <div className={`sync-card-head ${tone}`} role="status">
            <SyncIcon size={16} />
            <span>{syncLabel}</span>
          </div>
          <p title={syncPath ?? undefined}>
            {syncPath
              ? `${folderName} · ${formatRelativeTime(lastSyncMs)}`
              : "Choose a cloud folder to sync your libraries."}
          </p>
          <button type="button" className="subtle-button" onClick={onConnectSync}>
            <FolderOpen size={14} aria-hidden="true" />
            {syncPath ? "Change folder" : "Connect folder"}
          </button>
        </div>
      </div>
    </aside>
  );
}
