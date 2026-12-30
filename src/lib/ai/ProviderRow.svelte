<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { providerError } from "./remote";
import { onMount } from "svelte";
import { Cloud, Cpu } from "@lucide/svelte";
import { project, type AiConnection, type KeyAction } from "$lib/project/client";

let {
  connection,
  projects,
  selected,
  onSelect,
  busy,
  onKeyChange,
}: {
  connection: AiConnection;
  projects: string[];
  selected?: boolean;
  onSelect?: (connection: AiConnection) => Promise<void>;
  busy: boolean;
  onKeyChange: (connection: AiConnection) => void;
} = $props();

const remote = $derived(connection.endpoint.startsWith("https://"));
let status = $state<"Checking…" | "Key saved" | "No key" | "Store unavailable">("Checking…");
let pending = $state(false);
let confirmation = $state<"replace" | "remove" | "import" | null>(null);
let message = $state("");
let generation = 0;

onMount(() => {
  if (remote) void key("status");
  return () => {
    generation++;
  };
});

async function key(action: KeyAction) {
  const request = ++generation;
  pending = true;
  message = "";
  confirmation = null;
  try {
    const saved = await project.aiConnectionKey(connection, action);
    if (request !== generation || saved === null) return;
    status = saved ? "Key saved" : "No key";
    if (action !== "status") onKeyChange(connection);
  } catch (cause) {
    if (request !== generation) return;
    if (action === "status") status = "Store unavailable";
    message = String(cause);
  } finally {
    if (request === generation) pending = false;
  }
}

async function test() {
  const request = ++generation;
  pending = true;
  message = $ui("Checking model list…");
  try {
    const result = await project.aiTestConnection(connection);
    if (request !== generation) return;
    message = result.status.error
      ? providerError(result.status.error)
      : $ui(
          result.models.length === 1
            ? "Connected · {0} model listed. Generation was not tested."
            : "Connected · {0} models listed. Generation was not tested.",
          result.models.length,
        );
  } catch (cause) {
    if (request === generation) message = String(cause);
  } finally {
    if (request === generation) pending = false;
  }
}
</script>

<article class:selected>
  <div class="row">
    {#if remote}<Cloud size={16} />{:else}<Cpu size={16} />{/if}
    <strong>{connection.name}</strong>
    {#if selected}<span class="selected-label">{$ui("In use")}</span>{/if}
    <span class="status">{remote ? $ui(status) : $ui("Local")}</span>
  </div>
  <bdi>{connection.endpoint}</bdi>
  {#if connection.adapter === "anthropic-compatible"}<span>{$ui("Anthropic Messages · Keyword search")}</span>{/if}
  {#if confirmation}
    <div class="notice">
      {#if confirmation === "import"}
        {$ui("Import DAENA_REMOTE_API_KEY once for this address?")}
      {:else}
        {confirmation === "replace"
          ? $ui("Replace this key on this computer?")
          : $ui("Remove this key on this computer?")}
        {#if projects.length}
          {$ui("This affects the following projects and stops any active work using the key.")}
          <ul>
            {#each projects as root}<li>{root}</li>{/each}
          </ul>
        {/if}
      {/if}
      <div class="row">
        <button type="button" onclick={() => confirmation && void key(confirmation)}>
          {confirmation === "import"
            ? $ui("Confirm import")
            : confirmation === "replace"
              ? $ui("Confirm replace")
              : $ui("Confirm remove")}
        </button>
        <button type="button" onclick={() => (confirmation = null)}>{$ui("Cancel")}</button>
      </div>
    </div>
  {:else}
    <div class="row">
      {#if onSelect && !selected}
        <button type="button" class="use" disabled={busy} onclick={() => void onSelect?.(connection)}
          >{$ui("Use in project")}</button>
      {/if}
      {#if remote}
        {#if status === "Key saved"}
          <button type="button" disabled={pending} onclick={() => (confirmation = "replace")}
            >{$ui("Replace key")}</button>
          <button type="button" disabled={pending} onclick={() => (confirmation = "remove")}
            >{$ui("Remove key")}</button>
        {:else if status === "No key"}
          <button type="button" disabled={pending} onclick={() => void key("add")}>{$ui("Add key")}</button>
        {/if}
        {#if status === "Store unavailable" || message}
          <button type="button" disabled={pending} onclick={() => void key("status")}
            >{$ui("Refresh key status")}</button>
        {/if}
      {/if}
      {#if !selected}
        <button type="button" disabled={pending} onclick={() => void test()}>{$ui("Test connection")}</button>
      {/if}
      {#if remote && status === "No key"}
        <details>
          <summary>{$ui("Advanced")}</summary>
          <button type="button" disabled={pending} onclick={() => (confirmation = "import")}
            >{$ui("Import environment key")}</button>
        </details>
      {/if}
    </div>
  {/if}
  {#if message}<span role="status">{$nativeErrorText(message)}</span>{/if}
</article>

<style>
article {
  display: grid;
  gap: 8px;
  min-width: 0;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 12px;
  overflow-wrap: anywhere;
}
.selected {
  border-color: var(--accent);
}
.row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
strong {
  font-size: 13px;
  color: var(--ink);
}
.status {
  margin-left: auto;
  font-size: 11px;
}
.selected-label {
  color: var(--success);
  font-weight: 600;
}
button {
  padding: 6px 10px;
  font: inherit;
  font-weight: 600;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
button.use {
  background: var(--accent-bg);
}
button:hover {
  border-color: var(--accent);
}
button:disabled {
  opacity: 0.55;
  cursor: default;
}
summary {
  cursor: pointer;
  padding: 6px;
}
.notice {
  line-height: 1.5;
}
.notice .row {
  margin-top: 8px;
}
</style>
