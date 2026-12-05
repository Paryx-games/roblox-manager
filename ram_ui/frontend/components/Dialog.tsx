import type { ReactNode } from "react";
import { Icon } from "./Icon";

export function DialogHeader({ id, title, onClose, busy = false }: { id: string; title: ReactNode; onClose?: () => void; busy?: boolean }) {
  return (
    <div className="confirm-modal-header">
      <h2 id={id}>{title}</h2>
      {onClose && (
        <button className="icon-button" type="button" aria-label="Close" data-tip="Close" disabled={busy} onClick={onClose}>
          <Icon name="close" />
        </button>
      )}
    </div>
  );
}

export function DialogActions({ children }: { children: ReactNode }) {
  return <div className="confirm-modal-actions">{children}</div>;
}
