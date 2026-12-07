import type { Friend, FriendStatus, LaunchProgress } from "./ipc";
export type FriendFilter = "all" | FriendStatus | "requests";
export type FriendSort = "status" | "nameAsc" | "nameDesc" | "userAsc" | "userDesc";
export const friendStatusLabels: Record<FriendStatus, string> = {playing: "Playing", studio: "In Studio", online: "Online", offline: "Offline", unknown: "Unavailable"};
const rank: Record<FriendStatus, number> = {playing: 0, studio: 1, online: 2, offline: 3, unknown: 4};
export function friendCounts(friends: readonly Friend[]) {
  const counts = {all: friends.length, playing: 0, studio: 0, online: 0, offline: 0, unknown: 0};
  for (const friend of friends) counts[friend.status] += 1;
  return counts;
}
export function visibleFriends(friends: readonly Friend[], search: string, filter: FriendFilter, sort: FriendSort): Friend[] {
  const query = search.trim().toLocaleLowerCase();
  return friends.filter(friend => (filter === "all" || friend.status === filter) && `${friend.displayName} ${friend.username}`.toLocaleLowerCase().includes(query)).sort((a,b) => {
    const name = (a.displayName || a.username).localeCompare(b.displayName || b.username, undefined, {numeric: true, sensitivity: "base"}) || a.userId - b.userId;
    const username = a.username.localeCompare(b.username, undefined, {numeric: true, sensitivity: "base"}) || a.userId - b.userId;
    if (sort === "nameAsc") return name;
    if (sort === "nameDesc") return -name;
    if (sort === "userAsc") return username;
    if (sort === "userDesc") return -username;
    // friends in a game Roblox gave no details for sit at the bottom of the playing group
    const hidden = (friend: Friend) => friend.status === "playing" && !canJoinFriend(friend) ? 1 : 0;
    return rank[a.status] - rank[b.status] || hidden(a) - hidden(b) || name;
  });
}
export function reconcileFriendsSelection(selected: ReadonlySet<number>, friends: readonly {userId: number}[]): Set<number> {
  const ids = new Set(friends.map(friend => friend.userId));
  return new Set([...selected].filter(id => ids.has(id)));
}
export function clampFriendsSidebar(width: number, workspaceWidth: number): number {
  return Math.max(240, Math.min(520, workspaceWidth - 428, width));
}

export function canJoinFriend(friend: Friend): boolean {
  return friend.status === "playing"
    && Number.isSafeInteger(friend.placeId)
    && friend.placeId !== null
    && friend.placeId > 0;
}
export function isFriendLaunchProgress(progress: Pick<LaunchProgress, "userId" | "friendTargetId">, viewerId: number, targetId: number): boolean {
  return progress.userId === viewerId && progress.friendTargetId === targetId;
}
export function friendLabel(friend: {userId:number; displayName:string; username:string}): string { return friend.displayName || friend.username || `User ${friend.userId}`; }
/** Narrows columns towards their minimums so the table fits, keeping saved widths for wider windows. */
export function fitColumnWidths(columns: readonly {width: number; minWidth: number}[], budget: number): number[] {
  const excess = columns.reduce((total, column) => total + column.width, 0) - budget;
  const spare = columns.reduce((total, column) => total + column.width - column.minWidth, 0);
  if (budget <= 0 || excess <= 0 || spare <= 0) return columns.map(column => column.width);
  const ratio = Math.min(1, excess / spare);
  return columns.map(column => Math.floor(column.width - (column.width - column.minWidth) * ratio));
}

type CompareAccount = { userId: number; isPrimary: boolean; cookieExpired: boolean };

/** Accounts whose friend list can be compared with the viewer's. */
export function compareCandidates<T extends CompareAccount>(accounts: readonly T[], viewerId: number | null): T[] {
  return accounts.filter(account => account.userId !== viewerId && !account.cookieExpired);
}

/**
 * The account to compare with by default: the next usable one after the primary
 * account in the order the account lists show. Without a primary it starts at the top.
 */
export function defaultCompareAccount<T extends CompareAccount>(ordered: readonly T[], viewerId: number | null): number | null {
  const start = ordered.findIndex(account => account.isPrimary);
  for (let step = 1; step <= ordered.length; step += 1) {
    const account = ordered[(start + step) % ordered.length];
    if (account.userId !== viewerId && !account.cookieExpired) return account.userId;
  }
  return null;
}

/** The viewer's friends who are also friends of the other account, in the viewer's order. */
export function mutualFriends(friends: readonly Friend[], other: readonly { userId: number }[]): Friend[] {
  const ids = new Set(other.map(friend => friend.userId));
  return friends.filter(friend => ids.has(friend.userId));
}
