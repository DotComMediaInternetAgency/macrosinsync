import { ReactNode, useEffect, useId } from "react";
import { createPortal } from "react-dom";
import { X, Trash2 } from "lucide-react";

interface ModalProps {
  title: string;
  wide?: boolean;
  onClose: () => void;
  children: ReactNode;
}

/** The one pop-up used to confirm, rename and review. */
export function Modal({ title, wide, onClose, children }: ModalProps) {
  const titleId = useId();

  // Capture, so Escape closes this pop-up only and not one underneath.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [onClose]);

  // On the body, because a themed card would otherwise clip a fixed overlay.
  return createPortal(
    <div
      className="overlay"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      onClick={(event) => {
        // React bubbles portal clicks to the parent, which may be an overlay too.
        event.stopPropagation();
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className={wide ? "dialog" : "dialog dialog-sm"}>
        <div className="dialog-head">
          <h2 id={titleId}>{title}</h2>
          <button type="button" className="icon-button" aria-label="Close dialog" onClick={onClose}>
            <X size={17} />
          </button>
        </div>
        {children}
      </div>
    </div>,
    document.body,
  );
}

interface ConfirmDeleteProps {
  name: string;
  detail: string;
  onCancel: () => void;
  onDelete: () => void;
}

export function ConfirmDelete({ name, detail, onCancel, onDelete }: ConfirmDeleteProps) {
  return (
    <Modal title={`Delete "${name}"?`} onClose={onCancel}>
      <p className="dialog-text">{detail}</p>
      <div className="alert-actions dialog-actions">
        <button type="button" className="secondary" autoFocus onClick={onCancel}>
          <X size={14} aria-hidden="true" />
          Cancel
        </button>
        <button type="button" className="danger-btn" onClick={onDelete}>
          <Trash2 size={14} aria-hidden="true" />
          Delete
        </button>
      </div>
    </Modal>
  );
}
