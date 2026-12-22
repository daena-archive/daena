<script lang="ts">
import { onMount, tick } from "svelte";
import {
  ArrowUpCircle,
  BookOpen,
  CalendarDays,
  Castle,
  ChevronDown,
  Compass,
  ExternalLink,
  FileUp,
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
  matchesExtension,
  missingVersionNotice,
  releaseLinks,
  sortedCatalog,
  updateCandidate,
  type ExtensionActions,
} from "./extensions";

let {
  adminPlugins,
  missingPlugins,
  adminBusy,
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
  pluginActionId: string | null;
  installing: boolean;
  extensionNotice: { message: string; error?: boolean } | null;
  registryCatalog: PluginCatalogEntry[];
  registryBusy: boolean;
  registryError: string;
  catalogSavedAt: number | null;
  catalogSource: "none" | "saved" | "fresh";
  actions: ExtensionActions;
} = $props();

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
let busy = $derived(installing || adminBusy || !!pluginActionId);
let plugins = $derived(adminPlugins ?? []);
let filtered = $derived(plugins.filter((p) => matchesExtension(p, query, stateFilter, origin)));
let updates = $derived(
  plugins.flatMap((plugin) => {
    const target = updateCandidate(plugin);
    return target ? [{ plugin, target }] : [];
  }),
);
let entries = $derived(sortedCatalog(registryCatalog, sort));

async function switchExtension(plugin: PluginAdminEntry, button: HTMLButtonElement) {
  if (busy) return;
  await actions.togglePluginEnabled(plugin);
  await tick();
  // A state filter can remove the focused switch as soon as the project updates.
  if (!button.isConnected && panel?.isConnected && document.activeElement === document.body) {
    panel.querySelector<HTMLSelectElement>(".filters select")?.focus();
  }
}

async function openLink(url: string) {
  linkError = "";
  try {
    await openUrl(url);
  } catch {
    linkError = `Could not open ${url}. Copy the address into your browser.`;
  }
}
</script>

