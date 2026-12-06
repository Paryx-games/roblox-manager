import { useEffect, useId, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useWorkspaceActive } from "../hooks/useWorkspaceActive";
import { cachedPrivateServerPlayers, setPrivateServerPlayersActive, type ServerPlayer, type ServerPlayerList, type ServerPlayersSnapshot } from "../lib/ipc";
import { AccountAvatar } from "./AccountAvatar";
import { DialogActions, DialogHeader } from "./Dialog";
import { RefreshIcon } from "./Feedback";
import { Icon } from "./Icon";
import { IdentityAction } from "./IdentityAction";
import { Popup } from "./Popup";

/**
 * Player lists by bookmark address. RM looks them up in the background while this
 * workspace is on screen and publishes them as events, already filtered for the
 * anonymise setting, so nothing here polls Roblox or decides what may be shown.
 */
// strictly rising, and ahead of any earlier page load, so RM can tell which call was last sent
let lastSequence = 0;
const nextSequence = () => (lastSequence = Math.max(lastSequence + 1, Date.now()));

export function useServerPlayers() {
  const [lists, setLists] = useState<Record<string, ServerPlayerList>>({});
  const [failed, setFailed] = useState(false);
  const [connection, setConnection] = useState(0);
  const active = useWorkspaceActive();

  useEffect(() => {
    let alive = true;
    let published = false;
    const subscription = listen<ServerPlayersSnapshot>("private-server-players-updated", (event) => {
      if (!alive) return;
      published = true;
      setFailed(false);
      setLists(event.payload.lists);
    });
    subscription.catch(() => { if (alive) setFailed(true); });
    // a published event is newer than this snapshot, so it wins
    cachedPrivateServerPlayers()
      .then((snapshot) => { if (alive && !published) setLists(snapshot.lists); })
      .catch(() => { if (alive) setFailed(true); });
    return () => {
      alive = false;
      void subscription.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [connection]);

  useEffect(() => {
    // a hidden workspace stays mounted, so RM is told to stop while it is away.
    // Each call carries its place in the order sent, so a slow one cannot undo a later one.
    setPrivateServerPlayersActive(active, nextSequence()).catch(() => setFailed(true));
    return () => { void setPrivateServerPlayersActive(false, nextSequence()).catch(() => {}); };
  }, [active, connection]);

  // listens again, and asks RM for what it holds, after live updates were lost
  const reconnect = () => { setFailed(false); setConnection((value) => value + 1); };
  return { lists, failed, reconnect };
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

export function ServerPlayers({ serverName, list, failed = false, onReconnect }: { serverName: string; list: ServerPlayerList | undefined; failed?: boolean; onReconnect?: () => void }) {
  const [selectedId, setSelectedId] = useState<number | null>(null);
  // always the current entry, so the popup closes when that player leaves the list
  // or the list becomes anonymous
  const selected = selectedId === null ? null : list?.players.find((player) => player.userId === selectedId) ?? null;
  useEffect(() => { if (selectedId !== null && !selected) setSelectedId(null); }, [selectedId, selected]);
  const status = !list
    ? failed ? "Players could not be loaded" : "Checking who is playing..."
    : !list.available
      ? list.message ?? "Players unavailable"
      : list.players.length
        ? `${list.players.length}${list.maxPlayers ? ` of ${list.maxPlayers}` : ""} playing`
        : "No players online";

  return (
    <div className="server-players">
      <span className="server-players-status">
        {status}
        {list && failed && (
          <>
            {" - last known, no longer updating"}
            {onReconnect && <button type="button" className="icon-button bordered" aria-label="Reconnect live player updates" data-tip="Listen for player updates again" onClick={onReconnect}><RefreshIcon spinning={false} /></button>}
          </>
        )}
      </span>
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
      <DialogActions>
        <a className="account-button primary server-player-profile" href={`https://www.roblox.com/users/${userId}/profile`} target="_blank" rel="noreferrer">
          <Icon name="square-arrow-out-up-right" />
          View profile
        </a>
      </DialogActions>
    </Popup>
  );
}
