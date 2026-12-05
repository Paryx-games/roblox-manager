import { DialogActions, DialogHeader } from "./Dialog";
import { useState } from "react";
import { Popup } from "./Popup";

type PromptModalProps = {
  title: string;
  value?: string;
  onSubmit: (value: string) => void;
  onCancel: () => void;
};

export function PromptModal({
  title,
  value = "",
  onSubmit,
  onCancel,
}: PromptModalProps) {
  const [inputValue, setInputValue] = useState(value);

  return (
    <Popup
      className="confirm-modal"
      backdropClassName="confirm-modal-backdrop"
      onClose={onCancel}
      closeOnBackdrop
      labelledBy="prompt-modal-title"
    >
      <DialogHeader id="prompt-modal-title" title={title} onClose={onCancel} />
      <form
        className="prompt-modal-form"
        onSubmit={(event) => {
          event.preventDefault();
          onSubmit(inputValue);
        }}
      >
        <label htmlFor="prompt-modal-input">{title}</label>
        <input
          id="prompt-modal-input"
          autoFocus
          maxLength={80}
          value={inputValue}
          onChange={(event) => setInputValue(event.target.value)}
        />
        <DialogActions>
          <button className="account-button" type="button" onClick={onCancel}>Cancel</button>
          <button className="account-button primary" type="submit" disabled={!inputValue.trim()}>Save</button>
        </DialogActions>
      </form>
    </Popup>
  );
}
