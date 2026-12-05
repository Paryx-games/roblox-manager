import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { useWorkspaceActive } from "../hooks/useWorkspaceActive";
import { Icon } from "./Icon";
import { PopupMenu } from "./PopupMenu";

export type MenuAction = {
  label: string;
  icon: string;
  onSelect: () => void;
  disabled?: boolean;
  busy?: boolean;
  danger?: boolean;
  checked?: boolean;
  keepOpen?: boolean;
};

export type MenuEntry = MenuAction | "separator" | false | null | undefined;

// destructive actions sit flush against the others, so no divider ever precedes them
function arrange(entries: MenuEntry[]) {
  const items = entries.filter((entry): entry is MenuAction | "separator" => Boolean(entry));
  return items.filter((item, index) => {
    if (item !== "separator") return true;
    const next = items[index + 1];
    return index > 0 && next !== undefined && next !== "separator" && !next.danger;
  });
}

type MenuSurfaceProps = {
  ariaLabel: string;
  items: MenuEntry[];
  header?: ReactNode;
  position: { top: number; left: number };
  menuRef: RefObject<HTMLDivElement | null>;
  onClose: () => void;
  onChoose: (action: MenuAction) => void;
};

function MenuSurface({ ariaLabel, items, header, position, menuRef, onClose, onChoose }: MenuSurfaceProps) {
  return createPortal(
    <PopupMenu
      className="action-menu"
      ariaLabel={ariaLabel}
      style={position}
      menuRef={(element) => { menuRef.current = element; }}
      onClose={onClose}
    >
      {header && <><div className="action-menu-header">{header}</div><hr /></>}
      {arrange(items).map((item, index) => item === "separator" ? <hr key={`separator-${index}`} /> : (
        <button
          key={index}
          type="button"
          role={item.checked === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-checked={item.checked}
          aria-busy={item.busy}
          className={item.danger ? "is-danger" : undefined}
          disabled={item.disabled || item.busy}
          onClick={() => onChoose(item)}
        >
          <Icon name={item.icon} tone={item.danger ? "current-color" : "image"} />
          {item.label}
        </button>
      ))}
    </PopupMenu>,
    document.body,
  );
}

function useOutsideDismiss(open: boolean, inside: RefObject<HTMLElement | null>[], close: () => void) {
  const latest = useRef({ inside, close });
  latest.current = { inside, close };
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      const target = event.target;
      if (target instanceof Node && !latest.current.inside.some((ref) => ref.current?.contains(target))) latest.current.close();
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  }, [open]);
}

const edge = 8;
const gap = 4;

type ActionMenuProps = {
  label: string;
  items: MenuEntry[];
  header?: ReactNode;
  tip?: string;
  disabled?: boolean;
  icon?: string;
  triggerClassName?: string;
  side?: "below" | "right";
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  triggerRef?: RefObject<HTMLButtonElement | null>;
  triggerContent?: ReactNode;
};

/** A button that opens a menu of actions, positioned inside the window. */
export function ActionMenu({ label, items, header, tip = "More actions", disabled, icon = "more", triggerClassName = "icon-button", side = "below", open: controlled, onOpenChange, triggerRef, triggerContent }: ActionMenuProps) {
  const [uncontrolled, setUncontrolled] = useState(false);
  const active = useWorkspaceActive();
  const open = (controlled ?? uncontrolled) && active;
  const [position, setPosition] = useState({ top: 0, left: 0 });
  const ownTrigger = useRef<HTMLButtonElement>(null);
  const trigger = triggerRef ?? ownTrigger;
  const menu = useRef<HTMLDivElement | null>(null);
  function setOpen(next: boolean) {
    setUncontrolled(next);
    onOpenChange?.(next);
  }
  useEffect(() => {
    if (!active && (controlled ?? uncontrolled)) setOpen(false);
  });
  useOutsideDismiss(open, [trigger, menu], () => setOpen(false));
  useLayoutEffect(() => {
    if (!open) return;
    const place = () => {
      const anchor = trigger.current?.getBoundingClientRect();
      const bounds = menu.current?.getBoundingClientRect();
      if (!anchor || !bounds) return;
      // layout size ignores the entry animation's transform
      const width = menu.current!.offsetWidth;
      const height = menu.current!.offsetHeight;
      const left = side === "right" ? anchor.right + gap : anchor.right - width;
      const top = side === "right" ? anchor.bottom - height : anchor.bottom + gap + height > window.innerHeight - edge ? anchor.top - height - gap : anchor.bottom + gap;
      setPosition({
        left: Math.max(edge, Math.min(left, window.innerWidth - width - edge)),
        top: Math.max(edge, Math.min(top, window.innerHeight - height - edge)),
      });
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => { window.removeEventListener("resize", place); window.removeEventListener("scroll", place, true); };
  }, [open, side, items.length, trigger]);
  return <>
    <button ref={trigger} type="button" className={triggerClassName} aria-label={label} aria-haspopup="menu" aria-expanded={open} disabled={disabled} data-tip={tip} onClick={() => setOpen(!open)}>
      {triggerContent ?? <Icon name={icon} />}
    </button>
    {open && <MenuSurface ariaLabel={label} items={items} header={header} position={position} menuRef={menu} onClose={() => setOpen(false)} onChoose={(action) => {
      if (!action.keepOpen) { setOpen(false); trigger.current?.focus(); }
      action.onSelect();
    }} />}
  </>;
}

/** The same menu opened at the pointer, for right-click actions. */
export function ContextMenu({ x, y, label, items, onClose }: { x: number; y: number; label: string; items: MenuEntry[]; onClose: () => void }) {
  const active = useWorkspaceActive();
  const [position, setPosition] = useState({ top: y, left: x });
  const menu = useRef<HTMLDivElement | null>(null);
  useOutsideDismiss(active, [menu], onClose);
  useEffect(() => { if (!active) onClose(); }, [active, onClose]);
  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) return;
    setPosition({
      left: Math.max(edge, Math.min(x, window.innerWidth - element.offsetWidth - edge)),
      top: Math.max(edge, Math.min(y, window.innerHeight - element.offsetHeight - edge)),
    });
  }, [x, y, items.length]);
  if (!active) return null;
  return <MenuSurface ariaLabel={label} items={items} position={position} menuRef={menu} onClose={onClose} onChoose={(action) => { if (!action.keepOpen) onClose(); action.onSelect(); }} />;
}
