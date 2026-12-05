import type { ReactNode } from "react";

/** A section that slides open and shut. Closed content stays mounted but inert. */
export function Collapse({ open, children }: { open: boolean; children: ReactNode }) {
  return (
    <div className={`collapse ${open ? "is-open" : ""}`}>
      <div className="collapse-content" inert={!open}>{children}</div>
    </div>
  );
}
