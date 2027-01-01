import { RefreshIcon } from "./components/Feedback";
import { useEffect, useRef, useState } from "react";
import { AccountPicker } from "./components/AccountPicker";
import { InstanceRow, closeNoteId, instanceKey } from "./components/InstanceRow";
import { RangeField, RangeNumberField, SettingRow, ToggleField } from "./components/SettingRow";
import Select from "./components/Select";
import { Icon } from "./components/Icon";
import { Collapse } from "./components/Collapse";
import { LoadingSkeleton } from "./components/LoadingSkeleton";
import { ConfirmModal } from "./components/ConfirmModal";
import { Toast, type ToastItem } from "./components/Toast";
import { PageActions, ToolbarGroup } from "./components/Toolbar";
import { arrangeAccountWindows, focusInstance, getSettings, getClientLaunchSettings, getResourceMonitorSettings, saveClientLaunchSettings, saveResourceMonitorSettings, joinUserGame, killAllAccounts, killInstance, operationError, type AccountSummary, type ClientLaunchSettings, type InstanceSummary, type InstanceWorkspace, type LaunchProgress, type ResourceMonitorSettings, type ResourceMonitorSettingsUpdate } from "./lib/ipc";
import { hasResourceMonitorSettingsChanged } from "./lib/resourceMonitorSettings";

const phaseLabels: Record<LaunchProgress["phase"], string> = {
  queued: "Queued",
  starting: "Starting Roblox",
  retrying: "Retrying Roblox request",
  started: "Roblox started",
  failed: "Launch failed",
  blocked: "Launch blocked",
};

const defaultSettings: ClientLaunchSettings = { enabled: false, rmOnly: true, fps: 60, graphics: 5, fullscreen: false, muted: false };
const defaultResourceSettings: ResourceMonitorSettingsUpdate = { cpuLimitPercent: null, memoryLimitMb: null, cpuAction: "warn", memoryAction: "warn" };
const fpsOptions = ["30", "60", "120", "144", "240"].map((value) => ({ value, label: `${value} FPS` }));
const cpuActionOptions = [{ value: "warn", label: "Warn" }, { value: "throttle", label: "Slow down" }, { value: "kill", label: "Close" }];
const memoryActionOptions = [{ value: "warn", label: "Warn" }, { value: "kill", label: "Close" }];

const controlsTabs = [["launch", "Launch"], ["limits", "Limits"]] as const;
type ControlsTab = (typeof controlsTabs)[number][0];

