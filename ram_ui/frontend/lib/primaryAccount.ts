type Choice = { userId: number; isPrimary?: boolean; isDisabled?: boolean };

/** The primary account, unless it is disabled and so cannot be chosen for a launch. */
export function primaryAccountId(accounts: readonly Choice[]): number | undefined {
  return accounts.find((account) => account.isPrimary && !account.isDisabled)?.userId;
}

/** A picker's selection, starting from the primary account while nothing is chosen. */
export function withPrimary(accounts: readonly Choice[], selected: Set<number>): Set<number> {
  const primary = primaryAccountId(accounts);
  return selected.size || primary === undefined ? selected : new Set([primary]);
}

/** What a launch picker starts with, given the selection shared across pages. */
export function launchSelection(accounts: readonly Choice[], shared: ReadonlySet<number>): Set<number> {
  return withPrimary(accounts, new Set(enabledIds(accounts, shared)));
}

export function disabledIds(accounts: readonly Choice[]): Set<number> {
  return new Set(accounts.filter((account) => account.isDisabled).map((account) => account.userId));
}

export function enabledIds(accounts: readonly Choice[], selected: ReadonlySet<number>): number[] {
  const disabled = disabledIds(accounts);
  return [...selected].filter((userId) => !disabled.has(userId));
}
