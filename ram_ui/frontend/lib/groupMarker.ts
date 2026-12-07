import type { CSSProperties } from "react";
import type { AccountGroupSummary } from "./ipc";

/** The colour of a sidebar group's marker, muted for ungrouped or unknown groups. */
export function groupMarker(groups: readonly AccountGroupSummary[], name: string): CSSProperties {
  const color = groups.find((group) => group.name === name)?.color;
  return { "--group-color": color ? `rgb(${color.join(", ")})` : "var(--text-muted)" } as CSSProperties;
}
