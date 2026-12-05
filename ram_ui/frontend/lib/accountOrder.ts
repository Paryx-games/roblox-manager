import type { AccountSummary } from "./ipc";

export type SortMode = "custom" | "username" | "status" | "accountAge" | "lastActivity";
export type AccountSort = { mode: SortMode; descending: boolean };
type Sortable = Partial<Pick<AccountSummary, "username" | "group" | "isPinned" | "sortOrder" | "lastActivity" | "presenceText" | "createdAt">>;

const time = (value: string | null | undefined) => value ? Date.parse(value) : 0;

/** The order the Accounts list uses, shared by every other account list. */
export function sortAccounts<T extends Sortable>(accounts: readonly T[], { mode, descending }: AccountSort): T[] {
  const direction = descending ? -1 : 1;
  return [...accounts].sort((left, right) => {
    if (mode === "custom") return Number(right.isPinned ?? false) - Number(left.isPinned ?? false) || (left.sortOrder ?? 0) - (right.sortOrder ?? 0);
    if (mode === "username") return (left.username ?? "").localeCompare(right.username ?? "") * direction;
    if (mode === "status") return (left.presenceText ?? "").localeCompare(right.presenceText ?? "") * direction;
    if (mode === "accountAge") return (time(left.createdAt) - time(right.createdAt)) * direction;
    return (time(left.lastActivity) - time(right.lastActivity)) * direction;
  });
}

/** Splits already sorted accounts into groups in saved order; unlisted groups follow, then Ungrouped. */
export function groupAccounts<T extends Sortable>(accounts: readonly T[], groupOrder: readonly string[], extraNames: readonly string[] = []): [string, T[]][] {
  const grouped = new Map<string, T[]>([...groupOrder, ...extraNames].map(name => [name, []]));
  for (const account of accounts) {
    const name = account.group?.trim() || "Ungrouped";
    grouped.set(name, [...(grouped.get(name) ?? []), account]);
  }
  const rank = (name: string) => {
    const index = groupOrder.indexOf(name);
    return index >= 0 ? index : name === "Ungrouped" ? Number.MAX_SAFE_INTEGER : Number.MAX_SAFE_INTEGER - 1;
  };
  return [...grouped.entries()].sort(([left], [right]) => rank(left) - rank(right));
}
