import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getRobloxPrivacy, changeRobloxPrivacy, operationError, type AccountSummary, type AccountPrivacy, type RobloxPrivacyField, type RobloxSettingResult } from "../lib/ipc";
import { TimedNotice } from "./TimedNotice";
import Select from "./Select";

const fields: { field: RobloxPrivacyField; label: string; description: string }[] = [
  { field: "whoCanSeeMyOnlineStatus", label: "Online", description: "Who can see me online?" },
  { field: "whoCanJoinMeInExperiences", label: "In-game", description: "Who can see me in-game and join me?" },
];
const audiences = [
  { label: "Everyone", id: "everyone", dot: "var(--visibility-everyone)", values: ["All", "AllUsers", "Everyone"] },
  { label: "Friends, followers & people I follow", id: "followers", dot: "var(--visibility-followers)", values: ["Followers", "FriendsFollowingAndFollowers", "FriendsAndFollowingAndFollowers", "FriendsAndFollowersAndFollowing"] },
  { label: "Friends & people I follow", id: "following", dot: "var(--visibility-following)", values: ["Following", "FriendsAndFollowing"] },
  { label: "Friends", id: "friends", dot: "var(--visibility-friends)", values: ["Friends"] },
  { label: "Trusted friends", id: "trusted", dot: "var(--visibility-trusted)", values: ["TrustedFriends"] },
  { label: "No one", id: "no-one", dot: "var(--visibility-no-one)", values: ["NoOne", "Noone"] },
];

export function RobloxPrivacySettings({ accounts }: { accounts: AccountSummary[] }) {
  const [data, setData] = useState<AccountPrivacy[]>([]);
  const [busy, setBusy] = useState<RobloxPrivacyField | "load" | null>(null);
  const [pendingValue, setPendingValue] = useState("");
  const [error, setError] = useState("");
  const [results, setResults] = useState<RobloxSettingResult[]>([]);
  const selectionKey = accounts.map((account) => account.userId).join(",");
  const ids = useMemo(() => selectionKey ? selectionKey.split(",").map(Number) : [], [selectionKey]);
  const requestVersion = useRef(0);
  const load = useCallback(async () => {
    const version = ++requestVersion.current;
    setBusy("load");
    setError("");
    setResults([]);
    if (!ids.length) { setData([]); setBusy(null); return; }
    try {
      const loaded = await getRobloxPrivacy(ids);
      if (requestVersion.current === version) setData(loaded);
    } catch (reason) {
      if (requestVersion.current === version) { setData([]); setError(operationError(reason, "Couldn’t load visibility settings. Try again.")); }
    } finally { if (requestVersion.current === version) setBusy(null); }
  }, [ids]);
  useEffect(() => {
    ++requestVersion.current;
    setData([]);
    setError("");
    setResults([]);
    setBusy(ids.length ? "load" : null);
    const timer = ids.length ? window.setTimeout(() => void load(), 450) : undefined;
    return () => { window.clearTimeout(timer); ++requestVersion.current; };
  }, [ids, load]);
  async function save(field: RobloxPrivacyField, value: string, audience: string) {
    if (!ready || busy || !value || data.every((account) => account.settings.find((setting) => setting.field === field)?.currentValue === value)) return;
    setBusy(field);
    setPendingValue(audience);
    setError("");
    setResults([]);
    try {
      setResults(await changeRobloxPrivacy(ids, field, value));
      setData(await getRobloxPrivacy(ids));
    } catch (reason) { setData([]); setError(operationError(reason, "Couldn’t confirm these changes. Reload visibility settings before trying again.")); }
    finally { setBusy(null); setPendingValue(""); }
  }
  const ready = ids.length > 0 && data.length === ids.length && ids.every((id) => data.some((account) =>
    account.userId === id && !account.error && fields.every(({ field }) => account.settings.some((setting) => setting.field === field))
  ));
  if (!accounts.length) return null;
  return (
    <div className="roblox-privacy-settings" aria-busy={busy !== null}>
      {data.map((account) => account.error && <p key={account.userId} role="alert">{accounts.find((item) => item.userId === account.userId)?.label}: {account.error}</p>)}
      <div className="roblox-visibility-grid">
        {fields.map(({ field, label, description }) => {
          const settings = data.map((account) => account.settings.find((setting) => setting.field === field));
          const mixed = ready && settings.some((setting) => setting?.currentValue !== settings[0]?.currentValue);
          const current = ready && !mixed
            ? audiences.find((audience) => audience.values.includes(settings[0]?.currentValue ?? ""))
            : undefined;
          const placeholder = !ready ? (busy === "load" ? "Loading..." : "Unavailable") : mixed ? "Mixed - choose for all" : "Other setting";
          const common = (audience: (typeof audiences)[number]) => audience.values.find((value) => ready && settings.every((setting) => setting?.options.includes(value)));
          return <div className="roblox-visibility-row" key={field}>
            <span className="roblox-visibility-label">{label}</span>
            <Select
              ariaLabel={description}
              value={busy === field ? pendingValue : current?.id ?? ""}
              disabled={busy !== null || !ready}
              options={[
                ...(current || busy === field ? [] : [{ value: "", label: placeholder, disabled: true }]),
                ...audiences.map((audience) => ({ value: audience.id, dot: audience.dot, label: busy === field && pendingValue === audience.id ? `Saving ${audience.label}...` : audience.label, disabled: !common(audience) })),
              ]}
              onChange={(id) => {
                const audience = audiences.find((item) => item.id === id);
                const value = audience && common(audience);
                if (audience && value) void save(field, value, audience.id);
              }}
            />
          </div>;
        })}
      </div>
      {busy === "load" && <p role="status">Loading visibility settings...</p>}
      {(error || data.some((account) => account.error)) && <button className="account-button" type="button" disabled={busy !== null} onClick={() => void load()}>Retry loading settings</button>}
      {error && <p role="alert">{error}</p>}
      {results.filter((result) => result.success).map((result) => <TimedNotice
        key={result.userId}
        message={`${accounts.find((account) => account.userId === result.userId)?.label ?? result.userId}: ${result.message}`}
        onDismiss={() => setResults((current) => current.filter((item) => item.userId !== result.userId))}
      />)}
      {results.some((result) => !result.success) && <ul className="roblox-settings-results" aria-live="polite">{results.filter((result) => !result.success).map((result) => <li key={result.userId}>{accounts.find((account) => account.userId === result.userId)?.label ?? result.userId}: {result.message}</li>)}</ul>}
    </div>
  );
}
