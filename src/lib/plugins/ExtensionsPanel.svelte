<script lang="ts">
import ProjectSectionHeading from "$lib/shell/ProjectSectionHeading.svelte";
import { onMount, tick } from "svelte";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import {
  ArrowUpCircle,
  BookOpen,
  CalendarDays,
  Castle,
  Check,
  ChevronDown,
  Compass,
  ExternalLink,
  FileUp,
  Globe,
  Languages,
  Map as MapIcon,
  Package,
  PackageMinus,
  PenLine,
  Puzzle,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
} from "@lucide/svelte";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { MissingProjectPlugin, PluginAdminEntry, PluginCatalogEntry } from "$lib/project/types";
import ExtensionPermissions from "./ExtensionPermissions.svelte";
import { installedAtLabel } from "./labels";
import {
  installedReleaseState,
  matchesExtension,
  matchesRelease,
  missingVersionNotice,
  releaseLinks,
  sortedCatalog,
  updateCandidate,
  type ExtensionActions,
  type ExtensionNotice,
  type InstallProgress,
} from "./extensions";

let {
  adminPlugins,
  missingPlugins,
  adminBusy,
  adminError,
  pluginActionId,
  installing,
  extensionNotice,
  registryCatalog,
  registryBusy,
  registryError,
  catalogSource,
  catalogSavedAt,
  actions,
}: {
  adminPlugins: PluginAdminEntry[] | null;
  missingPlugins: MissingProjectPlugin[];
  adminBusy: boolean;
  adminError: string;
  pluginActionId: string | null;
  installing: InstallProgress;
  extensionNotice: ExtensionNotice | null;
  registryCatalog: PluginCatalogEntry[];
  registryBusy: boolean;
  registryError: string;
  catalogSavedAt: number | null;
  catalogSource: "none" | "saved" | "fresh";
  actions: ExtensionActions;
} = $props();

const panelId = $props.id();
let panel: HTMLDivElement;
onMount(() => {
  // WebKit can move focus to the workbench while a system file picker is open.
  function rememberTrigger(event: MouseEvent) {
    const button = event.target instanceof Element && event.target.closest("button");
    if (button) actions.rememberTrigger(button);
  }
  panel.addEventListener("click", rememberTrigger, true);
  return () => panel.removeEventListener("click", rememberTrigger, true);
});

const sections = ["Installed", "Discover", "Updates"] as const;
const sectionIcons = { Installed: Package, Discover: Compass, Updates: ArrowUpCircle };
const bundledIcons: Record<string, typeof Puzzle> = {
  "daena.lore": BookOpen,
  "daena.timeline": CalendarDays,
  "daena.writing": PenLine,
  "daena.language": Languages,
  "daena.houses": Castle,
  "daena.maps": MapIcon,
};
let section = $state<(typeof sections)[number]>("Installed");
let query = $state("");
let stateFilter = $state("");
let origin = $state("");
let sort = $state<"downloads" | "name">("downloads");
let managing = $state<string | null>(null);
let linkError = $state("");
let busy = $derived(!!installing || adminBusy || !!pluginActionId);
let plugins = $derived(adminPlugins ?? []);
let filtered = $derived(plugins.filter((p) => matchesExtension(p, query, stateFilter, origin)));
let updates = $derived(
  plugins.flatMap((plugin) => {
    const target = updateCandidate(plugin);
    return target ? [{ plugin, target }] : [];
  }),
);
let entries = $derived(sortedCatalog(registryCatalog, sort));
const firstVisit = $derived(catalogSource === "none");
const refresh = $derived(actions.catalogRefresh);

let checkedThisVisit = false;
$effect(() => {
  if (section !== "Discover" || !refresh.enabled) {
    checkedThisVisit = false;
    return;
  }
  // Wait for the local catalog timestamp. Manual retries never trigger another automatic request.
  if (checkedThisVisit || busy) return;
  checkedThisVisit = true;
  if (!registryBusy && refresh.beginIfDue(catalogSavedAt)) void actions.refreshPluginRegistry();
});

async function switchExtension(plugin: PluginAdminEntry, button: HTMLButtonElement) {
  if (busy) return;
  await actions.togglePluginEnabled(plugin);
  await tick();
  // A state filter can remove the focused switch as soon as the project updates.
  if (!button.isConnected && panel?.isConnected && document.activeElement === document.body) {
    panel.querySelector<HTMLSelectElement>(".filters select")?.focus();
  }
}

async function retryAdmin() {
  if (busy) return;
  await actions.retryAdmin();
  await tick();
  if (panel?.isConnected && document.activeElement === document.body) {
    const next = panel.querySelector<HTMLButtonElement>("[data-extension-action] button:enabled");
    (next ?? panel.querySelector<HTMLButtonElement>('[aria-pressed="true"]'))?.focus();
  }
}

