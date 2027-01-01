import { disabledIds, enabledIds, launchSelection } from "./lib/primaryAccount";
import { CopyButton, RefreshIcon } from "./components/Feedback";
import { LoadingSkeleton } from "./components/LoadingSkeleton";
import { InfoTip } from "./components/InfoTip";
import { TagSigns } from "./components/TagSigns";
import { useEffect, useMemo, useState } from "react";
import {
  launchLaunchPreset,
  listAccounts,
  listLaunchPresets,
  openPresetsFolder,
  removeLaunchPreset,
  saveLaunchPreset,
  updateLaunchPreset,
  type AccountSummary,
  type LaunchPresetOverrides,
  type LaunchPresetSummary,
} from "./lib/ipc";
import { Toast, ToastStack, type ToastItem } from "./components/Toast";
import { launchStarted } from "./lib/plural";
import { ConfirmModal } from "./components/ConfirmModal";
import { ActionMenu } from "./components/ActionMenu";
import { AccountPicker } from "./components/AccountPicker";
import { Icon } from "./components/Icon";
import { PageActions, ToolbarGroup } from "./components/Toolbar";
import { SortMenu } from "./components/SortMenu";
import { Popup } from "./components/Popup";
import Select from "./components/Select";
import { listen } from "@tauri-apps/api/event";
import { TagPicker } from "./components/TagPicker";
import { matchesTags } from "./lib/accountTags";
import { listAccountTags, operationError, type AccountTag } from "./lib/ipc";

type PresetSort = "custom" | "name" | "recent";
type OverrideChoice = "inherit" | "enabled" | "disabled";
const overrideOptions = [
  { value: "inherit", label: "Use Settings" },
  { value: "enabled", label: "On" },
  { value: "disabled", label: "Off" },
];

function overrideChoice(value: boolean | null): OverrideChoice {
  return value === null ? "inherit" : value ? "enabled" : "disabled";
}

function overrideValue(value: OverrideChoice): boolean | null {
  return value === "inherit" ? null : value === "enabled";
}

function presetOverrides(privacyMode: OverrideChoice, multiInstanceEnabled: OverrideChoice, autoArrangeWindows: OverrideChoice): LaunchPresetOverrides {
  return {
    privacyMode: overrideValue(privacyMode),
    multiInstanceEnabled: overrideValue(multiInstanceEnabled),
    autoArrangeWindows: overrideValue(autoArrangeWindows),
  };
}

function CopyChip({ value, label, onCopy }: { value: string; label: string; onCopy: (value: string) => Promise<boolean> }) {
  return (
    <CopyButton className="preset-copy-chip" glyph="end" label={`Copy ${label}`} tip="Copy" onCopy={() => onCopy(value)}>
      <span className="preset-copy-chip-value">{value}</span>
    </CopyButton>
  );
}

function PresetDetails({
  preset,
  onCopy,
}: {
  preset: LaunchPresetSummary;
  onCopy: (value: string) => Promise<boolean>;
}) {
  return (
    <div className="preset-details">
      <span>Place ID</span>
      <CopyChip value={String(preset.placeId)} label="place ID" onCopy={onCopy} />
      {preset.jobId && (
        <>
          <span className="preset-detail-separator">-</span>
          <span>Job ID</span>
          <CopyChip value={preset.jobId} label="job ID" onCopy={onCopy} />
        </>
      )}
      {preset.data && (
        <>
          <span className="preset-detail-separator">-</span>
          <CopyChip value={preset.data} label="launch data" onCopy={onCopy} />
        </>
      )}
    </div>
  );
}

