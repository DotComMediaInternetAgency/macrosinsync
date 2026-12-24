import { ReactNode, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { X, Trash2, Pencil } from "lucide-react";

interface ModalProps {
  title: string;
  wide?: boolean;
  onClose: () => void;
  children: ReactNode;
}

/** Open pop-ups, oldest first, so that Escape reaches only the one on top. */
const stack: symbol[] = [];

/**
 * The one pop-up used to confirm, rename and review. A click outside does not
 * close it; only its buttons and Escape do.
 */
export function Modal({ title, wide, onClose, children }: ModalProps) {
  const titleId = useId();
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    const id = Symbol();
    stack.push(id);
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || stack[stack.length - 1] !== id) return;
      event.stopImmediatePropagation();
      close.current();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      stack.splice(stack.indexOf(id), 1);
    };
  }, []);

  // On the body, because a themed card would otherwise clip a fixed overlay.
  return createPortal(
    <div
      className="overlay"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      // React bubbles portal clicks to the parent, which may react to them.
      onClick={(event) => event.stopPropagation()}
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

/**
 * Asks before unsaved changes are thrown away. Close through `requestClose`,
 * and render `prompt` outside the form it guards.
 */
export function useDiscardGuard(dirty: boolean, onClose: () => void) {
  const [asking, setAsking] = useState(false);
  const requestClose = () => (dirty ? setAsking(true) : onClose());
  const prompt = asking ? (
    <Modal title="Discard your changes?" onClose={() => setAsking(false)}>
      <p className="dialog-text">What you entered has not been saved.</p>
      <div className="alert-actions dialog-actions">
        <button type="button" className="secondary" autoFocus onClick={() => setAsking(false)}>
          <Pencil size={14} aria-hidden="true" />
          Keep editing
        </button>
        <button
          type="button"
          className="danger-btn"
          onClick={() => {
            setAsking(false);
            onClose();
          }}
        >
          <Trash2 size={14} aria-hidden="true" />
          Discard
        </button>
      </div>
    </Modal>
  ) : null;
  return { requestClose, prompt };
}
