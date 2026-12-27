<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { Bot, X, FolderOpen } from "@lucide/svelte";
import { checkAppUpdate, formatUpdateMessage, openDownloadPage, type AppUpdateCheck, type UpdateChannelPreference } from "$lib/appUpdate";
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
  updateChannelPreference,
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
  updateChannelPreference: UpdateChannelPreference;
  onUpdateChannelChange: (preference: UpdateChannelPreference) => void;
  onRemoveRecent: (root: string) => void;
  onClose: () => void;
  onBeforeNavigate?: (next: SettingsSection | null) => boolean | Promise<boolean>;
} = $props();

function createUpdateStatus(channel: UpdateChannelPreference) {
  const status = $state({ channel, pending: "", result: null as AppUpdateCheck | null, error: "", releaseUrl: "" });
  return status;
}

// Each channel selection owns its pending request, even when switching back.
const update = $derived(createUpdateStatus(updateChannelPreference));
let updateMessage = $derived(update.error ? $nativeErrorText(update.error) : update.result ? formatUpdateMessage(update.result, $messages.settings) : "");

const settingsId = $props.id();
const packIndex = $derived(themePack
  ? themePacks.findIndex(pack => pack.pluginId === themePack?.pluginId && pack.themeId === themePack?.themeId)
  : -1);
const missingPack = $derived(themePack && packIndex < 0);
const packHint = $derived(missingPack ? $messages.settings.packUnavailable
  : themePacks[packIndex]?.pluginName ?? $messages.settings.defaultPackHint);

function changePack(value: string) {
  const pack = themePacks[Number(value)];
  onThemePackChange?.(pack ? { pluginId: pack.pluginId, themeId: pack.themeId } : null);
}

async function checkForUpdate() {
  const status = update;
  if (status.pending) return;
  status.pending = "check";
  status.result = null;
  status.error = "";
  status.releaseUrl = "";
  try {
    const result = await checkAppUpdate(status.channel);
    status.result = result;
    if (result.newer) status.releaseUrl = result.htmlUrl;
  } catch (cause) {
    status.error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    status.pending = "";
  }
}

async function openUpdatesPage() {
  const status = update;
  if (status.pending) return;
  status.pending = "open";
  status.error = "";
  try {
    await openDownloadPage(status.releaseUrl || undefined);
  } catch (cause) {
    status.error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    status.pending = "";
  }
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
    <button type="button" aria-current={section === "general" ? "page" : undefined} onclick={() => goToSection("general")}>
      <FolderOpen size={14} /> {$messages.settings.general}
    </button>
    <button type="button" aria-current={section === "providers" ? "page" : undefined} onclick={() => goToSection("providers")}>
      <Bot size={14} /> {$ui("AI providers")}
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
            <option value={language.value} lang={language.value}>{language.status === "alpha" ? $ui("{0} (Alpha)", language.label) : language.label}</option>
          {/each}
        </select>
      </label>
      <div class="row">
        {$messages.settings.colorTheme}
        <div class="theme-options" role="group" aria-label={$messages.settings.colorTheme}>
          {#each ["light", "dark", "system"] as mode}
            {@const value = mode as ThemePreference}
            {@const hint = $messages.settings[`${value}Hint`]}
            <button type="button" class:active={themePreference === value} aria-pressed={themePreference === value}
              aria-describedby={settingsId + value} title={hint} onclick={() => onThemeChange(value)}>{$messages.settings[value]}</button>
            <span hidden id={settingsId + value}>{hint}</span>
          {/each}
        </div>
      </div>
      <label>
        {$messages.settings.themePack}
        <select value={missingPack ? "missing" : String(packIndex)} title={packHint} aria-describedby={settingsId + "pack"}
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
      <h2>{$ui("Updates")}</h2>
      <div class="row">
        {$ui("Release channel")}
        <div class="theme-options update-channel-options" role="group" aria-label={$messages.settings.updateChannel}>
          {#each ["auto", "stable", "beta", "alpha"] as channel}
            {@const value = channel as UpdateChannelPreference}
            {@const hint = $messages.settings[`${value}Hint`]}
            <button type="button" class:active={updateChannelPreference === value} aria-pressed={updateChannelPreference === value}
              aria-describedby={settingsId + value} title={hint} onclick={() => onUpdateChannelChange(value)}>{$messages.settings[value]}</button>
            <span hidden id={settingsId + value}>{hint}</span>
          {/each}
        </div>
      </div>
      <div class="row">
        {$ui("Daena Archive")} · {$ui("v{0}", version)}
        <div class="update-actions">
          <button type="button" class="download" onclick={openUpdatesPage} disabled={Boolean(update.pending)}>
            {update.releaseUrl ? $ui("View release") : $messages.settings.downloadPage}
          </button>
          <button type="button" class="quiet-button" onclick={checkForUpdate} disabled={Boolean(update.pending)}>
            {update.pending === "check" ? $messages.settings.checking : $messages.settings.checkForUpdate}
          </button>
        </div>
      </div>
      <p class="update-status" class:error={update.error} role="status">{updateMessage}</p>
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
              <button type="button" aria-label={$messages.settings.removeRecent(recent.name)}
                onclick={() => onRemoveRecent(recent.root)}><X size={14} /></button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</SettingsLayout>

<style>
section { font: var(--type-row); overflow-wrap: anywhere; }
section + section { margin-top: 12px; padding-top: 14px; border-top: 1px solid var(--line); }
h2 { font: var(--type-section); margin: 0 0 8px; }
label, .row, li, .update-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 12px;
}
label, .row, li {
  justify-content: space-between;
  min-height: 44px;
  padding: 4px 0;
}
label, .row, .update-status { max-inline-size: 34rem; }
label, .row {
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
button { cursor: pointer; }
.theme-options button, li button, .download {
  min-height: var(--control-min-height);
  padding: 6px 12px;
  background: transparent;
  color: var(--ink);
  border: none;
  font: var(--type-control);
}
.update-channel-options { grid-template-columns: repeat(4, minmax(0, 1fr)); width: min(100%, 17rem); }
.theme-options button { min-width: 0; padding-inline: 5px; overflow-wrap: anywhere; }
.theme-options button:first-child { border-radius: 5px 0 0 5px; }
.theme-options button:last-of-type { border-radius: 0 5px 5px 0; }
.theme-options button:hover, li button:hover { background: var(--selection-bg); }
.theme-options button.active { color: var(--action-ink); background: var(--action-bg); font-weight: 650; }
.download { color: var(--link-ink); font-weight: 600; padding-inline: 0; }
.download:hover { text-decoration: underline; }
button:disabled { cursor: default; color: var(--unavailable-ink); }
p, small { color: var(--secondary-ink); font: var(--type-control); }
p:empty { margin: 0; }
.error { color: var(--danger); }
ul { margin: 0; padding: 0; }
li small { min-width: 0; flex: 1 1 16rem; text-align: end; }
li button { display: grid; place-items: center; width: var(--control-min-height); padding: 0; }
@container workbench (max-width: 540px) {
  label, .row { grid-template-columns: minmax(0, 1fr); align-items: stretch; gap: 8px; padding-block: 8px; }
  select { width: 100%; }
}
</style>
