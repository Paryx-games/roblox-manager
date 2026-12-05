import { useState } from "react";
import { hexToRgb, rgbToHex, type Rgb } from "../lib/color";
import type { AccountTag } from "../lib/ipc";
import { ColorField } from "./ColorField";
import { ConfirmModal } from "./ConfirmModal";
import { DialogHeader } from "./Dialog";
import { Icon } from "./Icon";
import { Popup } from "./Popup";
import { TagSigns } from "./TagSigns";

const neutral = rgbToHex([107, 112, 128]);

export function TagManagerDialog({ tags, busy, error, onSave, onDelete, onClose }: {
  tags: AccountTag[];
  busy: boolean;
  error: string | null;
  onSave: (id: string | null, name: string, color?: Rgb) => Promise<boolean>;
  onDelete: (id: string) => Promise<boolean>;
  onClose: () => void;
}) {
  const [tagName, setTagName] = useState("");
  const [tagColor, setTagColor] = useState(neutral);
  const [editingTag, setEditingTag] = useState<string | null>(null);
  const [deleteTagTarget, setDeleteTagTarget] = useState<AccountTag | null>(null);
  function resetForm() {
    setEditingTag(null);
    setTagName("");
  }
  return (
    <>
      <Popup className="group-editor account-tags-manager" backdropClassName="group-editor-backdrop" labelledBy="tag-manager-title" busy={busy} onClose={onClose}>
        <DialogHeader id="tag-manager-title" title="Account tags" onClose={onClose} busy={busy} />
        <form
          className="tag-manager-form"
          onSubmit={(event) => {
            event.preventDefault();
            void onSave(editingTag, tagName, hexToRgb(tagColor) ?? undefined).then((saved) => {
              if (saved) {
                resetForm();
                setTagColor(neutral);
              }
            });
          }}
        >
          <div className="group-editor-field">
            <label htmlFor="account-tag-name">{editingTag ? "Edit tag" : "New tag"}</label>
            <div className="tag-manager-name">
              <input id="account-tag-name" value={tagName} maxLength={40} placeholder="Tag name" disabled={busy} onChange={(event) => setTagName(event.target.value)} />
              <button className="account-button primary" type="submit" disabled={busy || !tagName.trim()}>{busy ? "Saving..." : editingTag ? "Save" : "Create"}</button>
              {editingTag && <button className="account-button" type="button" disabled={busy} onClick={() => { resetForm(); setTagColor(neutral); }}>Cancel</button>}
            </div>
          </div>
          <ColorField subject="tag" value={tagColor} disabled={busy} onChange={setTagColor} />
        </form>
        {error && <p className="accounts-error" role="alert">{error}</p>}
        {tags.length ? (
          <ul className="tag-manager-list" aria-label="Your tags">
            {tags.map((tag) => (
              <li key={tag.id} className={editingTag === tag.id ? "is-editing" : undefined}>
                <TagSigns tags={[tag]} />
                <span>{tag.name}</span>
                <button
                  className="icon-button"
                  type="button"
                  disabled={busy}
                  aria-label={`Edit ${tag.name}`}
                  data-tip="Edit"
                  onClick={() => {
                    setEditingTag(tag.id);
                    setTagName(tag.name);
                    setTagColor(tag.color ? rgbToHex(tag.color) : neutral);
                  }}
                >
                  <Icon name="pencil" />
                </button>
                <button className="icon-button is-danger" type="button" disabled={busy} aria-label={`Delete ${tag.name}`} data-tip="Delete" onClick={() => setDeleteTagTarget(tag)}>
                  <Icon name="delete" tone="current-color" />
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <div className="tag-manager-empty"><Icon name="tags" /><p>No tags yet. Name one above to create it.</p></div>
        )}
      </Popup>
      {deleteTagTarget && (
        <ConfirmModal destructive
          title="Delete tag"
          message={<>Delete <strong>{deleteTagTarget.name}</strong> from every account? Presets using this tag will need to be edited before they can launch.</>}
          confirmLabel="Delete tag"
          busy={busy}
          onCancel={() => setDeleteTagTarget(null)}
          onConfirm={() => {
            const id = deleteTagTarget.id;
            void onDelete(id).then((saved) => {
              if (saved) {
                setDeleteTagTarget(null);
                if (editingTag === id) resetForm();
              }
            });
          }}
        />
      )}
    </>
  );
}
