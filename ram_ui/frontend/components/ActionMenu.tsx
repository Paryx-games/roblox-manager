import { CopyGlyph } from "./Feedback";
import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { useWorkspaceActive } from "../hooks/useWorkspaceActive";
import { Icon } from "./Icon";
import { PopupMenu } from "./PopupMenu";

export type MenuAction = {
  label: string;
  icon?: string;
  /** Content shown before the label, such as a colour sign. */
  leading?: ReactNode;
  /** Draws a tick box for `checked`. */
  checkbox?: boolean;
  onSelect?: () => void;
  /** Copies a value; the entry confirms with a tick before the menu closes. */
  onCopy?: () => Promise<boolean>;
  /** Nested actions, opened beside this entry. */
  children?: MenuEntry[];
  /** Current value shown at the end of the entry. */
  detail?: string;
  /** Marks `checked` as one choice out of the surrounding set. */
  radio?: boolean;
  disabled?: boolean;
  busy?: boolean;
  danger?: boolean;
  checked?: boolean | "mixed";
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

const edge = 8;
const gap = 4;

type MenuSurfaceProps = {
  group: string;
  ariaLabel: string;
  items: MenuEntry[];
  header?: ReactNode;
  position: { top: number; left: number };
  menuRef?: RefObject<HTMLDivElement | null>;
  onClose: () => void;
  onCloseAll: () => void;
  onChoose: (action: MenuAction) => void;
  nested?: boolean;
};

function MenuSurface({ group, ariaLabel, items, header, position, menuRef, onClose, onCloseAll, onChoose, nested = false }: MenuSurfaceProps) {
  const [submenu, setSubmenu] = useState<{ index: number; anchor: HTMLElement } | null>(null);
  const entries = arrange(items);
  const [copied, setCopied] = useState<number | null>(null);
  const copying = useRef(false);
  const closing = useRef<number | undefined>(undefined);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; window.clearTimeout(closing.current); };
  }, []);
  async function copy(index: number, action: MenuAction) {
    if (copying.current) return;
    copying.current = true;
    const ok = await action.onCopy!();
    if (!mounted.current) return;
    // a failed copy closes straight away so the page's error is visible
    if (!ok) { onCloseAll(); return; }
    setCopied(index);
    closing.current = window.setTimeout(onCloseAll, 800);
  }
  const parent = submenu ? entries[submenu.index] : undefined;
  const children = parent && parent !== "separator" ? parent.children : undefined;
  return <>
    {createPortal(
      <PopupMenu
        className="action-menu"
        ariaLabel={ariaLabel}
        style={position}
        menuRef={(element) => {
          element?.setAttribute("data-menu-group", group);
          if (menuRef) menuRef.current = element;
        }}
        onClose={onClose}
        onKeyDown={(event) => {
          if (nested && event.key === "ArrowLeft") { event.preventDefault(); onClose(); }
          else if (nested && event.key === "Tab") onCloseAll();
          else if (event.key === "ArrowRight" && event.target instanceof HTMLElement && event.target.getAttribute("aria-haspopup") === "menu") {
            event.preventDefault();
            event.target.click();
          }
        }}
      >
        {header && <><div className="action-menu-header">{header}</div><hr /></>}
        {entries.map((item, index) => {
          if (item === "separator") return <hr key={`separator-${index}`} />;
          const expanded = submenu?.index === index;
          const open = (anchor: HTMLElement) => {
            // hovering elsewhere must not strand focus inside a closing submenu
            anchor.focus();
            setSubmenu(item.children && !item.disabled ? { index, anchor } : null);
          };
          return (
            <button
              key={index}
              type="button"
              role={item.checked === undefined ? "menuitem" : item.radio ? "menuitemradio" : "menuitemcheckbox"}
              aria-checked={item.checked}
              aria-busy={item.busy}
              aria-disabled={item.busy || undefined}
              aria-haspopup={item.children ? "menu" : undefined}
              aria-expanded={item.children ? expanded : undefined}
              className={[item.danger && "is-danger", expanded && "is-expanded"].filter(Boolean).join(" ") || undefined}
              disabled={item.disabled}
              onPointerEnter={(event) => open(event.currentTarget)}
              onClick={(event) => {
                // busy entries stay focusable, so they ignore activation instead
                if (item.busy) return;
                if (item.children) open(event.currentTarget);
                else if (item.onCopy) void copy(index, item);
                else onChoose(item);
              }}
            >
              {item.checkbox && <span className={`action-menu-check ${item.checked === true ? "is-checked" : ""}`} aria-hidden="true">
                {item.checked === true ? <Icon name="check" tone="current-color" /> : item.checked === "mixed" ? "-" : null}
              </span>}
              {item.leading}
              {item.onCopy ? <CopyGlyph copied={copied === index} icon={item.icon} /> : item.icon && <Icon name={item.icon} tone={item.danger ? "current-color" : "image"} />}
              <span className="action-menu-label">{item.label}</span>
              {item.onCopy && <span className="sr-only" role="status">{copied === index ? "Copied!" : ""}</span>}
              {item.detail && <span className="action-menu-detail">{item.detail}</span>}
              {item.radio && item.checked && <Icon name="check" tone="current-color" />}
              {item.children && <Icon name="chevron-right" />}
            </button>
          );
        })}
      </PopupMenu>,
      document.body,
    )}
    {submenu && children && <Submenu
      key={submenu.index}
      group={group}
      anchor={submenu.anchor}
      ariaLabel={(parent as MenuAction).label}
      items={children}
      onClose={() => { submenu.anchor.focus(); setSubmenu(null); }}
      onCloseAll={onCloseAll}
      onChoose={onChoose}
    />}
  </>;
}

