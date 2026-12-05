import { useAccountUpdates } from "./hooks/useAccountUpdates";
import { LoadingSkeleton } from "./components/LoadingSkeleton";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useWorkspaceActive } from "./hooks/useWorkspaceActive";
import {
  changeGroupMembership,
  listAccounts,
  loadGroup,
  openGroupChallenge,
  searchGroups,
  type AccountSummary,
  type GroupInfo,
  type GroupMembership,
  type GroupSearchResult,
  type GroupWorkspace,
} from "./lib/ipc";
import { AccountAvatar } from "./components/AccountAvatar";
import { AccountPicker } from "./components/AccountPicker";
import { GroupAnnouncements } from "./components/GroupAnnouncements";
import { GroupForums } from "./components/GroupForums";
import Select from "./components/Select";
import { Icon } from "./components/Icon";

type GroupMode = "name" | "id";
type GroupTab = "about" | "announcements" | "forums";

const groupTabs: { id: GroupTab; label: string; icon: string }[] = [
  { id: "about", label: "About", icon: "groups" },
  { id: "announcements", label: "Announcements", icon: "megaphone" },
  { id: "forums", label: "Forums", icon: "message-square" },
];

type GroupsPageProps = {
  requestedGroup?: {id:number;name:string;request:number}|null;
  selectedIds: Set<number>;
  setSelectedIds: (ids: Set<number>) => void;
  onNavigateAccounts: () => void;
};

function formatDate(value: string | null) {
  if (!value) return "";
  const date = new Date(value);
  return Number.isNaN(date.valueOf()) ? value : date.toLocaleDateString();
}

function GroupIdentity({
  group,
  iconDataUrl,
}: {
  group: GroupInfo;
  iconDataUrl: string | null;
}) {
  const [iconFailed, setIconFailed] = useState(false);

  return (
    <section className="groups-card">
      <div className="groups-identity">
        <span className="groups-avatar-large">
          {iconDataUrl && !iconFailed ? (
            <img src={iconDataUrl} alt="" onError={() => setIconFailed(true)} />
          ) : (
            group.name.slice(0, 1).toUpperCase()
          )}
        </span>
        <div>
          <div className="groups-name-row">
            <strong>{group.name}</strong>
            {group.hasVerifiedBadge && (
              <span
                className="groups-verified"
                data-tip="Verified group"
                aria-label="Verified group"
              >
                <img src="/icons/verification.svg" alt="" />
              </span>
            )}
          </div>
          <span className="groups-data selectable-text">Group ID: {group.id}</span>
        </div>
      </div>
      <div className="groups-chip-row">
        <span className="groups-stat-chip">
          <Icon name="groups" />
          <b>{group.memberCount.toLocaleString()}</b> members
        </span>
        {group.owner && (
          <span className="groups-stat-chip">
            <Icon name="crown" />
            Owned by <b>{group.owner.displayName || group.owner.username}</b>
          </span>
        )}
      </div>
      <div className="groups-chip-row">
        <span
          className={`groups-status-pill ${
            group.publicEntryAllowed ? "is-allowed" : "is-restricted"
          }`}
        >
          <Icon
            name={group.publicEntryAllowed ? "check" : "close"}
            tone="current-color"
          />
          {group.publicEntryAllowed
            ? "Public entry allowed"
            : "Allow join only"}
        </span>
        <span
          className={`groups-status-pill ${
            group.hasSocialModules ? "is-allowed" : "is-restricted"
          }`}
        >
          <Icon
            name={group.hasSocialModules ? "globe" : "globe-off"}
            tone="current-color"
          />
          {group.hasSocialModules ? "Social links enabled" : "No social links"}
        </span>
      </div>
    </section>
  );
}

