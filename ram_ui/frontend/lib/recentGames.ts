import type { HistoryEvent } from "./ipc";

export type RecentGame = { placeId: number; name: string };

/** The games last seen in the session history, newest first and each listed once. */
export function recentGames(events: readonly HistoryEvent[], limit = 5): RecentGame[] {
  const games = new Map<number, RecentGame>();
  for (const event of [...events].sort((left, right) => right.id - left.id)) {
    // studio sessions have a place too, but it is not one to play
    if (!event.placeId || event.kind === "studio" || event.kind === "leftStudio") continue;
    const known = games.get(event.placeId);
    const name = event.location.trim();
    if (!known) {
      if (games.size < limit) games.set(event.placeId, { placeId: event.placeId, name });
    } else if (!known.name) known.name = name;
  }
  return [...games.values()].map((game) => ({ ...game, name: game.name || `Place ${game.placeId}` }));
}
