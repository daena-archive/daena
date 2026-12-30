<script lang="ts">
import { onMount } from "svelte";
import { CopyPlus, FolderOpen, History, RefreshCw } from "@lucide/svelte";
import { project } from "$lib/project/client";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import type { PluginAdminEntry, PluginBackup } from "$lib/project/types";

let {
  adminPlugins,
  onOpenRecoveredProject,
  disabled,
}: {
  adminPlugins: PluginAdminEntry[] | null;
  onOpenRecoveredProject: (path: string) => Promise<void>;
  disabled: boolean;
} = $props();

let backups = $state<PluginBackup[]>([]);
let selectedId = $state("");
let pending = $state<"loading" | "restoring" | "opening" | null>(null);
let error = $state("");
let copy = $state("");
const selected = $derived(backups.find((entry) => entry.id === selectedId));
const busy = $derived(disabled || !!pending);

function label(entry: PluginBackup) {
  const name = adminPlugins?.find((plugin) => plugin.id === entry.module_id)?.name ?? entry.module_id;
  const date = new Date(Number(entry.created_at) / 1_000_000).toLocaleString();
  const reason = entry.to_package_version
    ? $ui("Before update to {0}", entry.to_package_version)
    : $ui("Before data deletion");
  return `${date} · ${name} · ${reason}`;
}

async function load() {
  pending = "loading";
  error = "";
  try {
    const rows = await project.pluginBackups();
    backups = rows;
    selectedId = rows[0]?.id ?? "";
    copy = "";
  } catch (cause) {
    error = $ui("Could not list extension backups. {0}", $nativeErrorText(String(cause)));
  } finally {
    pending = null;
  }
}
onMount(() => void load());

async function restore() {
  if (!selected || busy) return;
  pending = "restoring";
  error = "";
  try {
    copy = await project.restorePluginBackupCopy(selected.id);
  } catch (cause) {
    error = $ui(
      "Could not restore this backup. Your current project is unchanged. {0}",
      $nativeErrorText(String(cause)),
    );
  } finally {
    pending = null;
  }
}

async function openCopy() {
  if (!copy || busy) return;
  pending = "opening";
  error = "";
  try {
    await onOpenRecoveredProject(copy);
  } catch (cause) {
    error = $ui("Could not open the recovered project. {0}", $nativeErrorText(String(cause)));
  } finally {
    pending = null;
  }
}
</script>

<section aria-label={$ui("Extension backups")}>
  <header>
    <h3><History size={16} aria-hidden="true" /> {$ui("Extension backups")}</h3>
    <button type="button" disabled={busy} onclick={load} aria-label={$ui("Refresh extension backups")}>
      <RefreshCw size={14} aria-hidden="true" />
      {$ui("Refresh")}
    </button>
  </header>
  {#if pending === "loading"}
    <p role="status">{$ui("Loading extension backups…")}</p>
  {:else if backups.length}
    <p>
      {$ui(
        "Recover the whole project as it was before an extension update or data deletion. Daena creates a separate folder beside this project. Your current work stays here.",
      )}
    </p>
    <label>
      {$ui("Backup to recover")}
      <select
        bind:value={selectedId}
        disabled={busy}
        onchange={() => {
          copy = "";
          error = "";
        }}>
        {#each backups as entry (entry.id)}
          <option value={entry.id}>{label(entry)}</option>
        {/each}
      </select>
    </label>
    {#if selected}
      <p class="detail">
        {selected.from_package_version
          ? $ui(
              "{0} · v{1} · Data version {2}",
              selected.module_id,
              selected.from_package_version,
              selected.data_version,
            )
          : $ui("{0} · Data version {1}", selected.module_id, selected.data_version)}
      </p>
    {/if}
    <p>{$ui("The copy uses current project settings. Extension permissions and local drafts stay behind.")}</p>
    {#if copy}
      <div role="status">
        <strong>{$ui("Recovered project created")}</strong>
        <p>{copy}</p>
      </div>
      <button class="action" type="button" disabled={busy} onclick={openCopy}>
        <FolderOpen size={15} aria-hidden="true" />
        {$ui("Open recovered project")}
      </button>
    {:else}
      <button class="action" type="button" disabled={busy || !selected} onclick={restore}>
        <CopyPlus size={15} aria-hidden="true" />
        {$ui("Restore as new project")}
      </button>
      {#if pending === "restoring"}<p role="status">{$ui("Verifying the backup and copying attachments…")}</p>{/if}
    {/if}
  {:else if !error}
    <p>{$ui("No extension backups yet. Daena creates one before updating an extension or deleting its data.")}</p>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
</section>

<style>
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  padding: 16px;
  background: var(--surface-subtle);
  border: 1px solid var(--line);
  border-radius: 12px;
  color: var(--ink);
  font-size: 13px;
  overflow-wrap: anywhere;
}
header,
h3,
button {
  display: flex;
  align-items: center;
  gap: 7px;
}
header {
  justify-content: space-between;
  flex-wrap: wrap;
}
h3 {
  margin: 0;
  font-size: 14px;
}
p {
  color: var(--ink-soft);
  line-height: 1.5;
  margin: 0;
}
label {
  display: grid;
  gap: 6px;
  font-weight: 600;
}
button,
select {
  min-width: 0;
  padding: 9px 10px;
  font: inherit;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
select {
  width: 100%;
  text-overflow: ellipsis;
}
button {
  font-size: 12px;
  font-weight: 650;
}
.action {
  justify-self: start;
  background: var(--accent-dark);
  border-color: var(--accent-dark);
  color: var(--on-accent);
}
:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}
:focus-visible {
  outline: 3px solid var(--focus-ring);
  outline-offset: 2px;
}
.detail {
  font-size: 12px;
}
[role="alert"] {
  color: var(--danger);
}
[role="status"] p {
  user-select: text;
}
</style>
