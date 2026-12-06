import { useEffect, useId, useState } from "react";
import { useAnonymizeNames } from "../hooks/useAnonymizeNames";
import { useWorkspaceActive } from "../hooks/useWorkspaceActive";
import { privateServerPlayers, type PrivateServerSummary, type ServerPlayer, type ServerPlayerList } from "../lib/ipc";
import { AccountAvatar } from "./AccountAvatar";
import { DialogHeader } from "./Dialog";
import { Icon } from "./Icon";
import { IdentityAction } from "./IdentityAction";
import { Popup } from "./Popup";

const REFRESH_MS = 120_000;

const unavailable = (message: string): ServerPlayerList => ({ available: false, message, maxPlayers: null, players: [] });

/**
 * Player lists by bookmark link, looked up one server at a time while this
 * workspace is on screen. Changing the anonymise setting drops what was shown
 * and anything still on its way, so a stale identity never lands afterwards.
 */
export function useServerPlayers(servers: PrivateServerSummary[]) {
  const [lists, setLists] = useState<Record<string, ServerPlayerList>>({});
  const active = useWorkspaceActive();
  const anonymize = useAnonymizeNames();
  const key = JSON.stringify(servers.map((server) => [server.index, server.url]));

  useEffect(() => { setLists({}); }, [anonymize]);

  useEffect(() => {
    // a hidden workspace stays mounted, so it must not keep asking Roblox
    if (!active || anonymize === null) return;
    let stopped = false;
    let timer: number | undefined;
    async function round() {
      if (document.visibilityState === "visible") {
        for (const [index, url] of JSON.parse(key) as [number, string][]) {
          const list = await privateServerPlayers(index).catch((error: unknown) => unavailable(typeof error === "string" ? error : "Players could not be loaded"));
          if (stopped) return;
          setLists((current) => ({ ...current, [url]: list }));
        }
      }
      if (!stopped) timer = window.setTimeout(() => void round(), REFRESH_MS);
    }
    void round();
    return () => {
      stopped = true;
      window.clearTimeout(timer);
    };
  }, [key, active, anonymize]);

  return lists;
}

const nameOf = (player: ServerPlayer) => player.displayName || player.username || (player.userId ? `User ${player.userId}` : "Unknown player");
const identity = (player: ServerPlayer) => ({ userId: player.userId ?? 0, username: player.username, displayName: player.displayName, label: nameOf(player), avatarUrl: player.avatarUrl });

function PlayerHead({ player }: { player: ServerPlayer }) {
  return (
    <>
      {player.avatarUrl || player.userId
        ? <AccountAvatar account={identity(player)} className="server-player-avatar" />
        : <span className="server-player-avatar" aria-hidden="true">?</span>}
      <span className="server-player-name">{player.username ? `@${player.username}` : nameOf(player)}</span>
    </>
  );
}

export function ServerPlayers({ serverName, list }: { serverName: string; list: ServerPlayerList | undefined }) {
  const [selectedId, setSelectedId] = useState<number | null>(null);
  // always the current entry, so the popup closes when that player leaves the list
  // or the list becomes anonymous
  const selected = selectedId === null ? null : list?.players.find((player) => player.userId === selectedId) ?? null;
  useEffect(() => { if (selectedId !== null && !selected) setSelectedId(null); }, [selectedId, selected]);
  const status = !list
    ? "Checking who is playing..."
    : !list.available
      ? list.message ?? "Players unavailable"
      : list.players.length
        ? `${list.players.length}${list.maxPlayers ? ` of ${list.maxPlayers}` : ""} playing`
        : "No players online";

  return (
    <div className="server-players">
      <span className="server-players-status">{status}</span>
      {list?.available && list.players.length > 0 && (
        <ul className="server-players-list" aria-label={`Players in ${serverName}`}>
          {list.players.map((player, index) => (
            <li key={player.userId ?? `unknown-${index}`}>
              {player.userId
                ? <button type="button" className="server-player" aria-label={`View ${nameOf(player)}`} aria-haspopup="dialog" onClick={() => setSelectedId(player.userId)}><PlayerHead player={player} /></button>
                : <span className="server-player is-unknown" data-tip="Roblox does not say who this is"><PlayerHead player={player} /></span>}
            </li>
          ))}
        </ul>
      )}
      {selected?.userId && <PlayerPopup player={selected} userId={selected.userId} onClose={() => setSelectedId(null)} />}
    </div>
  );
}

function PlayerPopup({ player, userId, onClose }: { player: ServerPlayer; userId: number; onClose: () => void }) {
  const titleId = useId();
  const [copyFailed, setCopyFailed] = useState(false);
  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopyFailed(false);
      return true;
    } catch {
      setCopyFailed(true);
      return false;
    }
  }
  return (
    <Popup className="confirm-modal" backdropClassName="confirm-modal-backdrop" onClose={onClose} closeOnBackdrop labelledBy={titleId}>
      <DialogHeader id={titleId} title="Player" onClose={onClose} />
      <div className="server-player-card">
        <AccountAvatar account={identity(player)} className="server-player-portrait" />
        <div className="server-player-identity">
          <strong>{nameOf(player)}</strong>
          {player.username && <IdentityAction label="Copy username" onCopy={() => copy(player.username)}>@{player.username}</IdentityAction>}
          <IdentityAction label="Copy user ID" onCopy={() => copy(String(userId))}>ID {userId}</IdentityAction>
        </div>
      </div>
      {copyFailed && <p className="private-server-error" role="alert">Couldn’t copy. Check clipboard access.</p>}
      <a className="account-button primary server-player-profile" href={`https://www.roblox.com/users/${userId}/profile`} target="_blank" rel="noreferrer">
        <Icon name="square-arrow-out-up-right" />
        View profile
      </a>
    </Popup>
  );
}