<div class="extensions" bind:this={panel}>
  <header>
    <h2>Extensions</h2>
    <button class="primary" onclick={actions.installFromPicker} disabled={busy}>
      <FileUp size={16} aria-hidden="true" /> Install from file
    </button>
  </header>
  <div class="sections" role="group" aria-label="Extension views">
    {#each sections as item}
      {@const Icon = sectionIcons[item]}
      <button aria-pressed={item === section} onclick={() => (section = item)}>
        <Icon size={16} aria-hidden="true" />
        {item}
        {#if item === "Updates" && updates.length}<span class="count">{updates.length}</span>{/if}
      </button>
    {/each}
  </div>
  <div role="status" aria-atomic="true">
    {#if installing || adminBusy || pluginActionId}
      <p class="note">
        {installing ? "Checking package…" : pluginActionId ? "Updating extension…" : "Loading extensions…"}
      </p>
    {:else if extensionNotice}
      <p class="note" class:warning={extensionNotice.error}>{extensionNotice.message}</p>
    {/if}
  </div>
  {#if section === "Installed"}
    {#if adminPlugins && missingPlugins.length}
      <section class="missing" aria-label="Missing extensions">
        <h3>Missing extensions</h3>
        <p>This project uses versions that aren’t installed in your profile. Your project data is preserved.</p>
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
                  aria-label={`Review ${name} ${missing.version} from Discover`}
                  disabled={busy || registryBusy}
                  onclick={() => actions.installFromCatalog(listing)}>
                  <ShieldCheck size={15} aria-hidden="true" /> Review v{missing.version}
                </button>
              {/if}
              <button
                aria-label={`Install ${name} ${missing.version} from file`}
                disabled={busy}
                onclick={actions.installFromPicker}>
                <FileUp size={15} aria-hidden="true" /> Install from file
              </button>
            </div>
          </div>
        {/each}
      </section>
    {/if}
    <p>Extensions are installed for your profile. Turn them on or off for this project.</p>
    <div class="filters">
      <label class="search">
        <Search size={16} aria-hidden="true" />
        <input
          type="search"
          aria-label="Search installed extensions"
          placeholder="Search name, ID or publisher"
          bind:value={query} />
      </label>
      <label class="select"
        ><select aria-label="Filter by project state" bind:value={stateFilter}>
          <option value="">All states</option><option value="enabled">Enabled</option><option value="disabled"
            >Disabled</option>
        </select><ChevronDown size={15} aria-hidden="true" /></label>
      <label class="select"
        ><select aria-label="Filter by origin" bind:value={origin}>
          <option value="">All origins</option><option value="bundled">Included with Daena</option><option
            value="installed">Profile installs</option>
        </select><ChevronDown size={15} aria-hidden="true" /></label>
    </div>
    {#if adminPlugins}
      <div class="row results">
        <span role="status">{filtered.length} of {plugins.length} extensions</span>
        {#if query || stateFilter || origin}
          <button
            class="link"
            onclick={() => {
              query = stateFilter = origin = "";
              panel.querySelector("input")?.focus();
            }}>Clear filters</button>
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
                  {#if plugin.stability && plugin.stability !== "stable"}<span class="badge">{plugin.stability}</span
                    >{/if}
                </div>
                <p>{plugin.publisher} · {bundled ? "Included with Daena" : "Installed in profile"}</p>
                {#if update}
                  <button
                    class="update"
                    disabled={busy}
                    aria-label={`Review update to ${update.version} for ${plugin.name}`}
                    onclick={() => actions.previewUpgrade(plugin, update.version)}>
                    <ArrowUpCircle size={14} aria-hidden="true" /> Review update to {update.version}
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
                aria-label={`${plugin.name} enabled in this project`}
                onclick={(event) => !missingSelection && switchExtension(plugin, event.currentTarget)}>
                <span class="track" aria-hidden="true"></span>
                {plugin.enabled ? "Enabled" : "Disabled"}
              </button>
              <button
                class="manage-toggle"
                aria-expanded={expanded}
                aria-label={`Manage ${plugin.name}`}
                onclick={() => (managing = expanded ? null : plugin.id)}>
                Manage <ChevronDown size={15} aria-hidden="true" />
              </button>
            </div>
          </div>
          {#if missingSelection}
            <p class="note warning" id="missing-{plugin.id}">{missingSelection}</p>
          {/if}
          {#if !plugin.dependencyState.resolved}
            <p class="warning">Dependency problem. {plugin.dependencyState.error}</p>
          {/if}
          {#if plugin.lifecycle.failures || plugin.lifecycle.lastError || plugin.lifecycle.state === "quarantined"}
            <div class="note warning">
              <p>
                {plugin.lifecycle.failures}
                {plugin.lifecycle.failures === 1 ? "failure" : "failures"} · {plugin.lifecycle.state}
              </p>
              <p>{plugin.lifecycle.lastError}</p>
              {#if plugin.lifecycle.state === "quarantined"}
                <button disabled={busy} aria-label={`Retry ${plugin.name}`} onclick={() => actions.retryPlugin(plugin)}
                  ><RefreshCw size={15} aria-hidden="true" /> Retry</button>
              {/if}
            </div>
          {/if}
          {#if expanded}
            <div class="manage">
              <div class="row">
                <h4><ShieldCheck size={17} aria-hidden="true" /> Project permissions</h4>
                {#if plugin.enabled && plugin.capabilities.length}
                  <button
                    class="edit"
                    aria-label={`Change permissions for ${plugin.name}`}
                    disabled={busy}
                    onclick={() => actions.reviewPluginCapabilities(plugin)}
                    ><SlidersHorizontal size={15} aria-hidden="true" />Change permissions</button>
                {/if}
              </div>
              <ExtensionPermissions
                capabilities={plugin.capabilities}
                enabled={plugin.enabled}
                granted={plugin.grantedCapabilities} />
              <h4>Dependencies</h4>
              <p>
                {dependencies.join(" → ") || (plugin.dependencyState.resolved ? "None" : plugin.dependencyState.error)}
              </p>
              <details>
                <summary aria-label={`Technical details for ${plugin.name}`}>Technical details</summary>
                <p>{plugin.id} · {plugin.kind} · Host API {plugin.hostApi} · Data format {plugin.dataVersion}</p>
                {#if plugin.namespaces.length}<p>Namespaces · {plugin.namespaces.join(", ")}</p>{/if}
                {#each plugin.services.provides as service}<p>Provides {service.name}@{service.major}</p>{/each}
                {#each plugin.services.consumes as service}<p>Uses {service.name}@{service.major}</p>{/each}
                {#each plugin.events.publishes as event}<p>Publishes {event.name}@{event.version}</p>{/each}
                {#each plugin.events.subscribes as event}<p>Subscribes to {event.name}@{event.version}</p>{/each}
                {#each plugin.migrations as migration}
                  <p>
                    Migration {migration.from} → {migration.to}{migration.recovery === "backup" ? " · with backup" : ""}
                  </p>
                {/each}
              </details>
              <h4>Versions</h4>
              {#if plugin.distribution.canUninstall}
                <p>
                  Uninstalling removes code from your profile and keeps project data.
                  {plugin.enabled ? "Disable this extension to remove the selected version." : ""}
                </p>
              {/if}
              {#each plugin.installedVersions as v (v.version)}
                <div class="row version">
                  <div class="identity">
                    <strong>{v.version}{v.isSelected ? " · Selected" : ""}</strong>
                    {#if v.rollbackBlockedByMigration}
                      <p>Data migrated. Go to Data &amp; recovery → Extension backups to restore a separate project.</p>
                    {/if}
                    {#if !v.bundled}
                      <p>{v.signed ? "Signed" : "Unsigned"} · {installedAtLabel(v.installedAt)}</p>
                      <details>
                        <summary aria-label={`Package details for ${plugin.name} ${v.version}`}
                          >Package details</summary>
                        <p>{v.publisher}</p>
                        <code>{v.digest}</code>
                      </details>
                    {/if}
                  </div>
                  {#if plugin.enabled && v.rollbackAvailable}
                    <button
                      disabled={busy}
                      aria-label={`Roll back ${plugin.name} to ${v.version}`}
                      onclick={() => actions.confirmRollback(plugin, v.version)}
                      ><RotateCcw size={15} aria-hidden="true" /> Roll back</button>
                  {/if}
                  {#if plugin.distribution.canUninstall && !(v.isSelected && plugin.enabled)}
                    <button
                      disabled={busy}
                      class="uninstall"
                      aria-label={`Uninstall ${plugin.name} ${v.version}`}
                      onclick={() => actions.confirmUninstall(plugin, v.version)}
                      ><PackageMinus size={15} aria-hidden="true" />Uninstall</button>
                  {/if}
                </div>
              {/each}
              <div class="removal">
                <h4>Project data</h4>
                <p>
                  Deleting data leaves the extension installed and disabled. Find the backup in Data &amp; recovery →
                  Extension backups.
                </p>
                {#if plugin.enabled}<p>Disable the extension before deleting its data.</p>
                {:else}
                  <button
                    class="danger"
                    disabled={busy}
                    aria-label={`Delete project data for ${plugin.name}`}
                    onclick={() => actions.openDeleteData(plugin)}
                    ><Trash2 size={15} aria-hidden="true" />Delete project data…</button>
                {/if}
              </div>
            </div>
          {/if}
        </article>
      {:else}
        <p class="note">{plugins.length ? "No extensions match these filters." : "No extensions installed."}</p>
      {/each}
    {/if}
  {:else if section === "Discover"}
    <div class="row">
      <h3>Community extensions</h3>
      <button disabled={registryBusy || busy} onclick={actions.refreshPluginRegistry}>
        <RefreshCw size={14} aria-hidden="true" /> Refresh catalog
      </button>
    </div>
    <div role="status" aria-atomic="true">
      {#if registryBusy}<p class="note">Loading catalog…</p>
      {:else if registryError}
        <p class="note warning">
          Catalog unavailable. {catalogSource === "saved"
            ? "Showing saved results."
            : "You can still install from a file."}
          {registryError}
        </p>
      {:else if catalogSource === "saved"}<p>Showing the saved catalog. Refresh to check for changes.</p>
      {:else if catalogSource === "none" && !adminBusy}<p>Refresh the catalog to browse extensions from GitHub.</p>{/if}
      {#if catalogSavedAt && !registryBusy}
        <p>Catalog saved {installedAtLabel(catalogSavedAt)}</p>
      {/if}
      {#if !entries.length && catalogSource !== "none" && !registryBusy}<p>
          No community extensions are listed yet.
        </p>{/if}
    </div>
    {#if entries.length}
      <div class="row results">
        <p>GitHub downloads include updates and repeat downloads.</p>
        <label class="select"
          ><select aria-label="Sort community extensions" bind:value={sort}>
            <option value="downloads">Most downloaded</option><option value="name">Name A–Z</option>
          </select><ChevronDown size={15} aria-hidden="true" /></label>
      </div>
    {/if}
    {#if linkError}<p role="alert" class="warning">{linkError}</p>{/if}
    {#each entries as entry}
      {@const installed = plugins.find((p) => p.id === entry.id)}
      {@const present = installed?.installedVersions.some((v) => v.version === entry.version)}
      {@const links = releaseLinks(entry.artifactUrl)}
      <article aria-label={entry.name}>
        <div class="row">
          <div class="identity">
            <h3>{entry.name}</h3>
            <p>{entry.version} · {entry.publisher}</p>
            <p>
              {entry.downloads == null
                ? "GitHub downloads unknown"
                : `${entry.downloads.toLocaleString()} GitHub downloads`} ·
              {entry.compatible == null
                ? "Compatibility checked during review"
                : entry.compatible
                  ? "Compatible"
                  : `Requires host API ${entry.hostApi ?? "unknown"}`}
            </p>
            {#if entry.downloadsAsOf}
              <p>Downloads counted {installedAtLabel(entry.downloadsAsOf)}</p>
            {:else if entry.observedAt}
              <p>Release last seen {installedAtLabel(entry.observedAt)}</p>
            {/if}
          </div>
          {#if present}<strong>Installed · {entry.version}</strong>
          {:else if entry.compatible !== false}
            <button
              class="primary"
              aria-label={`Review ${entry.name} ${entry.version}`}
              disabled={busy || registryBusy}
              onclick={() => actions.installFromCatalog(entry)}
              ><ShieldCheck size={15} aria-hidden="true" /> Review {entry.version}</button>
          {/if}
        </div>
        {#if installed && !present}<p>
            Installed versions · {installed.installedVersions.map((v) => v.version).join(", ")}
          </p>{/if}
        {#if entry.releaseNotes}
          <details>
            <summary>Release notes for {entry.version}</summary>
            <p class="notes">{entry.releaseNotes}</p>
          </details>
        {/if}
        {#if links}
          <div class="line">
            <button
              class="link"
              aria-label={`Source for ${entry.name} on GitHub`}
              onclick={() => openLink(links.source)}>
              Source <ExternalLink size={13} aria-hidden="true" />
            </button>
            <button
              class="link"
              aria-label={`Release for ${entry.name} on GitHub`}
              onclick={() => openLink(links.release)}>
              Release <ExternalLink size={13} aria-hidden="true" />
            </button>
          </div>
        {/if}
      </article>
    {/each}
  {:else}
    <p>Install a newer version from a file or Discover. Review it here before changing this project.</p>
    {#each updates as { plugin, target } (plugin.id)}
      {@const listing = registryCatalog.find((e) => e.id === plugin.id && e.version === target.version)}
      <article aria-label={plugin.name}>
        <div class="row">
          <div class="identity">
            <h3>{plugin.name}</h3>
            <p>{plugin.selectedVersion} → {target.version} · {target.publisher}</p>
          </div>
          <button
            disabled={busy}
            class="update"
            aria-label={`Review update for ${plugin.name} to ${target.version}`}
            onclick={() => actions.previewUpgrade(plugin, target.version)}
            ><ArrowUpCircle size={15} aria-hidden="true" /> Review update</button>
        </div>
        <p class="notes">{listing?.releaseNotes || "No release notes available."}</p>
      </article>
    {:else}
      {#if adminPlugins}<p class="note">No pending updates for enabled extensions.</p>{/if}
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
h2,
h3,
h4,
p {
  margin: 0;
}
h2 {
  font: 600 26px/1.2 var(--font-display);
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
  border-bottom: 1px solid var(--line-strong);
  gap: 6px;
}
.sections button {
  border: none;
  border-bottom: 2px solid transparent;
  padding: 10px 12px;
  color: var(--ink-soft);
  background: transparent;
  border-radius: 0;
  font-size: 14px;
}
.sections [aria-pressed="true"] {
  color: var(--accent-text);
  border-color: currentColor;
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
