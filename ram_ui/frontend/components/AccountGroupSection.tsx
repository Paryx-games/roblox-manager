import type { CSSProperties, MouseEvent } from "react";
import { setTransparentDragImage, type AccountGroupData, type AccountSelectionEvent, type DropIndicator, type DropPosition } from "../lib/accountList";
import type { AccountSummary, AccountTag } from "../lib/ipc";
import { AccountRow } from "./AccountRow";
import { Collapse } from "./Collapse";
import { Icon } from "./Icon";

export function AccountGroupSection({
  group,
  tags,
  tagBusy,
  onTagsChange,
  onManageTags,
  collapsed,
  onToggle,
  selectedIds,
  tabStopId,
  onFocusRow,
  onSelect,
  onOpenHome,
  onDropAccount,
  canDragAccounts,
  onDropGroup,
  color,
  onTogglePin,
  pinningIds,
  onContextMenu,
  onAccountContextMenu,
  draggingAccountId,
  onAccountDragStateChange,
  draggingGroupName,
  onGroupDragStateChange,
  dropIndicator,
  onDropIndicatorChange,
  showUngroupedSeparator,
}: {
  group: AccountGroupData;
  tags: AccountTag[];
  tagBusy: boolean;
  onTagsChange: (account: AccountSummary, ids: string[]) => void;
  onManageTags: () => void;
  collapsed: boolean;
  selectedIds: ReadonlySet<number>;
  tabStopId: number | null;
  onFocusRow: (userId: number) => void;
  onToggle: () => void;
  onSelect: (id: number, event: AccountSelectionEvent) => void;
  onOpenHome: (userId: number) => void;
  onDropAccount: (
    sourceId: number,
    targetId: number,
    position: DropPosition,
    targetGroup: string,
  ) => void;
  canDragAccounts: boolean;
  onDropGroup: (
    sourceName: string,
    targetName: string,
    position: DropPosition,
  ) => void;
  color: string;
  onTogglePin: (userId: number) => void;
  pinningIds: Set<number>;
  onContextMenu: (event: MouseEvent<HTMLButtonElement>, name: string) => void;
  onAccountContextMenu: (userId: number, x: number, y: number) => void;
  draggingAccountId: number | null;
  onAccountDragStateChange: (id: number | null) => void;
  draggingGroupName: string | null;
  onGroupDragStateChange: (name: string | null) => void;
  dropIndicator: DropIndicator | null;
  onDropIndicatorChange: (indicator: DropIndicator | null) => void;
  showUngroupedSeparator: boolean;
}) {
  const isUngrouped = group.name === "Ungrouped";

  return (
    <section
      className={`account-group group-${group.tone} ${
        isUngrouped && showUngroupedSeparator ? "is-ungrouped" : ""
      }`}
      style={
        {
          "--group-color": isUngrouped ? "var(--text-muted)" : color,
        } as CSSProperties
      }
    >
      {isUngrouped && showUngroupedSeparator && (
        <div className="special-categories-label" aria-hidden="true">
          <span>Special Categories</span>
        </div>
      )}
      <button
        className={`account-group-header ${isUngrouped ? "is-ungrouped" : ""}`}
        type="button"
        draggable={group.name !== "Ungrouped"}
        onDragStart={(event) => {
          if (group.name === "Ungrouped") return;
          event.dataTransfer.effectAllowed = "move";
          setTransparentDragImage(event.dataTransfer);
          event.dataTransfer.setData("text/plain", group.name);
          onGroupDragStateChange(group.name);
        }}
        onDragOver={(event) => {
          if (draggingAccountId !== null) {
            event.preventDefault();
            event.dataTransfer.dropEffect = "move";
            onDropIndicatorChange({
              kind: "account",
              id: group.name,
              position: "after",
            });
            return;
          }
          if (draggingGroupName === null) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          const bounds = event.currentTarget.getBoundingClientRect();
          onDropIndicatorChange({
            kind: "group",
            id: group.name,
            position:
              event.clientY < bounds.top + bounds.height / 2
                ? "before"
                : "after",
          });
        }}
        onDrop={(event) => {
          if (draggingAccountId !== null) {
            event.preventDefault();
            const sourceId = draggingAccountId;
            onAccountDragStateChange(null);
            onDropIndicatorChange(null);
            onDropAccount(sourceId, -1, "after", group.name);
            return;
          }
          if (draggingGroupName === null) return;
          event.preventDefault();
          const sourceName = draggingGroupName;
          onGroupDragStateChange(null);
          const position =
            dropIndicator?.kind === "group" && dropIndicator.id === group.name
              ? dropIndicator.position
              : "after";
          onDropIndicatorChange(null);
          if (sourceName !== group.name)
            onDropGroup(sourceName, group.name, position);
        }}
        onDragEnd={() => {
          onGroupDragStateChange(null);
          onDropIndicatorChange(null);
        }}
        onClick={onToggle}
        onContextMenu={(event) => onContextMenu(event, group.name)}
        aria-expanded={!collapsed}
        aria-haspopup={group.name !== "Ungrouped" ? "menu" : undefined}
      >
        {dropIndicator?.id === group.name && (
          <span
            className={`group-drop-line ${dropIndicator.position}`}
            aria-hidden="true"
          />
        )}
        <span className={`group-chevron ${collapsed ? "is-collapsed" : ""}`}>
          <Icon name="chevron-down" />
        </span>
        <span className="group-marker" aria-hidden="true" />
        <span>{group.name}</span>
        <span className="group-count">{group.accounts.length}</span>
      </button>
      <Collapse open={!collapsed}>
        <div className="account-group-rows">
          {group.accounts.map((account) => (
            <AccountRow
              account={account}
              tags={tags}
              tagBusy={tagBusy}
              onTagsChange={onTagsChange}
              onManageTags={onManageTags}
              key={account.userId}
              selected={selectedIds.has(account.userId)}
              isTabStop={tabStopId === account.userId}
              onFocusRow={onFocusRow}
              onSelect={(event) => onSelect(account.userId, event)}
              onOpenHome={onOpenHome}
              onContextMenu={(x, y) => onAccountContextMenu(account.userId, x, y)}
              onDropAccount={(sourceId, targetId, position, targetGroup) =>
                onDropAccount(sourceId, targetId, position, targetGroup)
              }
              canDragAccounts={canDragAccounts}
              accentColor={isUngrouped ? "var(--text-muted)" : color}
              onTogglePin={onTogglePin}
              pinning={pinningIds.has(account.userId)}
              draggingAccountId={draggingAccountId}
              onAccountDragStateChange={onAccountDragStateChange}
              dropIndicator={dropIndicator}
              onDropIndicatorChange={onDropIndicatorChange}
            />
          ))}
        </div>
      </Collapse>
    </section>
  );
}
