import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getSettings, type SettingsConfig } from "../lib/ipc";

/** The saved anonymise setting, kept current. `null` until it is first known. */
export function useAnonymizeNames(): boolean | null {
  const [anonymize, setAnonymize] = useState<boolean | null>(null);
  useEffect(() => {
    let active = true;
    const subscription = listen<SettingsConfig>("settings-updated", event => { if (active) setAnonymize(event.payload.anonymizeNames); });
    void subscription.catch(() => {});
    // an event that arrives first is newer than the snapshot, so it wins
    getSettings()
      .then(snapshot => { if (active) setAnonymize(current => current ?? snapshot.config.anonymizeNames); })
      .catch(() => { if (active) setAnonymize(current => current ?? false); });
    return () => { active = false; void subscription.then(unlisten => unlisten()).catch(() => {}); };
  }, []);
  return anonymize;
}
