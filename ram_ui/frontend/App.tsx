import { primaryAccountId } from "./lib/primaryAccount";
import { useSlideDirection } from "./hooks/useSlideDirection";
import { WorkspaceActiveContext } from "./hooks/useWorkspaceActive";
import {
  memo,
  useCallback,
  useEffect,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { InstancesPage } from "./InstancesPage";
import { Toast, type ToastItem } from "./components/Toast";
import { Popup } from "./components/Popup";
import { ReleaseNotes } from "./components/ReleaseNotes";
import { Walkthrough, walkthroughSteps } from "./components/Walkthrough";
import { WalkthroughAccounts, type DemoAccountName } from "./components/WalkthroughAccounts";
import { ConfirmModal } from "./components/ConfirmModal";
import { ActionMenu } from "./components/ActionMenu";
import { DialogActions, DialogHeader } from "./components/Dialog";
import { benchmarkReady, acknowledgeStartup, checkReleaseUpdate, clearPassword, installReleaseUpdate, migrateLegacyData, openReleasePage, skipReleaseUpdate, startupStatus, type StartupStatus } from "./lib/ipc";
import { defaultPageVisibility, workspacePages, listInstances, listAccounts, getSettings, clearApplicationCaches, operationError, type SettingsConfig, type AccountSummary, type InstanceWorkspace, type LaunchProgress } from "./lib/ipc";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AccountsPage } from "./AccountsPage";
import { FriendsPage } from "./FriendsPage";
import { GroupsPage } from "./GroupsPage";
import { PrivateServersPage } from "./PrivateServersPage";
import { PresetsPage } from "./PresetsPage";
import { SettingsPage, type SettingsNavigationGuard } from "./SettingsPage";
import { InventoriesPage } from "./InventoriesPage";
import { AssetsPage } from "./AssetsPage";
import { SessionHistory } from "./SessionHistory";
import { JoinUserDialog } from "./components/JoinUserDialog";
import { isSelectAllShortcut, isTextSelectionTarget } from "./lib/selectAllShortcut";

type NavItem = {
  label: string;
  icon: string;
  page?: PageName;
};

type PageName =
  | "Accounts"
  | "Instances"
  | "Groups"
  | "Friends"
  | "Private Servers"
  | "Presets"
  | "Inventories"
  | "Asset Manager"
  | "Settings";

const WorkspacePageLayer = memo(function WorkspacePageLayer({
  active,
  children,
}: {
  active: boolean;
  children: ReactNode;
}) {
  return (
    <WorkspaceActiveContext.Provider value={active}>
      <div className="page-transition-layer" hidden={!active}>
        {children}
      </div>
    </WorkspaceActiveContext.Provider>
  );
}, (previous, next) =>
  previous.active === next.active
  && (!next.active || previous.children === next.children));

const navItems: NavItem[] = [
  { label: "Accounts", icon: "id-card", page: "Accounts" },
  { label: "Instances", icon: "app-window", page: "Instances" },
  { label: "Groups", icon: "network", page: "Groups" },
  { label: "Friends", icon: "friends", page: "Friends" },
  { label: "Private Servers", icon: "game", page: "Private Servers" },
  { label: "Presets", icon: "star", page: "Presets" },
  { label: "Inventories", icon: "inventory", page: "Inventories" },
  { label: "Asset Manager", icon: "package", page: "Asset Manager" },
];

function Icon({ name }: { name: string }) {
  return (
    <img
      className="h-full w-full object-contain"
      src={`/icons/${name}.svg`}
      alt=""
      aria-hidden="true"
    />
  );
}

function RailButton({
  label,
  icon,
  page,
  active = false,
  disabled = false,
  onClick,
}: NavItem & { active?: boolean; disabled?: boolean; onClick: () => void }) {
  return (
    <button
      className={`rail-button ${active ? "is-active" : ""}`}
      type="button"
      aria-label={label}
      aria-current={active ? "page" : undefined}
      data-tip={label}
      data-walkthrough-page={page}
      disabled={disabled}
      onClick={onClick}
    >
      <span className="accent-bar" aria-hidden="true" />
      <span className="icon-box">
        <Icon name={icon} />
      </span>
    </button>
  );
}

