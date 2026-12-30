<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { Bot, X, FolderOpen } from "@lucide/svelte";
import { formatUpdateMessage, type UpdateChannelPreference } from "$lib/appUpdate";
import { AppUpdates } from "$lib/app-updates.svelte";
import { displayLanguage, languageOptions, messages, setDisplayLanguage } from "$lib/i18n";
import SettingsLayout from "$lib/shell/SettingsLayout.svelte";
import type { ThemePreference } from "$lib/theme";

type ThemePackRef = { pluginId: string; themeId: string };

type ThemePackChoice = {
  pluginId: string;
  themeId: string;
  name: string;
  pluginName: string;
};

import type { SettingsSection } from "$lib/modules/workspace";
import type { AiSettings, ConnectionActions } from "$lib/project/types";
import ProviderConnections from "$lib/ai/ProviderConnections.svelte";
type RecentProject = { name: string; root: string };

let {
  aiSettings,
  actions,
  section = $bindable("general" as SettingsSection),
  version,
  recentProjects,
  themePreference,
  onThemeChange,
  themePack = null,
  themePacks = [],
  projectOverride = false,
  onThemePackChange,
  appUpdates = new AppUpdates(),
  onUpdateChannelChange,
  onRemoveRecent,
  onClose,
  onBeforeNavigate,
}: {
  aiSettings: AiSettings;
  actions: ConnectionActions;
  section?: SettingsSection;
  version: string;
  recentProjects: RecentProject[];
  themePreference: ThemePreference;
  onThemeChange: (preference: ThemePreference) => void;
  themePack?: ThemePackRef | null;
  themePacks?: ThemePackChoice[];
  projectOverride?: boolean;
  onThemePackChange?: (pack: ThemePackRef | null) => void;
  appUpdates: AppUpdates;
  onUpdateChannelChange: (preference: UpdateChannelPreference) => void;
  onRemoveRecent: (root: string) => void;
  onClose: () => void;
  onBeforeNavigate?: (next: SettingsSection | null) => boolean | Promise<boolean>;
} = $props();

const dateFormat = $derived(new Intl.DateTimeFormat($displayLanguage, { dateStyle: "medium", timeStyle: "short" }));
const updateMessage = $derived.by(() => {
  if (appUpdates.error) return $nativeErrorText(appUpdates.error);
  if (appUpdates.limitedUntil) return $messages.settings.rateLimited(dateFormat.format(appUpdates.limitedUntil));
  return appUpdates.result ? formatUpdateMessage(appUpdates.result, $messages.settings) : "";
});

const settingsId = $props.id();
const showTransfer = $derived(
  appUpdates.result?.newer &&
    appUpdates.result.download?.kind === "available" &&
    !["verification", "missing", "stale"].includes(appUpdates.transfer),
);
let releaseButton: HTMLButtonElement | undefined = $state();
let transferButton: HTMLButtonElement | undefined = $state();
let discardButton: HTMLButtonElement | undefined = $state();

// Move focus before a control disappears, and only in the pane that owns it.
$effect.pre(() => {
  if (!showTransfer && (document.activeElement === transferButton || document.activeElement === discardButton)) {
    releaseButton?.focus();
  } else if (appUpdates.transfer !== "verified" && discardButton && document.activeElement === discardButton) {
    transferButton?.focus();
  }
});

