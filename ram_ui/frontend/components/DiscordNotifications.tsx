import { DialogActions, DialogHeader } from "./Dialog";
import { useEffect, useRef, useState } from "react";
import { Icon } from "./Icon";
import { Popup } from "./Popup";
import { ConfirmModal } from "./ConfirmModal";
import { getDiscordDestinationOrigins, openDiscordChannel, type DiscordDestinationOrigin, getDiscordNotifications, resetDiscordNotifications, saveDiscordNotifications, saveDiscordDestination, removeDiscordDestination, testDiscordDestination, testDiscordWebhook, operationError, type DiscordNotificationSettings, type DiscordDestination, type DiscordEvent, type SettingsInfoCard } from "../lib/ipc";
import { InfoTip } from "./InfoTip";
import { ActionMenu, type MenuEntry } from "./ActionMenu";

type EventOption = { key: DiscordEvent; label: string; info: string };

const eventGroups: { title: string; events: EventOption[] }[] = [
  {
    title: "Accounts and launching",
    events: [
      { key: "moderationDetected", label: "Moderation detected", info: "discord_moderation" },
      { key: "sessionExpired", label: "Account session expired", info: "discord_expiry" },
      { key: "batchLaunchFinished", label: "Batch launch finished", info: "discord_batch" },
      { key: "launchFailed", label: "Launch request failed", info: "discord_launch_failure" },
      { key: "clientExited", label: "Roblox client exited", info: "discord_client_exit" },
      { key: "resourceLimitExceeded", label: "Roblox resource threshold reached", info: "discord_resource_limit" },
    ],
  },
  {
    title: "Friends",
    events: [
      { key: "friendRequestReceived", label: "Friend request received", info: "discord_friend_received" },
      { key: "friendRequestSent", label: "Friend request sent", info: "discord_friend_sent" },
      { key: "friendAdded", label: "Friend added", info: "discord_friend_added" },
      { key: "friendRemoved", label: "Friend removed", info: "discord_friend_removed" },
      { key: "friendRequestDeclined", label: "Friend request declined", info: "discord_friend_declined" },
      { key: "userBlocked", label: "User blocked", info: "discord_friend_blocked" },
    ],
  },
];

