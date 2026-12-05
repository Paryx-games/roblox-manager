import { useId, type ReactNode } from "react";
import { DialogActions, DialogHeader } from "./Dialog";
import { Icon } from "./Icon";
import { Popup } from "./Popup";

type ConfirmModalProps = {
  title: string;
  message: ReactNode;
  confirmLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
  confirmDisabled?: boolean;
  confirmIcon?: string;
  busy?: boolean;
  destructive?: boolean;
};

export function ConfirmModal({
  title,
  message,
  confirmLabel,
  onConfirm,
  onCancel,
  confirmDisabled = false,
  confirmIcon,
  busy = false,
  destructive = false,
}: ConfirmModalProps) {
  const titleId = useId();
  const messageId = useId();
  return (
    <Popup
      className="confirm-modal"
      backdropClassName="confirm-modal-backdrop"
      onClose={onCancel}
      closeOnBackdrop
      role="alertdialog"
      labelledBy={titleId}
      describedBy={messageId}
      busy={busy}
    >
      <DialogHeader id={titleId} title={title} onClose={onCancel} busy={busy} />
      <div id={messageId} className="confirm-modal-message">
        {message}
      </div>
      <DialogActions>
        <button className="account-button" type="button" disabled={busy} onClick={onCancel}>
          Cancel
        </button>
        <button
          className={`account-button ${destructive ? "danger-solid" : "primary"}`}
          type="button"
          disabled={confirmDisabled || busy}
          onClick={onConfirm}
        >
          <Icon name={confirmIcon ?? (destructive ? "delete" : "check")} tone={destructive ? "current-color" : "image"} />
          {confirmLabel}
        </button>
      </DialogActions>
    </Popup>
  );
}
