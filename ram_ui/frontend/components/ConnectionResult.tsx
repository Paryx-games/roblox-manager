import type { UserSearchResult } from "../lib/ipc";
import { ActionMenu } from "./ActionMenu";
import { IdentityAction } from "./IdentityAction";
import { Icon } from "./Icon";

export type ConnectionAction = "follow" | "friend" | "block" | "unfollow";

export function ConnectionResult({ user, busy, onAction, onJoin, onProfile, onCopy }: {
  user: UserSearchResult;
  busy: boolean;
  onAction: (action: ConnectionAction) => void;
  onJoin: () => void;
  onProfile: () => void;
  /** Resolves true once the value is on the clipboard. */
  onCopy: (value: string, label: string) => Promise<boolean>;
}) {
  return (
    <li className="connection-result">
      <span className="connection-avatar">
        {user.avatarUrl ? <img src={user.avatarUrl} alt="" /> : user.username.slice(0, 1).toUpperCase()}
      </span>
      <div className="connection-identity">
        <IdentityAction className="connection-name" label="Open profile in browser" icon="square-arrow-out-up-right" onClick={onProfile}>{user.displayName}</IdentityAction>
        <div className="connection-handles">
          <IdentityAction label="Copy username" onCopy={() => onCopy(user.username, "username")}>@{user.username}</IdentityAction>
          <IdentityAction label="Copy user ID" onCopy={() => onCopy(String(user.userId), "user ID")}>ID: {user.userId}</IdentityAction>
        </div>
      </div>
      <div className="connection-actions">
        <button className="account-button primary" type="button" disabled={busy} onClick={onJoin}><Icon name="launch" tone="current-color" />Join game</button>
        <button className="account-button" type="button" disabled={busy} onClick={() => onAction("friend")}>Friend</button>
        <button className="account-button" type="button" disabled={busy} onClick={() => onAction("follow")}>Follow</button>
        <ActionMenu label={`More actions for ${user.displayName}`} items={[
          { label: "Unfollow", icon: "close", disabled: busy, onSelect: () => onAction("unfollow") },
          { label: "Block", icon: "shield-x", danger: true, disabled: busy, onSelect: () => onAction("block") },
        ]} />
      </div>
    </li>
  );
}
