import type { ThemeId } from "./themes";

export type WindowActionKind = "maximize" | "restore" | "move_next_monitor";

export type Action =
  | { kind: "type_text"; text: string }
  | { kind: "key_press"; key: string }
  | { kind: "delay"; milliseconds: number }
  | { kind: "window_action"; action: WindowActionKind };

export interface MacroDef {
  id: string;
  name: string;
  description: string;
  hotkey: string;
  tags: string[];
  actions: Action[];
  /** Switched off: no shortcut and not in the menu bar panel. */
  disabled?: boolean;
  created_by?: string;
  updated_by?: string;
}

export interface UsageCount {
  runs: number;
  failures: number;
  chars: number;
}

export interface StatsReport {
  device_id: string;
  devices: {
    device_id: string;
    device_name: string;
    hours: Record<string, Record<string, UsageCount>>;
    names: Record<string, string>;
    totals?: Record<string, UsageCount>;
  }[];
}

export interface LibraryInfo {
  schema_version?: number;
  id: string;
  name: string;
  author?: string | null;
  version?: string | null;
  updated_at_ms?: number | null;
  macros: MacroDef[];
  source: string;
}

export interface Provider {
  id: string;
  label: string;
  path: string | null;
  exists: boolean;
  running: boolean;
  writable: boolean;
}

export interface ConflictDiffItem {
  macro_id: string;
  name: string;
  status: "unchanged" | "modified" | "added_in_sync" | "only_in_local";
  local_summary: string;
  incoming_summary: string;
}

export interface SyncConflict {
  local_id: string;
  incoming_id: string;
  library_name: string;
  local_macro_count: number;
  incoming_macro_count: number;
  local_updated_at_ms: number | null;
  incoming_updated_at_ms: number | null;
  differences: ConflictDiffItem[];
}

export interface LoadIssue {
  file_name: string;
  location: string;
  error: string;
}

export interface PermissionsStatus {
  host_os: string;
  accessibility: boolean;
  input_monitoring: boolean;
  window_control_supported: boolean;
  guidance: string;
}

export interface Snapshot {
  libraries: LibraryInfo[];
  providers: Provider[];
  selected_provider: string | null;
  sync_path: string | null;
  sync_path_available: boolean;
  sync_error: string | null;
  last_sync_ms: number | null;
  conflicts: SyncConflict[];
  load_issues: LoadIssue[];
  permissions: PermissionsStatus;
  status: string;
  launch_at_login: "on" | "off" | "needs_approval";
  unbound_shortcuts: number;
  shortcuts_paused: boolean;
  theme: ThemeId;
  notifications_enabled: boolean;
  notification_permission:
    | "granted"
    | "denied"
    | "not_determined"
    | "unknown"
    | "system"
    | "unavailable";
  check_updates: boolean;
  install_updates: boolean;
}

export interface UpdateStatus {
  current: string;
  stage: "idle" | "checking" | "up_to_date" | "available" | "downloading" | "ready" | "failed";
  version: string | null;
  notes: string | null;
  message: string | null;
}

export interface ShortcutCollision {
  macro_id: string;
  macro_name: string;
  hotkey: string;
  existing_macro_name: string;
}

export interface UnsupportedActionNote {
  macro_name: string;
  step_index: number;
  kind: string;
}

export interface ImportPreview {
  file_name: string;
  file_path: string;
  valid: boolean;
  parse_error: string | null;
  library: LibraryInfo | null;
  collisions: ShortcutCollision[];
  unsupported_actions: UnsupportedActionNote[];
}

export interface MacroRunEvent {
  macro_id: string;
  name: string;
  ok: boolean;
  message: string;
}

export type NavTab = "Dashboard" | "My Macros" | "Libraries" | "Settings";

export function actionTitle(action: Action): string {
  switch (action.kind) {
    case "type_text":
      return "Type text";
    case "key_press":
      return "Press key";
    case "delay":
      return "Wait";
    case "window_action":
      return "Window control";
  }
}

export function actionDetail(action: Action): string {
  switch (action.kind) {
    case "type_text":
      return action.text;
    case "key_press":
      return action.key;
    case "delay":
      return `${action.milliseconds} ms`;
    case "window_action":
      return action.action.replace(/_/g, " ");
  }
}

export function formatRelativeTime(ms: number | null | undefined): string {
  if (!ms) return "Not synced yet";
  try {
    return new Date(ms).toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return "Recently";
  }
}
