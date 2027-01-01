import { IdentityAction } from "./components/IdentityAction";
import { CopyButton, RefreshIcon } from "./components/Feedback";
import { infoGroups, infoReport, lastCrashTitle, infoLine } from "./lib/diagnostics";
import { Collapse } from "./components/Collapse";
import { useSlideDirection } from "./hooks/useSlideDirection";
import { LoadingSkeleton } from "./components/LoadingSkeleton";
import {
  createContext,
  Fragment,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { ConfirmModal } from "./components/ConfirmModal";
import { Icon } from "./components/Icon";
import { LogTargetPicker } from "./components/LogTargetPicker";
import { DiscordNotifications } from "./components/DiscordNotifications";
import Select from "./components/Select";
import { addNotice, kindIcon, Toast, ToastStack, type ToastItem, type ToastKind } from "./components/Toast";
import {
  arrangeSettingsWindows,
  browseRobloxDirectory,
  changePassword,
  cleanOrphanedData,
  clearApplicationCaches,
  clearPassword,
  cleanPrivacyNow,
  enableMultiInstance,
  forceReleaseMultiInstance,
  getSettings,
  defaultPageVisibility,
  workspacePages,
  openDataFolder,
  operationError,
  restartApp,
  rotateMacAddress,
  saveSettings,
  setStartupWithWindows,
  type LogLevel,
  type MonitorTarget,
  type SettingsConfig,
  type SettingsInfoCard,
  type SettingsSnapshot,
  type SettingsUpdate,
  type TilingLayoutMode,
} from "./lib/ipc";

type SettingsDraft = SettingsUpdate & Pick<SettingsConfig, "startupWithWindows">;

type SettingsSectionId =
  | "account-security"
  | "launching"
  | "privacy-identity"
  | "app-data"
  | "roblox-installation"
  | "advanced"
  | "integrations"
  | "development"
  | "info";

type SettingsSectionGroup = {
  id: "workspace" | "application" | "about";
  label: string;
  sections: Array<{
    id: SettingsSectionId;
    label: string;
    icon: string;
    subsections: Array<{ id: string; label: string }>;
  }>;
};

/** Preset choices, keeping a saved value that is not one of them selectable. */
function numberOptions(presets: number[], current: number, label: (value: number) => string) {
  const values = presets.includes(current) ? presets : [...presets, current].sort((a, b) => a - b);
  return values.map((value) => ({ value: String(value), label: label(value) }));
}

const SETTINGS_SECTION_GROUPS: SettingsSectionGroup[] = [
  {
    id: "workspace",
    label: "Workspace",
    sections: [
      { id: "account-security", icon: "lock", label: "Account security", subsections: [{ id: "account-storage", label: "Saved logins" }, { id: "account-encryption", label: "Encryption" }] },
      {
        id: "launching",
        icon: "launch",
        label: "Launching",
        subsections: [
          { id: "app-startup", label: "App startup" },
          { id: "launch-safeguards", label: "Launch safeguards" },
          { id: "auto-relaunch", label: "Auto-relaunch" },
          { id: "window-layout", label: "Window layout" },
          { id: "launch-pacing", label: "Launch pacing" },
        ],
      },
      {
        id: "privacy-identity",
        icon: "eye",
        label: "Privacy and identity",
        subsections: [
          { id: "privacy-cleanup", label: "Privacy cleanup" },
          { id: "network-identity", label: "Network identity" },
          { id: "displayed-identity", label: "Displayed identity" },
        ],
      },
    ],
  },
  {
    id: "application",
    label: "Application",
    sections: [
      {
        id: "app-data",
        icon: "app-window",
        label: "App and data",
        subsections: [
          { id: "page-visibility", label: "Visible pages" },
          { id: "advanced-options", label: "Advanced options" },
          { id: "data-location", label: "Data location" },
        ],
      },
      { id: "roblox-installation", icon: "folder", label: "Roblox installation", subsections: [] },
      {
        id: "advanced",
        icon: "wrench",
        label: "Advanced",
        subsections: [
          { id: "launch-arguments", label: "Launch arguments" },
          { id: "fast-flags", label: "Fast flags" },
        ],
      },
      {
        id: "integrations",
        icon: "megaphone",
        label: "Integrations",
        subsections: [{ id: "discord-notifications", label: "Discord notifications" }],
      },
      { id: "development", icon: "code", label: "Development", subsections: [{ id: "logging", label: "Logging" }, { id: "roblox-singleton", label: "Roblox singleton" }, { id: "test-notifications", label: "Test notifications" }] },
    ],
  },
  {
    id: "about",
    label: "About",
    sections: [{ id: "info", icon: "info", label: "Info", subsections: [] }],
  },
];

const SETTINGS_SECTIONS = SETTINGS_SECTION_GROUPS.flatMap((group) => group.sections);

/** The section whose page is showing for a section or subsection anchor. */
function sectionForAnchor(anchorId: string) {
  return SETTINGS_SECTIONS.find((section) => section.id === anchorId || section.subsections.some((subsection) => subsection.id === anchorId))?.id ?? SETTINGS_SECTIONS[0].id;
}

const ActiveSettingsSection = createContext<SettingsSectionId>("account-security");

const LOG_LEVELS: LogLevel[] = ["Error", "Warn", "Info", "Debug", "Trace"];

function draftFromConfig(config: SettingsConfig): SettingsDraft {
  return { ...config, pageVisibility: { ...defaultPageVisibility, ...config.pageVisibility } };
}

function settingTitle(value: string) {
  return value.charAt(0).toUpperCase() + value.slice(1);
}

function InfoButton({
  referenceId,
  infoCards,
}: {
  referenceId: string;
  infoCards: Record<string, SettingsInfoCard>;
}) {
  const card = infoCards[referenceId];
  if (!card) return null;
  return (
    <button
      className={`settings-info settings-info-${card.kind}`}
      type="button"
      aria-label={`${settingTitle(card.kind)}: ${card.text}`}
      data-tip={card.text}
    >
      <Icon name="shield-question-mark" tone="current-color" />
    </button>
  );
}

function SettingRow({
  referenceId,
  infoCards,
  children,
}: {
  referenceId?: string;
  infoCards: Record<string, SettingsInfoCard>;
  children: ReactNode;
}) {
  return (
    <div className="settings-row">
      <div className="settings-row-content">{children}</div>
      {referenceId && (
        <InfoButton referenceId={referenceId} infoCards={infoCards} />
      )}
    </div>
  );
}

function Toggle({
  checked,
  label,
  disabled = false,
  onChange,
}: {
  checked: boolean;
  label: string;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className={`settings-toggle ${disabled ? "is-disabled" : ""}`}>
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span>{label}</span>
    </label>
  );
}

function Section({
  id,
  title,
  children,
}: {
  id: SettingsSectionId;
  title: string;
  children: ReactNode;
}) {
  // hidden pages stay mounted so unsaved fields and running requests survive switching
  const activeSection = useContext(ActiveSettingsSection);
  return (
    <section
      id={`settings-section-${id}`}
      className="settings-section"
      data-settings-anchor={id}
      hidden={activeSection !== id}
    >
      <h2>{title}</h2>
      <div className="settings-section-body">{children}</div>
    </section>
  );
}

function SubsectionHeading({ id, children }: { id: string; children: ReactNode }) {
  return (
    <h3 id={`settings-subsection-${id}`} data-settings-anchor={id}>
      {children}
    </h3>
  );
}

function SettingsSidebar({
  activeAnchor,
  footer,
  onNavigate,
}: {
  activeAnchor: string;
  footer: ReactNode;
  onNavigate: (anchorId: string) => void;
}) {
  const activeSection = sectionForAnchor(activeAnchor);
  return (
    <nav className="settings-sidebar" aria-label="Settings sections">
      {SETTINGS_SECTION_GROUPS.map((group) => (
        <div className="settings-sidebar-group" key={group.id} role="group" aria-labelledby={`settings-group-${group.id}`}>
          <span className="settings-sidebar-group-label" id={`settings-group-${group.id}`}>{group.label}</span>
          {group.sections.map((section) => (
            <div className="settings-sidebar-item" key={section.id}>
              <button
                className={`settings-sidebar-link ${activeSection === section.id ? "is-active" : ""}`}
                type="button"
                aria-current={activeSection === section.id ? "page" : undefined}
                onClick={() => onNavigate(section.id)}
              >
                <Icon name={section.icon} />
                <span>{section.label}</span>
              </button>
              {section.subsections.length > 1 && (
                <Collapse open={activeSection === section.id}>
                  <div className="settings-sidebar-subsections">
                    {section.subsections.map((subsection) => (
                      <button
                        className={`settings-sidebar-sublink ${activeAnchor === subsection.id ? "is-active" : ""}`}
                        type="button"
                        aria-current={activeAnchor === subsection.id ? "location" : undefined}
                        onClick={() => onNavigate(subsection.id)}
                        key={subsection.id}
                      >
                        {subsection.label}
                      </button>
                    ))}
                  </div>
                </Collapse>
              )}
            </div>
          ))}
        </div>
      ))}
      <div className="settings-sidebar-footer">{footer}</div>
    </nav>
  );
}

function WarningText({ children }: { children: ReactNode }) {
  return <p className="settings-warning">{children}</p>;
}

function targetValue(target: MonitorTarget) {
  if (target.type === "All") return "all";
  if (target.type === "Index") return `index:${target.value}`;
  return "primary";
}

function layoutValue(layout: TilingLayoutMode) {
  if (layout.type === "FixedColumns") return "columns";
  if (layout.type === "FixedRows") return "rows";
  if (layout.type === "CustomGrid") return "custom";
  if (layout.type === "SideBySide") return "side-by-side";
  if (layout.type === "Stacked") return "stacked";
  return "auto";
}

function InfoPage({
  snapshot,
  isRefreshingStatus,
  onRefreshStatus,
}: {
  snapshot: SettingsSnapshot;
  isRefreshingStatus: boolean;
  onRefreshStatus: () => void;
}) {
  const [copyFailed, setCopyFailed] = useState(false);
  const view = () => ({ width: window.innerWidth, height: window.innerHeight, scale: window.devicePixelRatio });
  const groups = infoGroups(snapshot, view());

  const copyInfo = () => copyText(infoReport(infoGroups(snapshot, view())));
  const crashReport = infoReport(groups.filter((group) => group.title === lastCrashTitle || group.title === "Roblox Manager"));

  async function copyText(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopyFailed(false);
      return true;
    } catch {
      setCopyFailed(true);
      return false;
    }
  }

  return (
    <>
      <p>Paste this into a bug report. It holds versions and settings, never paths, account names or credentials.</p>
      <div className="settings-action-row">
        <CopyButton confirm label="Copy info" className="account-button primary" onCopy={copyInfo}>Copy info</CopyButton>
        {snapshot.diagnostics.lastCrash && <CopyButton label="Copy last crash" className="account-button" onCopy={() => copyText(crashReport)}>Copy last crash</CopyButton>}
        <button className="account-button" type="button" disabled={isRefreshingStatus} onClick={onRefreshStatus}>
          <RefreshIcon spinning={isRefreshingStatus} />{isRefreshingStatus ? "Refreshing..." : "Refresh"}
        </button>
      </div>
      {copyFailed && <p className="settings-error-text" role="alert">Couldn't copy the info. Check clipboard access and try again.</p>}
      {groups.map((group) => (
        <Fragment key={group.title}>
          <h3>{group.title}</h3>
          <dl className="settings-status-list" aria-busy={isRefreshingStatus}>
            {group.rows.map(([label, value, tip]) => <div key={label}><dt data-tip={tip}>{label}</dt><dd><IdentityAction iconFirst label={`Copy ${label}`} onCopy={() => copyText(infoLine(label, value))}>{value}</IdentityAction></dd></div>)}
          </dl>
        </Fragment>
      ))}
    </>
  );
}

export type SettingsNavigationGuard = {
  isDirty: boolean;
  isBusy: boolean;
  save: () => Promise<boolean>;
  discard: () => void;
};

const testKinds: { kind: ToastKind; label: string }[] = [
  { kind: "info", label: "Info" },
  { kind: "success", label: "Success" },
  { kind: "warning", label: "Warning" },
  { kind: "error", label: "Error" },
];

/** Raises sample notifications; nothing here is saved. */
function NotificationTester({ onTrigger }: { onTrigger: (kind: ToastKind, message: string, title?: string) => void }) {
  const [title, setTitle] = useState("Test notification");
  const [description, setDescription] = useState("This is what a notification looks like.");
  return <div className="settings-notification-test">
    <label>Title<input className="settings-wide-input" type="text" value={title} maxLength={120} placeholder="Optional" onChange={event => setTitle(event.target.value)} /></label>
    <label>Description<textarea className="settings-wide-input" rows={4} value={description} maxLength={1000} onChange={event => setDescription(event.target.value)} /></label>
    <div className="settings-actions">
      {testKinds.map(({ kind, label }) => <button key={kind} className={`account-button settings-notify-button toast-${kind}`} type="button" disabled={!description.trim()} onClick={() => onTrigger(kind, description.trim(), title.trim() || undefined)}>
        <span className="toast-icon"><Icon name={kindIcon(kind)} tone="current-color" /></span>
        {label}
      </button>)}
    </div>
  </div>;
}

export function SettingsPage({ onNavigationGuardChange }: {
  onNavigationGuardChange: (guard: SettingsNavigationGuard | null) => void;
}) {
  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [draft, setDraft] = useState<SettingsDraft | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [notices, setNotices] = useState<ToastItem[]>([]);
  const nextNoticeId = useRef(0);
  const [isLoading, setIsLoading] = useState(true);
  const [isSaving, setIsSaving] = useState(false);
  const [isRefreshingStatus, setIsRefreshingStatus] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [pendingLogLevel, setPendingLogLevel] = useState<LogLevel | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [webhookBusy, setWebhookBusy] = useState(false);
  const [newFlagName, setNewFlagName] = useState("");
  const [newFlagValue, setNewFlagValue] = useState("");
  const [isAddingFlag, setIsAddingFlag] = useState(false);
  const [activeAnchor, setActiveAnchor] = useState("account-security");
  const [developerWarning, setDeveloperWarning] = useState(false);
  const [releaseSingletonConfirmation, setReleaseSingletonConfirmation] = useState(false);
  const [cleanupConfirmation, setCleanupConfirmation] = useState(false);
  const developerAccepted = useRef(false);
  const slideDirection = useSlideDirection(SETTINGS_SECTIONS.findIndex((section) => section.id === sectionForAnchor(activeAnchor)));
  const settingsPageRef = useRef<HTMLElement>(null);
  const navigationTargetRef = useRef<string | null>(null);
  const navigationTimeoutRef = useRef<number | null>(null);

  const notify = useCallback((kind: ToastKind, message: string, title?: string) => {
    const id = nextNoticeId.current;
    nextNoticeId.current += 1;
    setNotices((current) => addNotice(current, { id, kind, title, message, duration: kind === "error" ? "long" : "standard" }));
  }, []);

  async function loadSettings() {
    setIsLoading(true);
    try {
      const nextSnapshot = await getSettings();
      setSnapshot(nextSnapshot);
      setDraft(draftFromConfig(nextSnapshot.config));
      setLoadError(null);
    } catch (error) {
      setLoadError(String(error));
    } finally {
      setIsLoading(false);
    }
  }

  useEffect(() => {
    void loadSettings();
  }, []);

  useEffect(() => {
    if (isLoading) return;
    const animationFrame = window.requestAnimationFrame(() => {
      settingsPageRef.current?.scrollTo({ top: 0, behavior: "auto" });
    });
    return () => window.cancelAnimationFrame(animationFrame);
  }, [isLoading]);

  const passwordsMatch =
    newPassword.length > 0 && newPassword === confirmPassword;
  const passwordMismatch =
    newPassword.length > 0 &&
    confirmPassword.length > 0 &&
    newPassword !== confirmPassword;
  const availableLogLevels = useMemo(
    () =>
      LOG_LEVELS.filter(
        (level) => level !== "Debug" || import.meta.env.DEV,
      ),
    [],
  );
  const savedDraft = useMemo(
    () => (snapshot ? draftFromConfig(snapshot.config) : null),
    [snapshot],
  );
  const isDirty = useMemo(
    () =>
      Boolean(
        draft && savedDraft && JSON.stringify(draft) !== JSON.stringify(savedDraft),
      ),
    [draft, savedDraft],
  );

  function updateDraft(change: Partial<SettingsDraft>) {
    setDraft((current) => (current ? { ...current, ...change } : current));
  }

  function addFastFlag() {
    const name = newFlagName.trim();
    if (!draft || !/^[A-Za-z0-9_]{1,128}$/.test(name) || name in draft.robloxFastFlags ||
      newFlagValue.length > 4096 || /[\0\r\n]/.test(newFlagValue)) {
      notify("error", "Enter a unique flag name using letters, numbers, or underscores and a valid value.");
      return;
    }
    updateDraft({ robloxFastFlags: { ...draft.robloxFastFlags, [name]: newFlagValue } });
    setNewFlagName("");
    setNewFlagValue("");
    setIsAddingFlag(false);
    setNotices([]);
  }

  function removeFastFlag(name: string) {
    if (!draft) return;
    const robloxFastFlags = { ...draft.robloxFastFlags };
    delete robloxFastFlags[name];
    updateDraft({ robloxFastFlags });
  }

  function navigateToAnchor(anchorId: string) {
    if (sectionForAnchor(anchorId) === "development" && !developerAccepted.current) {
      setDeveloperWarning(true);
      return;
    }
    const switchesPage = sectionForAnchor(anchorId) !== sectionForAnchor(activeAnchor);
    navigationTargetRef.current = anchorId;
    if (navigationTimeoutRef.current !== null) {
      window.clearTimeout(navigationTimeoutRef.current);
    }
    navigationTimeoutRef.current = window.setTimeout(() => {
      navigationTargetRef.current = null;
      navigationTimeoutRef.current = null;
    }, 1200);
    setActiveAnchor(anchorId);
    window.requestAnimationFrame(() => {
      const page = settingsPageRef.current;
      const anchor = page?.querySelector<HTMLElement>(
        `[data-settings-anchor="${anchorId}"]`,
      );
      if (!page || !anchor) return;
      const scrollPadding = Number.parseFloat(
        window.getComputedStyle(page).scrollPaddingTop,
      ) || 0;
      const isPageTop = anchorId === sectionForAnchor(anchorId);
      const top = isPageTop ? 0 :
        anchor.getBoundingClientRect().top -
        page.getBoundingClientRect().top +
        page.scrollTop -
        scrollPadding;
      page.scrollTo({
        top,
        behavior: switchesPage || window.matchMedia("(prefers-reduced-motion: reduce)").matches
          ? "auto"
          : "smooth",
      });
    });
  }

  const handleCancelChanges = useCallback(() => {
    if (!savedDraft) return;
    setDraft(savedDraft);
    setPendingLogLevel(null);
    setIsAddingFlag(false);
    setNewFlagName("");
    setNewFlagValue("");
    setNotices([]);
  }, [savedDraft]);

  function showError(error: unknown, context = "The settings operation") {
    notify("error", `${context} failed. ${operationError(error, "Check this setting and try again.")}`);
  }

  async function handleBrowseRobloxDirectory() {
    if (busyAction !== null || isSaving) return;
    setBusyAction("roblox-directory");
    try {
      const playerPath = await browseRobloxDirectory();
      if (playerPath !== null) updateDraft({ robloxPlayerPath: playerPath });
    } catch (error) {
      showError(error, "Selecting the Roblox installation folder");
    } finally {
      setBusyAction(null);
    }
  }

  async function handleCleanPrivacyNow() {
    if (busyAction !== null || isSaving) return;
    setBusyAction("privacy-cleanup");
    try {
      await cleanPrivacyNow();
      notify("success", "Roblox data cleaned.");
    } catch (error) {
      showError(error, "Cleaning Roblox data");
    } finally {
      setCleanupConfirmation(false);
      setBusyAction(null);
    }
  }

  async function handleReleaseRobloxSingleton() {
    if (busyAction !== null || isSaving) return;
    setBusyAction("singleton-release");
    try {
      const report = await forceReleaseMultiInstance();
      setReleaseSingletonConfirmation(false);
      notify(
        "success",
        `Stopped ${report.robloxProcessesStopped} Roblox process(es). ${
          report.singletonHeld
            ? "RM is now holding the singleton."
            : "Verified the singleton is available; RM is not holding it."
        }`,
      );
    } catch (error) {
      showError(error, "Force-closing Roblox and checking singleton ownership");
    } finally {
      setBusyAction(null);
    }
  }

  const handleSave = useCallback(async () => {
    if (!draft || !snapshot || isSaving || busyAction === "roblox-directory" || busyAction === "singleton-release") return false;
    if (!isDirty) return true;
    const shouldRestart = draft.logLevel !== snapshot.config.logLevel || JSON.stringify([...draft.logTargets].sort()) !== JSON.stringify([...snapshot.config.logTargets].sort());
    const { startupWithWindows, ...settingsUpdate } = draft;
    setIsSaving(true);
    try {
      if (draft.multiInstanceEnabled && !snapshot.config.multiInstanceEnabled) {
        await enableMultiInstance();
      }
      if (startupWithWindows !== snapshot.config.startupWithWindows) {
        const startupRegistered = await setStartupWithWindows(startupWithWindows);
        setSnapshot((current) => current ? { ...current, startupRegistered } : current);
      }
      const config = await saveSettings(settingsUpdate);
      setSnapshot((current) => (current ? { ...current, config } : current));
      setDraft(draftFromConfig(config));
      if (shouldRestart) {
        notify("info", `Saved. Restarting RM to apply ${draft.logLevel} logging.`);
        try {
          await restartApp();
        } catch (error) {
          // the settings are saved, only the restart was refused
          notify("warning", `Settings saved, but RM did not restart. ${operationError(error, "Restart RM yourself to apply logging.")}`);
        }
      } else {
        notify("success", "Settings saved.");
      }
      return true;
    } catch (error) {
      try {
        setSnapshot(await getSettings());
      } catch {
        // keep the last known settings so the draft remains available
      }
      notify("error", `Settings could not be saved. ${operationError(error, "Check the settings and try again.")} Your changes are still here.`);
      return false;
    } finally {
      setIsSaving(false);
    }
  }, [draft, snapshot, isDirty, isSaving, busyAction, notify]);

  useEffect(() => {
    onNavigationGuardChange({
      isDirty,
      isBusy: isSaving || busyAction !== null || webhookBusy,
      save: handleSave,
      discard: handleCancelChanges,
    });
    return () => onNavigationGuardChange(null);
  }, [onNavigationGuardChange, isDirty, isSaving, busyAction, webhookBusy, handleSave, handleCancelChanges]);

  async function refreshSystemStatus() {
    if (isRefreshingStatus) return;
    setIsRefreshingStatus(true);
    try {
      const currentStatus = await getSettings();
      setSnapshot((current) => current ? {
        ...current,
        robloxRunning: currentStatus.robloxRunning,
        startupRegistered: currentStatus.startupRegistered,
        monitors: currentStatus.monitors,
        diagnostics: currentStatus.diagnostics,
        hasDiscordWebhook: currentStatus.hasDiscordWebhook,
      } : current);
    } catch (error) {
      showError(error);
    } finally {
      setIsRefreshingStatus(false);
    }
  }

  useEffect(() => {
    const page = settingsPageRef.current;
    if (!page || isLoading) return;

    const updateActiveAnchor = () => {
      if (navigationTargetRef.current) return;
      const scrollPadding = Number.parseFloat(
        window.getComputedStyle(page).scrollPaddingTop,
      ) || 0;
      const threshold = page.getBoundingClientRect().top + scrollPadding;
      const anchors = Array.from(
        page.querySelectorAll<HTMLElement>("[data-settings-anchor]"),
      ).filter((anchor) => !anchor.closest("[hidden]"));
      const isAtBottom = page.scrollTop > 0 &&
        page.scrollTop + page.clientHeight >= page.scrollHeight - scrollPadding;
      if (isAtBottom) {
        const finalAnchorId = anchors[anchors.length - 1]?.dataset.settingsAnchor;
        if (finalAnchorId) setActiveAnchor(finalAnchorId);
        return;
      }
      const visibleAnchor = anchors.reduce<HTMLElement | null>((current, anchor) => {
        if (anchor.getBoundingClientRect().top > threshold) return current;
        return anchor;
      }, anchors[0] ?? null);
      const anchorId = visibleAnchor?.dataset.settingsAnchor;
      if (anchorId) setActiveAnchor(anchorId);
    };

    updateActiveAnchor();
    const finishNavigation = () => {
      navigationTargetRef.current = null;
      if (navigationTimeoutRef.current !== null) {
        window.clearTimeout(navigationTimeoutRef.current);
        navigationTimeoutRef.current = null;
      }
    };
    page.addEventListener("scroll", updateActiveAnchor, { passive: true });
    page.addEventListener("scrollend", finishNavigation);
    return () => {
      page.removeEventListener("scroll", updateActiveAnchor);
      page.removeEventListener("scrollend", finishNavigation);
    };
  }, [isLoading, snapshot]);

  useEffect(() => () => {
    if (navigationTimeoutRef.current !== null) {
      window.clearTimeout(navigationTimeoutRef.current);
    }
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "s") return;
      if (!isDirty || isSaving || !draft || !snapshot) return;
      event.preventDefault();
      void handleSave();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleSave, isDirty, isSaving]);

  async function handleAction(action: string, callback: () => Promise<unknown>) {
    setBusyAction(action);
    try {
      const result = await callback();
      const messages: Record<string, string> = {
        "orphaned-data": `${String(result)} unused browser profiles removed.`,
        caches: Number(result) > 0 ? `${String(result)} cached items removed.` : "There’s no cache to clear.",
        tile: "Arranging Roblox windows.",
        mac: "Updating the MAC address. Your network may reconnect.",
        "data-folder": "Opening the data folder.",
      };
      const message = messages[action] ?? "Done.";
      notify("success", message);
    } catch (error) {
      showError(error, ({ "data-folder": "Opening the data folder", "orphaned-data": "Removing unused browser profiles", caches: "Clearing application caches", tile: "Arranging Roblox windows", mac: "Changing the network adapter MAC address" } as Record<string, string>)[action] ?? "The settings request");
    } finally {
      setBusyAction(null);
    }
  }

  async function handlePasswordChange() {
    if (!passwordsMatch) return;
    setBusyAction("password");
    try {
      await changePassword(newPassword);
      setSnapshot(await getSettings());
      setNewPassword("");
      setConfirmPassword("");
      notify("success", "Master password changed.");
    } catch (error) {
      showError(error, "Changing the master password");
    } finally {
      setBusyAction(null);
    }
  }

  async function handleClearPassword() {
    setBusyAction("password");
    try {
      await clearPassword();
      setSnapshot(await getSettings());
      setNewPassword("");
      setConfirmPassword("");
      notify("success", "Switched to device encryption. No password needed on this PC.");
    } catch (error) {
      showError(error, "Switching to device encryption");
    } finally {
      setBusyAction(null);
    }
  }

  if (isLoading) {
    return (
      <>
        <div className="header-row">
          <h1 className="header-title">Settings</h1>
        </div>
        <main className="content settings-page">
          <LoadingSkeleton layout="settings" label="Loading settings" />
        </main>
      </>
    );
  }

  if (!snapshot || !draft) {
    return (
      <>
        <div className="header-row">
          <h1 className="header-title">Settings</h1>
        </div>
        <main className="content settings-page">
          <section className="settings-error" role="alert">
            <h2>Settings unavailable</h2>
            <p>{loadError ?? "RM could not load its settings."}</p>
            <button className="account-button primary" type="button" onClick={() => void loadSettings()}>
              <Icon name="refresh" />
              Retry
            </button>
          </section>
        </main>
      </>
    );
  }

  const { config, infoCards } = snapshot;
  const currentLayout = layoutValue(draft.tilingLayoutMode);
  const currentTarget = targetValue(draft.tilingTargetMonitor);
  const passwordLabel = snapshot.hasPassword ? "Change password" : "Set password";

  return (
    <>
      <div className="header-row">
        <h1 className="header-title">Settings</h1>
      </div>
      <main className={`content settings-page ${isDirty ? "has-unsaved-changes" : ""}`}>
        <div className="settings-layout">
          <SettingsSidebar
            activeAnchor={activeAnchor}
            onNavigate={navigateToAnchor}
            footer={<><span>Roblox Manager v{snapshot.appVersion}</span><span>Windows {snapshot.systemArchitecture}</span></>}
          />
          <section ref={settingsPageRef} className="settings-content" aria-label="Settings controls" data-walkthrough="preferences">
            <ActiveSettingsSection.Provider value={sectionForAnchor(activeAnchor)}>
            <div className="settings-content-inner" data-slide={slideDirection}>

        <Section
          id="account-security"
          title="Account security"
        >
          <SubsectionHeading id="account-storage">Saved logins</SubsectionHeading>
          <SettingRow referenceId="credential_manager" infoCards={infoCards}>
            <Toggle
              checked={draft.useCredentialManager}
              label="Use Windows Credential Manager (instead of encrypted file)"
              onChange={(useCredentialManager) => updateDraft({ useCredentialManager })}
            />
          </SettingRow>

          <SubsectionHeading id="account-encryption">Encryption</SubsectionHeading>
          <p>
            {snapshot.hasPassword
              ? "Accounts are encrypted with your master password."
              : "Accounts are encrypted and unlock automatically on this PC."}
          </p>
          <p className="settings-muted">
            {snapshot.hasPassword
              ? "RM asks for it every time it starts. If you forget it, the accounts cannot be recovered."
              : "The key is held in Windows Credential Manager, so the file is useless on its own. Anything running as you can still read it."}
          </p>
          <div className="settings-encryption-heading">
            <span>{snapshot.hasPassword ? "Change your master password:" : "Require a master password at startup:"}</span>
            <InfoButton referenceId="encryption_password" infoCards={infoCards} />
          </div>
          <div className="settings-password-fields">
            <input
              type="password"
              placeholder="New password"
              value={newPassword}
              onChange={(event) => setNewPassword(event.target.value)}
            />
            <input
              type="password"
              placeholder="Confirm password"
              value={confirmPassword}
              onChange={(event) => setConfirmPassword(event.target.value)}
            />
          </div>
          {passwordMismatch && <p className="settings-error-text">Passwords do not match.</p>}
          <div className="settings-action-row">
            <button
              className="account-button"
              type="button"
              disabled={!passwordsMatch || busyAction === "password"}
              onClick={() => void handlePasswordChange()}
            >
              {passwordLabel}
            </button>
            {snapshot.hasPassword && (
              <button
                className="account-button"
                type="button"
                disabled={busyAction === "password"}
                onClick={() => void handleClearPassword()}
              >
                Stop asking for a password
              </button>
            )}
          </div>
        </Section>

        <Section
          id="launching"
          title="Launching"
        >
          <SubsectionHeading id="app-startup">App startup</SubsectionHeading>
          <SettingRow referenceId="startup_with_windows" infoCards={infoCards}>
            <Toggle
              checked={draft.startupWithWindows}
              label="Start RM with Windows"
              onChange={(startupWithWindows) => updateDraft({ startupWithWindows })}
            />
          </SettingRow>
          <div className="settings-indent">
            <SettingRow referenceId="start_minimised" infoCards={infoCards}>
              <Toggle
                checked={draft.startMinimised}
                label="Start minimised to the tray"
                disabled={!draft.startupWithWindows}
                onChange={(startMinimised) => updateDraft({ startMinimised })}
              />
            </SettingRow>
          </div>
          <SettingRow referenceId="refresh_on_startup" infoCards={infoCards}>
            <Toggle
              checked={draft.refreshOnStartup}
              label="Check accounts on startup"
              onChange={(refreshOnStartup) => updateDraft({ refreshOnStartup })}
            />
          </SettingRow>
          <SettingRow referenceId="auto_launch_on_startup" infoCards={infoCards}>
            <div className="settings-stack">
              <Toggle
                checked={draft.autoLaunchOnStartup}
                label="Auto-launch on startup"
                onChange={(autoLaunchOnStartup) => updateDraft({ autoLaunchOnStartup })}
              />
              {draft.autoLaunchOnStartup && (
                <div className="settings-stack">
                  <label className="settings-inline-field">
                    <span>Account ID:</span>
                    <input type="number" min="1" step="1" value={draft.autoLaunchAccountId ?? ""}
                      onChange={(event) => updateDraft({ autoLaunchAccountId: event.target.value ? Number(event.target.value) : null })} />
                  </label>
                  <label className="settings-inline-field">
                    <span>Place ID:</span>
                    <input type="number" min="1" step="1" value={draft.autoLaunchPlaceId ?? ""}
                      onChange={(event) => updateDraft({ autoLaunchPlaceId: event.target.value ? Number(event.target.value) : null })} />
                  </label>
                </div>
              )}
            </div>
          </SettingRow>

          <SubsectionHeading id="launch-safeguards">Launch safeguards</SubsectionHeading>
          <SettingRow referenceId="multi_instance" infoCards={infoCards}>
            <Toggle
              checked={draft.multiInstanceEnabled}
              label="Enable multi-instance"
              onChange={(multiInstanceEnabled) => updateDraft({ multiInstanceEnabled })}
            />
          </SettingRow>
          {draft.multiInstanceEnabled && (
            <WarningText>
              Warning: This interacts with Hyperion anti-cheat and may carry ban risk.
            </WarningText>
          )}
          {!draft.multiInstanceEnabled && snapshot.robloxRunning && (
            <p className="settings-muted">
              Close all Roblox processes (including tray) before enabling.
            </p>
          )}
          <SettingRow referenceId="kill_background_roblox" infoCards={infoCards}>
            <Toggle
              checked={draft.killBackgroundRoblox}
              label="Close Roblox tray and background processes automatically"
              onChange={(killBackgroundRoblox) => updateDraft({ killBackgroundRoblox })}
            />
          </SettingRow>
          {draft.multiInstanceEnabled && !draft.killBackgroundRoblox && (
            <WarningText>
              Warning: recommended when multi-instance is enabled. Tray processes stack up.
            </WarningText>
          )}
          <SettingRow referenceId="confirm_kill_all" infoCards={infoCards}>
            <Toggle
              checked={draft.confirmKillAll}
              label="Ask before closing all Roblox clients"
              onChange={(confirmKillAll) => updateDraft({ confirmKillAll })}
            />
          </SettingRow>

          <div className="settings-divider" />
          <SubsectionHeading id="auto-relaunch">Auto-relaunch</SubsectionHeading>
          <SettingRow referenceId="auto_relaunch_crash" infoCards={infoCards}>
            <Toggle
              checked={draft.autoRelaunchOnCrash}
              label="Relaunch an account after Roblox crashes"
              onChange={(autoRelaunchOnCrash) => updateDraft({ autoRelaunchOnCrash })}
            />
          </SettingRow>
          <SettingRow referenceId="auto_relaunch_close" infoCards={infoCards}>
            <Toggle
              checked={draft.autoRelaunchOnClose}
              label="Relaunch an account after Roblox is closed outside RM"
              onChange={(autoRelaunchOnClose) => updateDraft({ autoRelaunchOnClose })}
            />
          </SettingRow>
          {(draft.autoRelaunchOnCrash || draft.autoRelaunchOnClose) && (
            <div className="settings-indent">
              <SettingRow referenceId="auto_relaunch_delay" infoCards={infoCards}>
                <div className="settings-field-row">
                  <span>Delay:</span>
                  <Select
                    ariaLabel="Wait before relaunching"
                    sizing="content"
                    value={String(draft.autoRelaunchDelaySecs)}
                    options={numberOptions([5, 10, 30, 60, 120, 300], draft.autoRelaunchDelaySecs, (value) => `${value}s`)}
                    onChange={(value) => updateDraft({ autoRelaunchDelaySecs: Number(value) })}
                  />
                </div>
              </SettingRow>
              <SettingRow referenceId="auto_relaunch_attempts" infoCards={infoCards}>
                <div className="settings-field-row">
                  <span>Attempts:</span>
                  <Select
                    ariaLabel="Relaunch attempts in a row"
                    sizing="content"
                    value={String(draft.autoRelaunchMaxAttempts)}
                    options={numberOptions([1, 3, 5, 10], draft.autoRelaunchMaxAttempts, String)}
                    onChange={(value) => updateDraft({ autoRelaunchMaxAttempts: Number(value) })}
                  />
                </div>
              </SettingRow>
            </div>
          )}

          <div className="settings-divider" />
          <SubsectionHeading id="window-layout">Window layout</SubsectionHeading>
          <SettingRow referenceId="auto_arrange_windows" infoCards={infoCards}>
            <Toggle
              checked={draft.autoArrangeWindows}
              label="Auto-arrange Roblox windows after launch"
              onChange={(autoArrangeWindows) => updateDraft({ autoArrangeWindows })}
            />
          </SettingRow>
          <div className="settings-indent">
            <SettingRow referenceId="target_display" infoCards={infoCards}>
              <div className="settings-field-row">
                <span>Target Display:</span>
                <Select
                  ariaLabel="Target display"
                  animated
                  value={currentTarget}
                  options={[
                    { value: "primary", label: "Primary Monitor" },
                    ...(snapshot.monitors.length > 1
                      ? [{ value: "all", label: "All Monitors (Distribute / Span)" }]
                      : []),
                    ...snapshot.monitors.map((monitor) => ({
                      value: `index:${monitor.index}`,
                      label: monitor.name,
                    })),
                  ]}
                  onChange={(value) => {
                    const tilingTargetMonitor: MonitorTarget =
                      value === "all"
                        ? { type: "All" }
                        : value.startsWith("index:")
                          ? { type: "Index", value: Number(value.slice(6)) }
                          : { type: "Primary" };
                    updateDraft({ tilingTargetMonitor });
                  }}
                />
              </div>
            </SettingRow>
            <SettingRow referenceId="grid_layout" infoCards={infoCards}>
              <div className="settings-field-row">
                <span>Grid Layout:</span>
                <Select
                  ariaLabel="Grid layout"
                  animated
                  value={currentLayout}
                  options={[
                    { value: "auto", label: "Auto Grid (Square-like)" },
                    { value: "columns", label: "Fixed Columns" },
                    { value: "rows", label: "Fixed Rows" },
                    { value: "custom", label: "Custom Grid (Cols × Rows)" },
                    { value: "side-by-side", label: "Side-by-Side (1 Row)" },
                    { value: "stacked", label: "Stacked (1 Column)" },
                  ]}
                  onChange={(value) => {
                    const tilingLayoutMode: TilingLayoutMode =
                      value === "columns"
                        ? { type: "FixedColumns", value: draft.tilingCustomCols }
                        : value === "rows"
                          ? { type: "FixedRows", value: draft.tilingCustomRows }
                          : value === "custom"
                            ? {
                                type: "CustomGrid",
                                value: {
                                  cols: draft.tilingCustomCols,
                                  rows: draft.tilingCustomRows,
                                },
                              }
                            : value === "side-by-side"
                              ? { type: "SideBySide" }
                              : value === "stacked"
                                ? { type: "Stacked" }
                                : { type: "Auto" };
                    updateDraft({ tilingLayoutMode });
                  }}
                />
              </div>
            </SettingRow>
            {(currentLayout === "columns" || currentLayout === "custom") && (
              <SettingRow referenceId="layout_dimensions" infoCards={infoCards}>
                <label className="settings-field-row">
                  <span>Columns:</span>
                  <input
                    type="number"
                    min="1"
                    max="12"
                    value={draft.tilingCustomCols}
                    onChange={(event) => {
                      const value = Math.max(1, Math.min(12, Number(event.target.value) || 1));
                      updateDraft({
                        tilingCustomCols: value,
                        tilingLayoutMode:
                          currentLayout === "custom"
                            ? {
                                type: "CustomGrid",
                                value: { cols: value, rows: draft.tilingCustomRows },
                              }
                            : { type: "FixedColumns", value },
                      });
                    }}
                  />
                  {currentLayout === "custom" && (
                    <>
                      <span>Rows:</span>
                      <input
                        type="number"
                        min="1"
                        max="12"
                        value={draft.tilingCustomRows}
                        onChange={(event) => {
                          const value = Math.max(1, Math.min(12, Number(event.target.value) || 1));
                          updateDraft({
                            tilingCustomRows: value,
                            tilingLayoutMode: {
                              type: "CustomGrid",
                              value: { cols: draft.tilingCustomCols, rows: value },
                            },
                          });
                        }}
                      />
                    </>
                  )}
                </label>
              </SettingRow>
            )}
            {currentLayout === "rows" && (
              <SettingRow referenceId="layout_rows" infoCards={infoCards}>
                <label className="settings-field-row">
                  <span>Rows:</span>
                  <input
                    type="number"
                    min="1"
                    max="12"
                    value={draft.tilingCustomRows}
                    onChange={(event) => {
                      const value = Math.max(1, Math.min(12, Number(event.target.value) || 1));
                      updateDraft({
                        tilingCustomRows: value,
                        tilingLayoutMode: { type: "FixedRows", value },
                      });
                    }}
                  />
                </label>
              </SettingRow>
            )}
            <SettingRow referenceId="window_padding" infoCards={infoCards}>
              <label className="settings-field-row">
                <span>Window Padding:</span>
                <input
                  type="number"
                  min="0"
                  max="50"
                  value={draft.tilingPadding}
                  onChange={(event) =>
                    updateDraft({
                      tilingPadding: Math.max(0, Math.min(50, Number(event.target.value) || 0)),
                    })
                  }
                />
                <span>px</span>
              </label>
            </SettingRow>
            <button
              className="account-button settings-tile-button"
              type="button"
              disabled={busyAction === "tile"}
              onClick={() =>
                void handleAction("tile", () =>
                  arrangeSettingsWindows({
                    target_monitor: draft.tilingTargetMonitor,
                    layout_mode: draft.tilingLayoutMode,
                    custom_cols: draft.tilingCustomCols,
                    custom_rows: draft.tilingCustomRows,
                    padding: draft.tilingPadding,
                  }),
                )
              }
            >
              <Icon name="grid" />
              Tile Windows Now
            </button>
          </div>
          <SettingRow referenceId="rename_windows" infoCards={infoCards}>
            <Toggle
              checked={draft.renameRobloxWindows}
              label="Name Roblox windows after their account"
              onChange={(renameRobloxWindows) => updateDraft({ renameRobloxWindows })}
            />
          </SettingRow>
          {draft.renameRobloxWindows && !draft.anonymizeNames && (
            <p className="settings-muted">
              Window titles are readable by any program, and show up in screenshots and streams.
            </p>
          )}
          <div className="settings-divider" />
          <SubsectionHeading id="launch-pacing">Launch pacing</SubsectionHeading>
          <SettingRow referenceId="launch_delay" infoCards={infoCards}>
            <label className="settings-field-row">
              <span>Launch delay:</span>
              <input
                type="number"
                min="0"
                max="300"
                value={draft.launchDelaySecs}
                onChange={(event) =>
                  updateDraft({
                    launchDelaySecs: Math.max(0, Math.min(300, Number(event.target.value) || 0)),
                  })
                }
              />
              <span>s</span>
              <span className="settings-muted">(Roblox rate-limits some IPs)</span>
            </label>
          </SettingRow>
        </Section>

        <Section
          id="privacy-identity"
          title="Privacy and identity"
        >
          <SubsectionHeading id="privacy-cleanup">Privacy cleanup</SubsectionHeading>
          <SettingRow referenceId="privacy_mode" infoCards={infoCards}>
            <Toggle
              checked={draft.privacyMode}
              label="Clean before launch"
              onChange={(privacyMode) => updateDraft({ privacyMode })}
            />
          </SettingRow>
          <div className="settings-indent">
            <SettingRow referenceId="privacy_cookies" infoCards={infoCards}>
              <Toggle
                checked={draft.privacyCleanCookies}
                label="Clean cookies"
                disabled={!draft.privacyMode}
                onChange={(privacyCleanCookies) => updateDraft({ privacyCleanCookies })}
              />
            </SettingRow>
            <SettingRow referenceId="privacy_local_storage" infoCards={infoCards}>
              <Toggle
                checked={draft.privacyCleanLocalStorage}
                label="Clean cookies and LocalStorage"
                disabled={!draft.privacyMode}
                onChange={(privacyCleanLocalStorage) => updateDraft({ privacyCleanLocalStorage })}
              />
            </SettingRow>
            <SettingRow referenceId="privacy_full_profile" infoCards={infoCards}>
              <Toggle
                checked={draft.privacyCleanFullProfile}
                label="Clean full Roblox cache/profile"
                disabled={!draft.privacyMode}
                onChange={(privacyCleanFullProfile) => updateDraft({ privacyCleanFullProfile })}
              />
            </SettingRow>
            <SettingRow referenceId="privacy_on_exit" infoCards={infoCards}>
              <Toggle
                checked={draft.privacyCleanOnExit}
                label="Clean selected privacy data on exit"
                disabled={!draft.privacyMode}
                onChange={(privacyCleanOnExit) => updateDraft({ privacyCleanOnExit })}
              />
            </SettingRow>
            <SettingRow referenceId="privacy_clear_clipboard" infoCards={infoCards}>
              <Toggle
                checked={draft.privacyClearClipboard}
                label="Clear clipboard after launch"
                disabled={!draft.privacyMode}
                onChange={(privacyClearClipboard) => updateDraft({ privacyClearClipboard })}
              />
            </SettingRow>
          </div>
          <SettingRow infoCards={infoCards}>
            <div className="settings-stack">
              <span>Clean now</span>
              <p className="settings-muted">Runs the saved cleanup scope straight away. Close Roblox and Roblox Studio first.</p>
              <button
                className="account-button"
                type="button"
                disabled={isDirty || busyAction !== null || isSaving || !config.privacyMode
                  || !(config.privacyCleanCookies || config.privacyCleanLocalStorage || config.privacyCleanFullProfile)}
                aria-busy={busyAction === "privacy-cleanup"}
                onClick={() => setCleanupConfirmation(true)}
              >
                {busyAction === "privacy-cleanup" ? "Cleaning..." : "Clean now"}
              </button>
            </div>
          </SettingRow>
          <div className="settings-divider" />
          <SubsectionHeading id="network-identity">Network identity</SubsectionHeading>
          <SettingRow referenceId="mac_rotation" infoCards={infoCards}>
            <Toggle
              checked={draft.macRotationEnabled}
              label="Rotate MAC address before the first launch"
              onChange={(macRotationEnabled) => updateDraft({ macRotationEnabled })}
            />
          </SettingRow>
          {draft.macRotationEnabled && (
            <div className="settings-indent">
              <SettingRow referenceId="mac_preserve_oui" infoCards={infoCards}>
                <Toggle
                  checked={draft.macPreserveOui}
                  label="Keep this network adapter's maker"
                  onChange={(macPreserveOui) => updateDraft({ macPreserveOui })}
                />
              </SettingRow>
              {!draft.macPreserveOui && (
                <SettingRow referenceId="mac_alternate_oui" infoCards={infoCards}>
                  <div className="settings-field-row">
                    <span>Adapter maker to show:</span>
                    <Select
                      ariaLabel="Adapter maker to show"
                      animated
                      value={draft.macAlternateOui}
                      options={[
                        { value: "00:1B:21", label: "Intel (00:1B:21)" },
                        { value: "00:E0:4C", label: "Realtek (00:E0:4C)" },
                        { value: "3C:52:82", label: "Microsoft (3C:52:82)" },
                      ]}
                      onChange={(macAlternateOui) => updateDraft({ macAlternateOui })}
                    />
                  </div>
                </SettingRow>
              )}
              <button
                className="account-button"
                type="button"
                disabled={busyAction === "mac"}
                onClick={() =>
                  void handleAction("mac", () =>
                    rotateMacAddress(draft.macPreserveOui, draft.macAlternateOui),
                  )
                }
              >
                Rotate MAC address now
              </button>
              <p className="settings-muted">
                The adapter briefly disconnects and Windows may request administrator permission.
              </p>
            </div>
          )}
          <SubsectionHeading id="displayed-identity">Displayed identity</SubsectionHeading>
          <SettingRow referenceId="anonymize_names" infoCards={infoCards}>
            <Toggle
              checked={draft.anonymizeNames}
              label="Anonymize account names"
              onChange={(anonymizeNames) => updateDraft({ anonymizeNames })}
            />
          </SettingRow>
          <SettingRow referenceId="hide_from_screen_capture" infoCards={infoCards}>
            <Toggle
              checked={draft.hideFromScreenCapture}
              label="Hide RM from screen captures"
              onChange={(hideFromScreenCapture) => updateDraft({ hideFromScreenCapture })}
            />
          </SettingRow>
        </Section>

        <Section
          id="app-data"
          title="App and data"
        >
          {draft.pageVisibility.assetManager && (
            <WarningText>
              Asset Manager uploads are permanent and public. Every asset is moderated under the account that uploaded it.
            </WarningText>
          )}
          <SubsectionHeading id="page-visibility"><span className="settings-row"><span>Visible pages</span><InfoButton referenceId="page_visibility" infoCards={infoCards} /></span></SubsectionHeading>
          {workspacePages.map(({ key, label }) => <div className="settings-row" key={key}><Toggle checked={draft.pageVisibility[key]} label={`Show ${label}`} onChange={(visible) => updateDraft({ pageVisibility: { ...draft.pageVisibility, [key]: visible } })} /></div>)}
          <SettingRow referenceId="utility_enabled" infoCards={infoCards}>
            <Toggle
              checked={draft.utilityEnabled}
              label="Show Clear Cache in navigation"
              onChange={(utilityEnabled) => updateDraft({ utilityEnabled })}
            />
          </SettingRow>
          <SubsectionHeading id="advanced-options">Advanced options</SubsectionHeading>
          <SettingRow referenceId="tools_menu_enabled" infoCards={infoCards}>
            <Toggle
              checked={draft.toolsMenuEnabled}
              label="Show Advanced Options in navigation"
              onChange={(toolsMenuEnabled) => updateDraft({ toolsMenuEnabled })}
            />
          </SettingRow>
          <div className="settings-actions">
            <button
              className="account-button"
              type="button"
              disabled={busyAction === "orphaned-data"}
              onClick={() => void handleAction("orphaned-data", cleanOrphanedData)}
            >
              <Icon name="eraser" />
              Clean orphaned data
            </button>
            <button
              className="account-button"
              type="button"
              disabled={busyAction === "caches"}
              onClick={() => void handleAction("caches", clearApplicationCaches)}
            >
              <Icon name="delete" />
              Clear application caches
            </button>
          </div>
          <div className="settings-divider" />
          <SubsectionHeading id="data-location">Data location</SubsectionHeading>
          <SettingRow referenceId="data_folder" infoCards={infoCards}>
            <button
              className="account-button"
              type="button"
              onClick={() => void handleAction("data-folder", openDataFolder)}
            >
              <Icon name="folder" />
              Open RM data folder
            </button>
          </SettingRow>
        </Section>

        <Section
          id="roblox-installation"
          title="Roblox installation"
        >
          <SettingRow referenceId="roblox_player_path" infoCards={infoCards}>
            <div className="settings-field-row settings-field-grow">
              <label htmlFor="roblox-player-path">Player path</label>
              <input
                id="roblox-player-path"
                className="settings-wide-input"
                type="text"
                disabled={busyAction === "roblox-directory" || isSaving}
                value={draft.robloxPlayerPath ?? ""}
                placeholder="Auto-detect RobloxPlayerBeta.exe"
                onChange={(event) =>
                  updateDraft({ robloxPlayerPath: event.target.value || null })
                }
              />
              <button
                className="account-button settings-browse-button"
                type="button"
                disabled={busyAction !== null || isSaving}
                aria-busy={busyAction === "roblox-directory"}
                onClick={() => void handleBrowseRobloxDirectory()}
              >
                <Icon name="folder" />
                {busyAction === "roblox-directory" ? "Browsing..." : "Browse"}
              </button>
            </div>
          </SettingRow>
          <p className="settings-muted">Browse to the folder containing RobloxPlayerBeta.exe, then save Settings. Leave empty to detect Roblox automatically.</p>
        </Section>

        <Section
          id="advanced"
          title="Advanced"
        >
          <SubsectionHeading id="launch-arguments">Launch arguments</SubsectionHeading>
          <SettingRow referenceId="custom_game_args" infoCards={infoCards}>
            <label className="settings-field-row settings-field-grow">
              <span>Custom Roblox args:</span>
              <input
                type="text"
                value={draft.customGameArgs}
                onChange={(event) => updateDraft({ customGameArgs: event.target.value })}
              />
            </label>
          </SettingRow>
          <SubsectionHeading id="fast-flags">Fast flags</SubsectionHeading>
          <SettingRow referenceId="roblox_fast_flags" infoCards={infoCards}>
            {Object.keys(draft.robloxFastFlags).length === 0 ? (
              <span className="settings-code-box">(empty)</span>
            ) : (
              <div className="settings-fast-flags">
                {Object.entries(draft.robloxFastFlags).sort(([first], [second]) => first.localeCompare(second)).map(([key, value]) => (
                  <div className="settings-fast-flag" key={key}>
                    <span>{key} = {value}</span>
                    <button type="button" aria-label={`Remove ${key}`} onClick={() => removeFastFlag(key)}>
                      <Icon name="close" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </SettingRow>
          {isAddingFlag ? (
            <div className="settings-flag-editor">
              <input aria-label="Flag name" placeholder="Flag name" value={newFlagName} onChange={(event) => setNewFlagName(event.target.value)} />
              <input aria-label="Flag value" placeholder="Value" value={newFlagValue} onChange={(event) => setNewFlagValue(event.target.value)} />
              <button className="account-button" type="button" onClick={addFastFlag}>Add</button>
              <button className="account-button" type="button" onClick={() => setIsAddingFlag(false)}>Cancel</button>
            </div>
          ) : (
            <button className="account-button settings-inline-button" type="button" onClick={() => setIsAddingFlag(true)}>
              <Icon name="add" /> Add Flag
            </button>
          )}
        </Section>

        <Section
          id="integrations"
          title="Integrations"
        >
          <SubsectionHeading id="discord-notifications">Discord notifications</SubsectionHeading>
          <DiscordNotifications
            hasWebhook={snapshot.hasDiscordWebhook}
            infoCards={infoCards}
            onConfiguredChange={(hasDiscordWebhook) => setSnapshot((current) => current ? { ...current, hasDiscordWebhook } : current)}
            onBusyChange={setWebhookBusy}
          />
        </Section>

        <Section
          id="development"
          title="Development"
        >
          <SubsectionHeading id="logging">Logging</SubsectionHeading>
          <SettingRow referenceId="log_level" infoCards={infoCards}>
            <div className="settings-field-row">
              <span>Log level</span>
              <Select
                ariaLabel="Log level"
                animated
                value={draft.logLevel}
                options={availableLogLevels.map((level) => ({
                  value: level,
                  label: level,
                }))}
                onChange={(value) => {
                  const level = value as LogLevel;
                  if (level === config.logLevel) {
                    updateDraft({ logLevel: level });
                  } else {
                    setPendingLogLevel(level);
                  }
                }}
              />
            </div>
          </SettingRow>
          <SettingRow referenceId="log_targets" infoCards={infoCards}>
            <div className="settings-field-row"><span>Logging crates</span><LogTargetPicker disabled={isSaving} selected={draft.logTargets} onChange={logTargets => updateDraft({ logTargets })} /></div>
          </SettingRow>
          <SettingRow referenceId="session_history" infoCards={infoCards}><span>Open Advanced Options &gt; Session history</span></SettingRow>
          <div className="settings-divider" />
          <SubsectionHeading id="roblox-singleton">Roblox singleton</SubsectionHeading>
          <SettingRow infoCards={infoCards}>
            <div className="settings-stack">
              <span>Force-close Roblox and reset the singleton</span>
              <p className="settings-muted">Closes every Roblox player process, including tray clients. With multi-instance on, RM then holds the singleton so a client started elsewhere cannot take it; with it off, RM releases it. Other applications are not terminated.</p>
              <button
                className="account-button"
                type="button"
                disabled={busyAction !== null || isSaving}
                aria-busy={busyAction === "singleton-release"}
                onClick={() => setReleaseSingletonConfirmation(true)}
              >
                {busyAction === "singleton-release" ? "Stopping Roblox..." : "Force-close and reset"}
              </button>
            </div>
          </SettingRow>
          <div className="settings-divider" />
          <SubsectionHeading id="test-notifications">Test notifications</SubsectionHeading>
          <NotificationTester onTrigger={notify} />
        </Section>

        <Section id="info" title="Info">
          <InfoPage
            snapshot={snapshot}
            isRefreshingStatus={isRefreshingStatus}
            onRefreshStatus={() => void refreshSystemStatus()}
          />
        </Section>
            </div>
            </ActiveSettingsSection.Provider>
          </section>
        </div>
      </main>

      {isDirty && (
        <div className="settings-unsaved-bar">
          <span role="status">You have unsaved changes!</span>
          <div className="settings-unsaved-actions">
            <button className="account-button" type="button" disabled={isSaving || busyAction === "roblox-directory" || busyAction === "singleton-release"} onClick={handleCancelChanges}>
              Cancel
            </button>
            <button className="account-button primary" type="button" disabled={isSaving || busyAction === "roblox-directory" || busyAction === "singleton-release"} onClick={() => void handleSave()}>
              <Icon name="save" />
              {isSaving ? "Saving..." : "Save"}
            </button>
          </div>
        </div>
      )}

      <ToastStack className={`settings-toast-stack ${isDirty ? "is-above-unsaved" : ""}`}>
        {notices.map((item) => (
          <Toast key={item.id} item={item} placement="stack" onDismiss={() => setNotices((current) => current.filter((noticeItem) => noticeItem.id !== item.id))} />
        ))}
      </ToastStack>

      {developerWarning && (
        <ConfirmModal
          title="Open developer settings?"
          confirmLabel="I understand"
          confirmIcon="check"
          onCancel={() => setDeveloperWarning(false)}
          onConfirm={() => {
            developerAccepted.current = true;
            setDeveloperWarning(false);
            navigateToAnchor("development");
          }}
          message={<p>These settings are intended for developers. Only change them if you know what you are doing, or someone helping with a problem asked you to.</p>}
        />
      )}
      {cleanupConfirmation && (
        <ConfirmModal
          title="Clean Roblox data now?"
          confirmLabel={busyAction === "privacy-cleanup" ? "Cleaning..." : "Clean now"}
          confirmIcon="delete"
          destructive
          busy={busyAction === "privacy-cleanup"}
          onCancel={() => setCleanupConfirmation(false)}
          onConfirm={() => void handleCleanPrivacyNow()}
          message={<p>This permanently deletes {config.privacyCleanFullProfile
            ? "Roblox's LocalStorage, logs, downloads and client settings"
            : config.privacyCleanLocalStorage
              ? "Roblox's LocalStorage, including its cookies"
              : "Roblox's saved cookie file"} on this PC. Accounts saved in RM are not affected.</p>}
        />
      )}
      {releaseSingletonConfirmation && (
        <ConfirmModal
          title="Force-close Roblox and reset the singleton?"
          confirmLabel={busyAction === "singleton-release" ? "Stopping Roblox..." : "Force-close and reset"}
          confirmIcon="delete"
          destructive
          busy={busyAction === "singleton-release"}
          onCancel={() => setReleaseSingletonConfirmation(false)}
          onConfirm={() => void handleReleaseRobloxSingleton()}
          message={
            <p>
              This will force-close every Roblox player process, including active game sessions and tray clients, and cancel RM's automatic relaunches. RM will then hold the singleton if multi-instance is on, or release it if not. It cannot close a mutex held by another application.
            </p>
          }
        />
      )}
      {pendingLogLevel && (
        <ConfirmModal
          title="Change log level?"
          confirmLabel="Proceed"
          confirmIcon="check"
          onCancel={() => setPendingLogLevel(null)}
          onConfirm={() => {
            updateDraft({ logLevel: pendingLogLevel });
            setPendingLogLevel(null);
            notify("info", "Save to apply the new log level. RM will restart.");
          }}
          message={
            <>
              <p>
                Switch log level from {config.logLevel} to {pendingLogLevel}?
              </p>
              <p>
                Lower log levels show less detail, while higher levels can create more log noise.
              </p>
              <strong>
                {import.meta.env.DEV
                  ? "Debug is recommended for development builds."
                  : "Info is recommended for release builds."}
              </strong>
              <p>The app will restart once you save the setting.</p>
            </>
          }
        />
      )}

    </>
  );
}
