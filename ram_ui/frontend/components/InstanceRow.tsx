import type { ReactNode } from "react";
import type { AccountSummary, InstanceSummary } from "../lib/ipc";
import { AccountAvatar } from "./AccountAvatar";
import { Icon } from "./Icon";

export function instanceKey(instance: InstanceSummary) {
  return `${instance.pid}:${instance.startTime}`;
}

/** The id of the visible reason a client's Close button is off. */
export function closeNoteId(instance: InstanceSummary) {
  return `close-note-${instance.pid}-${instance.startTime}`;
}

function InstanceIdentity({ instance, account }: { instance: InstanceSummary; account?: AccountSummary }) {
  return <span className="instance-identity">
    {account ? <AccountAvatar account={account} className="instance-avatar" /> : <span className="instance-avatar"><Icon name="app-window" /></span>}
    <span className="instance-identity-copy"><strong>{instance.label}</strong><span className="selectable-text">PID {instance.pid}{instance.userId !== null && <> - User {instance.userId}</>}</span></span>
  </span>;
}

export function InstanceRow({ instance, account, actions }: {
  instance: InstanceSummary;
  account?: AccountSummary;
  actions: ReactNode;
}) {
  const matchDescription = instance.attribution === "exact" ? "RM confirmed this account. You can close this client." : instance.attribution === "inferred" ? "RM estimated the account from launch order." : "RM couldn't identify the account, so joining its server is unavailable.";
  return <li className="instance-row">
    <div className="instance-row-summary">
      <InstanceIdentity instance={instance} account={account} />
      <span className="instance-details">
        <span><span>Place ID</span><span className="selectable-text">{instance.placeId ?? "Unknown"}</span></span>
        <span className="instance-job"><span>Job ID</span><span className="selectable-text" data-tip={instance.jobId ?? "Server ID could not be confirmed for this client"}>{instance.jobId ?? "Unknown"}</span></span>
        <span><span>Match</span><span className="instances-attribution" data-attribution={instance.attribution} data-tip={matchDescription} aria-description={matchDescription}>{instance.attribution === "exact" ? "Verified" : instance.attribution === "inferred" ? "Estimated" : "Unknown"}</span></span>
        <span><span>Launched</span><span>{instance.launchedAt ? new Date(instance.launchedAt).toLocaleString() : "Unknown"}</span></span>
      </span>
    </div>
    <div className="instance-row-actions">
      {instance.attribution !== "exact" && <p className="instance-close-note" id={closeNoteId(instance)}>RM can only close clients it has confirmed. Close this one in Roblox.</p>}
      {actions}
    </div>
  </li>;
}
