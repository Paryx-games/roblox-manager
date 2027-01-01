import { useState, type CSSProperties } from "react";
import { ActionMenu, type MenuEntry } from "./ActionMenu";
import { Icon } from "./Icon";
import { TagSigns } from "./TagSigns";
import type { AccountTag } from "../lib/ipc";

export function TagPicker({
  tags,
  selected,
  onChange,
  disabled = false,
  label,
  emptyLabel = "No tags",
  clearLabel = "Clear tags",
  onManage,
  mixed = [],
  busy = false,
  signs = false,
  showSingleName = false,
  matchAll,
  onMatchAllChange,
  onSelectMatching,
  canSelectMatching = true,
  tabIndex,
}: {
  tags: AccountTag[];
  selected: string[];
  onChange: (ids: string[]) => void;
  disabled?: boolean;
  label: string;
  emptyLabel?: string;
  clearLabel?: string;
  onManage?: () => void;
  mixed?: string[];
  busy?: boolean;
  signs?: boolean;
  showSingleName?: boolean;
  matchAll?: boolean;
  onMatchAllChange?: (value: boolean) => void;
  onSelectMatching?: () => void;
  canSelectMatching?: boolean;
  tabIndex?: number;
}) {
  const [open, setOpen] = useState(false);
  const options = [
    ...tags,
    ...selected
      .filter((id) => !tags.some((tag) => tag.id === id))
      .map((id) => ({ id, name: "Missing tag", color: [107, 112, 128] as [number, number, number] })),
  ];
  const chosen = selected.map((id) => options.find((tag) => tag.id === id)!).filter(Boolean);
  const names = chosen.map((tag) => tag.name);
  const tint = chosen.length === 1 ? `rgb(${(chosen[0].color ?? [107, 112, 128]).join(", ")})` : undefined;
  const summary = names.length > 1 ? `${names[0]} +${names.length - 1}` : (names[0] ?? emptyLabel);

  const items: MenuEntry[] = [
    ...options.map((tag): MenuEntry => {
      const isSelected = selected.includes(tag.id);
      const isMixed = !isSelected && mixed.includes(tag.id);
      return {
        label: tag.name,
        leading: <TagSigns tags={[tag]} />,
        checkbox: true,
        checked: isSelected ? true : isMixed ? "mixed" : false,
        detail: isMixed ? "Some selected" : undefined,
        keepOpen: true,
        busy,
        disabled: disabled && !busy,
        onSelect: () => onChange(isSelected ? selected.filter((id) => id !== tag.id) : [...selected, tag.id]),
      };
    }),
    options.length > 0 && "separator",
    onMatchAllChange && selected.length > 1 && { label: "Match all selected tags", checkbox: true, checked: !!matchAll, keepOpen: true, onSelect: () => onMatchAllChange(!matchAll) },
    onSelectMatching && selected.length > 0 && { label: "Select matching accounts", icon: "list-checks", disabled: !canSelectMatching, onSelect: onSelectMatching },
    selected.length > 0 && { label: clearLabel, icon: "close", disabled: disabled && !busy, busy, keepOpen: true, onSelect: () => onChange([]) },
    onManage && { label: options.length ? "Manage tags" : "Create a tag", icon: options.length ? "tags" : "add", disabled: disabled && !busy, onSelect: onManage },
    !options.length && !onManage && { label: "Close", icon: "close", onSelect: () => {} },
  ];

  return (
    <div
      className={`account-picker account-picker-groups account-tag-picker ${signs ? "tag-picker-signs" : ""} ${open ? "is-open" : ""}`}
      onClick={(event) => {
        if (signs) event.stopPropagation();
      }}
      onKeyDown={(event) => {
        if (signs) event.stopPropagation();
      }}
      onDragStart={(event) => {
        if (signs) {
          event.preventDefault();
          event.stopPropagation();
        }
      }}
    >
      <ActionMenu
        label={`Tags for ${label}${signs ? `: ${names.length ? names.join(", ") : emptyLabel}` : ""}`}
        tip={names.length ? names.join(", ") : emptyLabel}
        side="below-start"
        open={open}
        onOpenChange={setOpen}
        disabled={disabled}
        triggerBusy={busy}
        triggerTabIndex={tabIndex}
        triggerClassName={`account-picker-trigger ${signs ? "account-tag-badge tag-chip" : ""} ${tint ? "is-tinted" : ""} ${selected.length ? "" : "is-empty"}`}
        triggerStyle={signs && tint ? ({ "--tag-color": tint } as CSSProperties) : undefined}
        triggerContent={signs ? (
          <>
            <TagSigns tags={chosen} />
            {showSingleName && (
              <span className="tag-badge-name">
                {names.length === 0 ? emptyLabel : names.length === 1 ? names[0] : `${names.length} tags`}
              </span>
            )}
          </>
        ) : (
          <>
            <span className="account-picker-left">
              <TagSigns tags={chosen} />
              <span>{busy ? "Saving tags..." : summary}</span>
            </span>
            <Icon name="chevron-down" />
          </>
        )}
        header={options.length ? undefined : <p className="tag-picker-empty">{onManage ? "No tags yet." : "No tags yet. Create tags in Accounts."}</p>}
        items={items}
      />
    </div>
  );
}
