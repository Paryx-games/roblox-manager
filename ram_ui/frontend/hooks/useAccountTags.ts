import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { listAccountTags, type AccountTag } from "../lib/ipc";

// last known tags, so a reopened menu draws them straight away
let known: AccountTag[] = [];

/** Read-only account tags, loaded and kept live while `active`. */
export function useAccountTags(active: boolean): AccountTag[] {
  const [tags, setTags] = useState(known);
  useEffect(() => {
    if (!active) return;
    let mounted = true;
    let live = false;
    const apply = (next: AccountTag[]) => { known = next; if (mounted) setTags(next); };
    const subscription = listen<AccountTag[]>("account-tags-updated", event => { live = true; apply(event.payload); });
    // tags are extra detail here, so a failed load leaves the menu usable without them
    void subscription.catch(() => {});
    void listAccountTags().then(snapshot => { if (!live) apply(snapshot.tags); }).catch(() => { if (!live) apply([]); });
    setTags(known);
    return () => { mounted = false; void subscription.then(stop => stop()).catch(() => {}); };
  }, [active]);
  return tags;
}
