import { groupMarker } from "./lib/groupMarker";
import { useAccountSort, useAccountGroups } from "./hooks/useAccountList";
import { CopyButton, RefreshIcon } from "./components/Feedback";
import { ActionMenu, type MenuEntry } from "./components/ActionMenu";
import { DialogActions, DialogHeader } from "./components/Dialog";
import { useAccountUpdates } from "./hooks/useAccountUpdates";
import { useAccountTags } from "./hooks/useAccountTags";
import { tagWash } from "./components/TagSigns";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { PresenceAvatar } from "./components/AccountAvatar";
import { Collapse } from "./components/Collapse";
import { Icon } from "./components/Icon";
import { LoadingSkeleton } from "./components/LoadingSkeleton";
import Select from "./components/Select";
import { Toast, type ToastItem } from "./components/Toast";
import { ConfirmModal } from "./components/ConfirmModal";
import { Popup } from "./components/Popup";
import { buildInventoryAccountGroups } from "./lib/inventoryBrowsing";
import {
  addAssetFiles,
  changeAssetQueue,
  listAccounts,
  listAccountGroups,
  listAssetUniverses,
  listAssetWorkspace,
  uploadAssets,
  listAssetCreators, updateAssetRow, listAssetCreations, grantAssetAccess, revealAssetFile, operationError,
  type AssetCreator, type CreationRow,
  type AccountSummary,
  type AssetRow,
  type AssetUniverse,
  type AssetWorkspace,
} from "./lib/ipc";

const stateLabels: Record<string, string> = {
  queued: "Queued",
  invalid: "Invalid",
  duplicate: "Duplicate",
  uploading: "Uploading",
  pending: "Processing",
  inReview: "In review",
  approved: "Approved",
  rejected: "Rejected",
  failed: "Failed",
  expired: "Expired",
  cancelled: "Cancelled",
};
const terminalStates = new Set([
  "invalid",
  "duplicate",
  "failed",
  "rejected",
  "expired",
  "cancelled",
]);
const assetTypeOptions = [
  { value: "all", label: "All types" },
  { value: "Decal", label: "Images" },
  { value: "Audio", label: "Audio" },
  { value: "Model", label: "Models" },
  { value: "Animation", label: "Animations" },
  { value: "Video", label: "Videos" },
];
const assetTabs = [["queue", "Queue"], ["library", "Uploaded"], ["creations", "On Roblox"]] as const;
const kindLabels: Record<string, string> = { Decal: "Image", Audio: "Audio", Model: "Model", Animation: "Animation", Video: "Video" };
const assetTypeIcons: Record<string, string> = {
  Decal: "grid",
  Audio: "megaphone",
  Model: "package",
  Animation: "launch",
  Video: "app-window",
};

function formatFileSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function AssetsPage({
  initialSelectedIds,
}: {
  initialSelectedIds: Set<number>;
}) {
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const tags = useAccountTags(true);
  const [groupOrder, setGroupOrder] = useState<string[]>([]);
  const [isGroupOrderUnavailable, setIsGroupOrderUnavailable] = useState(false);
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(new Set());
  const groupIdPrefix = useId();
  const [selectedUserId, setSelectedUserId] = useState<number | null>(
    () => initialSelectedIds.values().next().value ?? null,
  );
  const [workspace, setWorkspace] = useState<AssetWorkspace>({
    rows: [],
    isUploading: false,
    isReadOnly: true,
    notice: null,
  });
  const [isLoading, setIsLoading] = useState(true);
  const [isAccountsLoading, setIsAccountsLoading] = useState(true);
  const [accountsError, setAccountsError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refreshCount, setRefreshCount] = useState(0);
  const [tab, setTab] = useState<"queue" | "library" | "creations">("queue");
  const [creatorId, setCreatorId] = useState("user");
  const [creatorGroups, setCreatorGroups] = useState<AssetUniverse[]>([]);
  const [creatorError, setCreatorError] = useState<string | null>(null);
  const [selectedRows, setSelectedRows] = useState<Set<string>>(new Set());
  const [uploadConfirmation, setUploadConfirmation] = useState<string[] | null>(null);
  const [queueEdit, setQueueEdit] = useState<{ rowId: string; name: string; kind: string; creatorId: string } | null>(null);
  const [manualUniverseId, setManualUniverseId] = useState("");
  const [creationKind, setCreationKind] = useState("Decal");
  const [creations, setCreations] = useState<CreationRow[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [isLoadingCreations, setIsLoadingCreations] = useState(false);
  const [creationsError, setCreationsError] = useState<string | null>(null);
  const [creationRefresh, setCreationRefresh] = useState(0);
  const creationRequest = useRef(0);
  const [search, setSearch] = useState("");
  const [typeFilter, setTypeFilter] = useState("all");
  const [density, setDensity] = useState("details");
  const [universes, setUniverses] = useState<AssetUniverse[]>([]);
  const [universeId, setUniverseId] = useState("");
  const [isLoadingUniverses, setIsLoadingUniverses] = useState(false);
  const [universeError, setUniverseError] = useState<string | null>(null);
  const [isMutating, setIsMutating] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const [toast, setToast] = useState<ToastItem | null>(null);
  const isMounted = useRef(true);
  const hasWorkspaceEvent = useRef(false);
  const mutationPending = useRef(false);
  const selectedAccount = accounts.find(
    (account) => account.userId === selectedUserId,
  );
  const selectedAccountId = selectedAccount?.userId;
  // "manual" swaps the list for an ID the account's experiences do not include
  const targetUniverse = Number(universeId === "manual" ? manualUniverseId : universeId) || 0;
  const selectedCredentialRevision = selectedAccount?.credentialRevision ?? 0;
  const selectedCookieExpired = selectedAccount?.cookieExpired ?? false;
  function resolveCreator(value: string): AssetCreator {
    return value === "user" ? { kind: "user", id: selectedUserId ?? 0 } : { kind: "group", id: Number(value) };
  }
  const creatorOptions = [{ value: "user", label: "Selected account" }, ...creatorGroups.map((group) => ({ value: String(group.id), label: `${group.name} (${group.id})` }))];
  const canStage =
    !!selectedAccount &&
    !selectedAccount.cookieExpired &&
    !workspace.isReadOnly &&
    !isLoading &&
    !isMutating;

  const notify = useCallback(
    (title: string, message: string, kind: ToastItem["kind"] = "error") => {
      if (isMounted.current)
        setToast({
          id: Date.now(),
          title,
          message,
          kind,
          duration: "standard",
        });
    },
    [],
  );

  useAccountUpdates(updated => {
    setAccounts(updated);
    setSelectedUserId(current => updated.some(account => account.userId === current) ? current : null);
  }, () => notify("Live updates disconnected", "Restart RM to reconnect."));

  useEffect(() => {
    isMounted.current = true;
    return () => {
      isMounted.current = false;
    };
  }, []);

  useEffect(() => {
    let isActive = true;
    setCreatorId("user"); setCreatorGroups([]); setCreatorError(null); setSelectedRows(new Set()); setManualUniverseId(""); setQueueEdit(null); setUploadConfirmation(null);
    if (selectedUserId) void listAssetCreators(selectedUserId).then((groups) => { if (isActive) setCreatorGroups(groups); }).catch((error) => { if (isActive) setCreatorError(operationError(error, "Group creators could not be loaded. Account uploads remain available.")); });
    return () => { isActive = false; };
  }, [selectedUserId]);

  useEffect(() => {
    const request = ++creationRequest.current;
    setCreations([]); setNextCursor(null); setCreationsError(null); setSelectedRows(new Set());
    if (tab !== "creations" || !selectedUserId) { setIsLoadingCreations(false); return; }
    setIsLoadingCreations(true);
    const creator: AssetCreator = creatorId === "user" ? { kind: "user", id: selectedUserId } : { kind: "group", id: Number(creatorId) };
    void listAssetCreations(selectedUserId, { creator, kind: creationKind }).then((page) => {
      if (creationRequest.current === request) { setCreations(page.rows); setNextCursor(page.nextCursor); }
    }).catch((error) => { if (creationRequest.current === request) setCreationsError(operationError(error, "Creations could not be loaded. Retry.")); }).finally(() => { if (creationRequest.current === request) setIsLoadingCreations(false); });
    return () => { creationRequest.current += 1; };
  }, [tab, selectedUserId, creatorId, creationKind, creationRefresh]);

  async function loadMoreCreations() {
    if (!selectedUserId || !nextCursor || isLoadingCreations) return;
    const request = creationRequest.current;
    setIsLoadingCreations(true); setCreationsError(null);
    try {
      const page = await listAssetCreations(selectedUserId, { creator: resolveCreator(creatorId), kind: creationKind, cursor: nextCursor });
      if (creationRequest.current === request) { setCreations((current) => [...current, ...page.rows.filter((row) => !current.some((existing) => existing.assetId === row.assetId))]); setNextCursor(page.nextCursor); }
    } catch (error) { if (creationRequest.current === request) setCreationsError(operationError(error, "More creations could not be loaded. Retry.")); }
    finally { if (creationRequest.current === request) setIsLoadingCreations(false); }
  }

  function toggleRow(rowId: string) {
    setSelectedRows((current) => { const next = new Set(current); if (next.has(rowId)) next.delete(rowId); else next.add(rowId); return next; });
  }

  async function runAssetAction(context: string, operation: () => Promise<void>) {
    if (mutationPending.current) return;
    mutationPending.current = true; setIsMutating(true);
    try { await operation(); }
    catch (error) { notify(`${context} failed`, operationError(error, "Refresh Asset Manager to check the queue and accounts, then try again.")); }
    finally { mutationPending.current = false; if (isMounted.current) setIsMutating(false); }
  }

  async function saveQueueEdit() {
    if (!queueEdit || !selectedUserId) return;
    const edit = queueEdit;
    await runAssetAction("Save queued asset details", async () => {
      const result = await updateAssetRow(selectedUserId, { rowId: edit.rowId, name: edit.name, kind: edit.kind, creator: resolveCreator(edit.creatorId) });
      if (isMounted.current) { setWorkspace(result); setQueueEdit(null); }
    });
  }

  async function copyText(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      notify("Asset information could not be copied", "Check clipboard access and copy it again.");
      return false;
    }
  }

  useEffect(() => {
    let isActive = true;
    setIsAccountsLoading(true);
    setAccountsError(null);
    void Promise.allSettled([listAccounts(), listAccountGroups()]).then(
      ([accountResult, groupResult]) => {
        if (!isActive) return;
        if (accountResult.status === "fulfilled") {
          const nextAccounts = accountResult.value;
          setAccounts(nextAccounts);
          setSelectedUserId((current) =>
            nextAccounts.some((account) => account.userId === current)
              ? current
              : ((nextAccounts.find((account) => account.isPrimary && !account.isDisabled) ?? nextAccounts[0])?.userId ?? null),
          );
        } else {
          setAccountsError("Accounts could not be loaded. Retry to reconnect.");
        }
        if (groupResult.status === "fulfilled") {
          setGroupOrder(groupResult.value.map((group) => group.name));
        }
        setIsGroupOrderUnavailable(groupResult.status === "rejected");
        setIsAccountsLoading(false);
      },
    );
    return () => { isActive = false; };
  }, [refreshCount]);

  useEffect(() => {
    let isActive = true;
    let stopListening: (() => void) | undefined;
    hasWorkspaceEvent.current = false;
    setIsLoading(true);
    setError(null);
    async function load() {
      try {
        stopListening = await listen<AssetWorkspace>(
          "assets-updated",
          (event) => {
            if (!isActive) return;
            hasWorkspaceEvent.current = true;
            setWorkspace(event.payload);
          },
        );
        if (!isActive) {
          stopListening();
          return;
        }
        const nextWorkspace = await listAssetWorkspace();
        if (!isActive) return;
        if (!hasWorkspaceEvent.current) setWorkspace(nextWorkspace);
      } catch {
        if (isActive)
          setError("Could not load the asset workspace. Retry to reconnect.");
      } finally {
        if (isActive) setIsLoading(false);
      }
    }
    void load();
    return () => {
      isActive = false;
      stopListening?.();
    };
  }, [refreshCount]);

  useEffect(() => {
    let isActive = true;
    setUniverses([]);
    setUniverseId("");
    setTypeFilter("all");
    setUniverseError(null);
    if (!selectedAccountId || selectedCookieExpired) {
      setIsLoadingUniverses(false);
      return;
    }
    setIsLoadingUniverses(true);
    void listAssetUniverses(selectedAccountId)
      .then((nextUniverses) => {
        if (isActive) setUniverses(nextUniverses);
      })
      .catch(() => {
        if (isActive)
          setUniverseError(
            "Experience access is unavailable. Files can still be uploaded without a grant.",
          );
      })
      .finally(() => {
        if (isActive) setIsLoadingUniverses(false);
      });
    return () => {
      isActive = false;
    };
  }, [selectedAccountId, selectedCookieExpired, selectedCredentialRevision]);

  const stageFiles = useCallback(
    async (paths: string[] = []) => {
      if (!canStage || !selectedAccount || mutationPending.current) return;
      mutationPending.current = true;
      setIsMutating(true);
      try {
        const nextWorkspace = await addAssetFiles(selectedAccount.userId, {
          paths,
          creator: resolveCreator(creatorId),
          ...(targetUniverse ? { universeId: targetUniverse } : {}),
        });
        if (isMounted.current) {
          setWorkspace(nextWorkspace);
          setTab("queue");
        }
      } catch {
        notify(
          "Files could not be added",
          "Check the file types, account session, and file access, then try again.",
        );
      } finally {
        mutationPending.current = false;
        if (isMounted.current) setIsMutating(false);
      }
    },
    [canStage, selectedAccount, targetUniverse, creatorId, selectedUserId, notify],
  );

  useEffect(() => {
    let isActive = true;
    let stopListening: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (!isActive) return;
        setIsDragging(
          event.payload.type === "enter" || event.payload.type === "over",
        );
        if (event.payload.type === "drop") {
          if (canStage) void stageFiles(event.payload.paths);
          else
            notify(
              "Files could not be added",
              "Select an account with a valid session and an editable workspace first.",
            );
        }
      })
      .then((stop) => {
        if (isActive) stopListening = stop;
        else stop();
      })
      .catch(() => {});
    return () => {
      isActive = false;
      stopListening?.();
    };
  }, [canStage, stageFiles, notify]);

  async function changeQueue(
    action: "clearFinished" | "retry" | "remove",
    row?: AssetRow,
  ) {
    if (!selectedUserId || workspace.isReadOnly || mutationPending.current) return;
    mutationPending.current = true;
    setIsMutating(true);
    try {
      const nextWorkspace = await changeAssetQueue(
        selectedUserId,
        action,
        row ? { rowId: row.rowId } : {},
      );
      if (isMounted.current) setWorkspace(nextWorkspace);
    } catch {
      notify(
        "Queue could not be updated",
        "The asset queue update failed. Refresh Asset Manager to check which rows remain before retrying the queue action.",
      );
    } finally {
      mutationPending.current = false;
      if (isMounted.current) setIsMutating(false);
    }
  }

  async function startUpload(rowIds: string[]) {
    if (
      !canStage ||
      !selectedAccount ||
      workspace.isUploading ||
      mutationPending.current
    )
      return;
    mutationPending.current = true;
    setIsMutating(true);
    try {
      await uploadAssets(selectedAccount.userId, rowIds);
      if (isMounted.current) setWorkspace(await listAssetWorkspace());
    } catch {
      notify(
        "Upload could not be started",
        "Couldn’t start the upload. Refresh the account and check the file types and upload permissions, then try again.",
      );
    } finally {
      mutationPending.current = false;
      if (isMounted.current) setIsMutating(false);
    }
  }

  const accountSort = useAccountSort();
  const savedGroups = useAccountGroups(true, false);
  const accountGroups = useMemo(
    () => buildInventoryAccountGroups(accounts, groupOrder, accountSort),
    [accounts, groupOrder, accountSort],
  );

  function onGroupToggle(group: string) {
    setCollapsedGroups((current) => {
      const next = new Set(current);
      if (next.has(group)) next.delete(group);
      else next.add(group);
      return next;
    });
  }
  const ownedRows = workspace.rows.filter(
    (row) => row.uploadedBy === selectedUserId,
  );
  const rows = ownedRows.filter((row) => {
    const isVisibleInTab =
      tab === "library"
        ? row.assetId !== null
        : row.state !== "approved" &&
          (row.state !== "duplicate" || row.assetId === null);
    return (
      isVisibleInTab &&
      (typeFilter === "all" || row.kind === typeFilter) &&
      `${row.displayName} ${row.assetId ?? ""} ${row.kind} ${stateLabels[row.state] ?? row.state}`
        .toLowerCase()
        .includes(search.toLowerCase())
    );
  });
  const queuedSelection = ownedRows.filter((row) => row.state === "queued" && selectedRows.has(row.rowId)).map((row) => row.rowId);
  const canUpload = canStage && !workspace.isUploading && queuedSelection.length > 0;
  const selectedAssetIds = tab === "creations" ? creations.filter((row) => selectedRows.has(`creation-${row.assetId}`)).map((row) => row.assetId) : rows.filter((row) => selectedRows.has(row.rowId) && row.assetId !== null).map((row) => row.assetId!);
  const visibleCreationRows = creations.filter((row) => `${row.name} ${row.assetId}`.toLowerCase().includes(search.toLowerCase()));
  const selectableRows = tab === "creations" ? visibleCreationRows.map((row) => `creation-${row.assetId}`) : rows.filter((row) => tab === "library" || row.state === "queued").map((row) => row.rowId);
  async function grantAccess() {
    if (!selectedUserId) return;
    await runAssetAction("Grant experience access", async () => {
      const result = await grantAssetAccess(selectedUserId, targetUniverse, selectedAssetIds);
      if (result.notice) { notify("Permissions checked; local update failed", result.notice, "warning"); return; }
      notify("Experience access checked", `${result.granted.length} of ${selectedAssetIds.length} selected assets have confirmed access for experience ${targetUniverse}. ${result.failures.length ? `Roblox refused ${result.failures.length} permission requests.` : result.granted.length < selectedAssetIds.length ? "Some permissions were not confirmed. Check Creator Dashboard." : ""}`, result.granted.length === selectedAssetIds.length ? "success" : "warning");
    });
  }
  const hasFinishedRows = ownedRows.some(
    (row) => terminalStates.has(row.state) && row.state !== "approved",
  );

  const allSelected = selectableRows.length > 0 && selectableRows.every((id) => selectedRows.has(id));
  function toggleAll() {
    setSelectedRows(allSelected ? new Set() : new Set(selectableRows));
  }
  function openTab(next: typeof tab) {
    setTab(next);
    setSelectedRows(new Set());
    setTypeFilter("all");
  }
  function retryCreators() {
    if (!selectedUserId) return;
    void listAssetCreators(selectedUserId)
      .then((groups) => { setCreatorGroups(groups); setCreatorError(null); })
      .catch((failure) => notify("Group creators unavailable", operationError(failure, "Try again later.")));
  }

  const assetLink = (assetId: number) => `https://www.roblox.com/library/${assetId}`;
  const copyEntries = (name: string, assetId: number | null): MenuEntry[] => [
    { label: "Copy name", icon: "copy", onCopy: () => copyText(name) },
    assetId !== null && { label: "Copy asset ID", icon: "copy", onCopy: () => copyText(String(assetId)) },
    assetId !== null && { label: "Copy link", icon: "link", onCopy: () => copyText(assetLink(assetId)) },
  ];
  const rowMenu = (row: AssetRow) => <div className="assets-row-actions">
    {row.canRetry && <button className="account-button" type="button" disabled={workspace.isReadOnly || isMutating || selectedAccount?.cookieExpired} onClick={() => void changeQueue("retry", row)}><Icon name="refresh" />Retry</button>}
    <ActionMenu label={`More actions for ${row.displayName}`} items={[
      (row.state === "queued" || row.state === "duplicate") && { label: "Edit details", icon: "pencil", disabled: isMutating || workspace.isUploading, onSelect: () => setQueueEdit({ rowId: row.rowId, name: row.displayName, kind: row.kind, creatorId: row.creator.kind === "group" ? String(row.creator.id) : "user" }) },
      { label: "Reveal file", icon: "folder", disabled: isMutating, onSelect: () => void runAssetAction("Open asset file location", () => revealAssetFile(row.rowId)) },
      ...copyEntries(row.displayName, row.assetId),
      row.canRemove && { label: row.state === "queued" ? "Remove from queue" : "Remove", icon: "delete", danger: true, disabled: workspace.isReadOnly || isMutating, onSelect: () => void changeQueue("remove", row) },
    ]} />
  </div>;
  const rowCheck = (id: string, name: string, disabled = false) => <input type="checkbox" aria-label={`Select ${name}`} checked={selectedRows.has(id)} onChange={() => toggleRow(id)} disabled={isMutating || disabled} />;
  const headerCheck = <th scope="col" className="assets-check"><input type="checkbox" aria-label="Select all shown" checked={allSelected} ref={(element) => { if (element) element.indeterminate = !allSelected && selectableRows.some((id) => selectedRows.has(id)); }} disabled={!selectableRows.length || isMutating} onChange={toggleAll} /></th>;
  const copyId = (assetId: number) => <CopyButton className="assets-copy" glyph="end" label={`Copy asset ID ${assetId}`} onCopy={() => copyText(String(assetId))}>{assetId}</CopyButton>;
  const rowDetail = (row: AssetRow) => [kindLabels[row.kind] ?? row.kind, formatFileSize(row.fileBytes), row.creator.kind === "group" && `Group ${row.creator.id}`].filter(Boolean).join(" - ");

  const experiencePicker = (label: string, emptyLabel: string, disabled: boolean) => <>
    <label className="assets-inline-field">{label}<Select ariaLabel={label} sizing="content" value={universeId} onChange={setUniverseId} disabled={disabled || isLoadingUniverses} options={[
      { value: "", label: isLoadingUniverses ? "Loading..." : emptyLabel },
      ...universes.map((universe) => ({ value: String(universe.id), label: universe.name })),
      { value: "manual", label: "Enter an ID..." },
    ]} /></label>
    {universeId === "manual" && <input className="settings-input assets-universe-input" inputMode="numeric" aria-label="Experience universe ID" placeholder="Universe ID" value={manualUniverseId} disabled={disabled} onChange={(event) => setManualUniverseId(event.target.value.replace(/[^0-9]/g, ""))} />}
  </>;
  const creatorPicker = <label className="assets-inline-field">Creator<Select ariaLabel="Asset creator" sizing="content" value={creatorId} onChange={setCreatorId} options={creatorOptions} disabled={!selectedAccount || isMutating} /></label>;
  const addFiles = <button type="button" className={`account-button ${selectedRows.size ? "" : "primary"}`} disabled={!canStage} onClick={() => void stageFiles()}><Icon name="add" tone="current-color" />{isMutating ? "Working..." : "Add files"}</button>;

  return (
    <>
      <div className="header-row assets-header">
        <h1 className="header-title">Asset Manager</h1>
      </div>
      <main className={`assets-page ${isDragging ? "is-dragging" : ""}`}>
        <aside
          className="inventories-accounts assets-accounts"
          aria-label="Upload accounts"
        >
          {isGroupOrderUnavailable && <p role="alert">Saved group order could not be loaded. Reopen this page to retry.</p>}
          {isAccountsLoading ? (
            <LoadingSkeleton
              layout="accounts"
              label="Loading upload accounts"
            />
          ) : (
            accountGroups.map(([name, groupAccounts], index) => {
              const isCollapsed = collapsedGroups.has(name);
              const groupId = `${groupIdPrefix}-${index}`;
              return (
                <section
                  className={`inventories-account-group ${isCollapsed ? "is-collapsed" : ""}`}
                  key={name}
                >
                  <h3>
                    <button
                      className="inventories-group-toggle"
                      type="button"
                      aria-label={name}
                      data-tip={name}
                      aria-expanded={!isCollapsed}
                      aria-controls={groupId}
                      onClick={() => onGroupToggle(name)}
                    >
                      <span className={`inventories-group-chevron ${isCollapsed ? "is-collapsed" : ""}`}>
                        <Icon name="chevron-down" />
                      </span>
                      <span className="group-marker" style={groupMarker(savedGroups, name)} aria-hidden="true" />
                      <span>{name}</span>
                      <span className="group-count">{groupAccounts.length}</span>
                    </button>
                  </h3>
                  <div id={groupId} hidden={isCollapsed}>
                    {groupAccounts.map((account) => (
                      <button
                        className={`inventories-account ${selectedUserId === account.userId ? "is-selected" : ""}`}
                        key={account.userId}
                        type="button"
                        aria-label={`Upload as ${account.alias || account.username}`}
                        data-tip={account.alias || account.username}
                        aria-pressed={selectedUserId === account.userId}
                        style={tagWash(tags, account.tagIds)}
                        onClick={() => setSelectedUserId(account.userId)}
                      >
                        <PresenceAvatar account={account} />
                        <span className="assets-account-name">
                          {account.alias || account.username}
                        </span>
                      </button>
                    ))}
                  </div>
                </section>
              );
            })
          )}
          {accountsError && (
            <div role="alert">
              <p>{accountsError}</p>
              <button className="account-button" type="button" onClick={() => setRefreshCount((current) => current + 1)}>Retry accounts</button>
            </div>
          )}
          {!isAccountsLoading && !accountsError && accounts.length === 0 && (
            <p>Add an account on the Accounts page to begin uploading.</p>
          )}
        </aside>
        <section className="assets-main" aria-label="Asset workspace">
          <div className="assets-tabs-row">
            <div className="assets-tabs" role="tablist" aria-label="Asset views" onKeyDown={(event) => {
              const index = assetTabs.findIndex(([value]) => value === tab);
              const next = event.key === "ArrowRight" ? (index + 1) % 3 : event.key === "ArrowLeft" ? (index + 2) % 3 : event.key === "Home" ? 0 : event.key === "End" ? 2 : null;
              if (next === null) return;
              event.preventDefault();
              openTab(assetTabs[next][0]);
              event.currentTarget.querySelectorAll<HTMLButtonElement>("button")[next]?.focus();
            }}>{assetTabs.map(([value, label]) => <button key={value} type="button" role="tab" tabIndex={tab === value ? 0 : -1} aria-selected={tab === value} onClick={() => openTab(value)}>{label}</button>)}</div>
            <label className="inventories-search assets-search">
              <Icon name="search" />
              <input placeholder="Search" aria-label="Search assets" value={search} onChange={(event) => setSearch(event.target.value)} />
            </label>
          </div>
          <div className="assets-toolbar">
            {tab === "queue" ? <>
              {creatorPicker}
              {experiencePicker("Grant access to", "No experience", !canStage)}
              <span className="assets-toolbar-spacer" />
              {hasFinishedRows && <button type="button" className="account-button assets-ghost" disabled={workspace.isReadOnly || isMutating} onClick={() => void changeQueue("clearFinished")}>Clear finished</button>}
              {addFiles}
            </> : tab === "library" ? <>
              <label className="assets-inline-field">Type<Select ariaLabel="Asset type" sizing="content" value={typeFilter} onChange={setTypeFilter} options={assetTypeOptions} /></label>
              <label className="assets-inline-field">View<Select ariaLabel="Library view" sizing="content" value={density} onChange={setDensity} options={[{ value: "details", label: "Details" }, { value: "compact", label: "Compact" }, { value: "icons", label: "Large icons" }]} /></label>
              <span className="assets-toolbar-spacer" />
              {density === "icons" && <button className="account-button" type="button" disabled={!selectableRows.length || isMutating} onClick={toggleAll}>{allSelected ? "Clear selection" : "Select all"}</button>}
            </> : <>
              {creatorPicker}
              <label className="assets-inline-field">Type<Select ariaLabel="Creation type" sizing="content" value={creationKind} onChange={setCreationKind} options={assetTypeOptions.filter((option) => option.value !== "all")} disabled={isMutating} /></label>
              <span className="assets-toolbar-spacer" />
              <button className="account-button" type="button" disabled={isLoadingCreations || !selectedAccount} onClick={() => setCreationRefresh((current) => current + 1)}><RefreshIcon spinning={isLoadingCreations} />Refresh</button>
            </>}
          </div>
          {creatorError && <p role="alert" className="assets-notice">{creatorError}<button className="account-button" type="button" disabled={!selectedUserId || isMutating} onClick={retryCreators}>Retry group creators</button></p>}
          {workspace.notice && (
            <p className="assets-notice" role="status">
              {workspace.notice}
            </p>
          )}
          {selectedAccount?.cookieExpired && (
            <p className="assets-notice" role="status">
              This account's session has expired. Sign in again on the Accounts
              page before adding or uploading files.
            </p>
          )}
          {universeError && (
            <p className="assets-notice" role="status">
              {universeError}
            </p>
          )}
          <div className="assets-panel">
            {tab === "creations" ? <>
              <table className="assets-table"><caption className="sr-only">Creations on Roblox for the selected account or group</caption><thead><tr>{headerCheck}<th scope="col">Name</th><th scope="col">Asset ID</th><th scope="col" className="assets-secondary-column">Updated</th><th scope="col" className="assets-menu-column"><span className="sr-only">Actions</span></th></tr></thead><tbody>
                {creationsError && <tr><td colSpan={5}><div role="alert"><p className="selectable-text">{creationsError}</p><button className="account-button" type="button" disabled={isLoadingCreations} onClick={() => nextCursor ? void loadMoreCreations() : setCreationRefresh((current) => current + 1)}>Retry creations</button></div></td></tr>}
                {visibleCreationRows.map((row) => <tr key={row.assetId} aria-selected={selectedRows.has(`creation-${row.assetId}`)}>
                  <td className="assets-check">{rowCheck(`creation-${row.assetId}`, row.name)}</td>
                  <td><div className="asset-creation-name">{row.thumbnailUrl ? <img className="asset-creation-thumbnail" src={row.thumbnailUrl} alt="" /> : <Icon name={assetTypeIcons[row.kind] ?? "folder"} />}<span><strong>{row.name}</strong><small>{kindLabels[row.kind] ?? row.kind}</small></span></div></td>
                  <td>{copyId(row.assetId)}</td>
                  <td className="assets-secondary-column">{row.updatedAt ? new Date(row.updatedAt).toLocaleDateString() : "Unknown"}</td>
                  <td className="assets-menu-column"><ActionMenu label={`More actions for ${row.name}`} items={copyEntries(row.name, row.assetId)} /></td>
                </tr>)}
                {isLoadingCreations && <tr><td colSpan={5}><LoadingSkeleton layout="results" label="Loading creations" /></td></tr>}
                {!isLoadingCreations && !creationsError && visibleCreationRows.length === 0 && <tr><td colSpan={5}>{selectedAccount ? "No matching creations." : "Select an account to browse its creations."}</td></tr>}
              </tbody></table>
              {nextCursor && <button className="account-button assets-load-more" type="button" disabled={isLoadingCreations} onClick={() => void loadMoreCreations()}>{isLoadingCreations ? "Loading..." : "Load more"}</button>}
            </> : isLoading ? (
              <LoadingSkeleton layout={tab === "library" && density === "icons" ? "inventory-grid" : "results"} label="Loading assets" />
            ) : error ? (
              <div className="assets-empty" role="alert">
                <h2>Asset workspace unavailable</h2>
                <p>{error}</p>
                <button type="button" className="account-button" onClick={() => setRefreshCount((current) => current + 1)}>Retry</button>
              </div>
            ) : rows.length === 0 ? (
              <div className="assets-empty">
                <h2>{search || typeFilter !== "all" ? "No matching assets" : tab === "queue" ? "Nothing queued" : "Nothing uploaded yet"}</h2>
                <p>{search || typeFilter !== "all" ? "Try a different search or type." : tab === "queue" ? "Drop files on the window, or use Add files." : "Assets you upload with RM appear here."}</p>
              </div>
            ) : tab === "library" && density === "icons" ? (
              <div className="assets-library-grid" aria-label="Uploaded assets">
                {rows.map((row) => (
                  <article className="assets-library-item" key={row.rowId} aria-selected={selectedRows.has(row.rowId)}>
                    <div className="assets-library-top">{rowCheck(row.rowId, row.displayName)}{rowMenu(row)}</div>
                    <div className="assets-file-preview" aria-label={`${row.kind} file type icon`}>
                      <Icon name={assetTypeIcons[row.kind] ?? "folder"} />
                    </div>
                    <strong className="assets-library-name">{row.displayName}</strong>
                    <span className="assets-status" data-state={row.state}>{stateLabels[row.state] ?? row.state}</span>
                    {row.message && <small className="selectable-text">{row.message}</small>}
                    {row.assetId !== null && copyId(row.assetId)}
                  </article>
                ))}
              </div>
            ) : (
              <table className={`assets-table ${density === "compact" && tab === "library" ? "is-compact" : ""}`}>
                <thead><tr>
                  {headerCheck}
                  <th scope="col">Name</th>
                  {tab === "library" && <><th scope="col">Asset ID</th><th scope="col" className="assets-secondary-column">Access</th></>}
                  <th scope="col">Status</th>
                  <th scope="col" className="assets-menu-column"><span className="sr-only">Actions</span></th>
                </tr></thead>
                <tbody>
                  {rows.map((row) => (
                    <tr key={row.rowId} aria-selected={selectedRows.has(row.rowId)}>
                      <td className="assets-check">{rowCheck(row.rowId, row.displayName, tab === "queue" && row.state !== "queued")}</td>
                      <td>
                        <strong>{row.displayName}</strong>
                        <small>{rowDetail(row)}</small>
                        {row.message && <small className="selectable-text">{row.message}</small>}
                      </td>
                      {tab === "library" && <>
                        <td>{row.assetId !== null ? copyId(row.assetId) : "-"}</td>
                        <td className="assets-secondary-column">{row.grantedUniverses.length ? row.grantedUniverses.join(", ") : "None"}</td>
                      </>}
                      <td><span className="assets-status" data-state={row.state}>{stateLabels[row.state] ?? row.state}</span></td>
                      <td className="assets-menu-column">{rowMenu(row)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
          <Collapse open={selectedRows.size > 0}>
            <div className="assets-selection-bar">
              <strong role="status">{selectedRows.size} selected</strong>
              <button className="account-button assets-ghost" type="button" onClick={() => setSelectedRows(new Set())}>Clear</button>
              <span className="assets-toolbar-spacer" />
              {tab === "queue"
                ? <button type="button" className="account-button primary" disabled={!canUpload} onClick={() => setUploadConfirmation(queuedSelection)}><Icon name="upload" tone="current-color" />{workspace.isUploading ? "Uploading..." : "Upload"}</button>
                : <>
                  <CopyButton label="Copy selected IDs" disabled={!selectedAssetIds.length || isMutating} onCopy={() => copyText(selectedAssetIds.join(", "))}>Copy IDs</CopyButton>
                  {experiencePicker("Experience", "Choose one", isMutating)}
                  <button className="account-button primary" type="button" disabled={!selectedAssetIds.length || isMutating || !targetUniverse} onClick={() => void grantAccess()}><Icon name="check" tone="current-color" />Grant access</button>
                </>}
            </div>
          </Collapse>
          {isDragging && (
            <div className="assets-drop-overlay" role="status">
              {canStage
                ? "Drop files to add to the import queue"
                : "Select an account with a valid session first"}
            </div>
          )}
        </section>
      </main>
      {queueEdit && <Popup className="confirm-modal" backdropClassName="confirm-modal-backdrop" labelledBy="queue-edit-title" onClose={() => { if (!isMutating) setQueueEdit(null); }}><DialogHeader id="queue-edit-title" title="Edit queued asset" /><label className="settings-stack">Name<input className="settings-input" aria-label="Queued asset name" value={queueEdit.name} maxLength={100} disabled={isMutating} onChange={(event) => setQueueEdit({ ...queueEdit, name: event.target.value })} /></label><label className="settings-stack">Type<Select ariaLabel="Queued asset type" value={queueEdit.kind} onChange={(kind) => setQueueEdit({ ...queueEdit, kind })} options={assetTypeOptions.filter((option) => option.value !== "all")} disabled={isMutating} /></label><label className="settings-stack">Creator<Select ariaLabel="Queued asset creator" value={queueEdit.creatorId} onChange={(creatorId) => setQueueEdit({ ...queueEdit, creatorId })} options={creatorOptions} disabled={isMutating} /></label><p>Changing type does not convert the file's contents. Roblox must support the selected type and source file.</p><DialogActions><button className="account-button" type="button" disabled={isMutating} onClick={() => setQueueEdit(null)}>Cancel</button><button className="account-button primary" type="button" disabled={isMutating || !queueEdit.name.trim()} onClick={() => void saveQueueEdit()}>{isMutating ? "Saving..." : "Save changes"}</button></DialogActions></Popup>}
      {uploadConfirmation && <ConfirmModal title="Upload selected assets?" message={<><p>This creates permanent assets under the listed creators and submits them to Roblox moderation. Only these {uploadConfirmation.length} selected rows will be uploaded.</p><ul className="assets-upload-summary">{ownedRows.filter((row) => uploadConfirmation.includes(row.rowId)).map((row) => <li key={row.rowId}>{row.displayName} - {row.kind} - {row.creator.kind === "group" ? "Group" : "Account"} {row.creator.id}</li>)}</ul></>} confirmLabel="Upload selected assets" confirmIcon="upload" onConfirm={() => { const rows = uploadConfirmation; setUploadConfirmation(null); void startUpload(rows); }} onCancel={() => setUploadConfirmation(null)} />}
      {toast && <Toast item={toast} onDismiss={() => setToast(null)} />}
    </>
  );
}
