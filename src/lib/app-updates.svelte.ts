import {
  cancelUpdate,
  checkAppUpdate,
  downloadUpdate,
  openDownloadPage,
  readUpdateChannelPreference,
  updateInstall,
  type AppUpdateCheck,
  type DownloadProgress,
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

type InstallHost = {
  confirm: (tag: string) => Promise<boolean>;
  projectRoot: () => string | null;
  prepare: () => Promise<boolean>;
  finish: (closed: boolean) => void;
};

/** One per shell, including the launcher and all Settings tabs. */
export class AppUpdates {
  constructor(private readonly host?: InstallHost) {}

  channel = $state(readUpdateChannelPreference());
  enabled = $state(read("enabled") === "true");
  storageError = $state(false);
  pending = $state<"manual" | "automatic" | "open" | null>(null);
  result = $state<AppUpdateCheck | null>(null);
  error = $state("");
  lastSuccess = $state(timestamp("last-success"));
  limitedUntil = $state(0);
  notice = $state("");
  installing = $state(false);
  installError = $state<"interrupted" | "otherInstance" | "handoff" | "">("");
  transfer = $state<
    "idle" | "running" | "cancelling" | "cancelled" | "network" | "verification" | "missing" | "stale" | "verified"
  >("idle");
  progress = $state<DownloadProgress | null>(null);
  locked = $derived(this.transfer === "running" || this.transfer === "cancelling" || this.transfer === "verified");
  private attempt = 0;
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
    this.attempt++;
    const offer = this.result?.download;
    if (offer?.kind === "available") void cancelUpdate(offer.id).catch(() => {});
    this.transfer = "idle";
    this.progress = null;
    this.installError = "";
  }

  async install() {
    const result = this.result;
    const offer = result?.download;
    if (!this.host || !result || offer?.kind !== "available" || this.transfer !== "verified" || this.installing) return;
    this.installing = true;
    this.installError = "";
    this.error = "";
    const attempt = this.attempt;
    const root = this.host.projectRoot();
    let ticket: string | undefined;
    let prepared = false;
    let closed = false;
    let started = false;
    try {
      if (!(await this.host.confirm(result.latest)) || attempt !== this.attempt) return;
      ticket = await updateInstall.prepare(offer.id);
      if (attempt !== this.attempt || root !== this.host.projectRoot()) return;
      prepared = await this.host.prepare();
      if (!prepared || root !== this.host.projectRoot() || attempt !== this.attempt) {
        this.installError = "interrupted";
        return;
      }
      await updateInstall.start(ticket, root);
      // Remain frozen while the native run loop processes the restart.
      started = true;
    } catch (cause) {
      if (attempt !== this.attempt) return;
      const kind = cause && typeof cause === "object" && "kind" in cause ? cause.kind : null;
      if (kind === "handoff") {
        closed = true;
        this.transfer = "stale";
        this.installError = "handoff";
      } else if (kind === "otherInstance") {
        this.installError = "otherInstance";
      } else if (kind === "stale") {
        this.transfer = "stale";
      } else {
        this.installError = "interrupted";
        if (cause && typeof cause === "object" && "message" in cause) this.error = String(cause.message);
      }
    } finally {
      if (!started) {
        if (ticket) await updateInstall.cancel(ticket).catch(() => {});
        this.installing = false;
        if (prepared) this.host.finish(closed);
      }
    }
  }

  async download() {
    const offer = this.result?.download;
    if (offer?.kind !== "available" || !["idle", "network", "cancelled"].includes(this.transfer)) return;
    const attempt = ++this.attempt;
    this.progress = null;
    this.transfer = "running";
    try {
      const tag = await downloadUpdate(offer.id, (progress) => {
        if (attempt === this.attempt && this.transfer === "running") this.progress = progress;
      });
      if (attempt !== this.attempt) return;
      if (tag !== this.result?.latest) {
        this.transfer = "verification";
        void cancelUpdate(offer.id).catch(() => {});
        return;
      }
      this.transfer = "verified";
    } catch (error) {
      if (attempt !== this.attempt) return;
      this.transfer = error === "network" || error === "verification" || error === "missing" ? error : "stale";
    }
  }

  async discard() {
    if (this.installing) return;
    this.installError = "";
    const offer = this.result?.download;
    if (offer?.kind !== "available" || (this.transfer !== "running" && this.transfer !== "verified")) return;
    const completed = this.transfer === "verified";
    const attempt = ++this.attempt;
    this.transfer = "cancelling";
    this.progress = null;
    const id = await cancelUpdate(offer.id, true).catch(() => null);
    if (attempt !== this.attempt) {
      if (id) void cancelUpdate(id).catch(() => {});
      return;
    }
    if (id) offer.id = id;
    this.transfer = !id ? "stale" : completed ? "idle" : "cancelled";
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
    if (this.pending || this.locked || this.installing) return;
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
    this.attempt++;
    this.transfer = "idle";
    this.progress = null;
    this.pending = automatic ? "automatic" : "manual";
    this.installError = "";
    this.error = "";
    this.limitedUntil = 0;
    this.result = null;
    this.notice = "";
    try {
      const result = await checkAppUpdate(this.channel);
      if (request !== this.request) {
        if (result.download?.kind === "available") void cancelUpdate(result.download.id).catch(() => {});
        return;
      }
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