const downloadStatus = $derived.by(() => {
  const offer = appUpdates.result?.download;
  const copy = $messages.settings;
  if (!appUpdates.result?.newer || !offer) return "";
  if (appUpdates.installError === "handoff") return copy.updateHandoff;
  if (appUpdates.installError === "otherInstance") return copy.updateOtherInstance;
  if (appUpdates.installError === "interrupted") return copy.updateInterrupted;
  if (offer.kind !== "available") return copy[offer.kind];
  switch (appUpdates.transfer) {
    case "idle":
      return "";
    case "running":
      return appUpdates.progress?.verifying ? copy.verifying : copy.downloading;
    case "verified":
      return copy.verified(appUpdates.result!.latest);
    default:
      return copy[appUpdates.transfer];
  }
});
const megabytes = $derived(
  new Intl.NumberFormat($displayLanguage, {
    style: "unit",
    unit: "megabyte",
    maximumFractionDigits: 1,
  }),
);
const percent = $derived(new Intl.NumberFormat($displayLanguage, { style: "percent" }));
// The native progress bar exposes the current value. Keep live announcements
// to milestones instead of sending every network chunk to the screen reader.
const milestone = $derived.by(() => {
  const progress = appUpdates.progress;
  if (appUpdates.transfer !== "running" || !progress || progress.verifying) return "";
  if (progress.total) {
    const tenth = Math.floor((10 * progress.received) / progress.total);
    return tenth > 0 && tenth < 10 ? percent.format(tenth / 10) : "";
  }
  const mb = Math.floor(progress.received / 25e6) * 25;
  return mb ? megabytes.format(mb) : "";
});
const packIndex = $derived(
  themePack
    ? themePacks.findIndex((pack) => pack.pluginId === themePack?.pluginId && pack.themeId === themePack?.themeId)
    : -1,
);
const missingPack = $derived(themePack && packIndex < 0);
const packHint = $derived(
  missingPack
    ? $messages.settings.packUnavailable
    : (themePacks[packIndex]?.pluginName ?? $messages.settings.defaultPackHint),
);

function changePack(value: string) {
  const pack = themePacks[Number(value)];
  onThemePackChange?.(pack ? { pluginId: pack.pluginId, themeId: pack.themeId } : null);
}

async function goToSection(next: SettingsSection) {
  if (next === section) return;
  if (onBeforeNavigate && !(await onBeforeNavigate(next))) return;
  section = next;
}

async function handleClose() {
  if (onBeforeNavigate && !(await onBeforeNavigate(null))) return;
  onClose();
}
</script>

