/** The one row Tab stops at: the row last focused, else the selected one, else the first. */
export function rowTabStop(visible: readonly number[], focused: number | null, selected: number | null): number | null {
  if (focused !== null && visible.includes(focused)) return focused;
  if (selected !== null && visible.includes(selected)) return selected;
  return visible[0] ?? null;
}

/** The row index a key moves to, or null when the key does not move between rows. */
export function nextRowIndex(key: string, index: number, count: number): number | null {
  if (index < 0 || count < 1) return null;
  switch (key) {
    case "ArrowDown": return Math.min(index + 1, count - 1);
    case "ArrowUp": return Math.max(index - 1, 0);
    case "Home": return 0;
    case "End": return count - 1;
    default: return null;
  }
}
