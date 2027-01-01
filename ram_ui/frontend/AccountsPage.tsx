import { tagWash } from "./components/TagSigns";
import { ConnectionResult } from "./components/ConnectionResult";
import { maxSearchTerms, parseSearchTerms, searchEach } from "./lib/connectionSearch";
import { Collapse } from "./components/Collapse";
import { CopyButton, FieldSaveState, RefreshIcon } from "./components/Feedback";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "./components/Icon";
import { openAccountGuide } from "./lib/ipc";
import { AddAccountDialog } from "./components/AddAccountDialog";
import { TagManagerDialog } from "./components/TagManagerDialog";
import { GroupEditorDialog, type GroupEditorState } from "./components/GroupEditorDialog";
import { StoreRecoveryDialog } from "./components/StoreRecoveryDialog";
import { AccountGroupSection } from "./components/AccountGroupSection";
import { PresenceAvatar, StatusMark } from "./components/AccountAvatar";
import { parseCookies, type AccountSelectionEvent, type BulkImportResult, type DropIndicator, type DropPosition, type AccountGroupData } from "./lib/accountList";
import { launchStarted, plural } from "./lib/plural";
import { recentGames, type RecentGame } from "./lib/recentGames";
import { rowTabStop } from "./lib/rowFocus";
import { hexToRgb, rgbToHex } from "./lib/color";
import { LoadingSkeleton } from "./components/LoadingSkeleton";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type Dispatch,
  type MouseEvent,
  type SetStateAction,
} from "react";
import {
  confirmAccountAddition,
  browseRobloxDirectory,
  cancelAccountAddition,
  type AccountAddition,
  operationError,
  getSessionHistory,
  listLaunchPresets,
  type LaunchPresetSummary,
  resetAccountStore,
  getStoreStatus,
  launchAccount as launchAccountIpc,
  launchAccounts,
  removeAccount,
  runConnectionAction,
  saveLaunchPreset,
  searchConnectionUsers,
  toggleAccountPin,
  setAccountDisabled,
  setPrimaryAccount,
  openAccountUrl,
  updateAccountGroup,
  reorderAccounts,
  updatePlayerPath,
  createDeviceStore,
  addAccount,
  addAccountAnyway,
  browseAsAccount,
  copyAccountCookie,
  signOutAccountSessions,
  openAccountHome,
  loginAndAddAccount,
  listAccounts,
  listAccountGroupColors,
  listAccountGroups,
  reorderAccountGroups,
  refreshAccountPresence,
  revalidateAccounts,
  createAccountGroup,
  deleteAccountGroup,
  updateAccountGroupMeta,
  unlockDevice,
  unlockPassword,
  updateAccountAlias,
  type AccountSummary,
  type UserSearchResult,
  type StoreStatus,
} from "./lib/ipc";
import { ConfirmModal } from "./components/ConfirmModal";
import { ActionMenu, ContextMenu, type MenuEntry } from "./components/ActionMenu";
import { IdentityAction } from "./components/IdentityAction";
import { AccountExportDialog } from "./components/AccountExportDialog";
import { AccountPicker } from "./components/AccountPicker";
import { accountActionTargets, blockedReason, describeSkipped, splitByLaunchability } from "./lib/accountSelection";
import { useSelectAllShortcut } from "./hooks/useSelectAllShortcut";
import { isTextSelectionTarget } from "./lib/selectAllShortcut";
import { PromptModal } from "./components/PromptModal";
import { RobloxSettings } from "./components/RobloxSettings";
import { TimedNotice } from "./components/TimedNotice";
import { TagPicker } from "./components/TagPicker";
import { AccountInventoryPreview } from "./components/AccountInventoryPreview";
import { AccountSections, AccountSection } from "./components/AccountSections";
import { PageActions, ToolbarGroup } from "./components/Toolbar";
import { commonTags, matchesTags } from "./lib/accountTags";
import { groupAccounts, sortAccounts, type SortMode } from "./lib/accountOrder";
import { publishAccountSort } from "./hooks/useAccountList";
import { listAccountTags, saveAccountTag, deleteAccountTag, assignAccountTags, type AccountTag, type TagSnapshot } from "./lib/ipc";
import {
  addNotice, Toast,
  ToastStack,
  type ToastDuration,
  type ToastItem,
  type ToastKind,
} from "./components/Toast";

const launchDataExamples = ["linkCode=CODE", "accessCode=CODE", "userId=123456789"];

function hasDataArgument(data: string, key: string) {
  return new URLSearchParams(data.trim().replace(/^[?&]+/, "")).has(key);
}

const sortModes: { value: SortMode; label: string; icon: string }[] = [
  { value: "custom", label: "Custom", icon: "grip" },
  { value: "username", label: "Username", icon: "accounts" },
  { value: "status", label: "Status", icon: "eye" },
  { value: "accountAge", label: "Account age", icon: "layers" },
  { value: "lastActivity", label: "Last used", icon: "history" },
];

type AccountNotice = {
  id: number;
  message: string;
};

type GroupContextMenu = {
  name: string;
  x: number;
  y: number;
};

function formatActivity(value: string | null) {
  if (!value) return "Never";
  const date = new Date(value);
  return Number.isNaN(date.valueOf()) ? value : date.toLocaleString();
}

