import { BarChart3, Cloud, Command, Library, Settings2, Share2 } from "lucide-react";
import logoMark from "../../brand/logo-mark-dark.png";
import { NavTab } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  syncPath: string | null;
  conflictCount: number;
  onConnectSync: () => void;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  syncPath,
  conflictCount,
  onConnectSync,
}: SidebarProps) {
  return (
    <aside className="sidebar" aria-label="Workspace navigation">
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

        <div className="nav-label">Workspace</div>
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
            className={`nav-item ${activeTab === "Community" ? "active" : ""}`}
            onClick={() => onSelectTab("Community")}
            aria-current={activeTab === "Community" ? "page" : undefined}
          >
            <Share2 />
            <span>Community</span>
            <span className="nav-pill">Preview</span>
          </button>
        </nav>
      </div>

      <div className="side-bottom">
        <div className="sync-card">
          <div className="sync-card-head">
            <Cloud size={16} />
            <span>Library sync</span>
          </div>
          <p>{syncPath ?? "Choose a cloud folder to sync your libraries."}</p>
          <button type="button" className="subtle-button" onClick={onConnectSync}>
            {syncPath ? "Change folder" : "Connect folder"}
          </button>
        </div>

        <button
          type="button"
          className={`nav-item ${activeTab === "Settings" ? "active" : ""}`}
          onClick={() => onSelectTab("Settings")}
          aria-current={activeTab === "Settings" ? "page" : undefined}
        >
          <Settings2 />
          <span>Settings</span>
        </button>
      </div>
    </aside>
  );
}