<SettingsLayout
  kind="settings"
  title={$messages.common.settings}
  scope={$ui("Applies to all projects on this computer")}
  sections={$messages.settings.sections}
  onBack={handleClose}>
  {#snippet navigation()}
    <button
      type="button"
      aria-current={section === "general" ? "page" : undefined}
      onclick={() => goToSection("general")}>
      <FolderOpen size={14} />
      {$messages.settings.general}
    </button>
    <button
      type="button"
      aria-current={section === "providers" ? "page" : undefined}
      onclick={() => goToSection("providers")}>
      <Bot size={14} />
      {$ui("AI providers")}
    </button>
  {/snippet}

  {#if section === "providers"}
    <ProviderConnections {aiSettings} {actions} />
  {:else}
    <section>
      <h2>{$messages.settings.appearance}</h2>
      <label>
        {$messages.settings.displayLanguage}
        <select value={$displayLanguage} onchange={(event) => setDisplayLanguage(event.currentTarget.value)}>
          {#each languageOptions as language (language.value)}
            <option value={language.value} lang={language.value}
              >{language.status === "alpha" ? $ui("{0} (Alpha)", language.label) : language.label}</option>
          {/each}
        </select>
      </label>
      <div class="row">
        {$messages.settings.colorTheme}
        <div class="theme-options" role="group" aria-label={$messages.settings.colorTheme}>
          {#each ["light", "dark", "system"] as mode}
            {@const value = mode as ThemePreference}
            {@const hint = $messages.settings[`${value}Hint`]}
            <button
              type="button"
              class:active={themePreference === value}
              aria-pressed={themePreference === value}
              aria-describedby={settingsId + value}
              title={hint}
              onclick={() => onThemeChange(value)}>{$messages.settings[value]}</button>
            <span hidden id={settingsId + value}>{hint}</span>
          {/each}
        </div>
      </div>
      <label>
        {$messages.settings.themePack}
        <select
          value={missingPack ? "missing" : String(packIndex)}
          title={packHint}
          aria-describedby={settingsId + "pack"}
          onchange={(event) => changePack(event.currentTarget.value)}>
          <option value="-1">{$messages.settings.defaultPack}</option>
          {#if missingPack}<option value="missing" disabled>{themePack?.themeId}</option>{/if}
          {#each themePacks as pack, i}
            <option value={String(i)}>{pack.name} · {pack.pluginName}</option>
          {/each}
        </select>
      </label>
      <p hidden={!missingPack} id={settingsId + "pack"}>{packHint}</p>
      {#if projectOverride}<p>{$ui("This project uses its own theme pack setting.")}</p>{/if}
    </section>
    <section>
      <h2 tabindex="-1" data-app-updates>{$ui("Updates")}</h2>
      <div class="row">
        <span id={settingsId + "-channel"}>{$ui("Release channel")}</span>
        <div class="theme-options update-channel-options" role="group" aria-labelledby={settingsId + "-channel"}>
          {#each ["auto", "stable", "beta", "alpha"] as channel}
            {@const value = channel as UpdateChannelPreference}
            {@const hint = $messages.settings[`${value}Hint`]}
            <button
              type="button"
              disabled={appUpdates.installing}
              class:active={appUpdates.channel === value}
              aria-pressed={appUpdates.channel === value}
              aria-describedby={settingsId + value}
              title={hint}
              onclick={() => onUpdateChannelChange(value)}>{$messages.settings[value]}</button>
            <span hidden id={settingsId + value}>{hint}</span>
          {/each}
        </div>
      </div>
      <label class="automatic">
        <input
          class="choice-input"
          type="checkbox"
          checked={appUpdates.enabled}
          aria-describedby={settingsId + "-automatic"}
          onchange={(event) => {
            appUpdates.setEnabled(event.currentTarget.checked);
            event.currentTarget.checked = appUpdates.enabled;
          }} />
        {$messages.settings.automaticChecks}
      </label>
      <p class="update-hint" id={settingsId + "-automatic"}>{$messages.settings.automaticHint}</p>
      {#if appUpdates.storageError}
        <p class="error update-hint" role="alert">{$messages.settings.updateStorageError}</p>
      {/if}
      <div class="row">
        {$ui("Daena Archive")} · {$ui("v{0}", version)}
        <div class="update-actions">
          <button
            type="button"
            class="download"
            bind:this={releaseButton}
            onclick={() => appUpdates.openRelease()}
            aria-disabled={appUpdates.pending ? true : undefined}>
            {appUpdates.result?.newer ? $ui("View release") : $messages.settings.downloadPage}
          </button>
          <button
            type="button"
            class="quiet-button"
            onclick={() => appUpdates.check()}
            disabled={appUpdates.locked}
            aria-disabled={appUpdates.pending ? true : undefined}>
            {appUpdates.pending && appUpdates.pending !== "open"
              ? $messages.settings.checking
              : $messages.settings.checkForUpdate}
          </button>
        </div>
      </div>
      <p
        class="update-status"
        class:error={appUpdates.error || appUpdates.limitedUntil}
        role="status"
        aria-atomic="true">
        {updateMessage}
      </p>
      {#if appUpdates.result?.newer && appUpdates.result.latestPrerelease}
        <p class="update-status">{$messages.settings.previewBackup}</p>
      {/if}
      <p
        class="update-status transfer-status"
        role="status"
        aria-atomic="true"
        class:error={appUpdates.installError || ["network", "verification", "stale"].includes(appUpdates.transfer)}>
        {downloadStatus}{#if milestone}<span class="sr-only"> {milestone}</span>{/if}
      </p>
      {#if showTransfer}
        {@const state = appUpdates.transfer}
        {@const progress = appUpdates.progress}
        <div class="update-actions transfer">
          {#if state === "running" && !progress?.verifying}
            <progress
              aria-label={$messages.settings.downloading}
              max={progress?.total ?? 1}
              value={progress?.total ? progress.received : undefined}></progress>
            {#if progress}
              <span aria-hidden={progress.total ? true : undefined}
                >{progress.total
                  ? percent.format(Math.floor((100 * progress.received) / progress.total) / 100)
                  : megabytes.format(progress.received / 1e6)}</span>
            {/if}
          {/if}
          <button
            type="button"
            bind:this={transferButton}
            class={state === "running" || state === "cancelling" ? "quiet-button" : "primary-button"}
            aria-disabled={state === "cancelling" || appUpdates.installing}
            onclick={() =>
              state === "verified"
                ? appUpdates.install()
                : appUpdates.locked
                  ? appUpdates.discard()
                  : appUpdates.download()}>
            {#if state === "verified"}
              {$messages.settings.installUpdate}
            {:else if appUpdates.locked}
              {$ui("Cancel")}
            {:else}
              {state === "idle" ? $messages.settings.downloadUpdate : $ui("Retry")}
            {/if}
          </button>
          {#if state === "verified"}
            <button
              type="button"
              bind:this={discardButton}
              class="quiet-button"
              disabled={appUpdates.installing}
              onclick={() => appUpdates.discard()}>{$messages.settings.discardUpdate}</button>
          {/if}
        </div>
      {/if}
      <p class="last-check">
        {appUpdates.lastSuccess
          ? $messages.settings.lastCheck(dateFormat.format(appUpdates.lastSuccess))
          : $messages.settings.neverChecked}
      </p>
    </section>
    <section>
      <h2>{$messages.common.recentProjects}</h2>
      {#if !recentProjects.length}
        <p>{$messages.settings.noRecentHint}</p>
      {:else}
        <ul aria-label={$messages.settings.recentHint}>
          {#each recentProjects as recent}
            <li>
              <span>{recent.name}</span>
              <small>{recent.root}</small>
              <button
                type="button"
                aria-label={$messages.settings.removeRecent(recent.name)}
                onclick={() => onRemoveRecent(recent.root)}><X size={14} /></button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</SettingsLayout>

<style>
section {
  font: var(--type-row);
  overflow-wrap: anywhere;
}
section + section {
  margin-top: 12px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
h2 {
  font: var(--type-section);
  margin: 0 0 8px;
}
label,
.row,
li,
.update-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 12px;
}
label,
.row,
li {
  justify-content: space-between;
  min-height: 44px;
  padding: 4px 0;
}
label,
.row,
.update-status {
  max-inline-size: 34rem;
}
label,
.row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 18rem);
}
select {
  width: min(100%, 13.5rem);
  min-height: var(--control-min-height);
  background: var(--surface);
  color: var(--ink);
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  font: var(--type-control);
  padding-inline: 10px;
}
.theme-options {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  width: min(100%, 13.5rem);
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
}
button {
  cursor: pointer;
}
.theme-options button,
li button,
.download {
  min-height: var(--control-min-height);
  padding: 6px 12px;
  background: transparent;
  color: var(--ink);
  border: none;
  font: var(--type-control);
}
.update-channel-options {
  grid-template-columns: repeat(4, minmax(0, 1fr));
  width: min(100%, 17rem);
}
.theme-options button {
  min-width: 0;
  padding-inline: 5px;
  overflow-wrap: anywhere;
}
.theme-options button:first-child {
  border-radius: 5px 0 0 5px;
}
.theme-options button:last-of-type {
  border-radius: 0 5px 5px 0;
}
.theme-options button:hover,
li button:hover {
  background: var(--selection-bg);
}
.theme-options button.active {
  color: var(--action-ink);
  background: var(--action-bg);
  font-weight: 650;
}
.download {
  color: var(--link-ink);
  font-weight: 600;
  padding-inline: 0;
}
.download:hover {
  text-decoration: underline;
}
button:disabled,
button[aria-disabled="true"] {
  cursor: default;
  color: var(--unavailable-ink);
}
p,
small {
  color: var(--secondary-ink);
  font: var(--type-control);
}
p:empty {
  margin: 0;
}
label.automatic {
  grid-template-columns: auto 1fr;
  gap: 8px;
  min-height: 36px;
  align-items: center;
  cursor: pointer;
}
.update-hint,
.last-check,
.update-status:not(:empty) {
  max-inline-size: 34rem;
  margin: 4px 0;
}
.update-hint {
  margin: 0 0 8px 24px;
  max-inline-size: 31rem;
}
.update-status {
  color: var(--ink);
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
.transfer {
  margin-block: 8px;
  max-inline-size: 34rem;
  font: var(--type-control);
}
.transfer progress {
  accent-color: var(--action-bg);
  flex: 1 1 8rem;
  min-width: 0;
}
.transfer span {
  font-variant-numeric: tabular-nums;
}
[data-app-updates] {
  scroll-margin-top: 16px;
}
.error {
  color: var(--danger);
}
ul {
  margin: 0;
  padding: 0;
}
li small {
  min-width: 0;
  flex: 1 1 16rem;
  text-align: end;
}
li button {
  display: grid;
  place-items: center;
  width: var(--control-min-height);
  padding: 0;
}
@container workbench (max-width: 540px) {
  label,
  .row {
    grid-template-columns: minmax(0, 1fr);
    align-items: stretch;
    gap: 8px;
    padding-block: 8px;
  }
  select {
    width: 100%;
  }
}
</style>
