export const maxSearchTerms = 10;

/** Splits "name, @other, 123" into the distinct lookups to run. */
export function parseSearchTerms(input: string): string[] {
  const seen = new Set<string>();
  return input.split(",").map((term) => term.trim().replace(/^@/, "")).filter((term) => {
    const key = term.toLowerCase();
    if (!term || seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** Looks terms up one at a time so a list never bursts Roblox's rate limit. */
export async function searchEach<T extends { userId: number }>(
  terms: string[],
  search: (term: string) => Promise<T[]>,
  isCurrent: () => boolean,
): Promise<{ users: T[]; missing: string[]; failed: string[] }> {
  const users = new Map<number, T>();
  const missing: string[] = [];
  const failed: string[] = [];
  for (const term of terms) {
    if (!isCurrent()) break;
    try {
      const found = await search(term);
      if (!found.length) missing.push(term);
      for (const user of found) users.set(user.userId, user);
    } catch {
      failed.push(term);
    }
  }
  return { users: [...users.values()], missing, failed };
}
