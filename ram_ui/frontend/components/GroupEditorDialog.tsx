import { ColorField } from "./ColorField";
import { DialogActions, DialogHeader } from "./Dialog";
import { Popup } from "./Popup";

export type GroupEditorState = {
  originalName: string | null;
  name: string;
  color: string;
};

export function GroupEditorDialog({ editor, busy, onChange, onSave, onClose }: {
  editor: GroupEditorState;
  busy: boolean;
  onChange: (editor: GroupEditorState) => void;
  onSave: () => void;
  onClose: () => void;
}) {
  return (
    <Popup className="group-editor" backdropClassName="group-editor-backdrop" labelledBy="group-editor-title" onClose={onClose} busy={busy}>
      <DialogHeader id="group-editor-title" title={editor.originalName ? "Edit group" : "Create group"} onClose={onClose} busy={busy} />
      <label className="group-editor-field">
        <span>Group name</span>
        <input value={editor.name} onChange={(event) => onChange({ ...editor, name: event.target.value })} maxLength={64} autoFocus />
      </label>
      <ColorField subject="group" value={editor.color} onChange={(color) => onChange({ ...editor, color })} />
      <DialogActions>
        <button className="account-button" type="button" disabled={busy} onClick={onClose}>Cancel</button>
        <button className="account-button primary" type="button" disabled={busy} onClick={onSave}>{editor.originalName ? "Save group" : "Create group"}</button>
      </DialogActions>
    </Popup>
  );
}