export function PresetsPage({
  selectedIds,
  onNavigateAccounts,
}: {
  selectedIds: Set<number>;
  onNavigateAccounts: () => void;
}) {
  const [presets, setPresets] = useState<LaunchPresetSummary[]>([]);
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [tags, setTags] = useState<AccountTag[]>([]);
  const [tagError, setTagError] = useState<string | null>(null);
  const [tagLoading, setTagLoading] = useState(true);
  const [tagIds, setTagIds] = useState<string[]>([]);
  const [privacyOverride, setPrivacyOverride] = useState<OverrideChoice>("inherit");
  const [multiInstanceOverride, setMultiInstanceOverride] = useState<OverrideChoice>("inherit");
  const [tilingOverride, setTilingOverride] = useState<OverrideChoice>("inherit");
  const [editTagIds, setEditTagIds] = useState<string[]>([]);
  const [isAccountsLoading, setIsAccountsLoading] = useState(true);
  const [presetAccounts, setPresetAccounts] = useState<
    Record<number, Set<number>>
  >({});
  // a disabled account cannot be launched, so it also leaves any stored selection;
  // an explicitly empty selection stays empty rather than falling back to the primary
  useEffect(() => {
    setPresetAccounts((current) => {
      let changed = false;
      const next: Record<number, Set<number>> = {};
      for (const [index, ids] of Object.entries(current)) {
        const kept = enabledIds(accounts, ids);
        if (kept.length !== ids.size) changed = true;
        next[Number(index)] = kept.length === ids.size ? ids : new Set(kept);
      }
      return changed ? next : current;
    });
  }, [accounts]);
  const [name, setName] = useState("");
  const [placeId, setPlaceId] = useState("");
  const [jobId, setJobId] = useState("");
  const [data, setData] = useState("");
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<PresetSort>("custom");
  const [descending, setDescending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // for the open edit or delete dialog, which covers the page's own error
  const [dialogError, setDialogError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [showCreate, setShowCreate] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [launchNotice, setLaunchNotice] = useState<ToastItem | null>(null);
  const [launchingIndex, setLaunchingIndex] = useState<number | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<LaunchPresetSummary | null>(
    null,
  );
  const [editTarget, setEditTarget] = useState<LaunchPresetSummary | null>(
    null,
  );
  const [editName, setEditName] = useState("");
  const [editPlaceId, setEditPlaceId] = useState("");
  const [editJobId, setEditJobId] = useState("");
  const [editData, setEditData] = useState("");
  const [editPrivacyOverride, setEditPrivacyOverride] = useState<OverrideChoice>("inherit");
  const [editMultiInstanceOverride, setEditMultiInstanceOverride] = useState<OverrideChoice>("inherit");
  const [editTilingOverride, setEditTilingOverride] = useState<OverrideChoice>("inherit");
  const [editSaving, setEditSaving] = useState(false);
  const [openPicker, setOpenPicker] = useState<number | null>(null);

  async function reload() {
    setLoading(true);
    try {
      setPresets(await listLaunchPresets());
      setError(null);
    } catch {
      setError("Saved launch presets could not be loaded. Reopen this workspace to retry; no saved presets were changed.");
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void reload();
    void listAccounts()
      .then(setAccounts)
      .catch(() => { setAccounts([]); setError("Accounts could not be loaded. Unlock accounts and reopen Presets to retry."); })
      .finally(() => setIsAccountsLoading(false));
  }, []);

  useEffect(() => {
    let active = true;
    const stops: (() => void)[] = [];
    void listAccountTags().then(snapshot => { if(active) setTags(snapshot.tags); }).catch(() => { if(active) setTagError("Account tags could not be loaded. Unlock accounts and reopen Presets to retry."); }).finally(() => { if(active) setTagLoading(false); });
    for (const promise of [
      listen<AccountTag[]>("account-tags-updated", event => { if(active) { setTags(event.payload); setTagError(null); setTagLoading(false); } }),
      listen<AccountSummary[]>("accounts-updated", event => { if(active) setAccounts(event.payload); }),
    ]) void promise.then(stop => { if(active) stops.push(stop); else stop(); }).catch(() => { if(active) setTagError("Live account tags could not be connected. Reopen Presets to retry."); });
    return () => { active=false; stops.forEach(stop => stop()); };
  }, []);


  const visiblePresets = useMemo(() => {
    const query = search.trim().toLowerCase();
    const filtered = presets.filter((preset) =>
      `${preset.name} ${preset.placeId} ${preset.jobId ?? ""} ${preset.data ?? ""}`
        .toLowerCase()
        .includes(query),
    );
    return [...filtered].sort((left, right) => {
      if (sort === "name") return left.name.localeCompare(right.name);
      return left.index - right.index;
    });
  }, [presets, search, sort]);

  const orderedPresets = descending
    ? [...visiblePresets].reverse()
    : visiblePresets;

  function getPlaceId(value: string) {
    const parsed = Number.parseInt(value.trim(), 10);
    return Number.isSafeInteger(parsed) && parsed > 0 ? parsed : null;
  }

  async function addPreset() {
    const parsedPlaceId = getPlaceId(placeId);
    if (!name.trim() || parsedPlaceId === null) return;
    setSaving(true);
    setError(null);
    try {
      await saveLaunchPreset(name.trim(), parsedPlaceId, jobId, data, tagIds, presetOverrides(privacyOverride, multiInstanceOverride, tilingOverride));
      setName("");
      setPlaceId("");
      setJobId("");
      setData("");
      setTagIds([]);
      setPrivacyOverride("inherit");
      setMultiInstanceOverride("inherit");
      setTilingOverride("inherit");
      setShowCreate(false);
      await reload();
    } catch (reason) {
      setError(
        operationError(reason, "The launch preset could not be saved. Check its name and positive numeric Place ID, then retry."),
      );
    } finally {
      setSaving(false);
    }
  }

  /** Enabled accounts a tag preset launches, which is how RM chooses them too. */
  function accountsMatching(presetTagIds: string[]) {
    return accounts.filter((account) => !account.isDisabled && matchesTags(account.tagIds, presetTagIds));
  }

  async function launchPreset(preset: LaunchPresetSummary) {
    const selectedAccountIds = enabledIds(accounts, presetAccounts[preset.index] ?? launchSelection(accounts, selectedIds));
    if (!selectedAccountIds.length && !preset.tagIds.length) return;
    setLaunchingIndex(preset.index);
    setError(null);
    try {
      await launchLaunchPreset(preset.index, selectedAccountIds);
      setLaunchNotice({ id: Date.now(), message: launchStarted(preset.tagIds.length ? accountsMatching(preset.tagIds).length : selectedAccountIds.length), kind: "success", duration: "standard" });
    } catch (reason) {
      setError(
        operationError(reason, "Some accounts couldn’t launch. Refresh them and check the game. Check Instances before retrying; some may already be running."),
      );
    } finally {
      setLaunchingIndex(null);
    }
  }

  async function confirmDelete() {
    if (!deleteTarget) return;
    setDeleting(true);
    setDialogError(null);
    try {
      await removeLaunchPreset(deleteTarget.index);
      setPresetAccounts({});
      setDeleteTarget(null);
      await reload();
    } catch (reason) {
      setDialogError(operationError(reason, "The saved preset could not be removed. Refresh the preset list before trying to delete it again."));
    } finally {
      setDeleting(false);
    }
  }

  function openEdit(preset: LaunchPresetSummary) {
    setDialogError(null);
    setEditTagIds(preset.tagIds);
    setEditTarget(preset);
    setEditName(preset.name);
    setEditPlaceId(String(preset.placeId));
    setEditJobId(preset.jobId ?? "");
    setEditData(preset.data ?? "");
    setEditPrivacyOverride(overrideChoice(preset.privacyMode));
    setEditMultiInstanceOverride(overrideChoice(preset.multiInstanceEnabled));
    setEditTilingOverride(overrideChoice(preset.autoArrangeWindows));
  }

  async function saveEdit() {
    if (!editTarget || !editName.trim()) return;
    const parsedPlaceId = getPlaceId(editPlaceId);
    if (parsedPlaceId === null) return;
    setEditSaving(true);
    setDialogError(null);
    try {
      const updated = await updateLaunchPreset(
        editTarget.index,
        editName.trim(),
        parsedPlaceId,
        editJobId,
        editData,
        editTagIds,
        presetOverrides(editPrivacyOverride, editMultiInstanceOverride, editTilingOverride),
      );
      setPresets((current) =>
        current.map((preset) =>
          preset.index === updated.index ? updated : preset,
        ),
      );
      setEditTarget(null);
    } catch (reason) {
      setDialogError(
        operationError(reason, "The preset edits could not be saved. Check the name and Place ID; your draft is still available in the editor."),
      );
    } finally {
      setEditSaving(false);
    }
  }

  async function copyValue(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      return true;
    } catch {
      setError("The preset value could not be copied to the clipboard. Check clipboard access and retry the copy button.");
      return false;
    }
  }

  return (
    <>
      <div className="header-row">
        <h1 className="header-title">Presets</h1>
        <PageActions><ToolbarGroup label="Preset tools"><button className="account-button" type="button" disabled={loading || saving || deleting || editSaving} onClick={() => void reload()}><RefreshIcon spinning={loading} />Refresh</button><button className="account-button" type="button" disabled={saving} aria-expanded={showCreate} onClick={() => setShowCreate(current => !current)}><Icon name={showCreate ? "close" : "add"} />{showCreate ? "Close form" : "New preset"}</button></ToolbarGroup></PageActions>
      </div>
      <main className="presets-page">
        {showCreate && <section className="preset-card" aria-labelledby="new-preset">
          <div className="preset-card-head">
            <h2 id="new-preset">New preset</h2>
            <button
              className="account-button preset-folder-button"
              type="button"
              aria-label="Open presets folder"
              data-tip="Open presets folder"
              onClick={() => void openPresetsFolder()}
            >
              <Icon name="folder" />
              <span className="preset-folder-button-label">Open folder</span>
            </button>
          </div>
          <div className="preset-form">
            <label>
              <span>Name</span>
              <input
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder="e.g. Adopt Me"
                maxLength={80}
              />
            </label>
            <label>
              <span>Place ID</span>
              <input
                value={placeId}
                onChange={(event) => setPlaceId(event.target.value)}
                placeholder="e.g. 920587237"
                inputMode="numeric"
              />
            </label>
            <label>
              <span>Job ID (optional)</span>
              <input
                value={jobId}
                onChange={(event) => setJobId(event.target.value)}
                placeholder="Joins one exact server"
              />
            </label>
            <label>
              <span>Data (optional)</span>
              <input
                value={data}
                onChange={(event) => setData(event.target.value)}
                placeholder="e.g. ?vip=true"
              />
            </label>
          </div>
          <div className="preset-tag-target preset-tag-form"><span>Target tags <InfoTip text="Matching any saved tag selects accounts at launch time. Leave empty to use the account picker. Renaming tags preserves targets; deleted tags must be replaced before launching." /></span><TagPicker tags={tags} selected={tagIds} onChange={setTagIds} disabled={saving || tagLoading || !!tagError} label="new preset" /></div>
          <details className="preset-advanced">
            <summary>Advanced</summary>
            <p>Use Settings keeps each current global launch option.</p>
            <div className="preset-advanced-fields">
              <label><span>Privacy mode</span><Select ariaLabel="Preset privacy mode" value={privacyOverride} options={overrideOptions} disabled={saving} onChange={value=>setPrivacyOverride(value as OverrideChoice)} /></label>
              <label><span>Multi-instance</span><Select ariaLabel="Preset multi-instance" value={multiInstanceOverride} options={overrideOptions} disabled={saving} onChange={value=>setMultiInstanceOverride(value as OverrideChoice)} /></label>
              <label><span>Auto-arrange windows</span><Select ariaLabel="Preset auto-arrange windows" value={tilingOverride} options={overrideOptions} disabled={saving} onChange={value=>setTilingOverride(value as OverrideChoice)} /></label>
            </div>
          </details>
          <div className="preset-form-actions">
            <button
              className="account-button primary"
              type="button"
              disabled={saving || !name.trim() || getPlaceId(placeId) === null}
              onClick={() => void addPreset()}
            >
              <Icon name="add" />
              {saving ? "Adding..." : "Add preset"}
            </button>
          </div>
        </section>}

        <section className="preset-card" aria-labelledby="saved-presets">
          <div className="preset-card-head"><h2 id="saved-presets">Saved presets ({presets.length})</h2></div>
          {(error || tagError) && (
            <p className="preset-error" role="alert">
              {error || tagError}
            </p>
          )}
          <div className="preset-toolbar">
            <label className="preset-search">
              <Icon name="search" />
              <input
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                placeholder="Search saved presets"
              />
            </label>
            <SortMenu label="Sort presets" value={sort} options={[{ value: "custom", label: "Custom" }, { value: "name", label: "Name" }, { value: "recent", label: "Recently added" }]} descending={descending} onChange={setSort} onDescendingChange={setDescending} />
          </div>

          {loading ? (
            <LoadingSkeleton layout="presets" label="Loading presets" />
          ) : orderedPresets.length === 0 ? (
            <div className="account-empty-inline preset-empty">
              <Icon name="game" />
              <strong>{search.trim() ? "No matching presets" : "No presets yet"}</strong>
              <span>{search.trim() ? "Try another search term." : "Choose New preset to save a game and launch targets."}</span>
            </div>
          ) : (
            <div className="preset-rows">
              {orderedPresets.map((preset) => {
                const selectedAccountIds =
                  presetAccounts[preset.index] ?? launchSelection(accounts, selectedIds);
                return (
                  <div className="preset-row" key={preset.index}>
                    <span className="preset-thumb">
                      {preset.iconUrl ? (
                        <img src={preset.iconUrl} alt="" />
                      ) : (
                        <Icon name="game" />
                      )}
                    </span>
                    <div className="preset-info">
                      <strong>{preset.name}</strong>
                      <PresetDetails
                        preset={preset}
                        onCopy={copyValue}
                      />
                    </div>
                    {preset.tagIds.length > 0 ? <div className="preset-tag-target" data-tip={preset.tagIds.map(id => tags.find(tag => tag.id === id)?.name ?? "Missing tag").join(", ")}>
                      <span className="preset-tag-summary tag-chip"><TagSigns tags={preset.tagIds.flatMap(id => tags.filter(tag => tag.id === id))} />{preset.tagIds.length} {preset.tagIds.length === 1 ? "tag" : "tags"}</span>
                      <span>{accountsMatching(preset.tagIds).length} matching accounts</span>
                    </div> : <AccountPicker
                      accounts={accounts}
                      isLoading={isAccountsLoading}
                      mode="multiple"
                      showAllAccounts
                      open={openPicker === preset.index}
                      onOpenChange={(open) =>
                        setOpenPicker(open ? preset.index : null)
                      }
                      selectedIds={selectedAccountIds}
                      disabledAccountIds={disabledIds(accounts)}
                      onSelectedIdsChange={(ids) =>
                        setPresetAccounts((current) => ({
                          ...current,
                          [preset.index]: ids,
                        }))
                      }
                      showManageAccounts
                      onManageAccounts={onNavigateAccounts}
                      className="preset-account-picker"
                    />}
                    <div className="preset-actions">
                      <button
                        className={`account-button ${selectedAccountIds.size ? "primary" : ""}`}
                        type="button"
                        disabled={
                          (!enabledIds(accounts, selectedAccountIds).length && !preset.tagIds.length) || launchingIndex !== null || loading || deleting || editSaving || saving
                        }
                        onClick={() => void launchPreset(preset)}
                      >
                        <Icon name="launch" />
                        {launchingIndex === preset.index ? "Launching..." : "Launch"}
                      </button>
                      <div className="preset-menu-anchor">
                        <ActionMenu
                          label={`More actions for ${preset.name}`}
                          items={[
                            { label: "Copy place ID", icon: "copy", onCopy: () => copyValue(String(preset.placeId)) },
                            { label: "Edit", icon: "edit", onSelect: () => openEdit(preset) },
                            { label: "Delete", icon: "delete", danger: true, onSelect: () => { setDialogError(null); setDeleteTarget(preset); } },
                          ]}
                        />
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </main>

      <ToastStack>
        {launchNotice && <Toast key={launchNotice.id} item={launchNotice} placement="stack" onDismiss={() => setLaunchNotice(null)} />}
      </ToastStack>
      {deleteTarget && (
        <ConfirmModal destructive
          title="Delete preset?"
          message={
            <>
              This will permanently remove <strong>{deleteTarget.name}</strong>.
              {dialogError && <p className="preset-error" role="alert">{dialogError}</p>}
            </>
          }
          confirmLabel={deleting ? "Deleting..." : "Delete"}
          confirmDisabled={deleting}
          busy={deleting}
          onConfirm={() => void confirmDelete()}
          onCancel={() => {
            if (!deleting) setDeleteTarget(null);
          }}
        />
      )}

      {editTarget && (
        <Popup
          className="add-account-modal preset-edit-modal"
          backdropClassName="add-account-modal-backdrop"
          onClose={() => {
            if (!editSaving) setEditTarget(null);
          }}
          closeOnBackdrop
          labelledBy="edit-preset-title"
          busy={editSaving}
        >
          <div className="add-account-modal-header">
            <div>
              <h2 id="edit-preset-title">Edit preset</h2>
              <p>Update the saved launch details.</p>
            </div>
            <button
              className="icon-button"
              type="button"
              aria-label="Close edit dialog"
              data-tip="Close"
              disabled={editSaving}
              onClick={() => setEditTarget(null)}
            >
              <Icon name="close" />
            </button>
          </div>
          <div className="add-account-modal-body preset-edit-fields">
            <label htmlFor="preset-edit-name">Name</label>
            <input
              id="preset-edit-name"
              value={editName}
              onChange={(event) => setEditName(event.target.value)}
              maxLength={80}
              autoComplete="off"
            />
            <label htmlFor="preset-edit-place-id">Place ID</label>
            <input
              id="preset-edit-place-id"
              value={editPlaceId}
              onChange={(event) => setEditPlaceId(event.target.value)}
              inputMode="numeric"
              autoComplete="off"
            />
            <label htmlFor="preset-edit-job-id">Job ID (optional)</label>
            <input
              id="preset-edit-job-id"
              value={editJobId}
              onChange={(event) => setEditJobId(event.target.value)}
              autoComplete="off"
            />
            <label htmlFor="preset-edit-data">Data (optional)</label>
            <input
              id="preset-edit-data"
              value={editData}
              onChange={(event) => setEditData(event.target.value)}
              autoComplete="off"
            />
            <span>Target tags (optional)</span><TagPicker tags={tags} selected={editTagIds} onChange={setEditTagIds} disabled={editSaving || tagLoading || !!tagError} label="edited preset" />
            <details className="preset-advanced preset-advanced-edit">
              <summary>Advanced</summary>
              <p>Use Settings keeps each current global launch option.</p>
              <div className="preset-advanced-fields">
                <label><span>Privacy mode</span><Select ariaLabel="Edited preset privacy mode" value={editPrivacyOverride} options={overrideOptions} disabled={editSaving} onChange={value=>setEditPrivacyOverride(value as OverrideChoice)} /></label>
                <label><span>Multi-instance</span><Select ariaLabel="Edited preset multi-instance" value={editMultiInstanceOverride} options={overrideOptions} disabled={editSaving} onChange={value=>setEditMultiInstanceOverride(value as OverrideChoice)} /></label>
                <label><span>Auto-arrange windows</span><Select ariaLabel="Edited preset auto-arrange windows" value={editTilingOverride} options={overrideOptions} disabled={editSaving} onChange={value=>setEditTilingOverride(value as OverrideChoice)} /></label>
              </div>
            </details>
            {dialogError && <p className="preset-error preset-edit-error" role="alert">{dialogError}</p>}
            <button
              className="account-button primary"
              type="button"
              disabled={editSaving || !editName.trim() || getPlaceId(editPlaceId) === null}
              onClick={() => void saveEdit()}
            >
              <Icon name="save" />
              {editSaving ? "Saving..." : "Save changes"}
            </button>
          </div>
        </Popup>
      )}
    </>
  );
}
