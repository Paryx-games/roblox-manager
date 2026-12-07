import type { ReactNode } from "react";

/** Right-aligned strip in a page header that holds its button groups. */
export function PageActions({ children }: { children: ReactNode }) {
  return <div className="page-actions">{children}</div>;
}

/**
 * One bordered set of related buttons, joined by dividers. Unrelated actions go in
 * separate groups, and a destructive action sits alone in a `danger` group.
 */
export function ToolbarGroup({ label, tone, children }: { label: string; tone?: "danger"; children: ReactNode }) {
  return (
    <div className={tone === "danger" ? "toolbar-group is-danger" : "toolbar-group"} role="group" aria-label={label}>
      {children}
    </div>
  );
}