function GroupTabs({ tab, onChange }: { tab: GroupTab; onChange: (tab: GroupTab) => void }) {
  function move(event: KeyboardEvent<HTMLDivElement>) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const index = groupTabs.findIndex((item) => item.id === tab);
    const next = groupTabs[(index + step + groupTabs.length) % groupTabs.length];
    onChange(next.id);
    event.currentTarget.querySelector<HTMLButtonElement>(`#group-tab-${next.id}`)?.focus();
  }
  return (
    <div className="community-tabs" role="tablist" aria-label="Community sections" onKeyDown={move}>
      {groupTabs.map((item) => (
        <button
          key={item.id}
          id={`group-tab-${item.id}`}
          type="button"
          role="tab"
          aria-selected={tab === item.id}
          aria-controls={`group-panel-${item.id}`}
          tabIndex={tab === item.id ? 0 : -1}
          className={tab === item.id ? "is-active" : ""}
          onClick={() => onChange(item.id)}
        >
          <Icon name={item.icon} />
          {item.label}
        </button>
      ))}
    </div>
  );
}

function EmptyCard({
  icon,
  title,
  message,
}: {
  icon: string;
  title: string;
  message: string;
}) {
  return (
    <div className="groups-empty-inline">
      <Icon name={icon} />
      <div className="groups-empty-title">{title}</div>
      <div>{message}</div>
    </div>
  );
}

function MembershipStatus({
  membership,
  loading,
}: {
  membership?: GroupMembership;
  loading: boolean;
}) {
  if (loading) return <span className="groups-data">Checking...</span>;
  if (!membership)
    return <span className="groups-data">No membership data</span>;
  if (!membership.joined)
    return <span className="groups-data">Not a member</span>;
  return (
    <span className="groups-status-text">
      {membership.roleName || "Member"} - rank {membership.roleRank}
    </span>
  );
}

