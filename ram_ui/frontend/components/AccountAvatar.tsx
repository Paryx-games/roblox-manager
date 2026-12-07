import type { AccountSummary } from "../lib/ipc";
import { Icon } from "./Icon";

export type AccountIdentity = Pick<AccountSummary, "userId" | "username" | "displayName" | "label" | "avatarUrl"> & Partial<Pick<AccountSummary, "tagIds" | "group" | "isPinned" | "isPrimary" | "isDisabled" | "sortOrder" | "lastActivity" | "presenceText" | "createdAt">>;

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
    <span
      className={`${className}${account.isPrimary ? " is-primary-avatar" : ""}`}
      aria-label={account.isPrimary ? `${account.username}, primary account` : account.username}
    >
      {account.avatarUrl ? (
        <img src={account.avatarUrl} alt="" />
      ) : (
        initials(account)
      )}
    </span>
  );
}

export function StatusMark({ account }: { account: Pick<AccountSummary, "isDisabled" | "presence" | "presenceText"> }) {
  return account.isDisabled ? (
    <span className="presence-blocked" role="img" aria-label={`Disabled, ${account.presenceText}`}>
      <Icon name="ban" tone="current-color" />
    </span>
  ) : (
    <span className={`presence-dot presence-${account.presence}`} role="img" aria-label={account.presenceText} />
  );
}

/** The account list avatar. A disabled account shows a blocked symbol where its live presence dot would be. */
export function PresenceAvatar({
  account,
  large = false,
}: {
  account: AccountSummary;
  large?: boolean;
}) {
  return (
    <span
      className={`account-avatar ${large ? "account-avatar-large" : ""}`}
      data-tip={[account.isPrimary && "Primary account", account.isDisabled && "Disabled"].filter(Boolean).join(" - ") || undefined}
    >
      <span className={`account-avatar-media${account.isPrimary ? " is-primary-avatar" : ""}`}>
        {account.avatarUrl ? (
          <img src={account.avatarUrl} alt="" />
        ) : (
          initials(account)
        )}
      </span>
      <StatusMark account={account} />
      {account.isPrimary && <span className="sr-only">Primary account</span>}
    </span>
  );
}
