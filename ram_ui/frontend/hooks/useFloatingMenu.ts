import { useLayoutEffect, type RefObject } from "react";

const margin = 8;
const gap = 4;
const maxHeight = 360;
const minWidth = 240;

/** Lifts a menu into the top layer beside its anchor, so dialogs and scroll panes cannot clip it. */
export function useFloatingMenu(menuRef: RefObject<HTMLElement | null>, anchorRef?: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const menu = menuRef.current;
    if (!anchorRef || !menu) return;
    menu.showPopover?.();
    const place = () => {
      const anchor = anchorRef.current?.getBoundingClientRect();
      if (!anchor) return;
      const below = window.innerHeight - anchor.bottom - gap - margin;
      const above = anchor.top - gap - margin;
      const wanted = Math.min(maxHeight, menu.scrollHeight);
      const opensAbove = wanted > below && above > below;
      const limit = Math.min(maxHeight, opensAbove ? above : below);
      const width = Math.min(Math.max(anchor.width, minWidth), window.innerWidth - margin * 2);
      menu.style.width = `${width}px`;
      menu.style.maxHeight = `${limit}px`;
      menu.style.left = `${Math.max(margin, Math.min(anchor.left, window.innerWidth - margin - width))}px`;
      menu.style.top = `${opensAbove ? anchor.top - gap - Math.min(menu.offsetHeight, limit) : anchor.bottom + gap}px`;
    };
    place();
    // filtering and late loading change the height, which moves a menu that opens upwards
    const resized = new ResizeObserver(place);
    resized.observe(menu);
    const changed = new MutationObserver(place);
    changed.observe(menu, { childList: true, subtree: true });
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      resized.disconnect();
      changed.disconnect();
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [menuRef, anchorRef]);
}
