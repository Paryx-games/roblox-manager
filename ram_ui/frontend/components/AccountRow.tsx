import type { CSSProperties } from "react";
import { setTransparentDragImage, type AccountSelectionEvent, type DropIndicator, type DropPosition } from "../lib/accountList";
import type { AccountSummary, AccountTag } from "../lib/ipc";
import { nextRowIndex } from "../lib/rowFocus";
import { PresenceAvatar } from "./AccountAvatar";
import { Icon } from "./Icon";
import { TagPicker } from "./TagPicker";
import { tagWash } from "./TagSigns";

export function AccountRow({
  account,
  tags,
  tagBusy,
  onTagsChange,
  onManageTags,
  selected,
  isTabStop,
  onFocusRow,
  onSelect,
  onOpenHome,
  onContextMenu,
  onDropAccount,
  canDragAccounts,
  accentColor,
  onTogglePin,
  pinning,
  draggingAccountId,
  onAccountDragStateChange,
  dropIndicator,
  onDropIndicatorChange,
}: {
  account: AccountSummary;
  tags: AccountTag[];
  tagBusy: boolean;
  onTagsChange: (account: AccountSummary, ids: string[]) => void;
  onManageTags: () => void;
  selected: boolean;
  isTabStop: boolean;
  onFocusRow: (userId: number) => void;
  onSelect: (event: AccountSelectionEvent) => void;
  onOpenHome: (userId: number) => void;
  onContextMenu: (x: number, y: number) => void;
  onDropAccount: (
    sourceId: number,
    targetId: number,
    position: DropPosition,
    targetGroup: string,
  ) => void;
  canDragAccounts: boolean;
  accentColor: string;
  onTogglePin: (userId: number) => void;
  pinning: boolean;
  draggingAccountId: number | null;
  onAccountDragStateChange: (id: number | null) => void;
  dropIndicator: DropIndicator | null;
  onDropIndicatorChange: (indicator: DropIndicator | null) => void;
}) {
  return (
    <div
      className={`account-row ${account.isDisabled ? "is-disabled" : ""} ${selected ? "is-selected" : ""}`}
      style={{ "--account-accent": accentColor, ...tagWash(tags, account.tagIds) } as CSSProperties}
      role="button"
      aria-pressed={selected}
      tabIndex={isTabStop ? 0 : -1}
      onFocus={() => onFocusRow(account.userId)}
      draggable={canDragAccounts}
      onDragStart={
        canDragAccounts
          ? (event) => {
              event.dataTransfer.effectAllowed = "move";
              setTransparentDragImage(event.dataTransfer);
              // webview2 needs a standard mime type to actually start the drag
              event.dataTransfer.setData("text/plain", String(account.userId));
              onAccountDragStateChange(account.userId);
            }
          : undefined
      }
      onDragOver={
        canDragAccounts
          ? (event) => {
              // gate on our own state, not dataTransfer.types - webview2 hides
              // custom types during dragover so the types check never passes
              if (draggingAccountId === null) return;
              event.preventDefault();
              event.dataTransfer.dropEffect = "move";
              const bounds = event.currentTarget.getBoundingClientRect();
              onDropIndicatorChange({
                kind: "account",
                id: account.userId,
                position:
                  event.clientY < bounds.top + bounds.height / 2
                    ? "before"
                    : "after",
              });
            }
          : undefined
      }
      onDrop={(event) => {
        if (!canDragAccounts || draggingAccountId === null) return;
        event.preventDefault();
        const sourceId = draggingAccountId;
        onAccountDragStateChange(null);
        const position =
          dropIndicator?.kind === "account" &&
          dropIndicator.id === account.userId
            ? dropIndicator.position
            : "after";
        onDropIndicatorChange(null);
        if (sourceId !== account.userId) {
          onDropAccount(sourceId, account.userId, position, account.group);
        }
      }}
      onDragEnd={() => {
        onAccountDragStateChange(null);
        onDropIndicatorChange(null);
      }}
      onClick={onSelect}
      onContextMenu={(event) => {
        event.preventDefault();
        onContextMenu(event.clientX, event.clientY);
      }}
      onDoubleClick={(event) => {
        const target = event.target;
        if (
          !account.canLaunch ||
          (target instanceof Element &&
            target.closest("button, input, select, a, [role='menu'], [role='menuitem']"))
        ) {
          return;
        }
        onOpenHome(account.userId);
      }}
      onKeyDown={(event) => {
        // the pin and tag buttons inside the row handle their own keys
        if (event.target !== event.currentTarget) return;
        const rows = [...(event.currentTarget.closest(".accounts-groups")?.querySelectorAll<HTMLElement>(".account-row") ?? [])].filter((row) => !row.closest("[inert]"));
        const next = nextRowIndex(event.key, rows.indexOf(event.currentTarget), rows.length);
        if (next !== null) {
          event.preventDefault();
          rows[next].focus();
          return;
        }
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onSelect(event);
        }
      }}
    >
      {dropIndicator?.kind === "account" &&
        dropIndicator.id === account.userId && (
          <span
            className={`account-drop-line ${dropIndicator.position}`}
            aria-hidden="true"
          />
        )}
      <span className="account-row-bar" aria-hidden="true" />
      <PresenceAvatar account={account} />
      <span className="account-row-name">{account.label}</span>
      <TagPicker tags={tags} selected={account.tagIds} onChange={ids => onTagsChange(account, ids)} signs label={account.label} disabled={tagBusy} busy={tagBusy} onManage={onManageTags} tabIndex={isTabStop ? 0 : -1} />
      <button
        className={`account-row-pin ${account.isPinned ? "is-pinned" : ""}`}
        type="button"
        tabIndex={isTabStop ? 0 : -1}
        disabled={pinning}
        aria-label={account.isPinned ? "Unpin account" : "Pin account"}
        data-tip={account.isPinned ? "Unpin account" : "Pin account"}
        onClick={(event) => {
          event.stopPropagation();
          onTogglePin(account.userId);
        }}
      >
        <Icon name={account.isPinned ? "pin-filled" : "pin"} />
      </button>
    </div>
  );
}
