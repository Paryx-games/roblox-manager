import type { AccountSummary } from "../lib/ipc";

export type AccountIdentity = Pick<AccountSummary, "userId" | "username" | "displayName" | "label" | "avatarUrl"> & Partial<Pick<AccountSummary, "tagIds" | "group" | "isPinned" | "isDisabled" | "sortOrder" | "lastActivity" | "presenceText" | "createdAt">>;

function initials(account: AccountIdentity) {
  const source = account.displayName || account.username || account.label;
  return source
    .split(/\s+/)
    .map((part) => part[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
}

export function AccountAvatar({
  account,
  className = "shared-account-avatar",
}: {
  account: AccountIdentity;
  className?: string;
}) {
  return (
    <span className={className} aria-label={account.username}>
      {account.avatarUrl ? (
        <img src={account.avatarUrl} alt="" />
      ) : (
        initials(account)
      )}
    </span>
  );
}

/** The account list avatar with its live presence dot. */
export function PresenceAvatar({
  account,
  large = false,
}: {
  account: AccountSummary;
  large?: boolean;
}) {
  return (
    <span className={`account-avatar ${large ? "account-avatar-large" : ""}`}>
      <span className="account-avatar-media">
        {account.avatarUrl ? (
          <img src={account.avatarUrl} alt="" />
        ) : (
          initials(account)
        )}
      </span>
      <span
        className={`presence-dot presence-${account.presence}`}
        aria-label={account.presenceText}
      />
    </span>
  );
}
