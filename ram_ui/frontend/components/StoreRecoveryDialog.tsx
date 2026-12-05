import { DialogActions, DialogHeader } from "./Dialog";
import { Popup } from "./Popup";

const phrase = "START OVER";

export function StoreRecoveryDialog({ confirmation, busy, onConfirmationChange, onConfirm, onClose }: {
  confirmation: string;
  busy: boolean;
  onConfirmationChange: (value: string) => void;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Popup className="confirm-modal" backdropClassName="confirm-modal-backdrop" labelledBy="recovery-title" busy={busy} onClose={onClose}>
      <DialogHeader id="recovery-title" title="Create a new account store?" />
      <p className="confirm-modal-message">Your old encrypted store and its existing backup will be preserved as recovery files. Accounts must be re-added to the new store. This does not recover a forgotten password.</p>
      <label className="settings-stack">Type {phrase}<input className="settings-input" value={confirmation} disabled={busy} onChange={(event) => onConfirmationChange(event.target.value)} /></label>
      <DialogActions>
        <button className="account-button" type="button" disabled={busy} onClick={onClose}>Cancel</button>
        <button className="account-button danger-solid" type="button" disabled={busy || confirmation !== phrase} onClick={onConfirm}>{busy ? "Preserving old store..." : "Create new store"}</button>
      </DialogActions>
    </Popup>
  );
}
