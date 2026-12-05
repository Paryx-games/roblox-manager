import { useState } from "react";
import { hexToRgb, rgbToHex, type Rgb } from "../lib/color";
import type { AccountTag } from "../lib/ipc";
import { ColorField } from "./ColorField";
import { ConfirmModal } from "./ConfirmModal";
import { DialogHeader } from "./Dialog";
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
          className="group-editor-field"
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
          <label htmlFor="account-tag-name">
            {editingTag ? "Edit tag" : "New tag"}
          </label>
          <input
            id="account-tag-name"
            value={tagName}
            maxLength={40}
            disabled={busy}
            onChange={(event) => setTagName(event.target.value)}
          />
          <ColorField subject="tag" value={tagColor} disabled={busy} onChange={setTagColor} />
          <div className="account-tag-list">
            <button
              className="account-button"
              type="submit"
              disabled={busy || !tagName.trim()}
            >
              {busy ? "Saving..." : editingTag ? "Save tag" : "Create tag"}
            </button>
            {editingTag && (
              <button
                className="account-button"
                type="button"
                disabled={busy}
                onClick={resetForm}
              >
                Cancel rename
              </button>
            )}
          </div>
        </form>
        {error && (
          <p className="accounts-error" role="alert">
            {error}
          </p>
        )}
        <div className="account-tag-catalog">
          {!tags.length && <p>No tags yet. Create your first tag above.</p>}
          {tags.map((tag) => (
            <div className="account-tag-list" key={tag.id}>
              <TagSigns tags={[tag]} />
              <span>{tag.name}</span>
              <button
                className="account-button"
                type="button"
                disabled={busy}
                aria-label={"Edit " + tag.name}
                onClick={() => {
                  setEditingTag(tag.id);
                  setTagName(tag.name);
                  setTagColor(tag.color ? rgbToHex(tag.color) : neutral);
                }}
              >
                Edit
              </button>
              <button
                className="account-button danger"
                type="button"
                disabled={busy}
                aria-label={"Delete " + tag.name}
                onClick={() => setDeleteTagTarget(tag)}
              >
                Delete
              </button>
            </div>
          ))}
        </div>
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
