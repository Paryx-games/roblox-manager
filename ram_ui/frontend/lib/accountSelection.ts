export function accountActionTargets<T>(displayed: T | null, selected: readonly T[]): readonly T[] {
  return selected.length > 1 ? selected : displayed ? [displayed] : [];
}

export function allAccountsSelected(selected: ReadonlySet<number>, eligibleIds: readonly number[]): boolean {
  return eligibleIds.length > 0 && eligibleIds.every(id => selected.has(id));
}

export function toggleAllAccounts(selected: ReadonlySet<number>, eligibleIds: readonly number[]): Set<number> {
  const next = new Set(selected);
  const clear = allAccountsSelected(selected, eligibleIds);
  for (const id of eligibleIds) {
    if (clear) next.delete(id);
    else next.add(id);
  }
  return next;
}

export type BlockedReason = "disabled" | "login expired" | "restricted";

type LaunchState = { isDisabled: boolean; cookieExpired: boolean; canLaunch: boolean };

export function blockedReason(account: LaunchState): BlockedReason | null {
  if (account.isDisabled) return "disabled";
  if (account.cookieExpired) return "login expired";
  if (!account.canLaunch) return "restricted";
  return null;
}

/** Splits a selection into accounts that can act and those a batch skips, with why. */
export function splitByLaunchability<T extends LaunchState>(selected: readonly T[]) {
  const ready: T[] = [];
  const skipped: { account: T; reason: BlockedReason }[] = [];
  for (const account of selected) {
    const reason = blockedReason(account);
    if (reason) skipped.push({ account, reason });
    else ready.push(account);
  }
  return { ready, skipped };
}

/** "2 disabled, 1 login expired" for a note about what a batch left out. */
export function describeSkipped(skipped: readonly { reason: BlockedReason }[]): string {
  const counts = new Map<BlockedReason, number>();
  for (const { reason } of skipped) counts.set(reason, (counts.get(reason) ?? 0) + 1);
  return [...counts].map(([reason, count]) => `${count} ${reason}`).join(", ");
}