function WindowButton({
  label,
  icon,
  close = false,
  onClick,
}: {
  label: string;
  icon: string;
  close?: boolean;
  onClick: () => Promise<void>;
}) {
  return (
    <button
      className={`window-button ${close ? "window-button-close" : ""}`}
      type="button"
      aria-label={label}
      data-tip={label}
      onMouseDown={(event) => event.stopPropagation()}
      onClick={onClick}
    >
      <Icon name={icon} />
    </button>
  );
}

export function App() {
  const [historyOpen, setHistoryOpen] = useState(false);
  const historyToggle = useRef<HTMLButtonElement>(null);
  const [joinTarget, setJoinTarget] = useState<number | null | undefined>(undefined);
  const [joinSelection, setJoinSelection] = useState<Set<number> | null>(null);
  const [activeNav, setActiveNav] = useState<PageName>("Accounts");
  const displayedNav = activeNav;
  const slideDirection = useSlideDirection(activeNav === "Settings" ? navItems.length : navItems.findIndex((item) => item.page === activeNav));
  const [visitedPages, setVisitedPages] = useState<PageName[]>(["Accounts"]);
  useEffect(() => { setVisitedPages(pages => pages.includes(activeNav) ? pages : [...pages, activeNav]); }, [activeNav]);
  const settingsGuardRef = useRef<SettingsNavigationGuard | null>(null);
  const [pendingNavigation, setPendingNavigation] = useState<PageName | null>(null);
  const [pendingUpdateInstall, setPendingUpdateInstall] = useState(false);
  const [isNavigationSaving, setIsNavigationSaving] = useState(false);
  const updateSettingsGuard = useCallback((guard: SettingsNavigationGuard | null) => {
    settingsGuardRef.current = guard;
  }, []);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [workspace, setWorkspace] = useState<InstanceWorkspace>({ instances: [], runningCount: 0, startingCount: 0 });
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [accountsReady, setAccountsReady] = useState(false);
  const [accountsError, setAccountsError] = useState<string | null>(null);
  const hasSeededSelection = useRef(false);
  useEffect(() => {
    if (hasSeededSelection.current || !accounts.length) return;
    hasSeededSelection.current = true;
    const primary = primaryAccountId(accounts);
    if (primary !== undefined) setSelectedIds((current) => current.size ? current : new Set([primary]));
  }, [accounts]);
  const [launches, setLaunches] = useState<Record<string, LaunchProgress>>({});
  const isRobloxStarting = Object.keys(launches).length > 0 || workspace.startingCount > 0;
  const [isInstancesLoading, setIsInstancesLoading] = useState(true);
  const benchmarkDataReady = useRef(false);
  const [instancesError, setInstancesError] = useState<string | null>(null);
  const [runtimeToast, setRuntimeToast] = useState<ToastItem | null>(null);
  const [settings, setSettings] = useState<SettingsConfig | null>(null);
  const [isClearingCache, setIsClearingCache] = useState(false);
  const [isConfirmingCacheClear, setIsConfirmingCacheClear] = useState(false);
  const [startup, setStartup] = useState<StartupStatus | null>(null);
  const [startupError, setStartupError] = useState<string | null>(null);
  const [isStartupPending, setIsStartupPending] = useState(false);
  const [tutorialStep, setTutorialStep] = useState(0);
  const [isTourCompletionVisible, setIsTourCompletionVisible] = useState(false);
  const [selectedDemoAccount, setSelectedDemoAccount] = useState<DemoAccountName | null>(null);
  const [isMigrationDismissed, setIsMigrationDismissed] = useState(false);
  const [update, setUpdate] = useState<[string, string, string] | null>(null);
  const [updatePromptDismissed, setUpdatePromptDismissed] = useState(false);
  const [isReleaseDialogOpen, setIsReleaseDialogOpen] = useState(false);
  const [isInstallingUpdate, setIsInstallingUpdate] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [browserPlaceId, setBrowserPlaceId] = useState<number | null>(null);
  const [prefilledPlaceId, setPrefilledPlaceId] = useState<number>();
  const [requestedGroup, setRequestedGroup] = useState<{id:number;name:string;request:number}|null>(null);
  const isTourVisible = !!startup?.needsTutorial && (!startup.legacyMigrationAvailable || isMigrationDismissed);

  useEffect(() => {
    if (isTourVisible) setActiveNav(walkthroughSteps[tutorialStep].page);
  }, [isTourVisible, tutorialStep]);

  async function refreshStartup() {
    try {
      const status = await startupStatus();
      setStartup(status);
      setStartupError(null);
      if (status.migrationNotice) setRuntimeToast({ id: Date.now(), title: "Older favourites need attention", message: status.migrationNotice, kind: "warning", duration: "long" });
      if (!status.needsTutorial && !status.changelog) await acknowledgeStartup("version");
    } catch (error) { setStartupError(operationError(error, "Startup information could not be loaded.")); }
  }

  async function completeStartup(action: () => Promise<void>) {
    if (isStartupPending) return;
    setIsStartupPending(true);
    try { await action(); await refreshStartup(); }
    catch (error) { setStartupError(operationError(error, "Couldn’t finish setting up RM. Try again.")); }
    finally { setIsStartupPending(false); }
  }

  async function finishWalkthrough() {
    if (isStartupPending) return;
    setIsStartupPending(true);
    try {
      await acknowledgeStartup("version");
      setStartup((current) => current ? { ...current, needsTutorial: false } : current);
      navigateTo("Accounts");
      setIsTourCompletionVisible(true);
      setSelectedDemoAccount(null);
      setStartupError(null);
    } catch (error) {
      setStartupError(operationError(error, "Couldn’t finish the tour. Try again."));
    } finally { setIsStartupPending(false); }
  }

  useEffect(() => {
    if (!isTourCompletionVisible) return;
    const timeout = window.setTimeout(() => setIsTourCompletionVisible(false), 5000);
    return () => window.clearTimeout(timeout);
  }, [isTourCompletionVisible]);

  useEffect(() => {
    let isActive = true;
    const stops: Array<() => void> = [];
    void refreshStartup();
    void checkReleaseUpdate().then((result) => { if (isActive) setUpdate(result); }).catch(() => {
      if (isActive) setRuntimeToast({ id: Date.now(), title: "Couldn’t check for updates", message: "Check GitHub releases later.", kind: "warning", duration: "standard" });
    });
    void Promise.allSettled([
      listen<number>("browser-play-request", (event) => { if (isActive) setBrowserPlaceId(event.payload); }),
      listen("store-unlocked", () => { if (isActive) void refreshStartup(); }),
    ]).then((results) => results.forEach((result) => { if (result.status === "fulfilled") { if (isActive) stops.push(result.value); else result.value(); } }));
    return () => { isActive = false; stops.forEach((stop) => stop()); };
  }, []);
  const visibility = { ...defaultPageVisibility, ...settings?.pageVisibility };
  const updateVersion = update?.[0].startsWith("v") ? update[0] : update ? `v${update[0]}` : null;
  async function installUpdate() {
    if (!update) return;
    setIsReleaseDialogOpen(true);
    setIsInstallingUpdate(true);
    setUpdateError(null);
    try {
      await installReleaseUpdate(update[0]);
    } catch (error) {
      setIsInstallingUpdate(false);
      setUpdateError(operationError(
        error,
        "The update could not be started. Use Download manually to retry.",
      ));
    }
  }
  async function requestUpdateInstall() {
    const guard = settingsGuardRef.current;
    if (guard?.isBusy) {
      setUpdateError("Wait for settings to finish saving before installing the update.");
      return;
    }
    if (guard?.isDirty) {
      setIsReleaseDialogOpen(false);
      setPendingUpdateInstall(true);
      return;
    }
    await installUpdate();
  }
  async function openManualUpdate() {
    if (!update) return;
    try {
      await openReleasePage(update[1]);
      setIsReleaseDialogOpen(false);
    } catch {
      setUpdateError("The release page could not be opened. Try again.");
    }
  }
  const visibleNavItems = navItems.filter((item) => {
    const page = workspacePages.find((page) => page.label === item.page);
    return isTourVisible || !page || visibility[page.key];
  });

  async function clearCache() {
    if (isClearingCache) return;
    setIsConfirmingCacheClear(false);
    setIsClearingCache(true);
    try {
      const clearedCount = await clearApplicationCaches();
      setRuntimeToast(clearedCount > 0
        ? { id: Date.now(), title: "Cache cleared", message: `${clearedCount} cached items removed.`, kind: "success", duration: "standard" }
        : { id: Date.now(), title: "No cache to clear", message: "There’s no cached data to remove.", kind: "info", duration: "standard" });
    } catch (error) {
      setRuntimeToast({ id: Date.now(), title: "Couldn’t clear the cache", message: operationError(error, "Check access to RM’s data folder, then try Clear Cache in Settings again."), kind: "error", duration: "long" });
    } finally { setIsClearingCache(false); }
  }

  async function refreshInstances() {
    setIsInstancesLoading(true);
    try {
      setWorkspace(await listInstances());
      setInstancesError(null);
    } catch (error) {
      setInstancesError(operationError(error, "Running instances could not be loaded. Retry to reconnect."));
    } finally {
      setIsInstancesLoading(false);
    }
  }

  useEffect(() => {
    let isActive = true;
    let hasInstanceEvent = false;
    let hasAccountEvent = false;
    const stops: Array<() => void> = [];
    async function subscribe() {
      const results = await Promise.allSettled([
        listen<SettingsConfig>("settings-updated", (event) => { if (isActive) setSettings(event.payload); }),
        listen<InstanceWorkspace>("instances-updated", (event) => {
          if (!isActive) return;
          hasInstanceEvent = true;
          setWorkspace(event.payload);
          setIsInstancesLoading(false);
          setInstancesError(null);
        }),
        listen<AccountSummary[]>("accounts-updated", (event) => {
          if (!isActive) return;
          hasAccountEvent = true;
          setAccounts(event.payload);
          setAccountsReady(true); setAccountsError(null);
        }),
        listen<LaunchProgress>("launch-progress", (event) => {
          if (!isActive) return;
          setLaunches((current) => {
            const next = { ...current };
            if (["started", "failed", "blocked"].includes(event.payload.phase)) delete next[event.payload.requestId];
            else next[event.payload.requestId] = event.payload;
            return next;
          });
        }),
        listen<string>("background-notice", (event) => {
          if (isActive) setRuntimeToast({ id: Date.now(), title: "Background action needs attention", message: event.payload, kind: "warning", duration: "long" });
        }),
      ]);
      for (const result of results) {
        if (result.status === "fulfilled") {
          if (isActive) stops.push(result.value);
          else result.value();
        } else if (isActive) {
          setRuntimeToast({ id: Date.now(), title: "Live updates disconnected", message: "Refresh Accounts or Instances for the latest details. Restart RM to reconnect.", kind: "error", duration: "long" });
        }
      }
      if (!isActive) return;
      try { const snapshot = await getSettings(); if (isActive) setSettings(snapshot.config); } catch { /* settings remain unavailable until a successful save */ }
      const [instanceResult, accountResult] = await Promise.allSettled([listInstances(), listAccounts()]);
      if (!isActive) return;
      if (instanceResult.status === "fulfilled" && !hasInstanceEvent) setWorkspace(instanceResult.value);
      if (instanceResult.status === "rejected" && !hasInstanceEvent) setInstancesError("Running instances could not be loaded. Retry to reconnect.");
      if (accountResult.status === "fulfilled" && !hasAccountEvent) { setAccounts(accountResult.value); setAccountsError(null); }
      if (accountResult.status === "rejected" && !hasAccountEvent) setAccountsError("Managed accounts could not be loaded. Retry or open Accounts to check the store.");
      setAccountsReady(true);
      if (window.__RM_BENCHMARK__) {
        benchmarkDataReady.current = (instanceResult.status === "fulfilled" || hasInstanceEvent)
          && (accountResult.status === "fulfilled" || hasAccountEvent);
      }
      setIsInstancesLoading(false);
    }
    void subscribe();
    return () => { isActive = false; stops.forEach((stop) => stop()); };
  }, []);

  useEffect(() => {
    if (!window.__RM_BENCHMARK__ || !benchmarkDataReady.current || isInstancesLoading || !settings || !startup) return;
    // allow the committed initial shell/data a paint opportunity before notifying the harness.
    let secondFrame = 0;
    const firstFrame = requestAnimationFrame(() => {
      secondFrame = requestAnimationFrame(() => { void benchmarkReady().catch(() => {}); });
    });
    return () => { cancelAnimationFrame(firstFrame); cancelAnimationFrame(secondFrame); };
  }, [isInstancesLoading, settings, startup]);

  useEffect(() => {
    if (!settings || isTourVisible || activeNav === "Settings") return;
    const visibility = { ...defaultPageVisibility, ...settings.pageVisibility };
    const active = workspacePages.find((page) => page.label === activeNav);
    if (active && !visibility[active.key]) {
      setActiveNav(workspacePages.find((page) => visibility[page.key])?.label ?? "Settings");
    }
  }, [settings, activeNav, isTourVisible]);


  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (isSelectAllShortcut(event) && !isTextSelectionTarget(event.target)) event.preventDefault();
    }
    function onContextMenu(event: Event) {
      if (isTextSelectionTarget(event.target)) return;
      event.preventDefault();
    }
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("contextmenu", onContextMenu, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("contextmenu", onContextMenu, true);
    };
  }, []);

  function navigateTo(nextPage: PageName) {
    if (nextPage === activeNav) {
      return;
    }

    const guard = settingsGuardRef.current;
    if (activeNav === "Settings" && guard) {
      if (guard.isBusy) return;
      if (guard.isDirty) {
        setPendingNavigation(nextPage);
        return;
      }
    }
    setActiveNav(nextPage);
  }

  async function saveBeforeContinuing() {
    if ((!pendingNavigation && !pendingUpdateInstall) || isNavigationSaving) return;
    const guard = settingsGuardRef.current;
    if (!guard || guard.isBusy) return;
    setIsNavigationSaving(true);
    try {
      if (await guard.save()) {
        if (pendingUpdateInstall) {
          setPendingUpdateInstall(false);
          await installUpdate();
        } else if (pendingNavigation) {
          setActiveNav(pendingNavigation);
          setPendingNavigation(null);
        }
      } else if (pendingNavigation) {
        setPendingNavigation(null);
      }
    } finally {
      setIsNavigationSaving(false);
    }
  }

  function renderPage(page: PageName) {
    if (page === "Accounts") {
      if (isTourVisible) return <WalkthroughAccounts selectedName={selectedDemoAccount} onSelect={setSelectedDemoAccount} />;
      return (
        <AccountsPage
          selectedIds={selectedIds}
          setSelectedIds={setSelectedIds}
          prefilledPlaceId={prefilledPlaceId}
          inventoriesAvailable={visibility.inventories}
          onOpenInventories={() => navigateTo(visibility.inventories ? "Inventories" : "Settings")}
          onJoinUser={(target, ids) => { setJoinSelection(new Set(ids)); setJoinTarget(target); }}
        />
      );
    }

    if (page === "Instances") {
      return <InstancesPage workspace={workspace} accounts={accounts} selectedIds={selectedIds} onSelectedIdsChange={setSelectedIds} launches={Object.values(launches)} isLoading={isInstancesLoading} error={instancesError} onRefresh={refreshInstances} />;
    }

    if (page === "Friends") return <FriendsPage accounts={accounts} accountsReady={accountsReady} accountsError={accountsError} onRetryAccounts={async()=>{try{setAccounts(await listAccounts());setAccountsError(null);}catch{setAccountsError("Managed accounts could not be loaded. Open Accounts to check the store, then retry.");}finally{setAccountsReady(true);}}} multiInstanceEnabled={settings?.multiInstanceEnabled ?? false} onOpenGroup={visibility.groups ? group=>{setRequestedGroup(current=>({...group,request:(current?.request??0)+1}));navigateTo("Groups");} : undefined} />;

    if (page === "Groups") {
      return (
        <GroupsPage
          requestedGroup={requestedGroup}
          selectedIds={selectedIds}
          setSelectedIds={setSelectedIds}
          onNavigateAccounts={() => navigateTo("Accounts")}
        />
      );
    }

    if (page === "Private Servers") {
      return (
        <PrivateServersPage
          selectedIds={selectedIds}
          onNavigateAccounts={() => navigateTo("Accounts")}
        />
      );
    }

    if (page === "Presets") {
      return (
        <PresetsPage
          selectedIds={selectedIds}
          onNavigateAccounts={() => navigateTo("Accounts")}
        />
      );
    }

    if (page === "Settings") {
      return <SettingsPage onNavigationGuardChange={updateSettingsGuard} />;
    }

    if (page === "Inventories") {
      return <InventoriesPage initialSelectedIds={selectedIds} />;
    }

    if (page === "Asset Manager") {
      return <AssetsPage initialSelectedIds={selectedIds} />;
    }

    return (
      <>
        <div className="header-row">
          <h1 className="header-title">{page}</h1>
        </div>
        <main className="content">
          <section className="empty-state" aria-labelledby="whoops-title">
            <h2 id="whoops-title">Whoops!</h2>
            <p>
              You need to disable 'Auto-Pick Clients' inside the settings to use
              this feature.
            </p>
          </section>
        </main>
      </>
    );
  }

  function handleTitlebarMouseDown(event: MouseEvent<HTMLElement>) {
    const target = event.target;
    const clickedButton = target instanceof Element && target.closest("button");

    if (event.button === 0 && !clickedButton) {
      void getCurrentWindow().startDragging();
    }
  }

  function handleTitlebarDoubleClick(event: MouseEvent<HTMLElement>) {
    const target = event.target;
    const clickedButton = target instanceof Element && target.closest("button");

    if (!clickedButton) {
      void getCurrentWindow().toggleMaximize();
    }
  }

  return (
    <div className="flex h-screen min-h-0 flex-col overflow-hidden bg-canvas text-primary">
      <header
        className="titlebar"
        onMouseDown={handleTitlebarMouseDown}
        onDoubleClick={handleTitlebarDoubleClick}
      >
        <span className="titlebar-logo" aria-label="Roblox Manager">
          <Icon name="feather" />
        </span>
        <span className="titlebar-runtime-status" role="status" aria-busy={isRobloxStarting}>
          {isRobloxStarting && <span className="titlebar-runtime-spinner" aria-hidden="true" />}
          {workspace.runningCount} Roblox running{isRobloxStarting ? " | Loading Roblox..." : ""}
        </span>
        <span className="titlebar-version">
          {import.meta.env.VITE_RM_VERSION}
        </span>
        <div className="window-controls" aria-label="Window controls">
          <WindowButton
            label="Minimize"
            icon="minus"
            onClick={() => getCurrentWindow().minimize()}
          />
          <WindowButton
            label="Maximize"
            icon="square"
            onClick={() => getCurrentWindow().toggleMaximize()}
          />
          <WindowButton
            label="Close"
            icon="close"
            close
            onClick={() => getCurrentWindow().close()}
          />
        </div>
      </header>

      <div className={`body-row ${isTourVisible ? "is-walkthrough-active" : ""} ${isTourCompletionVisible ? "is-walkthrough-complete" : ""}`} data-walkthrough-content>
        <nav className="sidebar" aria-label="Primary navigation" data-walkthrough="navigation">
          {visibleNavItems.map((item) => (
            <RailButton
              {...item}
              key={item.label}
              active={activeNav === item.label}
              onClick={() => {
                if (item.page) {
                  navigateTo(item.page);
                }
              }}
            />
          ))}
          <span className="sidebar-spacer" />
          {settings?.utilityEnabled && <RailButton label="Clear Cache" icon="eraser" disabled={isClearingCache} onClick={() => setIsConfirmingCacheClear(true)} />}
          {(settings?.toolsMenuEnabled !== false || update) && <ActionMenu
            label="Advanced options"
            tip="Advanced options"
            icon="wrench"
            side="right"
            triggerRef={historyToggle}
            triggerClassName="rail-button"
            triggerContent={<><span className="accent-bar" aria-hidden="true" /><span className="icon-box"><Icon name="wrench" /></span></>}
            items={[
              { label: "Session history", icon: "history", checked: historyOpen, onSelect: () => setHistoryOpen(value => !value) },
              { label: "Join user", icon: "user-round-search", disabled: !accounts.length, onSelect: () => { setJoinSelection(null); setJoinTarget(null); } },
              update && { label: `Update to ${updateVersion}`, icon: "circle-arrow-up", onSelect: () => { setUpdateError(null); setIsInstallingUpdate(false); setIsReleaseDialogOpen(true); } },
            ]}
          />}
          <RailButton
            label="Settings"
            icon="settings"
            page="Settings"
            active={activeNav === "Settings"}
            onClick={() => navigateTo("Settings")}
          />
        </nav>

        <div className="main-col" data-walkthrough="workspace">
          <div className="page-transition-viewport" data-slide={slideDirection}>
            {[...new Set([...visitedPages, displayedNav])].map(page => (
              <WorkspacePageLayer key={page} active={page === displayedNav}>
                {renderPage(page)}
              </WorkspacePageLayer>
            ))}
            <span className="sr-only" aria-live="polite">{displayedNav} page</span>
          </div>
        </div>
        <SessionHistory open={historyOpen} accounts={accounts} anonymize={settings?.anonymizeNames ?? false} onClose={() => { setHistoryOpen(false); historyToggle.current?.focus(); }} />
      </div>
      {(pendingNavigation || pendingUpdateInstall) && <Popup className="confirm-modal" backdropClassName="confirm-modal-backdrop" labelledBy="unsaved-navigation-title" describedBy="unsaved-navigation-message" busy={isNavigationSaving} onClose={() => { setPendingNavigation(null); setPendingUpdateInstall(false); }}>
        <DialogHeader id="unsaved-navigation-title" title={pendingUpdateInstall ? "Save settings before installing the update?" : "Save settings before leaving?"} />
        <p id="unsaved-navigation-message" className="confirm-modal-message">Your settings have unsaved changes. Save them, discard them, or stay to keep editing.</p>
        <DialogActions>
          <button className="account-button" type="button" disabled={isNavigationSaving} onClick={() => { setPendingNavigation(null); setPendingUpdateInstall(false); }}>Stay</button>
          <button className="account-button" type="button" disabled={isNavigationSaving} onClick={() => {
            settingsGuardRef.current?.discard();
            setPendingNavigation(null);
            if (pendingUpdateInstall) {
              setPendingUpdateInstall(false);
              void installUpdate();
            } else if (pendingNavigation) {
              setActiveNav(pendingNavigation);
            }
          }}>{pendingUpdateInstall ? "Discard and install" : "Discard"}</button>
          <button className="account-button primary" type="button" disabled={isNavigationSaving} onClick={() => void saveBeforeContinuing()}>{isNavigationSaving ? "Saving..." : pendingUpdateInstall ? "Save and install" : "Save and leave"}</button>
        </DialogActions>
      </Popup>}
      {isConfirmingCacheClear && <ConfirmModal title="Clear cached data?" message="RM will fetch avatars, presence, friends and inventories from Roblox again. Accounts and settings are kept." confirmLabel="Clear cache" confirmIcon="eraser" onConfirm={() => void clearCache()} onCancel={() => setIsConfirmingCacheClear(false)} />}
      {isReleaseDialogOpen && update && updateVersion && <Popup className="confirm-modal" backdropClassName="confirm-modal-backdrop" labelledBy="release-update-title" describedBy="release-update-message" busy={isInstallingUpdate} onClose={() => { if (!isInstallingUpdate) setIsReleaseDialogOpen(false); }} closeOnBackdrop={!isInstallingUpdate}>
        <DialogHeader id="release-update-title" title="A new version is available" />
        <p id="release-update-message" className="confirm-modal-message" role={updateError ? "alert" : undefined}>
          {updateError ?? (isInstallingUpdate
            ? `Preparing and verifying the RM ${updateVersion} installer. This can take a few minutes; RM will close to apply the update.`
            : `RM ${updateVersion} is ready. Install it automatically; if that fails, RM will offer the manual download.`)}
        </p>
        <DialogActions>
          <button className="account-button" type="button" disabled={isInstallingUpdate} onClick={() => setIsReleaseDialogOpen(false)}>Cancel</button>
          {updateError ? (
            <button className="account-button primary" type="button" disabled={isInstallingUpdate} onClick={() => void openManualUpdate()}>Download manually</button>
          ) : (
            <button className="account-button primary" type="button" disabled={isInstallingUpdate} onClick={() => void requestUpdateInstall()}>{isInstallingUpdate ? "Preparing..." : "Install update"}</button>
          )}
        </DialogActions>
      </Popup>}
      {runtimeToast && <Toast item={runtimeToast} onDismiss={() => setRuntimeToast(null)} />}
      {joinTarget !== undefined && <JoinUserDialog accounts={accounts} selectedIds={joinSelection ?? selectedIds} initialTarget={joinTarget ?? undefined} onClose={() => setJoinTarget(undefined)} />}
      {startup?.legacyMigrationAvailable && !isMigrationDismissed ? <ConfirmModal title="Import older RM data?" message="Copy accounts and settings from an older RM installation. The original files stay where they are, and your existing RM data won’t be overwritten." confirmLabel={isStartupPending ? "Importing..." : "Import data"} confirmDisabled={isStartupPending} confirmIcon="import" onConfirm={() => void completeStartup(migrateLegacyData)} onCancel={() => setIsMigrationDismissed(true)} /> : isTourVisible ? <Walkthrough
        stepIndex={tutorialStep}
        isPageReady={displayedNav === walkthroughSteps[tutorialStep].page}
        isPending={isStartupPending}
        error={startupError}
        onBack={() => setTutorialStep((step) => Math.max(0, step - 1))}
        onNext={() => setTutorialStep((step) => Math.min(walkthroughSteps.length - 1, step + 1))}
        onFinish={() => void finishWalkthrough()}
        onReturnToStep={() => navigateTo(walkthroughSteps[tutorialStep].page)}
      /> : startup?.changelog ? <Popup className="confirm-modal changelog-modal" backdropClassName="confirm-modal-backdrop" labelledBy="changelog-title">
        <h2 id="changelog-title">What's changed in RM</h2><ReleaseNotes markdown={startup.changelog} /><button className="account-button" type="button" disabled={isStartupPending} onClick={() => void completeStartup(() => acknowledgeStartup("version"))}>Continue</button>
      </Popup> : startup?.passwordlessOffer ? <ConfirmModal title="Stop asking for a password on this PC?" message="Keep your account data encrypted and unlock it automatically on this PC. Keep a master password if you move your data between PCs." confirmLabel={isStartupPending ? "Updating..." : "Unlock automatically"} confirmDisabled={isStartupPending} confirmIcon="lock" onConfirm={() => void completeStartup(async () => { await clearPassword(); await acknowledgeStartup("passwordless"); })} onCancel={() => { if (!isStartupPending) void completeStartup(() => acknowledgeStartup("passwordless")); }} /> : update && startup && !startup.changelog && !startup.passwordlessOffer && !isTourVisible && !(startup.legacyMigrationAvailable && !isMigrationDismissed) && !updatePromptDismissed && !pendingUpdateInstall ? <Popup className="confirm-modal startup-update-prompt" backdropClassName="confirm-modal-backdrop" labelledBy="startup-update-title" describedBy="startup-update-message">
        <DialogHeader id="startup-update-title" title="A new version is available" />
        <p id="startup-update-message" className="confirm-modal-message" role={updateError ? "alert" : undefined}>{updateError ?? `RM ${updateVersion} is ready to install.`}</p>
        <details className="startup-update-notes">
          <summary tabIndex={0}>What's new in RM {updateVersion}</summary>
          {update[2] ? <ReleaseNotes markdown={update[2]} /> : <p>Release notes are not available.</p>}
        </details>
        <DialogActions className="startup-update-actions">
          <button className="account-button" type="button" disabled={isStartupPending || isInstallingUpdate} onClick={async () => {
            if (!update) return;
            setIsStartupPending(true);
            try {
              await skipReleaseUpdate(update[0]);
              setUpdate(null);
              setStartupError(null);
            } catch (error) {
              setStartupError(operationError(error, "Could not save the skipped version."));
            } finally { setIsStartupPending(false); }
          }}>{isStartupPending ? "Saving..." : "Skip"}</button>
          <button className="account-button" type="button" disabled={isStartupPending || isInstallingUpdate} onClick={() => setUpdatePromptDismissed(true)}>Remind me later</button>
          <button className="account-button primary" type="button" disabled={isStartupPending || isInstallingUpdate} onClick={() => {
            if (settingsGuardRef.current?.isBusy) {
              setUpdateError("Wait for settings to finish saving before installing the update.");
              return;
            }
            setUpdatePromptDismissed(true);
            void requestUpdateInstall();
          }}>{isInstallingUpdate ? "Updating..." : "Update"}</button>
        </DialogActions>
      </Popup> : browserPlaceId ? <ConfirmModal title="Launch this game through RM?" message={`Choose which account to use for game ${browserPlaceId} in Accounts.`} confirmLabel="Choose account" confirmIcon="game" onConfirm={() => { setPrefilledPlaceId(browserPlaceId); setBrowserPlaceId(null); navigateTo("Accounts"); }} onCancel={() => setBrowserPlaceId(null)} /> : null}
      {startupError && <Toast item={{ id: 1, title: "Startup action needs attention", message: startupError, kind: "error", duration: "long" }} onDismiss={() => setStartupError(null)} />}
      {isTourCompletionVisible && displayedNav === "Accounts" && <div className="walkthrough-completion" role="status">You're ready. Use the highlighted + button to add an account.</div>}
    </div>
  );
}
