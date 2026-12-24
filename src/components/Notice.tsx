import { ReactNode } from "react";
import { AlertCircle, AlertTriangle, CheckCircle2, Info, LoaderCircle, type LucideIcon } from "lucide-react";

export type NoticeTone = "success" | "info" | "warning" | "error";

const ICONS: Record<NoticeTone, LucideIcon> = {
  success: CheckCircle2,
  info: Info,
  warning: AlertTriangle,
  error: AlertCircle,
};

interface NoticeProps {
  tone: NoticeTone;
  title?: ReactNode;
  children?: ReactNode;
  /** Buttons, on the same line as the message. */
  actions?: ReactNode;
  icon?: LucideIcon;
  /** Shows a spinner while something is under way. */
  busy?: boolean;
}

/** Every message shown inside a page or pop-up. */
export function Notice({ tone, title, children, actions, icon, busy }: NoticeProps) {
  const Icon = busy ? LoaderCircle : (icon ?? ICONS[tone]);
  return (
    <div className={`notice ${tone}`} role={tone === "error" ? "alert" : "status"}>
      <span className="notice-icon" aria-hidden="true">
        <Icon size={17} className={busy ? "spin" : undefined} />
      </span>
      <div className="notice-text">
        {title && <strong>{title}</strong>}
        {children && <div>{children}</div>}
      </div>
      {actions && <div className="alert-actions">{actions}</div>}
    </div>
  );
}
