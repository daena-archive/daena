import {
  checkAppUpdate,
  openDownloadPage,
  readUpdateChannelPreference,
  type AppUpdateCheck,
  type UpdateChannelPreference,
} from "./appUpdate";

const prefix = "daena:app-updates:";
const day = 24 * 60 * 60 * 1000;

function read(key: string) {
  try {
    return localStorage.getItem(prefix + key);
  } catch {
    return null;
  }
}

function timestamp(key: string) {
  const value = Number(read(key));
  return Number.isSafeInteger(value) && value > 0 && value <= 8.64e15 ? value : 0;
}

/** One per shell, including the launcher and all Settings tabs. */
export class AppUpdates {
  channel = $state(readUpdateChannelPreference());
  enabled = $state(read("enabled") === "true");
  storageError = $state(false);
  pending = $state<"manual" | "automatic" | "open" | null>(null);
  result = $state<AppUpdateCheck | null>(null);
  error = $state("");
  lastSuccess = $state(timestamp("last-success"));
  limitedUntil = $state(0);
  notice = $state("");
  private request = 0;
  private retryAt = 0;

  private save(key: string, value: string | null) {
    try {
      if (value === null) localStorage.removeItem(prefix + key);
      else localStorage.setItem(prefix + key, value);
      return true;
    } catch {
      // A scheduled request must have a durable reservation before contacting GitHub.
      this.enabled = false;
      this.storageError = true;
      this.notice = "";
      return false;
    }
  }

  setEnabled(enabled: boolean) {
    if (!enabled) {
      this.notice = "";
      if (this.pending === "automatic") this.cancel();
    }
    if (this.save("enabled", enabled ? "true" : null)) {
      this.enabled = enabled;
      this.storageError = false;
    }
  }

  setChannel(channel: UpdateChannelPreference) {
    if (channel === this.channel) return;
    this.cancel();
    this.channel = channel;
    this.result = null;
    this.notice = "";
    this.error = "";
    this.limitedUntil = 0;
  }

  cancel() {
    this.request++;
    this.pending = null;
  }

  dismiss() {
    if (this.notice && this.result) this.save("dismissed:" + this.result.releaseChannel, this.notice);
    this.notice = "";
  }

  // Timers can pause while asleep. A wake or focus event also checks the wall clock.
  watch() {
    const wake = () => void this.check(true);
    const timer = window.setInterval(wake, 60_000);
    window.addEventListener("focus", wake);
    window.addEventListener("pageshow", wake);
    document.addEventListener("visibilitychange", wake);
    wake();
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", wake);
      window.removeEventListener("pageshow", wake);
      document.removeEventListener("visibilitychange", wake);
    };
  }

  async check(automatic = false) {
    if (this.pending) return;
    const now = Date.now();
    if (automatic) {
      if (!this.enabled) return;
      if (read("enabled") !== "true") {
        this.enabled = false;
        this.notice = "";
        return;
      }
      const lastAttempt = timestamp("last-attempt");
      if (lastAttempt > 0 && lastAttempt <= now && now - lastAttempt < day) return;
    }
    this.retryAt = Math.max(this.retryAt, timestamp("retry-at"));
    if (now < this.retryAt) {
      this.limitedUntil = this.retryAt;
      return;
    }
    if (!this.save("last-attempt", String(now)) && automatic) return;

    const request = ++this.request;
    this.pending = automatic ? "automatic" : "manual";
    this.error = "";
    this.limitedUntil = 0;
    this.result = null;
    this.notice = "";
    try {
      const result = await checkAppUpdate(this.channel);
      if (request !== this.request) return;
      this.result = result;
      this.lastSuccess = Date.now();
      this.save("last-success", String(this.lastSuccess));
      if (automatic && this.enabled && result.newer && read("dismissed:" + result.releaseChannel) !== result.latest) {
        this.notice = result.latest;
      }
    } catch (cause) {
      if (request !== this.request) return;
      if (
        cause &&
        typeof cause === "object" &&
        "retryAt" in cause &&
        typeof cause.retryAt === "number" &&
        cause.retryAt > 0 &&
        cause.retryAt <= 8.64e12
      ) {
        this.retryAt = this.limitedUntil = cause.retryAt * 1000;
        this.save("retry-at", String(this.retryAt));
      } else {
        this.error = cause instanceof Error ? cause.message : String(cause);
      }
    } finally {
      if (request === this.request) this.pending = null;
    }
  }

  async openRelease() {
    if (this.pending) return;
    const request = ++this.request;
    this.pending = "open";
    this.error = "";
    try {
      await openDownloadPage(this.result?.newer ? this.result.htmlUrl : undefined);
    } catch (cause) {
      if (request === this.request) this.error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      if (request === this.request) this.pending = null;
    }
  }
}
