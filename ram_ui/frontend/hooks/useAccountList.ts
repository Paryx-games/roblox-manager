import { useEffect, useState, useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { listAccountGroups, type AccountGroupSummary } from "../lib/ipc";
import type { AccountSort } from "../lib/accountOrder";

function createStore<T>(initial: T) {
  let value = initial;
  const listeners = new Set<() => void>();
  const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
  return {
    set(next: T) { value = next; listeners.forEach(listener => listener()); },
    use: () => useSyncExternalStore(subscribe, () => value),
  };
}

const sortStore = createStore<AccountSort>({ mode: "custom", descending: false });
export const publishAccountSort = sortStore.set;
export const useAccountSort = sortStore.use;

const namesKey = "rm.accountMenuGroupNames";
function savedGroupNames() {
  try { return localStorage.getItem(namesKey) !== "false"; } catch { return true; }
}
const namesStore = createStore(typeof window === "undefined" ? true : savedGroupNames());
export const useShowGroupNames = namesStore.use;
export function setShowGroupNames(show: boolean) {
  namesStore.set(show);
  // the choice still applies for this session when storage is unavailable
  try { localStorage.setItem(namesKey, String(show)); } catch { /* ignore */ }
}

// last known groups, so a reopened menu is ordered straight away
let known: AccountGroupSummary[] = [];

/** Saved account groups in order, reloaded when `open` changes or accounts update. */
export function useAccountGroups(enabled: boolean, open: boolean): AccountGroupSummary[] {
  const [groups, setGroups] = useState(known);
  useEffect(() => {
    if (!enabled) return;
    let mounted = true;
    let request = 0;
    const load = () => {
      const current = ++request;
      // a failed load keeps the last known order, with unknown groups still before Ungrouped
      void listAccountGroups().then(next => { if (mounted && current === request) { known = next; setGroups(next); } }).catch(() => {});
    };
    load();
    const subscription = listen("accounts-updated", load);
    void subscription.catch(() => {});
    return () => { mounted = false; void subscription.then(stop => stop()).catch(() => {}); };
  }, [enabled, open]);
  return groups;
}