function Submenu({ anchor, ...props }: Omit<MenuSurfaceProps, "position" | "menuRef" | "nested" | "header"> & { anchor: HTMLElement }) {
  const menu = useRef<HTMLDivElement | null>(null);
  const [position, setPosition] = useState({ top: 0, left: 0 });
  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) return;
    const bounds = anchor.getBoundingClientRect();
    const right = bounds.right + gap * 2;
    const left = right + element.offsetWidth > window.innerWidth - edge ? bounds.left - element.offsetWidth - gap * 2 : right;
    setPosition({
      left: Math.max(edge, left),
      top: Math.max(edge, Math.min(bounds.top - gap, window.innerHeight - element.offsetHeight - edge)),
    });
  }, [anchor, props.items.length]);
  return <MenuSurface {...props} nested position={position} menuRef={menu} />;
}

function useOutsideDismiss(open: boolean, group: string, trigger: RefObject<HTMLElement | null> | null, close: () => void) {
  const latest = useRef({ trigger, close });
  latest.current = { trigger, close };
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (latest.current.trigger?.current?.contains(target)) return;
      // submenus are separate surfaces that share their parent's group
      if (target.closest("[data-menu-group]")?.getAttribute("data-menu-group") === group) return;
      latest.current.close();
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  }, [open, group]);
}

type ActionMenuProps = {
  label: string;
  items: MenuEntry[];
  header?: ReactNode;
  tip?: string;
  disabled?: boolean;
  icon?: string;
  triggerClassName?: string;
  side?: "below" | "below-start" | "right";
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  triggerRef?: RefObject<HTMLButtonElement | null>;
  triggerContent?: ReactNode;
  triggerStyle?: CSSProperties;
  triggerBusy?: boolean;
};

/** A button that opens a menu of actions, positioned inside the window. */
export function ActionMenu({ label, items, header, tip = "More actions", disabled, icon = "more", triggerClassName = "icon-button", side = "below", open: controlled, onOpenChange, triggerRef, triggerContent, triggerStyle, triggerBusy }: ActionMenuProps) {
  const [uncontrolled, setUncontrolled] = useState(false);
  const active = useWorkspaceActive();
  const open = (controlled ?? uncontrolled) && active;
  const [position, setPosition] = useState({ top: 0, left: 0 });
  const ownTrigger = useRef<HTMLButtonElement>(null);
  const trigger = triggerRef ?? ownTrigger;
  const menu = useRef<HTMLDivElement | null>(null);
  const group = useId();
  function setOpen(next: boolean) {
    setUncontrolled(next);
    onOpenChange?.(next);
  }
  useEffect(() => {
    if (!active && (controlled ?? uncontrolled)) setOpen(false);
  });
  useOutsideDismiss(open, group, trigger, () => setOpen(false));
  useLayoutEffect(() => {
    if (!open) return;
    const place = () => {
      const anchor = trigger.current?.getBoundingClientRect();
      const bounds = menu.current?.getBoundingClientRect();
      if (!anchor || !bounds) return;
      // layout size ignores the entry animation's transform
      const width = menu.current!.offsetWidth;
      const height = menu.current!.offsetHeight;
      const left = side === "right" ? anchor.right + gap : side === "below-start" ? anchor.left : anchor.right - width;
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
    <button ref={trigger} type="button" className={triggerClassName} aria-label={label} aria-haspopup="menu" aria-expanded={open} aria-busy={triggerBusy} style={triggerStyle} disabled={disabled} data-tip={tip} onClick={() => setOpen(!open)}>
      {triggerContent ?? <Icon name={icon} />}
    </button>
    {open && <MenuSurface group={group} ariaLabel={label} items={items} header={header} position={position} menuRef={menu} onClose={() => setOpen(false)} onCloseAll={() => setOpen(false)} onChoose={(action) => {
      if (!action.keepOpen) { setOpen(false); trigger.current?.focus(); }
      action.onSelect?.();
    }} />}
  </>;
}

/** The same menu opened at the pointer, for right-click actions. */
export function ContextMenu({ x, y, label, items, onClose }: { x: number; y: number; label: string; items: MenuEntry[]; onClose: () => void }) {
  const active = useWorkspaceActive();
  const [position, setPosition] = useState({ top: y, left: x });
  const menu = useRef<HTMLDivElement | null>(null);
  const group = useId();
  useOutsideDismiss(active, group, null, onClose);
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
  return <MenuSurface group={group} ariaLabel={label} items={items} position={position} menuRef={menu} onClose={onClose} onCloseAll={onClose} onChoose={(action) => { if (!action.keepOpen) onClose(); action.onSelect?.(); }} />;
}