function noticeKind(message: string): ToastKind {
  if (/could not|couldn['’]t|failed|error|stopped|unable|not be/i.test(message)) {
    return "error";
  }
  if (/enter |not ready|cannot|can['’]t|warning|expired|restricted/i.test(message)) {
    return "warning";
  }
  if (
    /saved|added|requested|refreshed|completed|opened|exported|closed|copied|removed|deleted|created|accepted/i.test(
      message,
    )
  ) {
    return "success";
  }
  return "info";
}

export function AccountsPage({
  selectedIds,
  setSelectedIds,
  prefilledPlaceId,
  onJoinUser,
  onOpenInventories,
  inventoriesAvailable,
}: {
  selectedIds: Set<number>;
  setSelectedIds: Dispatch<SetStateAction<Set<number>>>;
  prefilledPlaceId?: number;
  onOpenInventories: () => void;
  inventoriesAvailable: boolean;
  onJoinUser: (targetUserId: number, accountIds: number[]) => void;
}) {
  const [showRecovery, setShowRecovery] = useState(false);
  const [recoveryConfirmation, setRecoveryConfirmation] = useState("");
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [draggingAccountId, setDraggingAccountId] = useState<number | null>(
    null,
  );
  const [draggingGroupName, setDraggingGroupName] = useState<string | null>(
    null,
  );
  const [dropIndicator, setDropIndicator] = useState<DropIndicator | null>(
    null,
  );
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [search, setSearch] = useState("");
  const [tags, setTags] = useState<AccountTag[]>([]);
  const [tagFilter, setTagFilter] = useState<string[]>([]);
  const [matchAllTags, setMatchAllTags] = useState(false);
  const [tagManagerOpen, setTagManagerOpen] = useState(false);
  const [tagBusy, setTagBusy] = useState(false);
  const [tagError, setTagError] = useState<string | null>(null);
  const tagPending = useRef(false);

  async function changeTags(action: () => Promise<TagSnapshot>): Promise<boolean> {
    if (tagPending.current) return false;
    tagPending.current = true;
    setTagBusy(true);
    setTagError(null);
    try {
      const snapshot = await action();
      setTags(snapshot.tags);
      setTagFilter(current => current.filter(id => snapshot.tags.some(tag => tag.id === id)));
      setAccounts(current => current.map(account => {
        const assignment = snapshot.assignments.find(item => item.userId === account.userId);
        return assignment ? { ...account, tagIds: assignment.tagIds } : account;
      }));
      return true;
    } catch (reason) {
      const message = typeof reason === "string" ? reason : "Tags could not be saved. Retry; your previous tags were kept.";
      setTagError(message);
      setNotice(message, "error", "standard", "Tag update failed");
      return false;
    } finally { tagPending.current = false; setTagBusy(false); }
  }
  const [sortMode, setSortMode] = useState<SortMode>("custom");
  const [descending, setDescending] = useState(false);
  useEffect(() => publishAccountSort({ mode: sortMode, descending }), [sortMode, descending]);
  const sortLabel = sortModes.find((mode) => mode.value === sortMode)?.label ?? "Custom";
  const [focusedRowId, setFocusedRowId] = useState<number | null>(null);
  const [unlockError, setUnlockError] = useState<string | null>(null);
  const [recoveryHelpOpen, setRecoveryHelpOpen] = useState(false);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [placeId, setPlaceId] = useState("");
  const [placeIdRequested, setPlaceIdRequested] = useState(false);
  const placeIdInput = useRef<HTMLInputElement>(null);
  const [gamesOpen, setGamesOpen] = useState(false);
  const [gameChoices, setGameChoices] = useState<{ recent: RecentGame[]; presets: LaunchPresetSummary[]; failed: boolean } | null>(null);
  const [launchOptionsOpen, setLaunchOptionsOpen] = useState(false);
  useEffect(() => { if (prefilledPlaceId) { setPlaceId(String(prefilledPlaceId)); setPlaceIdRequested(false); } }, [prefilledPlaceId]);
  const [jobId, setJobId] = useState("");
  const [launchData, setLaunchData] = useState("");
  const [privateServerInput, setPrivateServerInput] = useState("");
  function appendDataExample(argument: string) {
    const key = argument.split("=", 1)[0];
    setLaunchData((current) => {
      if (hasDataArgument(current, key)) return current;
      const data = current.trim();
      if (!data) return `?${argument}`;
      return `${data}${/[?&]$/.test(data) ? "" : "&"}${argument}`;
    });
  }
  const [connectionQuery, setConnectionQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notices, setNotices] = useState<ToastItem[]>([]);
  const [accountNotices, setAccountNotices] = useState<AccountNotice[]>([]);
  const nextNoticeId = useRef(0);
  const [reloadKey, setReloadKey] = useState(0);
  const [storeStatus, setStoreStatus] = useState<StoreStatus | null>(null);
  const [password, setPassword] = useState("");
  const [alias, setAlias] = useState("");
  const [mutationLoading, setMutationLoading] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const [openingHome, setOpeningHome] = useState(false);
  const homeLaunchPending = useRef(false);
  const [copyingLoginCookie, setCopyingLoginCookie] = useState(false);
  const copyLoginCookiePending = useRef(false);
  const connectionRequestPending = useRef(false);
  const [browserLoginLoading, setBrowserLoginLoading] = useState(false);
  const [browserLoginOverlayVisible, setBrowserLoginOverlayVisible] =
    useState(false);
  const browserLoginOverlayTimer = useRef<number | null>(null);
  const [showAddForm, setShowAddForm] = useState(false);
  const [addFormClosing, setAddFormClosing] = useState(false);
  const addFormCloseTimer = useRef<number | null>(null);
  const [cookie, setCookie] = useState("");
  const [bulkCookieInput, setBulkCookieInput] = useState("");
  const [bulkFileName, setBulkFileName] = useState("");
  const [bulkProgress, setBulkProgress] = useState<[number, number] | null>(
    null,
  );
  const [bulkResults, setBulkResults] = useState<BulkImportResult[]>([]);
  const [forceAddUsername, setForceAddUsername] = useState("");
  const [addError, setAddError] = useState<string | null>(null);
  const [isConnectionSearchLoading, setIsConnectionSearchLoading] = useState(false);
  const [connectionResults, setConnectionResults] = useState<
    UserSearchResult[]
  >([]);
  const [connectionMisses, setConnectionMisses] = useState("");
  const connectionSearch = useRef(0);
  const [showAccountMenu, setShowAccountMenu] = useState(false);
  const accountDetailsRef = useRef<HTMLElement>(null);
  const [presenceLoading, setPresenceLoading] = useState(false);
  const [isRevalidating, setIsRevalidating] = useState(false);
  const [groupColors, setGroupColors] = useState<
    Record<string, [number, number, number]>
  >({});
  const [groupOrder, setGroupOrder] = useState<string[]>([]);
  const [playerPath, setPlayerPath] = useState("");
  const [isBrowsingPlayerPath, setIsBrowsingPlayerPath] = useState(false);
  const browsingPlayerPathRef = useRef(false);
  const playerPathAccountRef = useRef<number | null>(null);
  const [savingField, setSavingField] = useState<"alias" | "playerPath" | null>(null);
  const savingFieldRef = useRef(false);
  const [savedField, setSavedField] = useState<"alias" | "playerPath" | null>(null);
  const [pinningIds, setPinningIds] = useState<Set<number>>(new Set());
  const closeGroupMenu = useCallback(() => setGroupContextMenu(null), []);
  const [accountContextMenu, setAccountContextMenu] = useState<{ userId: number; x: number; y: number } | null>(null);
  const closeAccountMenu = useCallback(() => setAccountContextMenu(null), []);
  const [groupContextMenu, setGroupContextMenu] =
    useState<GroupContextMenu | null>(null);
  const [groupPickerOpen, setGroupPickerOpen] = useState(false);
  const [groupEditor, setGroupEditor] = useState<GroupEditorState | null>(null);
  const [groupDeleteConfirmation, setGroupDeleteConfirmation] = useState<
    string | null
  >(null);
  const [additionConfirmation, setAdditionConfirmation] = useState<AccountAddition | null>(null);
  const additionResolver = useRef<((confirmed: boolean) => void) | null>(null);
  const pendingAdditionId = useRef<string | null>(null);

  useEffect(() => () => {
    additionResolver.current?.(false);
    if (pendingAdditionId.current) void cancelAccountAddition(pendingAdditionId.current).catch(() => {});
  }, []);

  async function finishAddition(outcome: AccountAddition): Promise<AccountSummary | null> {
    if (!outcome.confirmationId) return outcome.account;
    pendingAdditionId.current = outcome.confirmationId;
    setAdditionConfirmation(outcome);
    const confirmed = await new Promise<boolean>((resolve) => { additionResolver.current = resolve; });
    additionResolver.current = null;
    pendingAdditionId.current = null;
    setAdditionConfirmation(null);
    if (!confirmed) {
      await cancelAccountAddition(outcome.confirmationId);
      return null;
    }
    return confirmAccountAddition(outcome.confirmationId);
  }

  function notifyAccountAddition(account: AccountSummary, message = "Account added. Refresh it before launching if its login hasn’t been checked.") {
    if (accounts.some((existing) => existing.userId === account.userId)) {
      setNotice("Login updated. Your account settings were kept.", "warning", "standard", "Account updated");
    } else {
      setNotice(message);
    }
  }

  function upsertAccount(account: AccountSummary) {
    setAccounts((current) => current.some((existing) => existing.userId === account.userId)
      ? current.map((existing) => existing.userId === account.userId ? account : existing)
      : [...current, account]);
  }


  const [removeAccountConfirmation, setRemoveAccountConfirmation] = useState(false);
  const [removeSelectionConfirmation, setRemoveSelectionConfirmation] = useState(false);
  const [showSelectionMenu, setShowSelectionMenu] = useState(false);
  const [bulkBusy, setBulkBusy] = useState(false);
  const [roleUpdating, setRoleUpdating] = useState<"primary" | "disabled" | null>(null);
  const roleUpdatingRef = useRef(false);
  const [signOutConfirmation, setSignOutConfirmation] = useState<{ userId: number; label: string; everywhere: boolean } | null>(null);
  const [signingOut, setSigningOut] = useState(false);
  const signingOutRef = useRef(false);
  const [sortConfirmation, setSortConfirmation] = useState<SortMode | null>(null);
  const [promptRequest, setPromptRequest] = useState<{
    title: string;
    value?: string;
  } | null>(null);
  const promptResolverRef = useRef<((value: string | null) => void) | null>(null);

  function setNotice(
    message: string | null,
    kind?: ToastKind,
    duration: ToastDuration = "standard",
    title?: string,
  ) {
    if (message === null) {
      setNotices([]);
      return;
    }
    const id = nextNoticeId.current;
    nextNoticeId.current += 1;
    const resolvedKind = kind ?? noticeKind(message);
    setNotices((current) => addNotice(current, { id, title, message, kind: resolvedKind, duration }));
  }

  function setAccountNotice(message: string) {
    const id = nextNoticeId.current;
    nextNoticeId.current += 1;
    setAccountNotices((current) => [...current, { id, message }]);
  }

  function dismissNotice(id: number) {
    setNotices((current) => current.filter((notice) => notice.id !== id));
  }

  function dismissAccountNotice(id: number) {
    setAccountNotices((current) =>
      current.filter((notice) => notice.id !== id),
    );
  }

  function openAddForm() {
    if (addFormCloseTimer.current !== null) {
      window.clearTimeout(addFormCloseTimer.current);
      addFormCloseTimer.current = null;
    }
    setAddFormClosing(false);
    setShowAddForm(true);
  }

  function closeAddForm() {
    if (!showAddForm || addFormClosing) return;
    setAddFormClosing(true);
    addFormCloseTimer.current = window.setTimeout(() => {
      setShowAddForm(false);
      setAddFormClosing(false);
      addFormCloseTimer.current = null;
    }, 160);
  }

  useEffect(() => {
    return () => {
      if (addFormCloseTimer.current !== null) {
        window.clearTimeout(addFormCloseTimer.current);
      }
      if (browserLoginOverlayTimer.current !== null) {
        window.clearTimeout(browserLoginOverlayTimer.current);
      }
    };
  }, []);


  useEffect(() => {
    let mounted = true;
    setLoading(true);
    Promise.all([
      getStoreStatus(),
      listAccountGroupColors(),
      listAccountGroups(),
    ])
      .then(async ([status, colors, groupSummaries]) => {
        if (!mounted) return [];
        setGroupColors(colors);
        setGroupOrder(groupSummaries.map((group) => group.name));
        setStoreStatus(status);
        if (!status.unlocked) {
          if (status.needsPassword) throw new Error("password-required");
          if (status.exists) await unlockDevice();
          else await createDeviceStore();
        }
        const [nextAccounts, snapshot] = await Promise.all([listAccounts(), listAccountTags()]);
        if (mounted) setTags(snapshot.tags);
        return nextAccounts;
      })
      .then((nextAccounts) => {
        if (!mounted) return;
        setAccounts(nextAccounts);
        setSelectedId((current) => current ?? nextAccounts.find((account) => account.isPrimary)?.userId ?? nextAccounts[0]?.userId ?? null);
        setError(null);
      })
      .catch((loadError: unknown) => {
        const reason = operationError(loadError, "Accounts could not be loaded. Check that the account store is unlocked.");
        if (mounted) setError(reason === "password-required" ? "This account store needs a password to unlock." : reason);
      })
      .finally(() => {
        if (mounted) setLoading(false);
      });
    return () => {
      mounted = false;
    };
  }, [reloadKey]);

  useEffect(() => {
    let isActive = true;
    let stopListening: (() => void) | undefined;
    void listen<AccountSummary[]>("accounts-updated", (event) => {
      if (isActive) setAccounts(event.payload);
    }).then((stop) => {
      if (isActive) stopListening = stop;
      else stop();
    }).catch(() => setNotice("Live updates failed. Use Refresh."));
    return () => { isActive = false; stopListening?.(); };
  }, []);

  useEffect(() => {
    let active = true;
    let stopListening: (() => void) | undefined;
    void listen<AccountTag[]>("account-tags-updated", event => {
      if (!active) return;
      setTags(event.payload);
      setTagFilter(current => current.filter(id => event.payload.some(tag => tag.id === id)));
    }).then(stop => { if (active) stopListening = stop; else stop(); })
      .catch(() => { if (active) setTagError("Live tags could not be connected. Reopen Accounts to retry."); });
    return () => { active = false; stopListening?.(); };
  }, []);

  const visibleAccounts = useMemo(() => {
    const query = search.trim().toLocaleLowerCase();
    const filtered = accounts.filter((account) => {
      if (!matchesTags(account.tagIds, tagFilter, matchAllTags)) return false;
      if (!query) return true;
      return [account.label, account.username, account.displayName]
        .join(" ")
        .toLocaleLowerCase()
        .includes(query);
    });
    return sortAccounts(filtered, { mode: sortMode, descending });
  }, [accounts, descending, search, sortMode, tagFilter, matchAllTags]);

  useSelectAllShortcut(() => {
    setSelectedIds((current) => new Set([...current, ...visibleAccounts.map((account) => account.userId)]));
  }, { isEnabled: !loading && !mutationLoading });

  const groups = useMemo<AccountGroupData[]>(() => {
    return groupAccounts(visibleAccounts, groupOrder, Object.keys(groupColors))
      .map(([name, groupedAccounts], index) => ({
        name,
        tone: index % 2 === 0 ? "primary" : "secondary",
        accounts: groupedAccounts,
        color: groupColors[name]
          ? `rgb(${groupColors[name][0]}, ${groupColors[name][1]}, ${groupColors[name][2]})`
          : index % 2 === 0
            ? "var(--status-danger)"
            : "var(--status-warning)",
      }));
  }, [groupColors, groupOrder, visibleAccounts]);

  const tabStopId = rowTabStop(groups.flatMap((group) => collapsed[group.name] ? [] : group.accounts.map((account) => account.userId)), focusedRowId, selectedId);
  const hasNamedGroups = groups.some((group) => group.name !== "Ungrouped");
  const accountGroupOptions = groups
    .filter((group) => group.name !== "Ungrouped")
    .map(({ name, color }) => ({ name, color }));

  const selectedAccount =
    accounts.find((account) => account.userId === selectedId) ?? null;
  const selectedAccounts = accounts.filter((account) => selectedIds.has(account.userId));
  const isMultiSelection = selectedAccounts.length > 1;
  const homeAccounts = accountActionTargets(selectedAccount, selectedAccounts);
  // a disabled account's launch controls are shown, but disabled
  const launchDisabled = !isMultiSelection && !!selectedAccount?.isDisabled;
  // an expired or moderated account shows only its profile and notice
  const restricted = !isMultiSelection && !!selectedAccount && (selectedAccount.moderationActive || selectedAccount.cookieExpired);
  // a batch acts on the accounts that can, and says which it left out
  const { ready: readySelection, skipped: skippedSelection } = splitByLaunchability(selectedAccounts);
  const browserSelection = selectedAccounts.filter((account) => !account.isDisabled);
  const canOpenHome = isMultiSelection ? readySelection.length > 0 : homeAccounts.length > 0 && homeAccounts.every((account) => account.canLaunch);
  const tagAccounts = isMultiSelection ? selectedAccounts : selectedAccount ? [selectedAccount] : [];
  const selectedTagIds = commonTags(tagAccounts);
  const mixedTagIds = [...new Set(tagAccounts.flatMap(account => account.tagIds))].filter(id => !selectedTagIds.includes(id));
  function changeRowTags(account: AccountSummary, next: string[]) {
    const added = next.filter(id => !account.tagIds.includes(id));
    const removed = account.tagIds.filter(id => !next.includes(id));
    if (added.length || removed.length) void changeTags(() => assignAccountTags([account.userId], added.length ? added : removed, !added.length));
  }

  function changeSelectedTags(next: string[]) {
    const added = next.filter(id => !selectedTagIds.includes(id));
    const removed = selectedTagIds.filter(id => !next.includes(id));
    if (added.length || removed.length) void changeTags(() => assignAccountTags(tagAccounts.map(account => account.userId), added.length ? added : removed, !added.length));
  }
  const selectionKey = selectedAccounts.map((account) => account.userId).sort((a, b) => a - b).join(",");
  const browserBlocked = isMultiSelection ? browserSelection.length === 0 : !!selectedAccount?.isDisabled;

  function clearSelection() {
    setSelectedIds(new Set());
    setSelectedId(null);
  }

  function deselectAccount(userId: number) {
    const remaining = selectedAccounts.filter((account) => account.userId !== userId);
    setSelectedIds(new Set(remaining.map((account) => account.userId)));
    if (selectedId === userId) setSelectedId(remaining[0]?.userId ?? null);
  }

  useLayoutEffect(() => {
    playerPathAccountRef.current = selectedAccount?.userId ?? null;
  }, [selectedAccount?.userId]);

  useLayoutEffect(() => {
    playerPathAccountRef.current = selectedAccount?.userId ?? null;
  }, [selectedAccount?.userId]);

  useLayoutEffect(() => {
    accountDetailsRef.current?.scrollTo({ top: 0, left: 0, behavior: "instant" });
  }, [selectedAccount?.userId, selectedAccount?.cookieExpired, selectedAccount?.moderationActive]);
  const selectedGroupColor =
    groups.find((group) => group.name === selectedAccount?.group)?.color ??
    "var(--text-muted)";
  const placeIdValid = /^\d+$/.test(placeId.trim());
  // a filled option stays in view, because it changes where the launch goes
  const launchOptionsFilled = Boolean(jobId.trim() || launchData.trim() || privateServerInput.trim());
  const launchOptionsShown = launchOptionsOpen || launchOptionsFilled;
  const placeIdError = !placeIdValid && (placeIdRequested || placeId.trim() !== "");

  const aliasChanged = !!selectedAccount && alias.trim() !== selectedAccount.alias;
  const playerPathChanged = !!selectedAccount && (playerPath.trim() || null) !== selectedAccount.playerPath;

  useEffect(() => {
    if (!savedField) return;
    const timer = window.setTimeout(() => setSavedField(null), 2400);
    return () => window.clearTimeout(timer);
  }, [savedField]);

  useEffect(() => setSavedField(null), [selectedAccount?.userId]);

  useEffect(() => {
    setAlias(selectedAccount?.alias ?? "");
  }, [selectedAccount?.userId, selectedAccount?.alias]);

  useEffect(() => {
    setPlayerPath(selectedAccount?.playerPath ?? "");
    setAccountNotices([]);
    setConnectionResults([]);
    setConnectionMisses("");
    // a search still running belongs to the previous account
    connectionSearch.current += 1;
    setIsConnectionSearchLoading(false);
  }, [selectedAccount?.userId]);

  function selectAccount(id: number) {
    setSelectedId(id);
    setSelectedIds((current) => new Set(current).add(id));
    setNotice(null);
  }

  function selectAccountWithModifiers(
    id: number,
    event: AccountSelectionEvent,
  ) {
    if (event.ctrlKey || event.metaKey) {
      const next = new Set(selectedIds);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      setSelectedIds(next);
      setSelectedId(next.has(id) ? id : next.values().next().value ?? null);
      return;
    }
    setSelectedIds(new Set([id]));
    selectAccount(id);
  }

  async function refreshPresence(accountIds?: number[]) {
    const ids =
      accountIds ??
      (selectedIds.size
        ? [...selectedIds]
        : accounts.map((account) => account.userId));
    if (!ids.length) return;
    setPresenceLoading(true);
    try {
      const updates = await refreshAccountPresence(ids);
      setAccounts((current) =>
        current.map((account) => {
          const update = updates.find((item) => item.userId === account.userId);
          return update
            ? {
                ...account,
                presence: update.presence,
                presenceText: update.presenceText,
              }
            : account;
        }),
      );
    } catch (error) {
      setNotice(operationError(error, "Couldn't refresh presence. Check your connection and retry."), "error");
    } finally {
      setPresenceLoading(false);
    }
  }

  async function reorderAccount(
    sourceId: number,
    targetId: number,
    position: DropPosition,
    targetGroup: string,
  ) {
    if (sortMode !== "custom") return;
    const ordered = [...accounts].sort((left, right) => {
      if (left.isPinned !== right.isPinned) return left.isPinned ? -1 : 1;
      return left.sortOrder - right.sortOrder;
    });
    const sourceIndex = ordered.findIndex(
      (account) => account.userId === sourceId,
    );
    if (sourceIndex < 0) return;
    const [source] = ordered.splice(sourceIndex, 1);
    const targetIndex =
      targetId > 0
        ? ordered.findIndex((account) => account.userId === targetId)
        : -1;
    let insertionIndex = targetIndex;
    if (targetIndex < 0) {
      const groupIndexes = ordered.reduce<number[]>(
        (indexes, account, index) => {
          if ((account.group.trim() || "Ungrouped") === targetGroup)
            indexes.push(index);
          return indexes;
        },
        [],
      );
      insertionIndex =
        groupIndexes.length > 0
          ? groupIndexes[groupIndexes.length - 1]
          : ordered.length - 1;
      position = "after";
    } else if (position === "after") {
      insertionIndex += 1;
    }
    ordered.splice(Math.max(0, insertionIndex), 0, source);
    try {
      const currentGroup = source.group.trim() || "Ungrouped";
      const nextGroup = targetGroup.trim() || "Ungrouped";
      if (currentGroup !== nextGroup) {
        await updateAccountGroup(
          sourceId,
          nextGroup === "Ungrouped" ? "" : nextGroup,
        );
      }
      setAccounts(
        await reorderAccounts(ordered.map((account) => account.userId)),
      );
      setNotice("Account order saved.");
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the move. Refresh before retrying."), "error");
    }
  }

  async function reorderGroup(
    sourceName: string,
    targetName: string,
    position: DropPosition,
  ) {
    const nextOrder = [...groupOrder];
    const sourceIndex = nextOrder.indexOf(sourceName);
    if (sourceIndex < 0) return;
    nextOrder.splice(sourceIndex, 1);
    const targetIndex = nextOrder.indexOf(targetName);
    if (targetIndex < 0) return;
    nextOrder.splice(
      position === "after" ? targetIndex + 1 : targetIndex,
      0,
      sourceName,
    );
    try {
      const groups = await reorderAccountGroups(nextOrder);
      setGroupOrder(groups.map((group) => group.name));
      setNotice("Group order saved.");
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the group order. Refresh before retrying."), "error");
    }
  }

  async function revalidate(accountIds: number[]) {
    setMutationLoading(true);
    setIsRevalidating(true);
    try {
      const updated = await revalidateAccounts(accountIds);
      setAccounts((current) =>
        current.map(
          (account) =>
            updated.find((item) => item.userId === account.userId) ?? account,
        ),
      );
      const invalidAccounts = updated.filter((account) => account.cookieExpired);
      if (invalidAccounts.length) {
        setNotice(updated.length === 1 ? `${invalidAccounts[0].label}: log in again to use this account.` : `${plural(updated.length, "account")} checked. ${invalidAccounts.length} ${invalidAccounts.length === 1 ? "needs" : "need"} you to log in again.`, "warning", "standard", "Accounts checked");
      } else {
        setNotice(updated.length === 1 ? `${updated[0].label}: account details updated. You’re logged in.` : `${updated.length} accounts updated. All are logged in.`, "success", "standard", "Accounts refreshed");
      }
    } catch (error) {
      setNotice(operationError(error, "Couldn’t check this account. Try again."), "error", "standard", "Couldn’t check account");
    } finally {
      setMutationLoading(false);
      setIsRevalidating(false);
    }
  }

  function changeGamesOpen(open: boolean) {
    setGamesOpen(open);
    if (!open) return;
    void Promise.allSettled([getSessionHistory(), listLaunchPresets()]).then(([history, presets]) => setGameChoices({
      recent: history.status === "fulfilled" ? recentGames(history.value.events) : [],
      presets: presets.status === "fulfilled" ? presets.value : [],
      failed: history.status === "rejected" || presets.status === "rejected",
    }));
  }

  /** Fills the launch fields. Options left from another game would send the account to the wrong place. */
  function chooseGame(nextPlaceId: number, nextJobId = "", nextData = "") {
    setPlaceId(String(nextPlaceId));
    setPlaceIdRequested(false);
    setJobId(nextJobId);
    setLaunchData(nextData);
    setPrivateServerInput("");
  }

  /** Explains a missing Place ID at its own field, and says whether the action can go ahead. */
  function requirePlaceId() {
    if (placeIdValid) return true;
    setPlaceIdRequested(true);
    placeIdInput.current?.focus();
    return false;
  }

  async function bulkLaunch() {
    if (mutationLoading || !readySelection.length || !requirePlaceId()) return;
    const ids = readySelection.map((account) => account.userId);
    const left = skippedSelection.length ? ` Skipped ${describeSkipped(skippedSelection)}.` : "";
    setMutationLoading(true);
    try {
      await launchAccounts(ids, Number(placeId), jobId, launchData, privateServerInput);
      setNotice(`${launchStarted(ids.length)}${left}`);
    } catch (error) {
      setNotice(operationError(error, "Bulk launch stopped because one account could not launch."));
    } finally {
      setMutationLoading(false);
    }
  }

  function launchAccount() {
    if (!requirePlaceId()) return;
    if (!selectedAccount?.canLaunch) {
      setAccountNotice(selectedAccount?.isDisabled ? "This account is disabled. Enable it to launch." : "This account can't launch right now. Refresh it, check any restrictions, or log in again.");
      return;
    }
    setMutationLoading(true);
    void launchAccountCommand();
  }

  async function launchAccountCommand() {
    if (!selectedAccount) return;
    try {
      await launchAccountIpc(
        selectedAccount.userId,
        Number(placeId),
        jobId,
        launchData,
        privateServerInput,
      );
      setAccountNotice(`Starting Roblox for ${selectedAccount.label}. Check Instances for progress.`);
    } catch (error) {
      setAccountNotice(operationError(error, "Roblox could not be launched for this account."));
    } finally {
      setMutationLoading(false);
    }
  }

  function requestPrompt(title: string, value?: string) {
    return new Promise<string | null>((resolve) => {
      promptResolverRef.current = resolve;
      setPromptRequest({ title, value });
    });
  }

  async function savePreset() {
    if (!requirePlaceId()) return;
    const name = (await requestPrompt("Preset name"))?.trim();
    if (!name) return;
    try {
      await saveLaunchPreset(name, Number(placeId), jobId, launchData);
      setAccountNotice("The launch preset was saved with the current destination and launch options. Open Presets to select accounts and launch it.");
    } catch (error) {
      setAccountNotice(operationError(error, "The launch preset could not be saved. Check the Place ID and preset name, then try saving it again."));
    }
  }

  async function recoverStore() {
    setMutationLoading(true);
    try {
      const status = await resetAccountStore(recoveryConfirmation);
      setStoreStatus(status);
      setShowRecovery(false);
      setRecoveryConfirmation("");
      setReloadKey((current) => current + 1);
      setNotice("New store created. Old files were kept beside it.");
    } catch (error) { setNotice(operationError(error, "Recovery failed. Your old store has been preserved.")); }
    finally { setMutationLoading(false); }
  }

  async function unlockStore() {
    if (!password || mutationLoading) return;
    setMutationLoading(true);
    setUnlockError(null);
    try {
      await unlockPassword(password);
      setPassword("");
      setReloadKey((current) => current + 1);
    } catch (error) {
      setUnlockError(operationError(error, "The password was not accepted or the account store could not be opened."));
    } finally {
      setMutationLoading(false);
    }
  }

  async function saveAlias() {
    if (!selectedAccount || savingFieldRef.current || !aliasChanged) return;
    savingFieldRef.current = true;
    setSavingField("alias");
    setMutationLoading(true);
    try {
      const updated = await updateAccountAlias(selectedAccount.userId, alias);
      setAccounts((current) =>
        // only the alias: this reply can be older than an update that arrived first
        current.map((account) =>
          account.userId === updated.userId ? { ...account, alias: updated.alias } : account,
        ),
      );
      // spacing RM trimmed would otherwise still look unsaved
      if (playerPathAccountRef.current === updated.userId) {
        setAlias(updated.alias);
        setSavedField("alias");
      }
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the alias. Refresh and retry."), "error");
    } finally {
      savingFieldRef.current = false;
      setSavingField(null);
      setMutationLoading(false);
    }
  }

  async function togglePinForAccount(userId: number) {
    // a bulk change sets pins by toggling, so another toggle would undo it
    if (bulkBusy) return;
    setPinningIds((current) => new Set(current).add(userId));
    try {
      const updated = await toggleAccountPin(userId);
      setAccounts((current) =>
        current.map((account) =>
          account.userId === updated.userId ? updated : account,
        ),
      );
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the pin. Refresh before retrying."), "error");
    } finally {
      setPinningIds((current) => {
        const next = new Set(current);
        next.delete(userId);
        return next;
      });
    }
  }

  async function togglePin() {
    if (!selectedAccount) return;
    await togglePinForAccount(selectedAccount.userId);
  }

  async function saveGroup(group: string) {
    if (!selectedAccount) return;
    try {
      const updated = await updateAccountGroup(selectedAccount.userId, group);
      setAccounts((current) =>
        current.map((account) =>
          account.userId === updated.userId ? updated : account,
        ),
      );
      setNotice("Group saved.");
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the group. Refresh before retrying."), "error");
    }
  }

  async function selectGroup(value: string) {
    if (value === "__new__") {
      const name = await requestPrompt("Group name");
      if (!name) return;
      try {
        await createAccountGroup(name);
        await saveGroup(name);
      } catch (error) {
        setNotice(operationError(error, "Couldn't create the group. Use a unique name."), "error");
      }
      return;
    }
    if (value === "__delete__" && selectedAccount?.group) {
      requestGroupDeletion(selectedAccount.group);
      return;
    }
    await saveGroup(value);
  }

  async function createGroup() {
    setGroupEditor({
      originalName: null,
      name: "",
      color: rgbToHex([59, 130, 246]),
    });
  }

  function requestGroupDeletion(name: string) {
    setGroupContextMenu(null);
    setGroupDeleteConfirmation(name);
  }

  function handleGroupContextMenu(
    event: MouseEvent<HTMLButtonElement>,
    name: string,
  ) {
    event.preventDefault();
    if (name === "Ungrouped") return;
    setGroupContextMenu({ name, x: event.clientX, y: event.clientY });
  }

  function openGroupEditor(name: string) {
    const color = groupColors[name] ?? [59, 130, 246];
    setGroupEditor({ originalName: name, name, color: rgbToHex(color) });
    setGroupContextMenu(null);
  }

  async function saveGroupEditor() {
    if (!groupEditor) return;
    const name = groupEditor.name.trim();
    const color = hexToRgb(groupEditor.color);
    if (!name || !color) {
      setNotice("Enter a group name and a valid colour.");
      return;
    }
    setMutationLoading(true);
    try {
      if (groupEditor.originalName === null) {
        await createAccountGroup(name);
      }
      const groups = await updateAccountGroupMeta(
        groupEditor.originalName ?? name,
        name,
        color,
      );
      const nextColors: Record<string, [number, number, number]> = {};
      for (const group of groups) nextColors[group.name] = group.color;
      setGroupColors(nextColors);
      setGroupOrder(groups.map((group) => group.name));
      if (groupEditor.originalName && name !== groupEditor.originalName) {
        setAccounts((current) =>
          current.map((account) =>
            account.group === groupEditor.originalName
              ? { ...account, group: name }
              : account,
          ),
        );
      }
      setGroupEditor(null);
      setNotice(
        groupEditor.originalName === null ? "Group created." : "Group saved.",
      );
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the group. Refresh before retrying."), "error");
    } finally {
      setMutationLoading(false);
    }
  }

  async function deleteGroupFromMenu(name: string) {
    requestGroupDeletion(name);
  }

  async function confirmGroupDeletion() {
    if (!groupDeleteConfirmation) return;
    const name = groupDeleteConfirmation;
    setGroupDeleteConfirmation(null);
    setMutationLoading(true);
    try {
      await deleteAccountGroup(name);
      setAccounts((current) =>
        current.map((account) =>
          account.group === name ? { ...account, group: "" } : account,
        ),
      );
      setGroupColors((current) => {
        const next = { ...current };
        delete next[name];
        return next;
      });
      setGroupOrder((current) => current.filter((group) => group !== name));
      setNotice("Group deleted. Its accounts moved to Ungrouped.");
    } catch (error) {
      setNotice(operationError(error, "Couldn't delete the group. Refresh before retrying."), "error");
    } finally {
      setMutationLoading(false);
    }
  }

  async function savePlayerPath() {
    if (!selectedAccount || browsingPlayerPathRef.current || savingFieldRef.current || !playerPathChanged) return;
    savingFieldRef.current = true;
    setSavingField("playerPath");
    try {
      const updated = await updatePlayerPath(selectedAccount.userId, playerPath.trim() || null);
      setAccounts((current) => current.map((account) => account.userId === updated.userId ? updated : account));
      if (playerPathAccountRef.current === updated.userId) {
        setPlayerPath(updated.playerPath ?? "");
        setSavedField("playerPath");
      }
    } catch (error) {
      setNotice(operationError(error, "Couldn't save the player path. Check it and retry."), "error");
    } finally {
      savingFieldRef.current = false;
      setSavingField(null);
    }
  }

  async function browsePlayerPath() {
    if (!selectedAccount || mutationLoading || browsingPlayerPathRef.current) return;
    const { userId, label } = selectedAccount;
    browsingPlayerPathRef.current = true;
    setIsBrowsingPlayerPath(true);
    try {
      const path = await browseRobloxDirectory();
      if (path === null) return;
      const updated = await updatePlayerPath(userId, path);
      setAccounts((current) => current.map((account) => account.userId === userId ? updated : account));
      if (playerPathAccountRef.current === userId) setPlayerPath(path);
      setNotice(`Player path saved for ${label}.`);
    } catch (error) {
      setNotice(`Couldn’t save the player path for ${label}. ${operationError(error, "Choose the folder containing RobloxPlayerBeta.exe and try again.")}`, "error");
    } finally {
      browsingPlayerPathRef.current = false;
      setIsBrowsingPlayerPath(false);
    }
  }

  async function openAccountPage(inventory: boolean) {
    if (!selectedAccount) return;
    try {
      await openAccountUrl(selectedAccount.userId, inventory);
    } catch (error) {
      setNotice(operationError(error, "Couldn't open this Roblox page. Check the selected account and try again."), "error");
    }
  }

  async function copyUsername(): Promise<boolean> {
    if (!selectedAccount) return false;
    try {
      await navigator.clipboard.writeText(selectedAccount.username);
      return true;
    } catch {
      setNotice("Couldn’t copy the username. Check clipboard access.");
      return false;
    }
  }

  async function copyUserId(): Promise<boolean> {
    if (!selectedAccount) return false;
    try {
      await navigator.clipboard.writeText(String(selectedAccount.userId));
      return true;
    } catch {
      setNotice("Couldn’t copy the user ID. Check clipboard access.");
      return false;
    }
  }

  // runs one change per selected account, so a failure part-way leaves a clear count
  async function eachSelected(verb: string, change: (account: AccountSummary) => Promise<unknown>) {
    if (bulkBusy || mutationLoading) return;
    const targets = [...selectedAccounts];
    setBulkBusy(true);
    let done = 0;
    try {
      for (const account of targets) {
        await change(account);
        done += 1;
      }
      setNotice(`${verb} ${plural(done, "account")}.`, "success");
    } catch (error) {
      setNotice(`${done ? `${verb} ${done} of ${targets.length} accounts before stopping. ` : ""}${operationError(error, `Couldn't ${verb.toLowerCase()} every account. Refresh before retrying.`)}`, "error");
    } finally {
      setBulkBusy(false);
    }
    return done;
  }

  async function bulkPin(pinned: boolean) {
    await eachSelected(pinned ? "Pinned" : "Unpinned", async (account) => {
      if (account.isPinned === pinned) return;
      const updated = await toggleAccountPin(account.userId);
      setAccounts((current) => current.map((existing) => (existing.userId === updated.userId ? updated : existing)));
    });
  }

  async function bulkSetDisabled(disabled: boolean) {
    await eachSelected(disabled ? "Disabled" : "Enabled", async (account) => {
      if (account.isDisabled !== disabled) await setAccountDisabled(account.userId, disabled);
    });
  }

  async function removeSelection() {
    const targets = [...selectedAccounts];
    const removed = new Set<number>();
    await eachSelected("Removed", async (account) => {
      await removeAccount(account.userId);
      removed.add(account.userId);
    });
    if (!removed.size) return;
    // accounts can be added or updated while the removals run
    setAccounts((current) => current.filter((account) => !removed.has(account.userId)));
    const survivors = targets.filter((account) => !removed.has(account.userId)).map((account) => account.userId);
    setSelectedIds(new Set(survivors));
    setSelectedId(survivors[0] ?? accounts.find((account) => !removed.has(account.userId))?.userId ?? null);
  }

  async function removeSelectedAccount() {
    if (!selectedAccount) return;
    setMutationLoading(true);
    try {
      await removeAccount(selectedAccount.userId);
      const remaining = accounts.filter(
        (account) => account.userId !== selectedAccount.userId,
      );
      setAccounts(remaining);
      setSelectedId(remaining[0]?.userId ?? null);
      setNotice("Account removed from RM.");
    } catch (error) {
      setNotice(operationError(error, "Couldn't remove the account. Refresh before retrying."), "error");
    } finally {
      setMutationLoading(false);
    }
  }

  async function searchConnections() {
    const terms = parseSearchTerms(connectionQuery);
    if (!terms.length) {
      setNotice("Enter a username or user ID to search.");
      return;
    }
    if (terms.length > maxSearchTerms) {
      setNotice(`Search up to ${maxSearchTerms} users at a time.`);
      return;
    }
    const request = ++connectionSearch.current;
    const isCurrent = () => connectionSearch.current === request;
    setIsConnectionSearchLoading(true);
    setConnectionMisses("");
    const { users, missing, failed } = await searchEach(terms, searchConnectionUsers, isCurrent);
    if (!isCurrent()) return;
    setConnectionResults(users);
    setConnectionMisses([missing.length && `No match for ${missing.join(", ")}.`, failed.length && `Couldn’t search ${failed.join(", ")}.`].filter(Boolean).join(" "));
    if (failed.length === terms.length) setNotice("Couldn’t search Roblox. Check your connection and the usernames or user IDs, then try again.");
    setIsConnectionSearchLoading(false);
  }

  async function openConnectionProfile(targetUserId: number) {
    if (!selectedAccount) return;
    try {
      await browseAsAccount(selectedAccount.userId, false, targetUserId);
    } catch (error) {
      setNotice(operationError(error, "Couldn't open that Roblox profile. Refresh the account and try again."), "error");
    }
  }

  async function copyConnectionValue(value: string, label: string) {
    try {
      await navigator.clipboard.writeText(value);
      return true;
    } catch {
      setNotice(`Couldn’t copy the ${label}. Check clipboard access and try again.`);
      return false;
    }
  }

  async function applyConnectionAction(targetUserId: number, action: string) {
    if (!selectedAccount || mutationLoading || connectionRequestPending.current) return;
    connectionRequestPending.current = true;
    setMutationLoading(true);
    try {
      await runConnectionAction(selectedAccount.userId, targetUserId, action);
      setNotice(`Roblox accepted the ${action} request from ${selectedAccount.label}.`);
    } catch (error) {
      setNotice(operationError(error, `Couldn't ${action} user ${targetUserId} as ${selectedAccount.label}.`), "error");
    } finally {
      connectionRequestPending.current = false;
      setMutationLoading(false);
    }
  }

  async function applyBulkConnectionAction(
    targetUserId: number,
    action: string,
  ) {
    const ids = [...selectedIds];
    if (!ids.length || mutationLoading || connectionRequestPending.current) return;
    connectionRequestPending.current = true;
    setMutationLoading(true);
    try {
      for (const userId of ids) {
        await runConnectionAction(userId, targetUserId, action);
      }
      setNotice(`Roblox accepted ${action} requests from ${plural(ids.length, "account")}.`);
    } catch (error) {
      setNotice(`The ${action} batch stopped early. Some requests may have succeeded. ${operationError(error, "")}`.trim(), "error");
    } finally {
      connectionRequestPending.current = false;
      setMutationLoading(false);
    }
  }

  async function joinTargetGame(targetUserId: number) {
    if (!selectedAccount || mutationLoading || connectionRequestPending.current) return;
    onJoinUser(targetUserId, [selectedAccount.userId]);
  }

  async function joinSelectedTargetGame(targetUserId: number) {
    if (!selectedIds.size || mutationLoading || connectionRequestPending.current) return;
    onJoinUser(targetUserId, [...selectedIds]);
  }

  async function openSelectedBrowsers(inventory = false) {
    const ids = browserSelection.map((account) => account.userId);
    if (!ids.length) return;
    const left = selectedAccounts.length - ids.length;
    setMutationLoading(true);
    let opened = 0;
    try {
      for (const userId of ids) {
        await browseAsAccount(userId, inventory);
        opened += 1;
      }
      setNotice(`Opening ${inventory ? "inventories" : "Roblox browsers"} for ${plural(ids.length, "account")}.${left ? ` Skipped ${left} disabled.` : ""}`, "success");
    } catch {
      setNotice(`${opened ? `Opened ${opened} of ${ids.length} browsers before stopping. ` : ""}Some browsers couldn't open. Check which windows are already open before trying again.`);
    } finally {
      setMutationLoading(false);
    }
  }

  async function copySelectedIds(): Promise<boolean> {
    try {
      await navigator.clipboard.writeText([...selectedIds].join("\n"));
      return true;
    } catch {
      setNotice("Couldn’t copy the account IDs. Check clipboard access and try again.");
      return false;
    }
  }

  async function changeSelectedPath() {
    const path = await requestPrompt("Roblox player path", playerPath);
    if (path === null) return;
    setMutationLoading(true);
    try {
      const updates = await Promise.all(
        [...selectedIds].map((userId) =>
          updatePlayerPath(userId, path.trim() || null),
        ),
      );
      setAccounts((current) =>
        current.map(
          (account) =>
            updates.find((item) => item.userId === account.userId) ?? account,
        ),
      );
      setNotice("Player paths saved for future launches.");
    } catch (error) {
      setNotice(`Couldn't save every player path. Check each account. ${operationError(error, "")}`.trim(), "error");
    } finally {
      setMutationLoading(false);
    }
  }

  async function addManagedAccount() {
    setMutationLoading(true);
    setAddError(null);
    try {
      const account = await finishAddition(await addAccount(cookie));
      if (!account) return;
      upsertAccount(account);
      setSelectedId(account.userId);
      setCookie("");
      closeAddForm();
      notifyAccountAddition(account);
    } catch (addError) {
      const reason = operationError(addError, "The account could not be added.");
      setAddError(reason);
      setNotice(reason, "error");
    } finally {
      setMutationLoading(false);
    }
  }

  async function addManagedAccountAnyway() {
    setMutationLoading(true);
    try {
      const account = await finishAddition(await addAccountAnyway(cookie, forceAddUsername));
      if (!account) return;
      upsertAccount(account);
      setSelectedId(account.userId);
      setCookie("");
      setForceAddUsername("");
      setAddError(null);
      closeAddForm();
      notifyAccountAddition(account, "The account was added without Roblox validation. Refresh it before launching to check the saved session and any account restrictions.");
    } catch (error) {
      const reason = operationError(error, "The account could not be added.");
      setAddError(reason);
      setNotice(reason, "error");
    } finally {
      setMutationLoading(false);
    }
  }

  async function importAccounts() {
    const cookies = parseCookies(bulkCookieInput);
    if (!cookies.length) {
      setNotice("Enter at least one valid cookie to import.");
      return;
    }
    setMutationLoading(true);
    setBulkProgress([0, cookies.length]);
    setBulkResults([]);
    let added = 0;
    const results: BulkImportResult[] = [];
    for (const [index, value] of cookies.entries()) {
      try {
        const account = await finishAddition(await addAccount(value));
        if (account) {
          upsertAccount(account);
          setSelectedId(account.userId);
          added += 1;
          if (accounts.some((existing) => existing.userId === account.userId)) notifyAccountAddition(account);
          results.push({ index: index + 1, status: "added" });
        } else {
          results.push({ index: index + 1, status: "failed", message: "Addition cancelled" });
        }
      } catch (error) {
        results.push({
          index: index + 1,
          status: "failed",
          message: typeof error === "string" ? error : error instanceof Error ? error.message : "Validation failed",
        });
      }
      setBulkResults([...results]);
      setBulkProgress([index + 1, cookies.length]);
    }
    setMutationLoading(false);
    setBulkCookieInput("");
    setBulkFileName("");
    setNotice(`Import completed: ${added} of ${cookies.length} added. Check the results list.`, added === cookies.length ? "success" : added > 0 ? "warning" : "error");
    setBulkProgress(null);
  }

  function changeSortMode(nextMode: SortMode) {
    if (sortMode === "custom" && nextMode !== "custom") {
      setSortConfirmation(nextMode);
      return;
    }
    setSortMode(nextMode);
  }

  async function addAccountFromBrowser() {
    setBrowserLoginOverlayVisible(true);
    setBrowserLoginLoading(true);
    setMutationLoading(true);
    try {
      const outcome = await loginAndAddAccount();
      setBrowserLoginLoading(false);
      setBrowserLoginOverlayVisible(false);
      const account = outcome ? await finishAddition(outcome) : null;
      if (!account) {
        setNotice("Browser login cancelled. No account was added.");
        return;
      }
      upsertAccount(account);
      setSelectedId(account.userId);
      closeAddForm();
      notifyAccountAddition(account);
    } catch (error) {
      setNotice(operationError(error, "Browser login could not add the account. Close it and retry."), "error", "long", "Browser login needs attention");
    } finally {
      setBrowserLoginLoading(false);
      if (browserLoginOverlayTimer.current !== null) {
        window.clearTimeout(browserLoginOverlayTimer.current);
      }
      browserLoginOverlayTimer.current = window.setTimeout(() => {
        setBrowserLoginOverlayVisible(false);
        browserLoginOverlayTimer.current = null;
      }, 160);
      setMutationLoading(false);
    }
  }

  async function openHomeScreen(userIds?: number[]) {
    const targets =
      userIds === undefined
        ? isMultiSelection ? readySelection : homeAccounts
        : userIds
            .map((userId) => accounts.find((account) => account.userId === userId))
            .filter((account): account is AccountSummary => account !== undefined);
    if (
      mutationLoading ||
      homeLaunchPending.current ||
      targets.length === 0 ||
      (userIds !== undefined && targets.length !== userIds.length) ||
      targets.some((account) => !account.canLaunch)
    ) {
      return;
    }
    homeLaunchPending.current = true;
    setOpeningHome(true);
    setMutationLoading(true);
    const ids = targets.map((account) => account.userId);
    let opened = 0;
    try {
      for (const userId of ids) {
        await openAccountHome(userId);
        opened += 1;
      }
      setNotice(`Opening Roblox home for ${ids.length === 1 ? "the selected account" : `${ids.length} accounts`}. Check Instances while the clients load.`, "success", "standard", "Roblox home launch requested");
    } catch (error) {
      setNotice(`${opened ? `Requested ${opened} of ${ids.length} home launches before stopping. ` : ""}${operationError(error, "Roblox home could not open.")} Check Instances before retrying.`, "error", "long", "Roblox home launch failed");
    } finally {
      homeLaunchPending.current = false;
      setOpeningHome(false);
      setMutationLoading(false);
    }
  }

  async function changeAccountRole(role: "primary" | "disabled", change: () => Promise<void>, done: string) {
    if (roleUpdatingRef.current) return;
    roleUpdatingRef.current = true;
    setRoleUpdating(role);
    try {
      await change();
      setAccountNotice(done);
    } catch (error) {
      // an expired or restricted account blurs its launch card, which would hide this
      setNotice(operationError(error, "The account could not be updated. Try again."), "error");
    } finally {
      roleUpdatingRef.current = false;
      setRoleUpdating(null);
    }
  }

  async function browseAs(inventory = false) {
    if (!selectedAccount) return;
    try {
      await browseAsAccount(selectedAccount.userId, inventory);
      setAccountNotice(`Opening ${inventory ? "the inventory" : "Roblox"} for ${selectedAccount.label}.`);
    } catch (error) {
      setAccountNotice(operationError(error, "Couldn’t open this account’s browser. Refresh the account and try again."));
    }
  }

  async function confirmSignOut() {
    if (!signOutConfirmation || signingOutRef.current) return;
    const { userId, label, everywhere } = signOutConfirmation;
    signingOutRef.current = true;
    setSigningOut(true);
    try {
      const result = await signOutAccountSessions(userId, everywhere);
      if (result === "unverified") setNotice(`Roblox may have signed out sessions of ${label}, but RM could not confirm the result or that its own login still works. Refresh the account to check it before you try again.`, "warning", "long");
      else if (result === "signedOut") setNotice(everywhere ? `${label} is signed out everywhere, including RM. Add the account again to keep using it.` : `Roblox also ended RM's login for ${label}. Add the account again to keep using it.`, "warning", "long");
      else setNotice(`Other sessions of ${label} were signed out. RM is still signed in.`, "success");
    } catch (error) {
      setNotice(typeof error === "string" ? error : "The sessions could not be signed out. Try again.", "error", "long");
    } finally {
      signingOutRef.current = false;
      setSigningOut(false);
      setSignOutConfirmation(null);
    }
  }

  async function copyLoginCookie(): Promise<boolean> {
    if (!selectedAccount || copyLoginCookiePending.current) return false;
    copyLoginCookiePending.current = true;
    setCopyingLoginCookie(true);
    try {
      await copyAccountCookie(selectedAccount.userId);
      setNotice(
        "Cookie copied. Treat it like a password, then clear your clipboard.",
        "warning",
        "long",
        "Sensitive credential copied",
      );
      return true;
    } catch {
      setNotice(
        "Couldn’t copy the cookie. Check clipboard access.",
        "error",
      );
      return false;
    } finally {
      copyLoginCookiePending.current = false;
      setCopyingLoginCookie(false);
    }
  }

  function openHomeForAccount(userId: number) {
    void openHomeScreen([userId]);
  }

  // shared by the profile's menu button and the right-click menu on a row
  function toggleDisabled() {
    if (!selectedAccount) return;
    const { userId, label, isDisabled } = selectedAccount;
    void changeAccountRole("disabled", () => setAccountDisabled(userId, !isDisabled), isDisabled ? `${label} is enabled.` : `${label} is disabled. RM won't launch it or open Roblox as it.`);
  }

  const accountMenuItems: MenuEntry[] = selectedAccount ? [
      { label: "Log in as account", icon: "browser", disabled: selectedAccount.isDisabled, onSelect: () => void browseAs() },
      { label: selectedAccount.isPinned ? "Unpin account" : "Pin account", icon: selectedAccount.isPinned ? "pin-off" : "pin", disabled: bulkBusy, onSelect: () => void togglePin() },
      { label: roleUpdating === "primary" ? "Updating..." : selectedAccount.isPrimary ? "Remove as primary account" : "Set as primary account", icon: "star", disabled: roleUpdating !== null, onSelect: () => void changeAccountRole("primary", () => setPrimaryAccount(selectedAccount.isPrimary ? null : selectedAccount.userId), selectedAccount.isPrimary ? "No primary account is set." : `${selectedAccount.label} is now the primary account.`) },
      { label: roleUpdating === "disabled" ? "Updating..." : selectedAccount.isDisabled ? "Enable account" : "Disable account", icon: selectedAccount.isDisabled ? "check" : "ban", disabled: roleUpdating !== null, onSelect: toggleDisabled },
      { label: "Check account", icon: "refresh", onSelect: () => void revalidate([selectedAccount.userId]) },
      "separator",
      { label: copyingLoginCookie ? "Copying login cookie..." : "Copy login cookie", icon: "copy", busy: copyingLoginCookie, onCopy: copyLoginCookie },
      { label: "Sign out other sessions", icon: "log-out", danger: true, disabled: selectedAccount.cookieExpired, onSelect: () => setSignOutConfirmation({ userId: selectedAccount.userId, label: selectedAccount.label, everywhere: false }) },
      { label: "Sign out everywhere", icon: "globe-off", danger: true, disabled: selectedAccount.cookieExpired, onSelect: () => setSignOutConfirmation({ userId: selectedAccount.userId, label: selectedAccount.label, everywhere: true }) },
      { label: "Remove account", icon: "delete", danger: true, onSelect: () => setRemoveAccountConfirmation(true) },
  ] : [];

  const updateLoginAction = (
    <button className={`account-warning-action${selectedAccount?.cookieExpired ? " is-primary" : ""}`} type="button" disabled={mutationLoading} onClick={openAddForm}>
      <span className="account-warning-action-icon"><Icon name="log-in" tone="current-color" /></span>
      <span><strong>Update account login</strong><small>Log in again or paste a new cookie</small></span>
    </button>
  );
  const openBrowserAction = (
    <button className={`account-warning-action${selectedAccount?.cookieExpired ? "" : " is-primary"}`} type="button" disabled={mutationLoading} onClick={() => void browseAs()}>
      <span className="account-warning-action-icon"><Icon name="globe" tone="current-color" /></span>
      <span><strong>Open browser as account</strong><small>{selectedAccount?.cookieExpired ? "Logging in there won't update the login saved in RM" : "See the restriction on Roblox"}</small></span>
    </button>
  );

  return (
    <>
      <div className="header-row accounts-header-row">
        <h1 className="header-title">Accounts</h1>
        <PageActions>
          <ToolbarGroup label="Account tools">
            <button className="account-button" type="button" disabled={mutationLoading || loading || !!error || !accounts.length} data-tip="Refresh every managed account, including unselected accounts" onClick={() => void revalidate([])}>
              <RefreshIcon spinning={isRevalidating} />
              {isRevalidating ? "Refreshing..." : "Refresh accounts"}
            </button>
            <button
              className="account-button"
              type="button"
              aria-label="Export accounts"
              disabled={mutationLoading || !accounts.length}
              onClick={() => setExportOpen(true)}
            >
              <Icon name="download" />
              Export accounts
            </button>
          </ToolbarGroup>
        </PageActions>
      </div>
      <main
        className="accounts-page"
        aria-busy={loading}
        onContextMenu={(event) => { if (!isTextSelectionTarget(event.target)) event.preventDefault(); }}
      >
        <aside className="accounts-list-panel" aria-label="Managed accounts" data-walkthrough="accounts">
          <div className="accounts-list-head">
            <div className="accounts-search-row">
              <label className="accounts-search-field">
                <Icon name="search" />
                <input
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                  placeholder="Search accounts"
                />
              </label>
              <button
                className="icon-button bordered"
                type="button"
                aria-label="Add account"
                data-walkthrough="add-account"
                data-tip="Add account"
                onClick={() => (showAddForm ? closeAddForm() : openAddForm())}
              >
                <Icon name="add" />
              </button>
              <button
                className="icon-button bordered"
                type="button"
                aria-label="Add group"
                data-tip="Add group"
                onClick={() => void createGroup()}
              >
                <Icon name="folder-plus" />
              </button>
            </div>
            <div className="accounts-sort-row">
              <ActionMenu
                label="Sort accounts"
                side="below-start"
                tip={`Sorted by ${sortLabel}${sortMode === "custom" ? "" : descending ? ", descending" : ", ascending"}`}
                triggerClassName="account-button accounts-sort-button"
                triggerContent={<><Icon name="arrow-up-down" />Sort</>}
                items={[
                  {
                    label: "Sort by",
                    icon: "list-filter",
                    detail: sortLabel,
                    children: sortModes.map(({ value, label, icon }) => ({ label, icon, radio: true, checked: sortMode === value, onSelect: () => changeSortMode(value) })),
                  },
                  {
                    label: "Order",
                    icon: descending ? "arrow-down-wide-narrow" : "arrow-up-narrow-wide",
                    detail: sortMode === "custom" ? "Manual" : descending ? "Descending" : "Ascending",
                    disabled: sortMode === "custom",
                    children: [
                      { label: "Ascending", icon: "arrow-up-narrow-wide", radio: true, checked: !descending, onSelect: () => setDescending(false) },
                      { label: "Descending", icon: "arrow-down-wide-narrow", radio: true, checked: descending, onSelect: () => setDescending(true) },
                    ],
                  },
                ]}
              />
              <TagPicker tags={tags} selected={tagFilter} onChange={setTagFilter} signs showSingleName label="account filter" emptyLabel="Tags" clearLabel="Show all accounts" disabled={loading || !!error || tagBusy} onManage={() => setTagManagerOpen(true)} matchAll={matchAllTags} onMatchAllChange={setMatchAllTags} onSelectMatching={() => { setSelectedIds(new Set(visibleAccounts.map(account => account.userId))); setSelectedId(visibleAccounts[0]?.userId ?? null); }} canSelectMatching={visibleAccounts.length > 0} />
            </div>
            {isMultiSelection && (
              <div className="bulk-account-actions">
                <span>{selectedAccounts.length} selected</span>
                <button type="button" disabled={mutationLoading} onClick={clearSelection}>
                  <Icon name="close" /> Clear selection
                </button>
              </div>
            )}
          </div>
          <div className="accounts-groups">
            {loading && (
              <LoadingSkeleton layout="accounts" label="Loading accounts" count={6} />
            )}
            {!loading && error && (
              <div className="accounts-list-message accounts-store-state">
                {storeStatus?.needsPassword ? (
                  <form className="unlock-form" onSubmit={(event) => { event.preventDefault(); void unlockStore(); }}>
                    <label htmlFor="master-password">Master password</label>
                    <input
                      id="master-password"
                      type="password"
                      value={password}
                      onChange={(event) => { setPassword(event.target.value); setUnlockError(null); }}
                      aria-invalid={unlockError !== null}
                      aria-describedby={unlockError ? "unlock-error" : undefined}
                      autoComplete="current-password"
                      autoFocus
                    />
                    {unlockError && <p className="unlock-error" id="unlock-error" role="alert">{unlockError}</p>}
                    <button className="account-button primary" type="submit" disabled={!password || mutationLoading}>
                      {mutationLoading ? "Unlocking..." : "Unlock accounts"}
                    </button>
                  </form>
                ) : (
                  <>
                    <p className="unlock-error" role="alert">{error}</p>
                    <button className="account-button primary" type="button" onClick={() => setReloadKey((current) => current + 1)}>
                      Retry loading accounts
                    </button>
                  </>
                )}
                <button
                  className="account-button store-help-toggle"
                  type="button"
                  aria-expanded={recoveryHelpOpen}
                  aria-controls="store-recovery-help"
                  onClick={() => setRecoveryHelpOpen((open) => !open)}
                >
                  <Icon name={recoveryHelpOpen ? "chevron-down" : "chevron-right"} />
                  {storeStatus?.needsPassword ? "Can't unlock?" : "Still not loading?"}
                </button>
                <Collapse open={recoveryHelpOpen}>
                  <div className="store-recovery-help" id="store-recovery-help">
                    <p>If this store belongs to another PC, unlock it there and set a master password before moving it. If the file is damaged, keep accounts.dat and its .bak backup for recovery.</p>
                    <button className="account-button danger" type="button" disabled={mutationLoading} onClick={() => setShowRecovery(true)}>Start over with a new store</button>
                  </div>
                </Collapse>
              </div>
            )}
            {!loading && !error && groups.length === 0 && (
              <p className="accounts-list-message">
                {accounts.length ? "No accounts match this search or tag filter." : "Accounts you add are listed here."}
              </p>
            )}
            {!loading && !error && groups.map((group) => (
              <AccountGroupSection
                group={group}
                tags={tags}
                tagBusy={tagBusy}
                onTagsChange={changeRowTags}
                onManageTags={() => setTagManagerOpen(true)}
                key={group.name}
                collapsed={Boolean(collapsed[group.name])}
                onToggle={() =>
                  setCollapsed((current) => ({
                    ...current,
                    [group.name]: !current[group.name],
                  }))
                }
                selectedIds={selectedIds}
                tabStopId={tabStopId}
                onFocusRow={setFocusedRowId}
                onSelect={selectAccountWithModifiers}
                onOpenHome={openHomeForAccount}
                onDropAccount={(sourceId, targetId, position, targetGroup) =>
                  void reorderAccount(sourceId, targetId, position, targetGroup)
                }
                canDragAccounts={sortMode === "custom"}
                onDropGroup={(sourceName, targetName, position) =>
                  void reorderGroup(sourceName, targetName, position)
                }
                color={group.color}
                onTogglePin={(userId) => void togglePinForAccount(userId)}
                pinningIds={pinningIds}
                onContextMenu={handleGroupContextMenu}
                onAccountContextMenu={(userId, x, y) => {
                  selectAccountWithModifiers(userId, { ctrlKey: false, metaKey: false } as AccountSelectionEvent);
                  setAccountContextMenu({ userId, x, y });
                }}
                draggingAccountId={draggingAccountId}
                onAccountDragStateChange={setDraggingAccountId}
                draggingGroupName={draggingGroupName}
                onGroupDragStateChange={setDraggingGroupName}
                dropIndicator={dropIndicator}
                onDropIndicatorChange={setDropIndicator}
                showUngroupedSeparator={hasNamedGroups}
              />
            ))}
          </div>
          {accountContextMenu && selectedAccount?.userId === accountContextMenu.userId && (
            <ContextMenu
              x={accountContextMenu.x}
              y={accountContextMenu.y}
              label={`Options for ${selectedAccount.label}`}
              onClose={closeAccountMenu}
              items={accountMenuItems}
            />
          )}
          {groupContextMenu && (
            <ContextMenu
              x={groupContextMenu.x}
              y={groupContextMenu.y}
              label={`Options for ${groupContextMenu.name}`}
              onClose={closeGroupMenu}
              items={[
                { label: "Rename and colour", icon: "edit", onSelect: () => openGroupEditor(groupContextMenu.name) },
                { label: "Delete group", icon: "delete", danger: true, onSelect: () => void deleteGroupFromMenu(groupContextMenu.name) },
              ]}
            />
          )}
        </aside>

        {showAddForm && !additionConfirmation && (
          <AddAccountDialog
            isClosing={addFormClosing}
            busy={mutationLoading}
            browserPending={browserLoginLoading}
            overlayVisible={browserLoginOverlayVisible}
            onClose={closeAddForm}
            onBrowserLogin={() => void addAccountFromBrowser()}
            cookie={cookie}
            onCookieChange={setCookie}
            onSubmit={() => void addManagedAccount()}
            error={addError}
            forceUsername={forceAddUsername}
            onForceUsernameChange={setForceAddUsername}
            onForceAdd={() => void addManagedAccountAnyway()}
            bulkInput={bulkCookieInput}
            onBulkInputChange={setBulkCookieInput}
            bulkFileName={bulkFileName}
            onBulkFile={(contents, name) => { setBulkCookieInput(contents); setBulkFileName(name); }}
            onBulkFileError={() => setNotice("Couldn’t read that file. Choose another.")}
            onImport={() => void importAccounts()}
            progress={bulkProgress}
            results={bulkResults}
          />
        )}

        {tagManagerOpen && (
          <TagManagerDialog
            tags={tags}
            busy={tagBusy}
            error={tagError}
            onSave={(id, name, color) => changeTags(() => saveAccountTag(id, name, color))}
            onDelete={(id) => changeTags(() => deleteAccountTag(id))}
            onClose={() => setTagManagerOpen(false)}
          />
        )}

        {groupEditor && (
          <GroupEditorDialog
            editor={groupEditor}
            busy={mutationLoading}
            onChange={setGroupEditor}
            onSave={() => void saveGroupEditor()}
            onClose={() => setGroupEditor(null)}
          />
        )}

        {groupDeleteConfirmation && (
          <ConfirmModal destructive
            title="Delete group?"
            message={
              <>
                Delete{" "}
                <strong
                  style={{
                    color: groups.find(
                      (group) => group.name === groupDeleteConfirmation,
                    )?.color,
                  }}
                >
                  {groupDeleteConfirmation}
                </strong>
                ? This will not delete the accounts. They will remain managed
                and become ungrouped.
              </>
            }
            confirmLabel="Delete group"
            confirmDisabled={mutationLoading}
            onCancel={() => setGroupDeleteConfirmation(null)}
            onConfirm={() => void confirmGroupDeletion()}
          />
        )}

        {showRecovery && <StoreRecoveryDialog
          confirmation={recoveryConfirmation}
          busy={mutationLoading}
          onConfirmationChange={setRecoveryConfirmation}
          onConfirm={() => void recoverStore()}
          onClose={() => { if (!mutationLoading) setShowRecovery(false); }}
        />}
        {additionConfirmation && (
          <ConfirmModal
            title="Add restricted account?"
            message={<><p>{additionConfirmation.account.moderationBanned ? "Roblox has terminated this account." : "Roblox has restricted this account."} It can’t launch while restricted.</p><p className="selectable-text">{additionConfirmation.account.moderationReason ?? "Roblox didn’t give a reason."}</p><p>{additionConfirmation.isReplacement ? "Update this account’s login and keep its saved settings?" : "You can still add it and check the restriction in its browser."}</p></>}
            confirmLabel={additionConfirmation.isReplacement ? "Update login" : "Add account"}
            confirmIcon="add"
            onConfirm={() => additionResolver.current?.(true)}
            onCancel={() => additionResolver.current?.(false)}
          />
        )}
        {signOutConfirmation && (
          <ConfirmModal
            destructive
            title={signOutConfirmation.everywhere ? "Sign out everywhere, including RM?" : "Sign out other sessions?"}
            message={signOutConfirmation.everywhere
              ? <><p><strong>RM will be signed out of {signOutConfirmation.label} too.</strong> You will have to add the account again before RM can launch or check it.</p><p>Browsers, phones and other devices are signed out, and running Roblox clients may be disconnected.</p></>
              : <><p>Browsers, phones and other devices signed in to {signOutConfirmation.label} are signed out, and running Roblox clients may be disconnected.</p><p>RM stays signed in.</p></>}
            confirmLabel={signingOut ? "Signing out..." : signOutConfirmation.everywhere ? "Sign out everywhere" : "Sign out others"}
            confirmIcon="lock"
            busy={signingOut}
            onCancel={() => { if (!signingOut) setSignOutConfirmation(null); }}
            onConfirm={() => void confirmSignOut()}
          />
        )}

        {removeAccountConfirmation && selectedAccount && (
          <ConfirmModal destructive
            title="Remove account?"
            message={`Remove ${selectedAccount.label}? This cannot be undone.`}
            confirmLabel="Remove account"
            confirmDisabled={mutationLoading}
            onCancel={() => setRemoveAccountConfirmation(false)}
            onConfirm={() => {
              setRemoveAccountConfirmation(false);
              void removeSelectedAccount();
            }}
          />
        )}

        {removeSelectionConfirmation && isMultiSelection && (
          <ConfirmModal destructive
            title="Remove selected accounts?"
            message={`Remove ${selectedAccounts.length} accounts from RM? This cannot be undone.`}
            confirmLabel={`Remove ${selectedAccounts.length} accounts`}
            confirmDisabled={bulkBusy}
            onCancel={() => setRemoveSelectionConfirmation(false)}
            onConfirm={() => {
              setRemoveSelectionConfirmation(false);
              void removeSelection();
            }}
          />
        )}

        {sortConfirmation && (
          <ConfirmModal
            title="Leave custom order?"
            message="Drag-and-drop reordering is disabled until Custom sorting is selected again."
            confirmLabel="Change sorting"
            onCancel={() => setSortConfirmation(null)}
            onConfirm={() => {
              setSortMode(sortConfirmation);
              setSortConfirmation(null);
            }}
          />
        )}

        {promptRequest && (
          <PromptModal
            title={promptRequest.title}
            value={promptRequest.value}
            onCancel={() => {
              promptResolverRef.current?.(null);
              promptResolverRef.current = null;
              setPromptRequest(null);
            }}
            onSubmit={(value) => {
              promptResolverRef.current?.(value);
              promptResolverRef.current = null;
              setPromptRequest(null);
            }}
          />
        )}

        <section
          key={isMultiSelection ? "selection" : selectedAccount?.userId ?? "empty"}
          ref={accountDetailsRef}
          className="accounts-detail-panel"
          aria-label={isMultiSelection ? "Selected accounts" : "Account details"}
          data-walkthrough="account-details"
          style={{ "--account-accent": selectedGroupColor } as CSSProperties}
        >
          {loading ? <LoadingSkeleton layout="account" label="Loading account details" /> : !error && !accounts.length ? (
            <div className="accounts-detail-empty">
              <Icon name="id-card" />
              <h2>No accounts yet</h2>
              <p>Add a Roblox account to launch games, join servers and manage it from here.</p>
              <button className="account-button primary" type="button" onClick={openAddForm}>
                <Icon name="add" />
                Add account
              </button>
            </div>
          ) : !selectedAccount ? (
            <div className="accounts-detail-empty">
              <Icon name="id-card" />
              <h2>{error ? storeStatus?.needsPassword ? "Your accounts are locked" : "Accounts are unavailable" : "Select an account"}</h2>
              <p>
                {error
                  ? storeStatus?.needsPassword
                    ? "Enter your master password in the list on the left to open them."
                    : "Use the options in the list on the left to try again."
                  : "Choose a managed account to view launch controls and account details."}
              </p>
            </div>
          ) : (
            <>
              {isMultiSelection ? (
                <section className="account-card account-selection-card">
                  <div className="account-selection-heading">
                    <div className="account-selection-avatars" aria-hidden="true">
                      {selectedAccounts.slice(0, 3).map((account) => <PresenceAvatar key={account.userId} account={account} large />)}
                      {selectedAccounts.length > 3 && <span className="account-selection-overflow">+{selectedAccounts.length - 3}</span>}
                    </div>
                    <div className="account-profile-copy">
                      <div className="account-identity-name"><h2>{selectedAccounts.length} accounts selected</h2><TagPicker tags={tags} selected={selectedTagIds} mixed={mixedTagIds} onChange={changeSelectedTags} signs showSingleName disabled={tagBusy || mutationLoading} busy={tagBusy} label="selected accounts" emptyLabel="Add tag" onManage={() => setTagManagerOpen(true)} /></div>
                      <p>Launch options and connection actions apply to every selected account that can use them.</p>
                    </div>
                    <button className="account-button" type="button" disabled={mutationLoading} onClick={clearSelection}>
                      <Icon name="close" /> Clear selection
                    </button>
                    <ActionMenu
                      label="More actions for selected accounts"
                      open={showSelectionMenu}
                      onOpenChange={setShowSelectionMenu}
                      items={[
                        { label: "Pin selected", icon: "pin", disabled: bulkBusy, onSelect: () => void bulkPin(true) },
                        { label: "Unpin selected", icon: "pin-off", disabled: bulkBusy, onSelect: () => void bulkPin(false) },
                        { label: "Disable selected", icon: "lock", disabled: bulkBusy || selectedAccounts.every((account) => account.isDisabled), onSelect: () => void bulkSetDisabled(true) },
                        { label: "Enable selected", icon: "check", disabled: bulkBusy || !selectedAccounts.some((account) => account.isDisabled), onSelect: () => void bulkSetDisabled(false) },
                        { label: "Remove selected", icon: "delete", danger: true, disabled: bulkBusy, onSelect: () => setRemoveSelectionConfirmation(true) },
                      ]}
                    />
                  </div>
                  <p className="account-selection-summary" role="status">
                    <strong>{readySelection.length} of {selectedAccounts.length}</strong> can launch.
                    {skippedSelection.length > 0 && <> {describeSkipped(skippedSelection)} will be skipped by launching and home. Browsers skip only disabled accounts.</>}
                  </p>
                  <div className="account-selection-chips" aria-label="Selected accounts">
                    {selectedAccounts.map((account) => {
                      const reason = blockedReason(account);
                      return (
                        <button className={`account-button account-selection-chip${reason ? " is-blocked" : ""}`} type="button" key={account.userId} disabled={mutationLoading} aria-label={`Deselect ${account.label}${reason ? `, ${reason}` : ""}`} onClick={() => deselectAccount(account.userId)}>
                          <span className={`presence-dot presence-${account.presence}`} />
                          {account.label}
                          {reason && <small>{reason}</small>}
                          <Icon name="close" />
                        </button>
                      );
                    })}
                  </div>
                  <div className="account-selection-tools">
                    <button className="account-button" type="button" disabled={mutationLoading || presenceLoading} onClick={() => void refreshPresence()}><RefreshIcon spinning={presenceLoading} />{presenceLoading ? "Refreshing..." : "Refresh status"}</button>
                    <button className="account-button" type="button" disabled={mutationLoading} onClick={() => void revalidate([...selectedIds])}><RefreshIcon spinning={isRevalidating} />Check accounts</button>
                    <CopyButton label="Copy IDs" onCopy={copySelectedIds}>Copy IDs</CopyButton>
                    <button className="account-button" type="button" disabled={mutationLoading} onClick={() => void changeSelectedPath()}><Icon name="folder" />Change player paths</button>
                  </div>
                </section>
              ) : (
              <section className="account-card account-profile-card" style={tagWash(tags, selectedAccount.tagIds)}>
                <PresenceAvatar account={selectedAccount} large />
                <div className="account-profile-copy">
                  <div className="account-identity-name">
                    <h2>
                      <IdentityAction label="Open profile in browser" icon="square-arrow-out-up-right" onClick={() => void openAccountPage(false)}>
                        {selectedAccount.label}
                      </IdentityAction>
                    </h2>
                  </div>
                  <div className="account-identity-details">
                    {selectedAccount.displayName && ![selectedAccount.label, selectedAccount.username].includes(selectedAccount.displayName) && <span className="account-display-name selectable-text">{selectedAccount.displayName}</span>}
                    <IdentityAction label="Copy username" key={`copyUsername-${selectedAccount.userId}`} onCopy={copyUsername}>
                      @{selectedAccount.username}
                    </IdentityAction>
                    <IdentityAction className="account-id" label="Copy user ID" key={`copyUserId-${selectedAccount.userId}`} onCopy={copyUserId}>
                      ID: {selectedAccount.userId}
                    </IdentityAction>
                  </div>
                  <div className="account-identity-badges">
                    <span className="status-pill" data-tip={selectedAccount.isDisabled ? "Disabled" : undefined}>
                      <StatusMark account={selectedAccount} />
                      {selectedAccount.presenceText}
                    </span>
                      <TagPicker tags={tags} selected={selectedTagIds} onChange={changeSelectedTags} signs showSingleName disabled={tagBusy || mutationLoading} busy={tagBusy} label="this account" emptyLabel="Add tag" onManage={() => setTagManagerOpen(true)} />
                  </div>
                </div>
                <div className="account-actions-menu-anchor">
                  <ActionMenu
                    key={selectedAccount.userId}
                    label="More account actions"
                    open={showAccountMenu}
                    onOpenChange={setShowAccountMenu}
                    items={accountMenuItems}
                  />
                </div>
              </section>

              )}

              {restricted && (
                <section className={`account-warning${selectedAccount.moderationActive ? " is-moderated" : ""}`} role="alert">
                  {selectedAccount.moderationActive && (
                    <div className="account-warning-heading is-moderation">
                      <span className="account-warning-symbol"><Icon name="warning" tone="current-color" /></span>
                      <div className="account-warning-copy">
                        <h2>{selectedAccount.moderationBanned
                          ? "Roblox terminated this account"
                          : selectedAccount.moderationLocked
                            ? "Roblox locked this account"
                            : "Roblox moderated this account"}</h2>
                        {selectedAccount.moderationReason && <p>{selectedAccount.moderationReason}</p>}
                        {selectedAccount.moderationExpiresAt && <p>Expires: {formatActivity(selectedAccount.moderationExpiresAt)}</p>}
                      </div>
                    </div>
                  )}
                  {selectedAccount.cookieExpired && !selectedAccount.moderationActive && (
                    <div className="account-warning-heading">
                      <span className="account-warning-symbol"><Icon name="lock" tone="current-color" /></span>
                      <div className="account-warning-copy">
                        <h2>Account login expired</h2>
                        <p>The saved login cookies for this account are no longer valid. This can happen when you change your password, log out on another device, or Roblox invalidates the session.</p>
                      </div>
                    </div>
                  )}
                  <div className="account-warning-recovery">
                    <h3>What you can do</h3>
                    <div className="account-warning-actions">
                      {/* only an updated login fixes an expired one; a restriction is dealt with on Roblox */}
                      {selectedAccount.cookieExpired ? <>{updateLoginAction}{openBrowserAction}</> : <>{openBrowserAction}{updateLoginAction}</>}
                      <button className="account-warning-action" type="button" disabled={mutationLoading} onClick={() => void revalidate([selectedAccount.userId])}>
                        <span className="account-warning-action-icon"><RefreshIcon spinning={isRevalidating} tone="current-color" /></span>
                        <span><strong>Check account</strong><small>Check whether this account is still logged in</small></span>
                      </button>
                    </div>
                    <div className="account-warning-help">
                      <div><h3>Need help?</h3><p>If you recently changed your password, you'll need to log in again. Your saved account data (name, ID, etc.) will be kept.</p></div>
                      <button className="account-button" type="button" onClick={() => void openAccountGuide().catch(() => setNotice("Couldn’t open the recovery guide."))}><Icon name="square-arrow-out-up-right" />Learn more</button>
                    </div>
                  </div>
                </section>
              )}

              {tagError && <p className="accounts-error" role="alert">{tagError}</p>}
              {!restricted && <AccountSections>
              <AccountSection id="launch" label="launch controls">
              <section
                data-walkthrough="launch"
                className={`account-card launch-card ${launchDisabled ? "is-account-disabled" : ""}`}
                aria-disabled={
                  isMultiSelection ? readySelection.length === 0 : launchDisabled
                }
              >
                {launchDisabled && (
                  <div className="account-disabled-overlay" role="status">
                    <p><Icon name="ban" tone="current-color" />This account is disabled, so RM won't launch it.</p>
                    <button className="account-button" type="button" disabled={roleUpdating !== null} onClick={toggleDisabled}>
                      <Icon name="check" />
                      {roleUpdating === "disabled" ? "Enabling..." : "Enable account"}
                    </button>
                  </div>
                )}
                <div className="account-field-grid account-launch-fields">
                  <div className="account-field">
                    <label htmlFor="place-id">Place ID</label>
                    <div className="launch-place-row">
                    <input
                      id="place-id"
                      ref={placeIdInput}
                      className={placeIdError ? "has-error" : ""}
                      aria-invalid={placeIdError}
                      aria-describedby={placeIdError ? "place-id-error" : undefined}
                      disabled={launchDisabled}
                      value={placeId}
                      onChange={(event) => { setPlaceId(event.target.value); setPlaceIdRequested(false); }}
                      inputMode="numeric"
                    />
                    <ActionMenu
                      label="Choose a game"
                      tip="Recent games and presets"
                      side="below"
                      open={gamesOpen}
                      onOpenChange={changeGamesOpen}
                      disabled={launchDisabled}
                      triggerClassName="account-button"
                      triggerContent={<><Icon name="game" />Choose a game<Icon name="chevron-down" /></>}
                      items={gameChoices === null
                        ? [{ label: "Loading games...", icon: "history", disabled: true }]
                        : [
                            ...gameChoices.recent.map((game) => ({ label: game.name, icon: "history", detail: "Recent", onSelect: () => chooseGame(game.placeId) })),
                            "separator" as const,
                            ...gameChoices.presets.map((preset) => ({ label: preset.name, icon: "star", detail: "Preset", onSelect: () => chooseGame(preset.placeId, preset.jobId ?? "", preset.data ?? "") })),
                            gameChoices.failed && { label: "Some games couldn't be loaded", icon: "warning", disabled: true },
                            !gameChoices.failed && !gameChoices.recent.length && !gameChoices.presets.length && { label: "Games you play or save as presets appear here", icon: "info", disabled: true },
                          ]}
                    />
                    </div>
                    {placeIdError && <p className="account-field-error" id="place-id-error" role="alert">Enter the number from the game's Roblox link, such as 920587237.</p>}
                  </div>
                </div>
                <button
                  className="account-button launch-options-toggle"
                  type="button"
                  aria-expanded={launchOptionsShown}
                  aria-controls="launch-options"
                  disabled={launchDisabled || launchOptionsFilled}
                  data-tip={launchOptionsFilled ? "Clear these fields to hide them" : undefined}
                  onClick={() => setLaunchOptionsOpen((open) => !open)}
                >
                  <Icon name={launchOptionsShown ? "chevron-down" : "chevron-right"} />
                  More launch options
                </button>
                <Collapse open={launchOptionsShown}>
                <div className="launch-options" id="launch-options">
                <div className="account-field-grid account-launch-fields">
                  <div className="account-field">
                    <label htmlFor="job-id">Job ID (optional)</label>
                    <input
                      id="job-id"
                      disabled={launchDisabled}
                      value={jobId}
                      onChange={(event) => setJobId(event.target.value)}
                      placeholder="Joins one exact server"
                    />
                  </div>
                  <div className="account-field">
                    <label htmlFor="launch-data">Data (optional)</label>
                    <input
                      id="launch-data"
                      disabled={launchDisabled}
                      value={launchData}
                      onChange={(event) => setLaunchData(event.target.value)}
                      placeholder="Passed to the game, e.g. vip=true"
                    />
                  </div>
                  <div className="account-field">
                    <label htmlFor="private-server-input">Private server link or code (optional)</label>
                    <input
                      id="private-server-input"
                      disabled={launchDisabled}
                      value={privateServerInput}
                      onChange={(event) => setPrivateServerInput(event.target.value)}
                      placeholder="Share link, ?code=..., or link code"
                      autoCapitalize="none"
                      spellCheck={false}
                    />
                  </div>
                </div>
                <div className="account-hint account-data-examples" aria-label="Launch data examples">
                  <span>Examples:</span>
                  {launchDataExamples.map((argument) => {
                    const present = hasDataArgument(launchData, argument.split("=", 1)[0]);
                    return <button className="account-data-example" type="button" key={argument} disabled={present || launchDisabled} aria-label={`Add ${argument} to Data`} data-tip={present ? "This argument is already in Data" : "Append this example to Data"} onClick={() => appendDataExample(argument)}>?{argument}</button>;
                  })}
                </div>
                </div>
                </Collapse>
                <div className="account-action-row account-launch-actions">
                  <button
                    // with nothing but disabled accounts selected, launch is not the main action
                    className={browserBlocked ? "account-button" : "account-button primary"}
                    type="button"
                    onClick={() => isMultiSelection ? void bulkLaunch() : launchAccount()}
                    disabled={mutationLoading || (isMultiSelection ? readySelection.length === 0 : !selectedAccount.canLaunch)}
                  >
                    <Icon name="launch" />
                    {mutationLoading && isMultiSelection ? "Working..." : isMultiSelection ? `Launch (${plural(readySelection.length, "account")})` : "Launch"}
                  </button>
                  <button
                    className="account-button"
                    type="button"
                    disabled={mutationLoading || browserBlocked}
                    data-tip={browserBlocked ? "Disabled accounts can’t open a browser" : undefined}
                    onClick={() => isMultiSelection ? void openSelectedBrowsers() : void browseAs()}
                  >
                    <Icon name="browser" />
                    {isMultiSelection ? `Open browsers (${browserSelection.length})` : "Open browser"}
                  </button>
                  <button
                    className="account-button"
                    type="button"
                    disabled={mutationLoading || !canOpenHome}
                    aria-busy={openingHome}
                    data-tip={isMultiSelection ? "Open the installed Roblox app's home screen for each selected account" : "Open the installed Roblox app's home screen as the selected account"}
                    onClick={() => void openHomeScreen()}
                  >
                    <Icon name="home" />
                    {openingHome ? "Opening home..." : isMultiSelection ? `Open to home screen (${readySelection.length})` : "Open to home screen"}
                  </button>
                  <button
                    className="icon-button bordered"
                    type="button"
                    aria-label="Save preset"
                    disabled={launchDisabled}
                    data-tip="Save preset"
                    onClick={() => void savePreset()}
                  >
                    <Icon name="star" />
                  </button>
                </div>
                {accountNotices.map((notice) => (
                  <TimedNotice
                    key={notice.id}
                    message={notice.message}
                    onDismiss={() => dismissAccountNotice(notice.id)}
                  />
                ))}
              </section>

              </AccountSection>
              <AccountSection id="roblox-settings" label="Roblox settings">
              <RobloxSettings
                key={isMultiSelection ? selectionKey : selectedAccount.userId}
                accounts={isMultiSelection ? selectedAccounts : [selectedAccount]}
              />

              </AccountSection>
              <AccountSection id="connections" label="connections">
              <section className="account-card connections-card">
                <h3>Connections</h3>
                <p>
                  {isMultiSelection ? `Search Roblox, then act from all ${selectedAccounts.length} selected accounts.` : "Search Roblox by username or user ID, then choose an action. Separate several with commas."}
                </p>
                <form className="connections-row" onSubmit={(event) => { event.preventDefault(); if (!isConnectionSearchLoading) void searchConnections(); }}>
                  <input
                    value={connectionQuery}
                    onChange={(event) => setConnectionQuery(event.target.value)}
                    placeholder="Username or user ID, e.g. builderman, 156"
                    aria-label="Usernames or user IDs"
                    disabled={isConnectionSearchLoading}
                  />
                  <button
                    className="account-button"
                    type="submit"
                    disabled={isConnectionSearchLoading}
                  >
                    <Icon name="search" />
                    {isConnectionSearchLoading ? "Searching..." : "Search Roblox"}
                  </button>
                </form>
                {isConnectionSearchLoading && <LoadingSkeleton layout="results" label="Searching Roblox users" count={3} />}
                {!isConnectionSearchLoading && connectionResults.length > 0 && (
                  <ul className="connection-results" aria-label="Search results">
                    {connectionResults.map((result) => (
                      <ConnectionResult
                        key={result.userId}
                        user={result}
                        busy={mutationLoading}
                        onAction={(action) => void (isMultiSelection ? applyBulkConnectionAction : applyConnectionAction)(result.userId, action)}
                        onJoin={() => void (isMultiSelection ? joinSelectedTargetGame : joinTargetGame)(result.userId)}
                        onProfile={() => void openConnectionProfile(result.userId)}
                        onCopy={copyConnectionValue}
                      />
                    ))}
                  </ul>
                )}
                {!isConnectionSearchLoading && connectionMisses && <p className="connection-misses" role="status">{connectionMisses}</p>}
              </section>

              </AccountSection>
              <AccountSection id="inventory" label="inventory">
                <AccountInventoryPreview accounts={isMultiSelection ? selectedAccounts : [selectedAccount]} onOpenInventories={onOpenInventories} inventoriesAvailable={inventoriesAvailable} />
              </AccountSection>
              {!isMultiSelection && <AccountSection id="details" label="account details"><section className="account-card account-info-grid">
                <div>
                  <div className="field-label-row"><label htmlFor="account-alias">Alias</label><FieldSaveState dirty={aliasChanged} saving={savingField === "alias"} saved={savedField === "alias"} /></div>
                  <input
                    id="account-alias"
                    value={alias}
                    onChange={(event) => setAlias(event.target.value)}
                    onBlur={() => void saveAlias()}
                    onKeyDown={(event) => { if (event.key === "Enter") void saveAlias(); }}
                    placeholder="No alias set"
                    disabled={mutationLoading}
                  />
                </div>
                <div>
                  <span>Group</span>
                  <AccountPicker
                    accounts={[]}
                    mode="groups"
                    open={groupPickerOpen}
                    onOpenChange={setGroupPickerOpen}
                    groups={accountGroupOptions}
                    selectedGroup={selectedAccount.group}
                    onSelectedGroupChange={(group) => void selectGroup(group)}
                    createGroupLabel="Create group..."
                    onCreateGroup={() => void createGroup()}
                    deleteGroupLabel="Delete group..."
                    onDeleteGroup={() => {
                      if (selectedAccount.group) {
                        requestGroupDeletion(selectedAccount.group);
                      }
                    }}
                    disabled={mutationLoading}
                    className="account-group-picker"
                  />
                </div>

                <div>
                  <span>Last activity</span>
                  <strong className="data-value">
                    {formatActivity(selectedAccount.lastActivity)}
                  </strong>
                </div>
                <div>
                  <span>Location</span>
                  <strong>
                    {selectedAccount.presenceLocation || "Website"}
                  </strong>
                </div>
                <div>
                  <div className="field-label-row"><label htmlFor="player-path">Player path</label><FieldSaveState dirty={playerPathChanged && !isBrowsingPlayerPath} saving={savingField === "playerPath"} saved={savedField === "playerPath"} /></div>
                  <div
                    className="account-player-path-controls"
                    onBlur={(event) => {
                      if (!event.currentTarget.contains(event.relatedTarget)) void savePlayerPath();
                    }}
                  >
                    <input
                      id="player-path"
                      value={playerPath}
                      onChange={(event) => setPlayerPath(event.target.value)}
                      onKeyDown={(event) => { if (event.key === "Enter") void savePlayerPath(); }}
                      placeholder="Default (Auto-detect)"
                      disabled={mutationLoading || isBrowsingPlayerPath || savingField === "playerPath"}
                    />
                    <button
                      className="account-button"
                      type="button"
                      disabled={mutationLoading || isBrowsingPlayerPath}
                      aria-busy={isBrowsingPlayerPath}
                      onClick={() => void browsePlayerPath()}
                    >
                      <Icon name="folder" />
                      {isBrowsingPlayerPath ? "Browsing..." : "Browse"}
                    </button>
                  </div>
                </div>
              </section></AccountSection>}
              </AccountSections>}


            </>
          )}
        </section>
      </main>
      {exportOpen && <AccountExportDialog accounts={accounts} initialIds={selectedIds} onClose={() => setExportOpen(false)} onExported={(count, encrypted) => setNotice(`Exported ${plural(count, "account")}${encrypted?" to an encrypted RM export":""}.`, "success", "standard", "Account export saved")} />}
      <ToastStack>
        {notices.map((notice) => (
          <Toast
            key={notice.id}
            item={notice}
            placement="stack"
            onDismiss={() => dismissNotice(notice.id)}
          />
        ))}
      </ToastStack>
    </>
  );
}
