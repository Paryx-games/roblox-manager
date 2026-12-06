import { useEffect, useState } from "react";

/** How long a menu takes to fold back into its trigger. Matches `--duration-fast`. */
export const MENU_EXIT_MS = 100;

export function prefersReducedMotion() {
  return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/**
 * Keeps a menu mounted for its exit animation. `mounted` says whether to render it,
 * and `leaving` that it is closing and should play the exit.
 */
export function useMenuPresence(open: boolean) {
  const [mounted, setMounted] = useState(open);
  useEffect(() => {
    if (open) {
      setMounted(true);
      return;
    }
    if (prefersReducedMotion()) {
      setMounted(false);
      return;
    }
    const timer = window.setTimeout(() => setMounted(false), MENU_EXIT_MS);
    return () => window.clearTimeout(timer);
  }, [open]);
  return { mounted: open || mounted, leaving: !open && mounted };
}