export function GroupsPage({
  selectedIds,
  setSelectedIds,
  onNavigateAccounts,
  requestedGroup,
}: GroupsPageProps) {
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [isAccountsLoading, setIsAccountsLoading] = useState(true);
  const [mode, setMode] = useState<GroupMode>("name");
  const [input, setInput] = useState("");
  const [searchResults, setSearchResults] = useState<GroupSearchResult[]>([]);
  const [workspace, setWorkspace] = useState<GroupWorkspace | null>(null);
  const [pendingGroup, setPendingGroup] = useState<Pick<
    GroupSearchResult,
    "name" | "hasVerifiedBadge"
  > | null>(null);
  const [loading, setLoading] = useState(false);
  const [searching, setSearching] = useState(false);
  const [action, setAction] = useState<"join" | "leave" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [actionNotice, setActionNotice] = useState<string | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [tab, setTab] = useState<GroupTab>("about");
  const [visited, setVisited] = useState<ReadonlySet<GroupTab>>(new Set());
  const [viewerId, setViewerId] = useState<number | null>(null);
  const shownGroup = useRef<number | null>(null);
  const active = useWorkspaceActive();
  const handledRequest = useRef<number | null>(null);
  const groupLoadRequest = useRef(0);

  useEffect(() => () => { groupLoadRequest.current += 1; }, []);
  useEffect(() => {
    if (!active || isAccountsLoading || !requestedGroup || handledRequest.current === requestedGroup.request) return;
    handledRequest.current = requestedGroup.request;
    setMode("id");
    setInput(String(requestedGroup.id));
    setSearchResults([]);
    setWorkspace(null);
    void openGroup(requestedGroup.id, {name:requestedGroup.name,hasVerifiedBadge:false});
  }, [active, isAccountsLoading, requestedGroup]);

  useAccountUpdates(setAccounts, () => setError("Live account updates disconnected. Restart RM to reconnect."));

  useEffect(() => {
    void listAccounts()
      .then((items) => {
        setAccounts(items);
        setSelectedIds(
          new Set(
            [...selectedIds].filter((id) =>
              items.some((account) => account.userId === id),
            ),
          ),
        );
      })
      .catch(() => setAccounts([]))
      .finally(() => setIsAccountsLoading(false));
  }, []);

  const selectedAccounts = accounts.filter((account) =>
    selectedIds.has(account.userId),
  );
  const viewers = selectedAccounts.filter((account) => !account.cookieExpired);
  const viewer = viewers.find((account) => account.userId === viewerId) ?? viewers[0];

  function showTab(next: GroupTab) {
    setTab(next);
    setVisited((previous) => new Set([...previous, next]));
  }

  const membershipMap = new Map(
    (workspace?.memberships ?? []).map((membership) => [
      membership.userId,
      membership,
    ]),
  );
  const canJoin = Boolean(
    workspace &&
    selectedAccounts.some(
      (account) => !membershipMap.get(account.userId)?.joined,
    ),
  );
  const canLeave = Boolean(
    workspace &&
    selectedAccounts.some(
      (account) => membershipMap.get(account.userId)?.joined,
    ),
  );

  function changeMode(nextMode: GroupMode) {
    setMode(nextMode);
    setInput("");
    setSearchResults([]);
    setError(null);
  }

  async function submitSearch() {
    const value = input.trim();
    if (!value) {
      setError(
        mode === "name"
          ? "Enter a Roblox group name in the search field, then select Search to find matching groups."
          : "Enter a positive numeric Roblox group ID to load the group directly. A username or group name cannot be used in ID mode.",
      );
      return;
    }
    setError(null);
    setActionNotice(null);
    setWorkspace(null);
    if (mode === "id") {
      setSearchResults([]);
      const groupId = Number(value);
      if (!Number.isSafeInteger(groupId) || groupId <= 0) {
        setError("Enter the group’s numeric ID. To search by name, switch to name search.");
        return;
      }
      await openGroup(groupId, {
        name: `Group ${groupId}`,
        hasVerifiedBadge: false,
      });
      return;
    }
    setSearching(true);
    try {
      setSearchResults(await searchGroups(value));
    } catch {
      setError("Couldn’t search groups. Check your connection and try again, or search by group ID.");
    } finally {
      setSearching(false);
    }
  }

  async function openGroup(
    groupId: number,
    requestedGroup?: Pick<GroupSearchResult, "name" | "hasVerifiedBadge">,
    preserveActionFeedback = false,
  ) {
    const request = ++groupLoadRequest.current;
    if (groupId !== shownGroup.current) {
      shownGroup.current = groupId;
      setTab("about");
      setVisited(new Set());
    }
    setLoading(true);
    setPendingGroup(requestedGroup ?? null);
    if (!preserveActionFeedback) {
      setError(null);
      setActionNotice(null);
    }
    try {
      const result = await loadGroup(
          groupId,
          selectedAccounts.map((account) => account.userId),
        );
      if (request === groupLoadRequest.current) setWorkspace(result);
    } catch {
      if (request !== groupLoadRequest.current) return;
      const refreshError = "The Roblox group details and account memberships could not be loaded. Check the group ID and connection, then select the group again.";
      setError((current) => preserveActionFeedback && current ? `${current} ${refreshError}` : refreshError);
    } finally {
      if (request === groupLoadRequest.current) {
        setLoading(false);
        setPendingGroup(null);
      }
    }
  }

  async function updateMembership(join: boolean) {
    if (!workspace || !selectedAccounts.length) {
      setActionNotice("Select at least one managed account before requesting a Roblox group membership change.");
      return;
    }
    const userIds = selectedAccounts
      .filter((account) => membershipMap.get(account.userId)?.joined !== join)
      .map((account) => account.userId);
    if (!userIds.length) {
      setActionNotice(
        join
          ? "All selected accounts are already in this group."
          : "None of the selected accounts are in this group.",
      );
      return;
    }
    setAction(join ? "join" : "leave");
    setError(null);
    setActionNotice(null);
    try {
      const results = await changeGroupMembership(
        workspace.group.id,
        join,
        userIds,
      );
      const failed = results.filter((result) => !result.ok);
      if (failed.length) {
        setError(
          `${results.length - failed.length} of ${results.length} accounts ${join ? "joined" : "left"} ${workspace.group.name}. ${failed.length} couldn’t be updated. Refresh memberships and complete any Roblox verification before trying again.`,
        );
        if (failed[0]?.challenge) {
          const account = selectedAccounts.find(
            (candidate) => candidate.userId === failed[0].userId,
          );
          if (account)
            await openGroupChallenge(workspace.group.id, account.userId);
        }
      } else {
        setActionNotice(
          join
            ? `${userIds.length} accounts joined ${workspace.group.name}.`
            : `${userIds.length} accounts left ${workspace.group.name}.`,
        );
      }
      await openGroup(workspace.group.id, undefined, true);
    } catch (reason) {
      setError(
        reason instanceof Error
          ? reason.message
          : "Some accounts couldn’t join or leave the group. Refresh memberships before trying again; some changes may have worked.",
      );
    } finally {
      setAction(null);
    }
  }

  return (
    <>
      <div className="header-row">
        <h1 className="header-title">Groups</h1>
      </div>
      <main className="groups-page">
        <aside className="groups-rail">
          <section className="groups-card">
            <h2>Find a group</h2>
            <p className="groups-subtitle">
              Search Roblox groups, then manage membership for the selected
              accounts.
            </p>
            <p className="groups-banner" role="status">
              <Icon name="warning" />
              <span>
                <strong>Verification may be required.</strong> RM will open a
                signed-in group page when Roblox presents a challenge.
              </span>
            </p>
            <div
              className="groups-mode-toggle"
              role="tablist"
              aria-label="Group lookup mode"
            >
              <button
                className={mode === "name" ? "is-active" : ""}
                type="button"
                role="tab"
                aria-selected={mode === "name"}
                onClick={() => changeMode("name")}
              >
                By name
              </button>
              <button
                className={mode === "id" ? "is-active" : ""}
                type="button"
                role="tab"
                aria-selected={mode === "id"}
                onClick={() => changeMode("id")}
              >
                By ID
              </button>
            </div>
            <label className="groups-input-wrap">
              <Icon name={mode === "name" ? "search" : "hash"} />
              <input
                value={input}
                onChange={(event) => setInput(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") void submitSearch();
                }}
                placeholder={
                  mode === "name" ? "Search by group name" : "Enter a group ID"
                }
                aria-label={
                  mode === "name" ? "Search by group name" : "Enter a group ID"
                }
              />
            </label>
            <button
              className="groups-button primary"
              type="button"
              disabled={searching || loading}
              onClick={() => void submitSearch()}
            >
              <Icon name={mode === "name" ? "search" : "hash"} />
              {searching
                ? "Searching..."
                : loading
                  ? "Loading..."
                  : mode === "name"
                    ? "Search groups"
                    : "Load group"}
            </button>
            {error && (
              <p className="groups-error" role="alert">
                {error}
              </p>
            )}
            {actionNotice && (
              <p className="groups-notice" role="status">
                {actionNotice}
              </p>
            )}
          </section>

          <section className="groups-card">
            <div className="groups-card-head">
              <h2>Selected accounts</h2>
              <span className="groups-count">
                {selectedAccounts.length} selected
              </span>
            </div>
            <AccountPicker
              accounts={accounts}
              isLoading={isAccountsLoading}
              mode="multiple"
              showAllAccounts
              open={pickerOpen}
              onOpenChange={setPickerOpen}
              selectedIds={selectedIds}
              onSelectedIdsChange={setSelectedIds}
              showManageAccounts={true}
              onManageAccounts={onNavigateAccounts}
              manageAccountsLabel="Manage on Accounts page"
            />
            <div className="groups-action-row">
              <button
                className="groups-button primary"
                type="button"
                disabled={!canJoin || action !== null}
                onClick={() => void updateMembership(true)}
              >
                <Icon name="log-in" />
                {action === "join" ? "Joining..." : "Join selected"}
              </button>
              <button
                className="groups-button"
                type="button"
                disabled={!canLeave || action !== null}
                onClick={() => void updateMembership(false)}
              >
                <Icon name="log-out" />
                {action === "leave" ? "Leaving..." : "Leave selected"}
              </button>
            </div>
          </section>
        </aside>

        <section className="groups-detail">
          {searching ? (
            <LoadingSkeleton layout="group-results" label="Searching groups" />
          ) : loading ? (
            <LoadingSkeleton layout="group" label={`Loading ${pendingGroup?.name ?? "group details"}`} count={selectedAccounts.length} />
          ) : !workspace && searchResults.length > 0 ? (
            <section className="groups-results-page">
              <div className="groups-results-header">
                <div>
                  <h2>Search results</h2>
                  <p>
                    {searchResults.length} groups found for &quot;{input}&quot;.
                  </p>
                </div>
                <span className="groups-count">
                  {searchResults.length} results
                </span>
              </div>
              <div className="groups-results" aria-label="Group search results">
                {searchResults.map((result) => (
                  <button
                    className="groups-result"
                    key={result.id}
                    type="button"
                    onClick={() => {
                      setInput(String(result.id));
                      void openGroup(result.id, result);
                    }}
                  >
                    <span className="groups-result-heading">
                      <strong>{result.name}</strong>
                      {result.hasVerifiedBadge && (
                        <img src="/icons/verification.svg" alt="" />
                      )}
                    </span>
                    <span>
                      {result.memberCount.toLocaleString()} members
                      {result.hasVerifiedBadge ? " - Verified" : ""}
                    </span>
                    {result.description && <small>{result.description}</small>}
                    <span className="groups-result-action">
                      View group <Icon name="chevron-down" />
                    </span>
                  </button>
                ))}
              </div>
            </section>
          ) : !workspace ? (
            <section className="groups-card groups-start">
              <Icon name="search" />
              <strong>Find a group to get started</strong>
              <span>
                Search by name or enter a group ID. Details and selected-account
                membership will appear here.
              </span>
            </section>
          ) : (
            <>
              {searchResults.length > 0 && (
                <button
                  className="groups-back-button"
                  type="button"
                  onClick={() => {
                    setWorkspace(null);
                    setError(null);
                    setActionNotice(null);
                  }}
                >
                  <Icon name="chevron-down" />
                  Back to search results
                </button>
              )}
              <GroupIdentity
                group={workspace.group}
                iconDataUrl={workspace.iconDataUrl}
              />
              <GroupTabs tab={tab} onChange={showTab} />
              <div className="community-panel" role="tabpanel" id="group-panel-about" aria-labelledby="group-tab-about" hidden={tab !== "about"}>
              <section className="groups-card">
                <h2>About</h2>
                <div className="groups-about">
                  {workspace.group.description ? (
                    <p className="groups-about-description">
                      {workspace.group.description}
                    </p>
                  ) : (
                    <p className="groups-about-description groups-data">
                      This group has not provided a description.
                    </p>
                  )}
                  <div className="groups-about-meta">
                    {workspace.group.communityTier !== null && (
                      <span>
                        Community tier {workspace.group.communityTier}
                      </span>
                    )}
                    {workspace.group.created && (
                      <span>Created {formatDate(workspace.group.created)}</span>
                    )}
                  </div>
                </div>
              </section>
              <section className="groups-card">
                <div className="groups-card-head">
                  <h2>Selected account membership</h2>
                  <span className="groups-count">
                    {selectedAccounts.length}
                  </span>
                </div>
                {selectedAccounts.length ? (
                  <div className="groups-membership-list">
                    {selectedAccounts.map((account) => (
                      <div className="groups-membership" key={account.userId}>
                        <AccountAvatar
                          account={account}
                          className="groups-avatar-small"
                        />
                        <strong>{account.label}</strong>
                        <MembershipStatus
                          membership={membershipMap.get(account.userId)}
                          loading={loading}
                        />
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="groups-data">
                    Select accounts to inspect membership.
                  </p>
                )}
              </section>
              </div>
              {(["announcements", "forums"] as const).map((id) => (
                <div key={id} className="community-panel" role="tabpanel" id={`group-panel-${id}`} aria-labelledby={`group-tab-${id}`} hidden={tab !== id}>
                  {visited.has(id) && (viewer ? (
                    <>
                      <div className="community-viewer">
                        <span>Viewing as</span>
                        <Select
                          ariaLabel="Account used to view this community"
                          sizing="content"
                          value={String(viewer.userId)}
                          options={viewers.map((account) => ({ value: String(account.userId), label: account.label }))}
                          onChange={(value) => setViewerId(Number(value))}
                        />
                      </div>
                      {id === "announcements" ? (
                        <GroupAnnouncements key={`${workspace.group.id}:${viewer.userId}:${viewer.credentialRevision}`} groupId={workspace.group.id} userId={viewer.userId} />
                      ) : (
                        <GroupForums key={`${workspace.group.id}:${viewer.userId}:${viewer.credentialRevision}`} groupId={workspace.group.id} userId={viewer.userId} />
                      )}
                    </>
                  ) : (
                    <EmptyCard
                      icon="accounts"
                      title="Select an account"
                      message={`Roblox only shows ${id} to signed-in users. Select an account with a working login.`}
                    />
                  ))}
                </div>
              ))}
            </>
          )}
        </section>
      </main>
    </>
  );
}