export function InstancesPage({ workspace, accounts, selectedIds, onSelectedIdsChange, launches, isLoading, error, onRefresh }: {
  workspace: InstanceWorkspace;
  accounts: AccountSummary[];
  selectedIds: Set<number>;
  onSelectedIdsChange: (ids: Set<number>) => void;
  launches: LaunchProgress[];
  isLoading: boolean;
  error: string | null;
  onRefresh: () => Promise<void>;
}) {
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [pendingAction, setPendingAction] = useState<string | null>(null);
  const [closeTarget, setCloseTarget] = useState<InstanceSummary | "all" | null>(null);
  const [toast, setToast] = useState<ToastItem | null>(null);
  const [controlsTab, setControlsTab] = useState<ControlsTab>("launch");
  const [draft, setDraft] = useState<ClientLaunchSettings>(defaultSettings);
  const [savedSettings, setSavedSettings] = useState<ClientLaunchSettings>(defaultSettings);
  const [settingsLoading, setSettingsLoading] = useState(true);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [settingsRevision, setSettingsRevision] = useState(0);
  const [resourceDraft, setResourceDraft] = useState<ResourceMonitorSettingsUpdate>(defaultResourceSettings);
  const [resourceSaved, setResourceSaved] = useState<ResourceMonitorSettingsUpdate>(defaultResourceSettings);
  const [resourceMaximum, setResourceMaximum] = useState<number | null>(null);
  const [resourceLoading, setResourceLoading] = useState(true);
  const [resourceError, setResourceError] = useState<string | null>(null);
  const [resourceRevision, setResourceRevision] = useState(0);
  const actionPending = useRef(false);
  const launchAccounts = accounts.filter((account) => account.canLaunch && !account.cookieExpired);
  const controlsDisabled = settingsLoading || settingsError !== null || pendingAction !== null;
  const hasSettingsChanges = JSON.stringify(draft) !== JSON.stringify(savedSettings);
  const hasResourceChanges = hasResourceMonitorSettingsChanged(resourceDraft, resourceSaved);

  useEffect(() => {
    let cancelled = false;
    setSettingsLoading(true);
    setSettingsError(null);
    void getClientLaunchSettings().then((settings) => {
      if (cancelled) return;
      setDraft(settings);
      setSavedSettings(settings);
    }).catch((failure) => {
      if (!cancelled) setSettingsError(operationError(failure, "Client launch settings could not be loaded."));
    }).finally(() => { if (!cancelled) setSettingsLoading(false); });
    return () => { cancelled = true; };
  }, [settingsRevision]);

  useEffect(() => {
    let cancelled = false;
    setResourceLoading(true);
    setResourceError(null);
    void getResourceMonitorSettings().then((settings: ResourceMonitorSettings) => {
      if (cancelled) return;
      const { systemMemoryLimitMb, ...editable } = settings;
      setResourceMaximum(systemMemoryLimitMb);
      setResourceDraft(editable);
      setResourceSaved(editable);
    }).catch((failure) => {
      if (!cancelled) setResourceError(operationError(failure, "Resource monitoring settings could not be loaded."));
    }).finally(() => { if (!cancelled) setResourceLoading(false); });
    return () => { cancelled = true; };
  }, [resourceRevision]);

  function updateSettings(update: Partial<ClientLaunchSettings>) {
    if (controlsDisabled) return;
    setDraft((current) => ({ ...current, ...update }));
  }

  function updateResourceSettings(update: Partial<ResourceMonitorSettingsUpdate>) {
    if (pendingAction !== null) return;
    setResourceDraft((current) => ({ ...current, ...update }));
  }

  async function saveControls() {
    await runAction("save-controls", async () => {
      const saved = await saveClientLaunchSettings(draft);
      setDraft(saved);
      setSavedSettings(saved);
    }, draft.enabled ? "Settings saved for future Roblox launches" : "Launch overrides disabled", draft.enabled ? `${draft.fps} FPS, graphics quality ${draft.graphics}, fullscreen ${draft.fullscreen ? "on" : "off"} and audio mute ${draft.muted ? "on" : "off"} were saved. ${draft.rmOnly ? "Only RM launches will use these overrides." : "RM launches will update Roblox's shared settings, which also affect launches outside RM."} Existing clients are unchanged.` : "RM will stop reapplying overrides before launch. Roblox keeps its last saved settings; existing clients are unchanged.");
  }

  async function resetControls() {
    await runAction("reset-controls", async () => {
      await saveClientLaunchSettings(defaultSettings);
      setSettingsRevision((current) => current + 1);
    }, "Launch overrides reset", "Saved shared launch overrides were reset and disabled. Roblox retains its last saved settings; running clients were not changed.");
  }

  async function saveResourceControls() {
    await runAction("save-resource-controls", async () => {
      const saved = await saveResourceMonitorSettings(resourceDraft);
      const { systemMemoryLimitMb, ...editable } = saved;
      setResourceMaximum(systemMemoryLimitMb);
      setResourceDraft(editable);
      setResourceSaved(editable);
    }, "Resource monitoring saved", "Limits apply while RM is running, to clients whose account it has confirmed. Slow down starts with clients launched from now on; running clients are slowed when they go over the limit.");
  }

  async function runAction(action: string, operation: () => Promise<unknown>, success?: string, detail?: string) {
    if (actionPending.current) return;
    actionPending.current = true;
    setPendingAction(action);
    try {
      await operation();
      if (success) setToast({ id: Date.now(), message: detail ?? success, kind: "success", duration: "standard" });
    } catch (error) {
      setToast({ id: Date.now(), title: "Instance action failed", message: `Couldn’t ${action.startsWith("focus-") ? "focus this window" : action.startsWith("join-") ? "join this server" : action === "close" ? "close Roblox" : action === "save-controls" ? "save launch settings" : action === "save-resource-controls" ? "save resource monitoring settings" : action === "reset-controls" ? "reset launch settings" : action === "check-confirmation" ? "check the close-confirmation setting" : action === "arrange" ? "arrange Roblox windows" : action}. ${operationError(error, "Refresh Instances and try again.")}`, kind: "error", duration: "long" });
    } finally {
      actionPending.current = false;
      setPendingAction(null);
    }
  }

  async function requestKillAll() {
    await runAction("check-confirmation", async () => {
      const settings = await getSettings();
      if (settings.config.confirmKillAll) setCloseTarget("all");
      else {
        await killAllAccounts();
        await onRefresh();
        setToast({ id: Date.now(), message: "Closed all Roblox clients.", kind: "success", duration: "standard" });
      }
    });
  }

  function confirmClose() {
    const target = closeTarget;
    setCloseTarget(null);
    if (!target) return;
    void runAction("close", async () => {
      if (target === "all") await killAllAccounts();
      else await killInstance(target);
      await onRefresh();
    }, target === "all" ? "Roblox clients closed" : "Instance closed", target === "all" ? "Closed all Roblox clients." : `Closed Roblox for ${target.label}.`);
  }

  async function joinServer(target: InstanceSummary) {
    if (target.userId === null) return;
    const targetUserId = target.userId;
    const userIds = launchAccounts.filter((account) => selectedIds.has(account.userId) && account.userId !== targetUserId).map((account) => account.userId);
    if (!userIds.length) return;
    await runAction(`join-${target.pid}`, async () => {
      // one account's failure must not stop the others from joining
      const failures: string[] = [];
      for (const userId of userIds) {
        try {
          await joinUserGame(userId, targetUserId);
        } catch (error) {
          const label = launchAccounts.find((account) => account.userId === userId)?.label ?? `User ${userId}`;
          failures.push(`${label}: ${operationError(error, "The launch could not be requested.")}`);
        }
      }
      const requested = userIds.length - failures.length;
      setToast(failures.length
        ? { id: Date.now(), title: `${requested} of ${userIds.length} joins requested`, message: failures.join(" "), kind: requested ? "warning" : "error", duration: "long" }
        : { id: Date.now(), title: "Joining server", message: `Joining with ${requested} ${requested === 1 ? "account" : "accounts"}. Check Instances for progress.`, kind: "success", duration: "standard" });
    });
  }

  return <>
    <main className="instances-page assets-page" data-walkthrough="instances">
      <div className="assets-main">
        <div className="header-row">
          <h1 className="header-title">Instances</h1>
          <PageActions>
            <ToolbarGroup label="Client tools">
              <button className="account-button" type="button" disabled={isLoading || pendingAction !== null} onClick={() => void onRefresh()}><RefreshIcon spinning={isLoading} />{isLoading ? "Refreshing..." : "Refresh"}</button>
              <button className="account-button" type="button" disabled={!workspace.runningCount || pendingAction !== null || isLoading} onClick={() => void runAction("arrange", arrangeAccountWindows, "Windows arranged", "Roblox windows arranged using your saved layout.")}><Icon name="grid" />{pendingAction === "arrange" ? "Arranging..." : "Arrange windows"}</button>
            </ToolbarGroup>
            <ToolbarGroup label="Close clients" tone="danger">
              <button className="account-button danger" type="button" disabled={!workspace.runningCount || pendingAction !== null || isLoading} onClick={() => void requestKillAll()}><Icon name="kill" tone="current-color" />{pendingAction === "check-confirmation" || pendingAction === "close" ? "Working..." : "Close all Roblox"}</button>
            </ToolbarGroup>
          </PageActions>
        </div>
        <div className="assets-toolbar instances-join-section">
          <span className="instances-picker-label">Join server as</span>
          <div className="instances-join-picker" data-tip={launchAccounts.length ? "Choose accounts, then use Join server on a client" : "Add a valid account in Accounts to join a server"}><AccountPicker accounts={launchAccounts} mode="multiple" showAllAccounts open={isPickerOpen} onOpenChange={setIsPickerOpen} selectedIds={selectedIds} onSelectedIdsChange={onSelectedIdsChange} disabled={pendingAction !== null || !launchAccounts.length} unselectedLabel="Select accounts" /></div>
          <span className="instances-count" role="status">{isLoading ? "Checking clients..." : error ? "Client status unavailable" : `${workspace.runningCount} client${workspace.runningCount === 1 ? "" : "s"} running`}</span>
        </div>
        {launches.length > 0 && <div className="assets-notice" role="status">{launches.map((launch) => <p key={launch.requestId}>{accounts.find((account) => account.userId === launch.userId)?.label ?? "Account"}: {phaseLabels[launch.phase]}</p>)}</div>}
        <div className="instances-workspace">
          <section className="instances-list-panel" aria-label="Running clients" aria-busy={isLoading}>
            {isLoading ? <LoadingSkeleton layout="results" label="Loading running instances" /> : error ? <div className="instances-empty" role="alert"><p className="selectable-text">{error}</p><button className="account-button" type="button" onClick={() => void onRefresh()}><Icon name="refresh" />Retry</button></div> : workspace.instances.length === 0 ? <div className="account-empty-inline"><Icon name="app-window" /><strong>No Roblox clients running</strong><span>Launch an account from Accounts, Presets or Private Servers to track it here.</span></div> : <ul className="instances-client-list">{workspace.instances.map((instance) => {
                const canJoin = instance.userId !== null && launchAccounts.some((account) => selectedIds.has(account.userId) && account.userId !== instance.userId);
                return <InstanceRow key={instanceKey(instance)} instance={instance} account={accounts.find((account) => account.userId === instance.userId)} actions={<>
                    <button className="account-button" type="button" disabled={pendingAction !== null} onClick={() => void runAction(`focus-${instance.pid}`, () => focusInstance(instance), "Window focused", `Switched to ${instance.label}’s Roblox window.`)}><Icon name="focus" />{pendingAction === `focus-${instance.pid}` ? "Focusing..." : "Focus"}</button>
                    <button className="account-button" type="button" disabled={!canJoin || pendingAction !== null} data-tip={instance.userId === null ? "Identify this client's account before joining its server" : !canJoin ? "Select another valid account above to join this client's server" : "Launch the selected accounts into this client's server"} onClick={() => void joinServer(instance)}><Icon name="launch" />{pendingAction === `join-${instance.pid}` ? "Joining..." : "Join server"}</button>
                    <button className="account-button danger" type="button" disabled={instance.attribution !== "exact" || pendingAction !== null} data-tip={instance.attribution === "exact" ? "Close this Roblox client" : undefined} aria-describedby={instance.attribution === "exact" ? undefined : closeNoteId(instance)} onClick={() => setCloseTarget(instance)}><Icon name="kill" tone="current-color" />Close</button>
                  </>} />;
              })}</ul>}
          </section>
          <aside className="instances-sidebar" aria-label="Client controls">
            <div className="instances-sidebar-tabs" role="tablist" aria-label="Client control sections" onKeyDown={(event) => {
              if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
              event.preventDefault();
              const next = event.key === "Home" || (event.key !== "End" && controlsTab === "limits") ? 0 : 1;
              setControlsTab(controlsTabs[next][0]);
              event.currentTarget.querySelectorAll<HTMLButtonElement>("button")[next]?.focus();
            }}>{controlsTabs.map(([value, label]) => <button key={value} id={`instances-tab-${value}`} type="button" role="tab" tabIndex={controlsTab === value ? 0 : -1} aria-selected={controlsTab === value} aria-controls="instances-controls" onClick={() => setControlsTab(value)}>{label}</button>)}</div>
            <div className="instances-sidebar-body" id="instances-controls" role="tabpanel" aria-labelledby={`instances-tab-${controlsTab}`}>
              {controlsTab === "launch" ? settingsLoading ? <LoadingSkeleton layout="status" label="Loading client launch settings" /> : settingsError ? <div className="instances-empty" role="alert"><p className="selectable-text">{settingsError}</p><button className="account-button" type="button" disabled={pendingAction !== null} onClick={() => setSettingsRevision((current) => current + 1)}>Retry</button><button className="account-button" type="button" disabled={pendingAction !== null} onClick={() => void resetControls()}>{pendingAction === "reset-controls" ? "Resetting..." : "Reset launch settings"}</button></div> : <>
                <SettingRow label="Apply on launch" tip="Applies to clients launched from now on. Running clients do not change.">{(labelId, descriptionId) => <ToggleField checked={draft.enabled} onChange={(enabled) => updateSettings({ enabled })} labelId={labelId} descriptionId={descriptionId} disabled={controlsDisabled} />}</SettingRow>
                <Collapse open={draft.enabled}>
                  <SettingRow label="Only RM launches" tip="On: RM applies these for its launches and restores your Roblox settings once the client is in game. Off: the changes stay.">{(labelId, descriptionId) => <ToggleField checked={draft.rmOnly} onChange={(rmOnly) => updateSettings({ rmOnly })} labelId={labelId} descriptionId={descriptionId} disabled={controlsDisabled} />}</SettingRow>
                  <SettingRow label="FPS limit">{() => <Select value={String(draft.fps)} options={fpsOptions} onChange={(fps) => updateSettings({ fps: Number(fps) })} ariaLabel="FPS limit for future launches" disabled={controlsDisabled} />}</SettingRow>
                  <SettingRow label="Graphics quality">{(labelId, descriptionId) => <RangeField min={1} max={10} value={draft.graphics} onChange={(graphics) => updateSettings({ graphics })} labelId={labelId} descriptionId={descriptionId} disabled={controlsDisabled} />}</SettingRow>
                  <SettingRow label="Fullscreen">{(labelId, descriptionId) => <ToggleField checked={draft.fullscreen} onChange={(fullscreen) => updateSettings({ fullscreen })} labelId={labelId} descriptionId={descriptionId} disabled={controlsDisabled} />}</SettingRow>
                  <SettingRow label="Muted audio">{(labelId, descriptionId) => <ToggleField checked={draft.muted} onChange={(muted) => updateSettings({ muted })} labelId={labelId} descriptionId={descriptionId} disabled={controlsDisabled} />}</SettingRow>
                </Collapse>
              </> : resourceLoading ? <LoadingSkeleton layout="status" label="Loading resource monitoring settings" /> : resourceError ? <div className="instances-empty" role="alert"><p className="selectable-text">{resourceError}</p><button className="account-button" type="button" disabled={pendingAction !== null} onClick={() => setResourceRevision((current) => current + 1)}>Retry</button></div> : <>
                <SettingRow label="CPU limit" tip="Share of the whole processor one client may use, for clients RM launched and confirmed. A client that has been slowed down stays that way until it closes.">{(labelId, descriptionId) => <ToggleField checked={resourceDraft.cpuLimitPercent !== null} onChange={(enabled) => updateResourceSettings({ cpuLimitPercent: enabled ? 80 : null })} labelId={labelId} descriptionId={descriptionId} disabled={pendingAction !== null} />}</SettingRow>
                <Collapse open={resourceDraft.cpuLimitPercent !== null}>
                  <div className="instances-limit-fields">
                    <RangeNumberField min={1} max={99} value={resourceDraft.cpuLimitPercent ?? 80} unit="%" onChange={(cpuLimitPercent) => { if (resourceDraft.cpuLimitPercent !== null) updateResourceSettings({ cpuLimitPercent }); }} label="CPU threshold" disabled={pendingAction !== null} />
                    <Select value={resourceDraft.cpuAction} options={cpuActionOptions} onChange={(cpuAction) => {
                      if (cpuAction === "warn" || cpuAction === "throttle" || cpuAction === "kill") updateResourceSettings({ cpuAction });
                    }} ariaLabel="Action when CPU threshold is reached" disabled={pendingAction !== null} />
                  </div>
                </Collapse>
                <SettingRow label="RAM limit" tip="Memory one client may use. Windows can't slow memory use down, so RM can only warn or close the client.">{(labelId, descriptionId) => <ToggleField checked={resourceDraft.memoryLimitMb !== null} onChange={(enabled) => updateResourceSettings({ memoryLimitMb: enabled ? Math.min(8192, Math.max(1024, resourceMaximum ?? 8192)) : null })} labelId={labelId} descriptionId={descriptionId} disabled={pendingAction !== null || (resourceMaximum === null && resourceDraft.memoryLimitMb === null)} />}</SettingRow>
                <Collapse open={resourceDraft.memoryLimitMb !== null}>
                  <div className="instances-limit-fields">
                    <RangeNumberField min={1024} max={Math.max(1024, resourceMaximum ?? 1024)} value={resourceDraft.memoryLimitMb ?? 1024} unit="MB" onChange={(memoryLimitMb) => { if (resourceDraft.memoryLimitMb !== null) updateResourceSettings({ memoryLimitMb }); }} label="RAM threshold" disabled={pendingAction !== null || resourceMaximum === null} />
                    <Select value={resourceDraft.memoryAction} options={memoryActionOptions} onChange={(memoryAction) => {
                      if (memoryAction === "warn" || memoryAction === "kill") updateResourceSettings({ memoryAction });
                    }} ariaLabel="Action when RAM threshold is reached" disabled={pendingAction !== null} />
                  </div>
                </Collapse>
                {resourceMaximum === null && <p className="instances-description" role="status">Installed memory is unknown, so RAM limits are unavailable.</p>}
              </>}
            </div>
            <div className="instances-sidebar-footer">
              {controlsTab === "launch"
                ? <><span className="instances-description" role="status">{hasSettingsChanges ? "Unsaved changes" : "New launches only"}</span><button className="account-button" type="button" disabled={controlsDisabled || !hasSettingsChanges} onClick={() => void saveControls()}>{pendingAction === "save-controls" ? "Saving..." : "Save"}</button></>
                : <><span className="instances-description" role="status">{hasResourceChanges ? "Unsaved changes" : "RM launches only"}</span><button className="account-button" type="button" disabled={resourceLoading || resourceError !== null || pendingAction !== null || !hasResourceChanges} onClick={() => void saveResourceControls()}>{pendingAction === "save-resource-controls" ? "Saving..." : "Save"}</button></>}
            </div>
          </aside>
        </div>
      </div>
    </main>
    {closeTarget && <ConfirmModal destructive title={closeTarget === "all" ? "Close all Roblox clients?" : "Close this Roblox client?"} message={closeTarget === "all" ? "This closes every Roblox client, including those opened outside RM." : `Close Roblox for ${closeTarget.label}?`} confirmLabel={closeTarget === "all" ? "Close all Roblox" : "Close Roblox"} confirmIcon="kill" onConfirm={confirmClose} onCancel={() => setCloseTarget(null)} />}
    {toast && <Toast item={toast} onDismiss={() => setToast(null)} />}
  </>;
}
