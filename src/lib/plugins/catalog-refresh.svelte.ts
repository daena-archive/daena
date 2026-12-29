const enabledKey = "daena:extensions:auto-refresh";
const attemptKey = "daena:extensions:last-auto-refresh";
const day = 24 * 60 * 60 * 1000;

/** Shared by all Discover panels in this desktop profile, independent of project files. */
export class CatalogRefresh {
  enabled = $state(false);
  storageError = $state(false);

  constructor() {
    try {
      this.enabled = localStorage.getItem(enabledKey) === "true";
    } catch {
      // A profile without preference storage can still browse manually.
    }
  }

  setEnabled(enabled: boolean) {
    this.enabled = false;
    try {
      if (enabled) localStorage.setItem(enabledKey, "true");
      else localStorage.removeItem(enabledKey);
      this.enabled = enabled;
      this.storageError = false;
    } catch {
      this.storageError = true;
    }
  }

  /** Reserve the attempt before starting IPC so offline visits and split panes cannot repeat it. */
  beginIfDue(savedAtSeconds: number | null, now = Date.now()): boolean {
    if (!this.enabled) return false;
    try {
      const lastAttempt = Number(localStorage.getItem(attemptKey));
      const savedAt = (savedAtSeconds ?? 0) * 1000;
      if ([lastAttempt, savedAt].some((time) => time > 0 && time <= now && now - time < day)) return false;
      localStorage.setItem(attemptKey, String(now));
      return true;
    } catch {
      this.enabled = false;
      this.storageError = true;
      return false;
    }
  }
}