async function openLink(url: string) {
  linkError = "";
  try {
    await openUrl(url);
  } catch {
    linkError = $ui("Could not open {0}. Copy the address into your browser.", url);
  }
}
</script>

{#snippet releaseAction(plugin: PluginAdminEntry, version: string, inNotice = false)}
  {@const state = installedReleaseState(plugin, version)}
  {#if state === "enable"}
    <button
      class:primary={!inNotice}
      disabled={busy}
      aria-label={$ui("Enable in this project · {0}", plugin.name)}
      onclick={() => !busy && !plugin.enabled && actions.togglePluginEnabled(plugin)}>
      {$ui("Enable in this project")}
    </button>
  {:else if state === "update"}
    <button
      class="update"
      disabled={busy}
      aria-label={$ui("Review update for {0} to {1}", plugin.name, version)}
      onclick={() => actions.previewUpgrade(plugin, version)}>
      <ArrowUpCircle size={15} aria-hidden="true" />
      {$ui("Review update to {0}", version)}
    </button>
  {:else if state === "enabled"}
    <strong class="line"><Check size={16} aria-hidden="true" /> {$ui("Enabled in this project")}</strong>
  {:else if state === "theme"}
    <span>{$ui("Choose the theme in Appearance.")}</span>
  {:else if state === "missing"}
    <span class="warning">{missingVersionNotice(plugin)}</span>
  {:else if state === "quarantined"}
    <span class="warning">{$ui("Quarantined. Retry from Installed.")}</span>
  {:else if state === "dependencies"}
    <span class="warning">
      {plugin.dependencyState.error
        ? $ui("Dependency problem. {0}", $nativeErrorText(plugin.dependencyState.error))
        : $ui("Dependency problem.")}
    </span>
  {:else if state === "other-version"}
    <span>
      {plugin.enabled
        ? $ui("This project uses v{0}.", plugin.selectedVersion ?? plugin.version)
        : $ui("Enable v{0} from Installed to use it in this project.", plugin.selectedVersion ?? plugin.version)}
    </span>
  {:else if !inNotice}
    <strong>{$ui("Installed · {0}", version)}</strong>
  {/if}
{/snippet}

<div class="extensions" bind:this={panel}>
  <header>
    <ProjectSectionHeading title={$ui("Extensions")} />
    <button class:primary={section !== "Discover" || !firstVisit} onclick={actions.installFromPicker} disabled={busy}>
      <FileUp size={16} aria-hidden="true" />
      {$ui("Install from file")}
    </button>
  </header>
  <div class="sections" role="group" aria-label={$ui("Extension views")}>
    {#each sections as item}
      {@const Icon = sectionIcons[item]}
      <button aria-pressed={item === section} onclick={() => (section = item)}>
        <Icon size={16} aria-hidden="true" />
        {$ui(item)}
        {#if item === "Updates" && updates.length}<span class="count">{updates.length}</span>{/if}
      </button>
    {/each}
  </div>
  <div role="status" aria-atomic="true" data-extension-action tabindex="-1">
    {#if installing || adminBusy || pluginActionId}
      <p class="note">
        {installing === "checking"
          ? $ui("Checking package…")
          : installing
            ? $ui("Installing…")
            : pluginActionId
              ? $ui("Updating extension…")
              : $ui("Loading extensions…")}
      </p>
    {:else}
      {#if adminError}
        <div class="note row warning">
          <span>{adminError}</span>
          <button onclick={retryAdmin}>{$ui("Retry loading extensions")}</button>
        </div>
      {/if}
      {#if extensionNotice}
        {@const release = extensionNotice.installed}
        {@const plugin = release && plugins.find((p) => p.id === release.id)}
        {@const target = plugin?.installedVersions.find((v) => v.version === release?.version)}
        <div class="note row" class:warning={extensionNotice.error}>
          <span>{extensionNotice.message}</span>
          {#if release && plugin && matchesRelease(release, plugin.id, target)}
            {@render releaseAction(plugin, release.version, true)}
          {/if}
        </div>
      {/if}
    {/if}
  </div>
  {#if section === "Installed"}
    {#if adminPlugins && missingPlugins.length}
      <section class="missing" aria-label={$ui("Missing extensions")}>
        <h3>{$ui("Missing extensions")}</h3>
        <p>
          {$ui("This project uses versions that aren’t installed in your profile. Your project data is preserved.")}
        </p>
        {#each missingPlugins as missing (missing.id)}
          {@const listing = registryCatalog.find((entry) => entry.id === missing.id)}
          {@const name = listing?.name || missing.id}
          <div class="row">
            <div class="copy">
              <strong>{name} · v{missing.version}</strong>
              {#if listing?.name}<p>{missing.id}</p>{/if}
            </div>
            <div class="actions">
              {#if listing && listing.version === missing.version && listing.compatible !== false}
                <button
                  class="primary"
                  aria-label={$ui("Review {0} {1} from Discover", name, missing.version)}
                  disabled={busy || registryBusy}
                  onclick={() => actions.installFromCatalog(listing)}>
                  <ShieldCheck size={15} aria-hidden="true" />
                  {$ui("Review v{0}", missing.version)}
                </button>
              {/if}
              <button
                aria-label={$ui("Install {0} {1} from file", name, missing.version)}
                disabled={busy}
                onclick={actions.installFromPicker}>
                <FileUp size={15} aria-hidden="true" />
                {$ui("Install from file")}
              </button>
            </div>
          </div>
        {/each}
      </section>
    {/if}
    <p>{$ui("Extensions are installed for your profile. Turn them on or off for this project.")}</p>
    <div class="filters">
      <label class="search">
        <Search size={16} aria-hidden="true" />
        <input
          type="search"
          aria-label={$ui("Search installed extensions")}
          placeholder={$ui("Search name, ID or publisher")}
          bind:value={query} />
      </label>
      <label class="select"
        ><select aria-label={$ui("Filter by project state")} bind:value={stateFilter}>
          <option value="">{$ui("All states")}</option><option value="enabled">{$ui("Enabled")}</option><option
            value="disabled">{$ui("Disabled")}</option>
        </select><ChevronDown size={15} aria-hidden="true" /></label>
      <label class="select"
        ><select aria-label={$ui("Filter by origin")} bind:value={origin}>
          <option value="">{$ui("All origins")}</option><option value="bundled">{$ui("Included with Daena")}</option
          ><option value="installed">{$ui("Profile installs")}</option>
        </select><ChevronDown size={15} aria-hidden="true" /></label>
    </div>
    {#if adminPlugins}
      <div class="row results">
        <span role="status"
          >{$ui(
            plugins.length === 1 ? "{0} of {1} extension" : "{0} of {1} extensions",
            filtered.length,
            plugins.length,
          )}</span>
        {#if query || stateFilter || origin}
          <button
            class="link"
            onclick={() => {
              query = stateFilter = origin = "";
              panel.querySelector("input")?.focus();
            }}>{$ui("Clear filters")}</button>
        {/if}
      </div>
      {#each filtered as plugin (plugin.id)}
        {@const expanded = managing === plugin.id}
        {@const dependencies = plugin.dependencyState.order.filter((id) => id !== plugin.id)}
        {@const update = updateCandidate(plugin)}
        {@const bundled = plugin.distribution.origin === "bundled"}
        {@const missingSelection = missingVersionNotice(plugin)}
        {@const Icon = bundled ? (bundledIcons[plugin.id] ?? Package) : Puzzle}
        <article aria-label={plugin.name}>
          <div class="row installed">
            <div class="identity">
              <span class="mark" class:bundled><Icon size={20} aria-hidden="true" /></span>
              <div class="copy">
                <div class="line">
                  <h3>{plugin.name}</h3>
                  <span class="version-label"
                    >v{missingSelection ? plugin.version : (plugin.selectedVersion ?? plugin.version)}</span>
                  {#if plugin.stability && plugin.stability !== "stable"}<span class="badge"
                      >{$ui(plugin.stability)}</span
                    >{/if}
                </div>
                <p>{plugin.publisher} · {bundled ? $ui("Included with Daena") : $ui("Installed in profile")}</p>
                {#if update}
                  <button
                    class="update"
                    disabled={busy}
                    aria-label={$ui("Review update to {0} for {1}", update.version, plugin.name)}
                    onclick={() => actions.previewUpgrade(plugin, update.version)}>
                    <ArrowUpCircle size={14} aria-hidden="true" />
                    {$ui("Review update to {0}", update.version)}
                  </button>
                {/if}
              </div>
            </div>
            <div class="actions">
              <button
                class="power"
                role="switch"
                aria-checked={plugin.enabled}
                aria-disabled={busy || !!missingSelection}
                aria-describedby={missingSelection ? `missing-${plugin.id}` : undefined}
                aria-label={$ui("{0} enabled in this project", plugin.name)}
                onclick={(event) => !missingSelection && switchExtension(plugin, event.currentTarget)}>
                <span class="track" aria-hidden="true"></span>
                {plugin.enabled ? $ui("Enabled") : $ui("Disabled")}
              </button>
              <button
                class="manage-toggle"
                aria-expanded={expanded}
                aria-label={$ui("Manage {0}", plugin.name)}
                onclick={() => (managing = expanded ? null : plugin.id)}>
                {$ui("Manage")}
                <ChevronDown size={15} aria-hidden="true" />
              </button>
            </div>
          </div>
          {#if missingSelection}
            <p class="note warning" id="missing-{plugin.id}">{missingSelection}</p>
          {/if}
          {#if !plugin.dependencyState.resolved}
            <p class="warning">
              {plugin.dependencyState.error
                ? $ui("Dependency problem. {0}", $nativeErrorText(plugin.dependencyState.error))
                : $ui("Dependency problem.")}
            </p>
          {/if}
          {#if plugin.lifecycle.failures || plugin.lifecycle.lastError || plugin.lifecycle.state === "quarantined"}
            <div class="note warning">
              <p>
                {$ui(
                  plugin.lifecycle.failures === 1 ? "{0} failure · {1}" : "{0} failures · {1}",
                  plugin.lifecycle.failures,
                  $ui(plugin.lifecycle.state),
                )}
              </p>
              <p>{plugin.lifecycle.lastError ? $nativeErrorText(plugin.lifecycle.lastError) : ""}</p>
              {#if plugin.lifecycle.state === "quarantined"}
                <button
                  disabled={busy}
                  aria-label={$ui("Retry {0}", plugin.name)}
                  onclick={() => actions.retryPlugin(plugin)}
                  ><RefreshCw size={15} aria-hidden="true" /> {$ui("Retry")}</button>
              {/if}
            </div>
          {/if}
          {#if expanded}
            <div class="manage">
              <div class="row">
                <h4><ShieldCheck size={17} aria-hidden="true" /> {$ui("Project permissions")}</h4>
                {#if plugin.enabled && plugin.capabilities.length}
                  <button
                    class="edit"
                    aria-label={$ui("Change permissions for {0}", plugin.name)}
                    disabled={busy}
                    onclick={() => actions.reviewPluginCapabilities(plugin)}
                    ><SlidersHorizontal size={15} aria-hidden="true" />{$ui("Change permissions")}</button>
                {/if}
              </div>
              <ExtensionPermissions
                capabilities={plugin.capabilities}
                enabled={plugin.enabled}
                granted={plugin.grantedCapabilities} />
              <h4>{$ui("Dependencies")}</h4>
              <p>
                {dependencies.join(" → ") ||
                  (plugin.dependencyState.resolved
                    ? $ui("None")
                    : plugin.dependencyState.error
                      ? $nativeErrorText(plugin.dependencyState.error)
                      : "")}
              </p>
              <details>
                <summary aria-label={$ui("Technical details for {0}", plugin.name)}>{$ui("Technical details")}</summary>
                <p>
                  {$ui(
                    "{0} · {1} · Host API {2} · Data format {3}",
                    plugin.id,
                    $ui(plugin.kind),
                    plugin.hostApi,
                    plugin.dataVersion,
                  )}
                </p>
                {#if plugin.namespaces.length}<p>{$ui("Namespaces · {0}", plugin.namespaces.join(", "))}</p>{/if}
                {#each plugin.services.provides as service}<p>
                    {$ui("Provides {0}@{1}", service.name, service.major)}
                  </p>{/each}
                {#each plugin.services.consumes as service}<p>
                    {$ui("Uses {0}@{1}", service.name, service.major)}
                  </p>{/each}
                {#each plugin.events.publishes as event}<p>
                    {$ui("Publishes {0}@{1}", event.name, event.version)}
                  </p>{/each}
                {#each plugin.events.subscribes as event}<p>
                    {$ui("Subscribes to {0}@{1}", event.name, event.version)}
                  </p>{/each}
                {#each plugin.migrations as migration}
                  <p>
                    {$ui(
                      migration.recovery === "backup" ? "Migration {0} → {1} · with backup" : "Migration {0} → {1}",
                      migration.from,
                      migration.to,
                    )}
                  </p>
                {/each}
              </details>
              <h4>{$ui("Versions")}</h4>
              {#if plugin.distribution.canUninstall}
                <p>
                  {plugin.enabled
                    ? $ui(
                        "Uninstalling removes code from your profile and keeps project data. Disable this extension to remove the selected version.",
                      )
                    : $ui("Uninstalling removes code from your profile and keeps project data.")}
                </p>
              {/if}
              {#each plugin.installedVersions as v (v.version)}
                <div class="row version">
                  <div class="identity">
                    <strong>{v.isSelected ? $ui("{0} · Selected", v.version) : v.version}</strong>
                    {#if v.rollbackBlockedByMigration}
                      <p>
                        {$ui("Data migrated. Go to Data & recovery → Extension backups to restore a separate project.")}
                      </p>
                    {/if}
                    {#if !v.bundled}
                      <p>{v.signed ? $ui("Signed") : $ui("Unsigned")} · {installedAtLabel(v.installedAt)}</p>
                      <details>
                        <summary aria-label={$ui("Package details for {0} {1}", plugin.name, v.version)}
                          >{$ui("Package details")}</summary>
                        <p>{v.publisher}</p>
                        <code>{v.digest}</code>
                      </details>
                    {/if}
                  </div>
                  {#if plugin.enabled && v.rollbackAvailable}
                    <button
                      disabled={busy}
                      aria-label={$ui("Roll back {0} to {1}", plugin.name, v.version)}
                      onclick={() => actions.confirmRollback(plugin, v.version)}
                      ><RotateCcw size={15} aria-hidden="true" /> {$ui("Roll back")}</button>
                  {/if}
                  {#if plugin.distribution.canUninstall && !(v.isSelected && plugin.enabled)}
                    <button
                      disabled={busy}
                      class="uninstall"
                      aria-label={$ui("Uninstall {0} {1}", plugin.name, v.version)}
                      onclick={() => actions.confirmUninstall(plugin, v.version)}
                      ><PackageMinus size={15} aria-hidden="true" />{$ui("Uninstall")}</button>
                  {/if}
                </div>
              {/each}
              <div class="removal">
                <h4>{$ui("Project data")}</h4>
                <p>
                  {$ui(
                    "Deleting data leaves the extension installed and disabled. Find the backup in Data & recovery → Extension backups.",
                  )}
                </p>
                {#if plugin.enabled}<p>{$ui("Disable the extension before deleting its data.")}</p>
                {:else}
                  <button
                    class="danger"
                    disabled={busy}
                    aria-label={$ui("Delete project data for {0}", plugin.name)}
                    onclick={() => actions.openDeleteData(plugin)}
                    ><Trash2 size={15} aria-hidden="true" />{$ui("Delete project data…")}</button>
                {/if}
              </div>
            </div>
          {/if}
        </article>
      {:else}
        <p class="note">
          {plugins.length ? $ui("No extensions match these filters.") : $ui("No extensions installed.")}
        </p>
      {/each}
    {/if}
  {:else if section === "Discover"}
    <div class="catalog" class:intro={firstVisit}>
      <div class="row">
        {#if firstVisit}
          <img src="/illustrations/notebook-compass.svg" alt="" width="220" height="104" />
          <h3>{$ui("Discover community extensions")}</h3>
          <p>{$ui("Explore new tools, integrations, and workspaces created by the Daena community.")}</p>
        {:else}
          <h3>{$ui("Community extensions")}</h3>
        {/if}
        <button
          class:primary={firstVisit}
          disabled={registryBusy || busy}
          aria-describedby={firstVisit ? panelId + "-connection" : undefined}
          onclick={actions.refreshPluginRegistry}>
          {#if registryBusy}
            <RefreshCw class="loading-icon" size={15} aria-hidden="true" /> {$ui("Loading catalog…")}
          {:else if registryError}
            <RotateCcw size={15} aria-hidden="true" /> {$ui("Try again")}
          {:else if firstVisit}
            <Compass size={16} aria-hidden="true" /> {$ui("Browse extensions")}
          {:else}
            <RefreshCw size={14} aria-hidden="true" /> {$ui("Refresh catalog")}
          {/if}
        </button>
        {#if firstVisit}
          <p class="connection" id={panelId + "-connection"}>
            <Globe size={14} aria-hidden="true" />{$ui("Browsing connects to GitHub to load the catalog.")}
            <br />{$ui("Nothing is installed automatically.")}
          </p>
        {/if}
      </div>
      <div role="status" aria-atomic="true">
        {#if registryBusy}
          <span class="sr-only">{$ui("Loading catalog…")}</span>
        {:else if registryError}
          <p class="note warning">
            {$ui(
              firstVisit
                ? "Catalog unavailable. You can still install from a file. {0}"
                : "Catalog unavailable. Showing saved results. {0}",
              $nativeErrorText(registryError),
            )}
          </p>
        {/if}
        {#if !firstVisit && catalogSavedAt}
          <p>{$ui("Catalog saved {0}", installedAtLabel(catalogSavedAt))}</p>
        {:else if catalogSource === "saved" && !registryBusy && !registryError}
          <p>{$ui("Showing the saved catalog. Refresh to check for changes.")}</p>
        {/if}
        {#if !entries.length && !firstVisit && !registryBusy}
          <p>{$ui("No community extensions are listed yet.")}</p>
        {/if}
      </div>
      <div class="catalog-preference">
        <button
          class="power"
          role="switch"
          aria-checked={refresh.enabled}
          aria-describedby={panelId + "-automatic"}
          onclick={() => refresh.setEnabled(!refresh.enabled)}>
          <span class="track" aria-hidden="true"></span>
          {$ui("Automatically refresh the catalog")}
        </button>
        <p id={panelId + "-automatic"}>
          {$ui("Check GitHub when you open Discover, at most once every 24 hours across all projects on this device.")}
        </p>
        {#if refresh.storageError}
          <p role="alert" class="note warning">
            {$ui("Could not save this preference. Automatic refresh is off for this session.")}
          </p>
        {/if}
      </div>
    </div>
    {#if entries.length}
      <div class="row results">
        <p>{$ui("GitHub downloads include updates and repeat downloads.")}</p>
        <label class="select"
          ><select aria-label={$ui("Sort community extensions")} bind:value={sort}>
            <option value="downloads">{$ui("Most downloaded")}</option><option value="name">{$ui("Name A–Z")}</option>
          </select><ChevronDown size={15} aria-hidden="true" /></label>
      </div>
    {/if}
    {#if linkError}<p role="alert" class="warning">{linkError}</p>{/if}
    {#each entries as entry (entry.id + "@" + entry.version)}
      {@const installed = plugins.find((p) => p.id === entry.id)}
      {@const present = installed?.installedVersions.find((v) => v.version === entry.version)}
      {@const links = releaseLinks(entry.artifactUrl)}
      <article aria-label={entry.name}>
        <div class="row">
          <div class="identity">
            <h3>{entry.name}</h3>
            <p>{entry.version} · {entry.publisher}</p>
            <p>
              {entry.downloads == null
                ? $ui("GitHub downloads unknown")
                : $ui(
                    entry.downloads === 1 ? "{0} GitHub download" : "{0} GitHub downloads",
                    entry.downloads.toLocaleString(),
                  )} ·
              {entry.compatible == null
                ? $ui("Compatibility checked during review")
                : entry.compatible
                  ? $ui("Compatible")
                  : $ui("Requires host API {0}", entry.hostApi ?? $ui("unknown"))}
            </p>
            {#if entry.downloadsAsOf}
              <p>{$ui("Downloads counted {0}", installedAtLabel(entry.downloadsAsOf))}</p>
            {:else if entry.observedAt}
              <p>{$ui("Release last seen {0}", installedAtLabel(entry.observedAt))}</p>
            {/if}
          </div>
          <div data-extension-action tabindex="-1">
            {#if installing && installing !== "checking" && matchesRelease(entry, installing.id, installing)}
              <strong>{$ui("Installing…")}</strong>
            {:else if installed && present}
              {#if matchesRelease(entry, installed.id, present)}
                {@render releaseAction(installed, entry.version)}
              {:else}
                <span class="warning">
                  {$ui("The installed package could not be matched to this release. Check its details in Installed.")}
                </span>
              {/if}
            {:else if adminPlugins && entry.compatible !== false}
              <button
                class="primary"
                aria-label={$ui("Review {0} {1}", entry.name, entry.version)}
                disabled={busy || registryBusy}
                onclick={() => actions.installFromCatalog(entry)}
                ><ShieldCheck size={15} aria-hidden="true" /> {$ui("Review {0}", entry.version)}</button>
            {/if}
          </div>
        </div>
        {#if installed && !present}<p>
            {$ui("Installed versions · {0}", installed.installedVersions.map((v) => v.version).join(", "))}
          </p>{/if}
        {#if entry.releaseNotes}
          <details>
            <summary>{$ui("Release notes for {0}", entry.version)}</summary>
            <p class="notes">{entry.releaseNotes}</p>
          </details>
        {/if}
        {#if links}
          <div class="line">
            <button
              class="link"
              aria-label={$ui("Source for {0} on GitHub", entry.name)}
              onclick={() => openLink(links.source)}>
              {$ui("Source")}
              <ExternalLink size={13} aria-hidden="true" />
            </button>
            <button
              class="link"
              aria-label={$ui("Release for {0} on GitHub", entry.name)}
              onclick={() => openLink(links.release)}>
              {$ui("Release")}
              <ExternalLink size={13} aria-hidden="true" />
            </button>
          </div>
        {/if}
      </article>
    {/each}
  {:else}
    <p>{$ui("Install a newer version from a file or Discover. Review it here before changing this project.")}</p>
    {#each updates as { plugin, target } (plugin.id)}
      {@const listing = registryCatalog.find((e) => matchesRelease(e, plugin.id, target))}
      <article aria-label={plugin.name}>
        <div class="row">
          <div class="identity">
            <h3>{plugin.name}</h3>
            <p>{plugin.selectedVersion} → {target.version} · {target.publisher}</p>
          </div>
          <button
            disabled={busy}
            class="update"
            aria-label={$ui("Review update for {0} to {1}", plugin.name, target.version)}
            onclick={() => actions.previewUpgrade(plugin, target.version)}
            ><ArrowUpCircle size={15} aria-hidden="true" /> {$ui("Review update")}</button>
        </div>
        <p class="notes">{listing?.releaseNotes || $ui("No release notes available.")}</p>
      </article>
    {:else}
      {#if adminPlugins}<p class="note">{$ui("No pending updates for enabled extensions.")}</p>{/if}
    {/each}
  {/if}
</div>

<style>
.extensions {
  container-type: inline-size;
  min-width: 0;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
header,
.row,
.line,
.sections,
.actions,
.installed .identity {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}
header,
.row {
  justify-content: space-between;
}
h3,
h4,
p {
  margin: 0;
}
h3 {
  font-size: 16px;
  line-height: 1.35;
}
h4 {
  font-size: 14px;
  display: flex;
  align-items: center;
  gap: 6px;
}
p,
.results {
  color: var(--ink-soft);
}
button,
input,
select {
  max-width: 100%;
  min-width: 0;
  min-height: 36px;
  padding: 6px 12px;
  font: inherit;
  font-size: 13px;
  color: var(--ink);
  border-radius: 8px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
}
button,
select,
summary {
  cursor: pointer;
}
button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-weight: 600;
  white-space: normal;
}
button:hover,
button[aria-expanded="true"] {
  background: var(--surface-muted);
}
button[aria-expanded="true"] :global(svg) {
  transform: rotate(180deg);
}
button.primary {
  background: var(--accent-dark);
  color: var(--on-accent);
  border-color: transparent;
}
button:hover {
  text-decoration: underline;
}
button:disabled,
button[aria-disabled="true"] {
  opacity: 0.65;
  cursor: wait;
}
:is(button, input, select, summary):focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: 2px;
}
.sections {
  margin: 14px 0 16px;
  gap: 6px;
}
.sections button {
  color: var(--secondary-ink);
  border-color: transparent;
  background: transparent;
}
.sections button:hover {
  background: var(--surface-muted);
}
.sections [aria-pressed="true"] {
  color: var(--action-ink);
  background: var(--action-bg);
  font-weight: 700;
}
.catalog {
  border-top: 1px solid var(--line);
  padding-top: 18px;
}
.catalog.intro {
  text-align: center;
  padding-top: clamp(24px, 6cqi, 56px);
}
.intro .row {
  flex-direction: column;
  gap: 12px;
}
.intro img {
  width: min(220px, 70%);
  height: auto;
  margin-bottom: 8px;
}
:global(:root[data-theme="dark"]) .intro img {
  filter: invert(1) hue-rotate(180deg);
}
.intro h3 {
  max-width: 100%;
  font:
    500 24px/1.25 Georgia,
    serif;
}
.intro .row > p {
  max-width: min(100%, 46ch);
  text-wrap: balance;
}
.intro .primary {
  margin-top: 8px;
  padding-inline: 18px;
}
.connection :global(svg) {
  margin-inline-end: 6px;
  vertical-align: -2px;
}
.connection,
.catalog-preference p,
.catalog [role="status"] p {
  font-size: 13px;
  color: var(--secondary-ink);
}
.catalog-preference {
  margin-block: 16px;
}
.intro .catalog-preference {
  max-width: 54ch;
  margin: 24px auto 0;
  padding-top: 12px;
  border-top: 1px solid var(--line);
  text-wrap: balance;
}
.catalog-preference .track {
  flex-shrink: 0;
}
.catalog .note.warning {
  color: var(--warning);
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
@media (prefers-reduced-motion: no-preference) {
  .catalog :global(.loading-icon) {
    animation: spin 1.2s linear infinite;
  }
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
.count {
  display: inline-grid;
  place-items: center;
  min-width: 20px;
  height: 20px;
  border-radius: 10px;
  background: var(--accent-bg);
  color: var(--ink);
  font-size: 12px;
}
.missing {
  margin-bottom: 16px;
  padding: 14px 16px;
  background: var(--surface-subtle);
  border: 1px solid var(--line-strong);
  border-radius: 12px;
}
.missing .row {
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--line);
}
.filters {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(116px, auto) minmax(180px, auto);
  gap: 10px;
  margin-top: 16px;
}
.search,
.select {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
}
.search :global(svg),
.select :global(svg) {
  position: absolute;
  color: var(--ink-soft);
  pointer-events: none;
}
.search :global(svg) {
  left: 12px;
}
.select :global(svg) {
  right: 11px;
}
.search input,
.select select {
  box-sizing: border-box;
  appearance: none;
  -webkit-appearance: none;
  height: 40px;
  min-height: 40px;
  width: 100%;
  margin: 0;
  padding-block: 0;
  line-height: normal;
  background: var(--surface-subtle);
  border-color: color-mix(in srgb, var(--ink) 40%, var(--surface));
}
.search input {
  padding-left: 36px;
}
.select select {
  padding-right: 34px;
  cursor: pointer;
  text-overflow: ellipsis;
}
input::placeholder {
  color: var(--ink-soft);
  opacity: 1;
}
.results {
  margin: 8px 0;
  color: var(--ink-soft);
  font-size: 13px;
  min-height: 30px;
}
article {
  padding: 16px 0;
  border-top: 1px solid var(--line);
}
article:last-child {
  padding-bottom: 0;
}
.identity {
  flex: 1 1 230px;
  min-width: 0;
}
article p {
  font-size: 13px;
  margin: 3px 0;
}
.installed .identity {
  align-items: flex-start;
  gap: 12px;
}
.copy {
  flex: 1 1 150px;
  min-width: 0;
}
.mark {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  border-radius: 11px;
  background: var(--accent-bg);
  color: var(--accent-text);
}
.mark.bundled {
  background: var(--surface-muted);
  color: var(--ink-soft);
}
.version-label {
  font-size: 12px;
  color: var(--ink-soft);
  font-variant-numeric: tabular-nums;
}
.badge {
  padding: 1px 7px;
  color: var(--warning);
  background: var(--warning-bg);
  border-radius: 6px;
  font-size: 12px;
  text-transform: capitalize;
}
.actions {
  gap: 16px;
}
.power {
  gap: 8px;
  border: none;
  background: transparent;
  padding: 4px 2px;
  min-width: 106px;
  justify-content: flex-start;
}
.track {
  display: flex;
  align-items: center;
  background: var(--ink-soft);
  height: 22px;
  width: 38px;
  border-radius: 20px;
}
.track::before {
  content: "";
  background: var(--surface);
  border-radius: 50%;
  width: 16px;
  height: 16px;
  margin-left: 3px;
}
.power[aria-checked="true"] .track {
  background: var(--accent-dark);
}
.power[aria-checked="true"] .track::before {
  margin-left: auto;
  margin-right: 3px;
  background: var(--on-accent);
}
.power[aria-checked="false"] {
  color: var(--ink-soft);
}
.manage-toggle {
  background: var(--surface-muted);
  border-color: transparent;
  padding-inline: 14px;
}
.manage-toggle:hover,
.manage-toggle[aria-expanded="true"] {
  border-color: var(--ink-soft);
}
button.update {
  color: var(--ink);
  background: var(--accent-bg);
  border-color: transparent;
}
.copy .update {
  padding: 4px 8px;
  min-height: 28px;
  margin-top: 4px;
  font-size: 12px;
}
button.edit {
  background: var(--surface);
}
button.uninstall {
  background: transparent;
  color: var(--danger);
  border-color: transparent;
}
.link {
  min-height: 30px;
  border: none;
  background: transparent;
  padding: 3px;
  color: var(--accent-text);
  text-decoration: underline;
  text-underline-offset: 3px;
}
.note,
.manage {
  background: var(--surface-subtle);
  padding: 14px;
  margin: 12px 0;
  border-radius: 10px;
  color: var(--ink);
}
.warning {
  background: var(--warning-bg);
  color: var(--warning);
}
.notes {
  white-space: pre-line;
}
.manage > h4,
.removal {
  margin-top: 16px;
}
.version,
.removal {
  border-top: 1px solid var(--line);
  padding-top: 8px;
  margin-top: 8px;
  font-size: 13px;
}
summary {
  width: fit-content;
  padding: 6px 0;
  font-weight: 600;
}
.removal {
  margin-top: 16px;
  padding-top: 14px;
}
.danger {
  margin-top: 8px;
  color: var(--danger);
  border-color: currentColor;
  background: var(--danger-bg);
}
@container (max-width: 580px) {
  .search {
    grid-column: 1 / -1;
  }
  .filters {
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
  }
  .sections button {
    flex: 1 1 auto;
    padding-inline: 4px;
    font-size: 13px;
  }
  .manage {
    padding: 10px;
  }
  .installed .identity {
    flex-basis: 100%;
  }
  .actions {
    padding-left: 52px;
  }
}
@container (max-width: 380px) {
  .sections button :global(svg) {
    display: none;
  }
  .actions {
    padding-left: 0;
    gap: 8px;
    justify-content: space-between;
    width: 100%;
  }
  .filters {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