export function DiscordNotifications({ hasWebhook, onConfiguredChange, onBusyChange, infoCards }: {
  hasWebhook: boolean;
  onConfiguredChange: (configured: boolean) => void;
  onBusyChange: (busy: boolean) => void;
  infoCards: Record<string, SettingsInfoCard>;
}) {
  const [settings, setSettings] = useState<DiscordNotificationSettings | null>(null);
  const [busy, setBusy] = useState<"load" | "save" | "test" | "remove" | "preferences" | null>("load");
  const [error, setError] = useState("");
  const [feedback, setFeedback] = useState("");
  const [modalOpen, setModalOpen] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [removing, setRemoving] = useState<DiscordDestination | null>(null);
  const [url, setUrl] = useState("");
  const [name, setName] = useState("");
  const [editingId, setEditingId] = useState<string | null>(null);
  const pending = useRef(false);
  const [origins, setOrigins] = useState<Record<string, DiscordDestinationOrigin> | null>(null);
  // bumped when a URL changes, since replacing one keeps the destination's id
  const [originRevision, setOriginRevision] = useState(0);
  const destinationIds = settings?.destinations.map((item) => item.id).join() ?? "";
  useEffect(() => {
    let active = true;
    setOrigins(null);
    if (!destinationIds) return;
    getDiscordDestinationOrigins()
      .then((found) => { if (active) setOrigins(Object.fromEntries(found.map((item) => [item.id, item]))); })
      .catch(() => { if (active) setOrigins({}); });
    return () => { active = false; };
  }, [destinationIds, originRevision]);

  async function copyId(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      return true;
    } catch {
      setError("Couldn’t copy the ID. Check clipboard access and try again.");
      return false;
    }
  }

  function originTip(id: string) {
    if (!origins) return "Looking up server and channel...";
    const { serverId, channelId, webhookName } = origins[id] ?? {};
    if (!serverId || !channelId) return "Server and channel unavailable";
    return [webhookName && `Posts as ${webhookName}`, `Server ID ${serverId}`, `Channel ID ${channelId}`].filter(Boolean).join("\n");
  }

  function originActions(id: string): MenuEntry[] {
    const { serverId, channelId } = origins?.[id] ?? {};
    if (!serverId || !channelId) return [];
    return [
      { label: "Copy server ID", icon: "copy", onCopy: () => copyId(serverId) },
      { label: "Copy channel ID", icon: "copy", onCopy: () => copyId(channelId) },
      { label: "Open channel in Discord", icon: "link", onSelect: () => void openDiscordChannel(serverId, channelId).catch((reason) => setError(operationError(reason, "Discord could not be opened."))) },
      "separator",
    ];
  }
  useEffect(() => {
    let active = true;
    getDiscordNotifications().then((value) => { if (active) setSettings(value); }).catch((reason) => { if (active) setError(operationError(reason, "Couldn’t load notification settings. Try again.")); }).finally(() => { if (active) setBusy(null); });
    return () => { active = false; };
  }, []);
  useEffect(() => { onBusyChange(busy !== null); return () => onBusyChange(false); }, [busy, onBusyChange]);

  async function run(action: Exclude<typeof busy, null>, operation: () => Promise<void>) {
    if (busy || pending.current) return;
    pending.current = true;
    setBusy(action);
    setError("");
    setFeedback("");
    try { await operation(); }
    catch (reason) { setError(operationError(reason, "Couldn’t update Discord. Try again or replace the webhook.")); }
    finally { pending.current = false; setBusy(null); }
  }
  function close() { if (!busy) { setModalOpen(false); setUrl(""); } }
  function save() {
    void run("save", async () => {
      const next = await saveDiscordDestination(editingId, name.trim(), url.trim());
      setSettings(next);
      setOriginRevision((current) => current + 1);
      onConfiguredChange(next.destinations.length > 0);
      setModalOpen(false);
      setUrl("");
      setFeedback("Webhook saved. Send a test to check it works.");
    });
  }
  function openEditor(destination?: DiscordDestination) {
    setEditingId(destination?.id ?? null);
    setName(destination?.name ?? "");
    setUrl("");
    setError("");
    setFeedback("");
    setModalOpen(true);
  }
  function testDestination(destination: DiscordDestination) {
    void run("test", async () => { await testDiscordDestination(destination.id); setFeedback(`Test sent to ${destination.name}.`); });
  }
  function remove(destination: DiscordDestination) {
    void run("remove", async () => {
      const next = await removeDiscordDestination(destination.id);
      setSettings(next);
      onConfiguredChange(next.destinations.length > 0);
      setRemoving(null);
      setFeedback(`${destination.name} removed.`);
    });
  }
  function updateDestination(id: string, change: (destination: DiscordDestination) => DiscordDestination) {
    if (!settings) return;
    update({ ...settings, destinations: settings.destinations.map(item => item.id === id ? change(item) : item) });
  }
  function test(candidate = "") {
    void run("test", async () => { await testDiscordWebhook(candidate); setFeedback("Test sent. Check your Discord channel."); });
  }
  function preference(key: DiscordEvent | "enabled", enabled: boolean) {
    if (!settings) return;
    const next = { ...settings, [key]: enabled };
    void run("preferences", async () => { await saveDiscordNotifications(next); setSettings(next); setFeedback("Notification preference saved."); });
  }
  function update(next: DiscordNotificationSettings) {
    void run("preferences", async () => { await saveDiscordNotifications(next); setSettings(next); setFeedback("Discord preferences saved."); });
  }
  const destinations = settings?.destinations ?? [];
  const full = destinations.length >= 16;

  function routeMenu(option: EventOption) {
    const chosen = destinations.filter(item => item.events.includes(option.key));
    const summary = !destinations.length ? "No webhooks" : !chosen.length ? "Not sent" : chosen.length === 1 ? chosen[0].name : chosen.length === destinations.length ? "All webhooks" : `${chosen.length} webhooks`;
    return <ActionMenu
      label={`Destinations for ${option.label}: ${summary}`}
      tip={destinations.length ? "Choose webhooks" : "Add a webhook first"}
      triggerClassName="account-button discord-route"
      triggerContent={<><span>{summary}</span><Icon name="chevron-down" /></>}
      disabled={!destinations.length}
      items={destinations.map(destination => ({
        label: destination.name,
        detail: destination.enabled ? undefined : "Paused",
        checkbox: true,
        checked: destination.events.includes(option.key),
        keepOpen: true,
        busy: busy !== null,
        onSelect: () => updateDestination(destination.id, item => ({ ...item, events: item.events.includes(option.key) ? item.events.filter(key => key !== option.key) : [...item.events, option.key] })),
      }))}
    />;
  }

  return <div className="discord-notifications" aria-busy={busy !== null}>
    <label className="settings-toggle"><input type="checkbox" checked={settings?.enabled ?? false} disabled={busy !== null || !settings} onChange={event => preference("enabled", event.target.checked)} /><span>Enable Discord notifications</span></label>

    <div className="discord-heading">
      <h4>Webhooks</h4>
      {infoCards.discord_webhook && <InfoTip text={infoCards.discord_webhook.text} kind={infoCards.discord_webhook.kind} />}
      <button className="account-button primary" type="button" disabled={busy !== null || !settings || full} data-tip={full ? "RM saves up to 16 webhooks" : undefined} onClick={() => openEditor()}><Icon name="add" tone="current-color" />Add webhook</button>
    </div>
    {destinations.length ? <ul className="discord-list" aria-label="Saved webhooks">
      {destinations.map(destination => <li key={destination.id}>
        <label className="settings-toggle"><input type="checkbox" aria-label={`Enable ${destination.name}`} checked={destination.enabled} disabled={busy !== null} onChange={event => { const enabled = event.target.checked; updateDestination(destination.id, item => ({ ...item, enabled })); }} /></label>
        <div className="discord-list-name">
          <div className="discord-list-title"><strong>{destination.name}</strong><InfoTip text={originTip(destination.id)} /></div>
          <span>{destination.enabled ? `${destination.events.length} ${destination.events.length === 1 ? "event" : "events"}` : "Paused"}</span>
        </div>
        <button className="account-button" type="button" disabled={busy !== null} onClick={() => testDestination(destination)}>Send test</button>
        <ActionMenu label={`More actions for ${destination.name}`} items={[
          ...originActions(destination.id),
          { label: "Replace webhook URL", icon: "pencil", disabled: busy !== null, onSelect: () => openEditor(destination) },
          { label: "Remove webhook", icon: "delete", danger: true, disabled: busy !== null, onSelect: () => { setError(""); setFeedback(""); setRemoving(destination); } },
        ]} />
      </li>)}
    </ul> : <p className="discord-empty">{busy === "load" ? "Loading notification preferences..." : !settings && hasWebhook ? "A webhook is saved, but preferences did not load." : "No webhooks yet. Add one to start receiving notifications."}</p>}

    {eventGroups.map(group => <div key={group.title}>
      <div className="discord-heading"><h4>{group.title}</h4></div>
      <ul className="discord-list">
        {group.events.map(option => <li key={option.key}>
          <label className="settings-toggle"><input type="checkbox" checked={settings?.[option.key] ?? false} disabled={busy !== null || !settings} onChange={event => preference(option.key, event.target.checked)} /><span>{option.label}</span></label>
          {infoCards[option.info] && <InfoTip text={infoCards[option.info].text} />}
          {routeMenu(option)}
        </li>)}
      </ul>
    </div>)}

    {!modalOpen && !removing && error && <p className="settings-error-text" role="alert">{error}</p>}
    {!modalOpen && feedback && <p className="settings-muted" role="status">{feedback}</p>}
    {!settings && busy === null && <div className="settings-action-row">
      <button className="account-button" type="button" onClick={() => void run("load", async () => { setSettings(await getDiscordNotifications()); })}>Retry loading preferences</button>
      <button className="account-button danger" type="button" onClick={() => setConfirmReset(true)}>Reset notification preferences</button>
    </div>}
    {removing && <ConfirmModal destructive title={`Remove ${removing.name}?`} message={<><p>RM deletes the saved webhook URL and its event routing. The webhook itself stays in Discord.</p>{error && <p role="alert">{error}</p>}</>} confirmLabel={busy === "remove" ? "Removing..." : "Remove webhook"} busy={busy !== null} confirmDisabled={busy !== null} onCancel={() => { if (!busy) { setRemoving(null); setError(""); } }} onConfirm={() => remove(removing)} />}
    {confirmReset && <ConfirmModal destructive title="Reset notification preferences?" message={<><p>Delivery will be paused and routing reset. Your current preferences will be backed up. The primary webhook is kept if saved; additional destinations must be added again.</p>{error && <p role="alert">{error}</p>}</>} confirmLabel={busy ? "Resetting..." : "Reset preferences"} confirmIcon="refresh" busy={busy !== null} confirmDisabled={busy !== null} onCancel={() => { if (!busy) setConfirmReset(false); }} onConfirm={() => void run("preferences", async () => { const next = await resetDiscordNotifications(); setSettings(next); onConfiguredChange(next.destinations.length > 0); setConfirmReset(false); setFeedback("Notification preferences reset. Delivery is paused. Review routing before enabling notifications."); })} />}
    {modalOpen && <Popup className="group-editor settings-webhook-modal" backdropClassName="group-editor-backdrop" onClose={close} closeOnBackdrop labelledBy="settings-webhook-title" describedBy="settings-webhook-description" busy={busy !== null}>
      <DialogHeader id="settings-webhook-title" title={editingId ? "Replace Discord webhook" : "Add Discord webhook"} onClose={close} busy={busy !== null} />
      <p id="settings-webhook-description">Create a webhook for a Discord text channel and paste its URL here. RM stores the URL in Windows Credential Manager.{editingId ? " Replacing it keeps the event routing and enabled state." : ""}</p>
      <form onSubmit={event => { event.preventDefault(); if (name.trim() && url.trim()) save(); }}>
        <div className="group-editor-field">
          <label htmlFor="discord-webhook-name">Name</label>
          <input id="discord-webhook-name" value={name} maxLength={40} disabled={busy !== null} onChange={event => setName(event.target.value)} placeholder="e.g. Moderation alerts" />
        </div>
        <div className="group-editor-field">
          <label htmlFor="discord-webhook-url">Webhook URL</label>
          <input id="discord-webhook-url" type="password" autoComplete="off" spellCheck={false} placeholder="https://discord.com/api/webhooks/..." value={url} disabled={busy !== null} onChange={(event) => setUrl(event.target.value)} />
        </div>
        {error && <p className="settings-error-text" role="alert">{error}</p>}
        {feedback && <p className="settings-muted" role="status">{feedback}</p>}
        <DialogActions className="settings-webhook-actions">
          <button className="account-button" type="button" disabled={!url.trim() || busy !== null} onClick={() => test(url.trim())}>{busy === "test" ? "Sending..." : "Send test"}</button>
          <button className="account-button primary" type="submit" disabled={!name.trim() || !url.trim() || busy !== null}>{busy === "save" ? "Saving..." : "Save webhook"}</button>
        </DialogActions>
      </form>
    </Popup>}
  </div>;
}
