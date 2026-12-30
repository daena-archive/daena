<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { Plus } from "@lucide/svelte";
import type { AiConnection, AiSettings, ConnectionActions } from "$lib/project/types";
import ProviderRow from "./ProviderRow.svelte";

let {
  aiSettings,
  actions,
  active,
}: {
  aiSettings: AiSettings;
  actions: ConnectionActions;
  active?: AiConnection;
} = $props();

const presets: AiConnection[] = [
  { adapter: "openai-compatible", id: "openai", name: "OpenAI", endpoint: "https://api.openai.com/v1" },
  { adapter: "anthropic-compatible", id: "anthropic", name: "Anthropic", endpoint: "https://api.anthropic.com/v1" },
  { adapter: "openai-compatible", id: "openrouter", name: "OpenRouter", endpoint: "https://openrouter.ai/api/v1" },
  { adapter: "openai-compatible", id: "groq", name: "Groq", endpoint: "https://api.groq.com/openai/v1" },
  { adapter: "openai-compatible", id: "lm-studio", name: "LM Studio", endpoint: "http://127.0.0.1:1234/v1" },
  { adapter: "openai-compatible", id: "ollama", name: "Ollama", endpoint: "http://127.0.0.1:11434/v1" },
  { adapter: "openai-compatible", id: "openai-compatible", name: "OpenAI-compatible", endpoint: "" },
  { adapter: "anthropic-compatible", id: "anthropic-compatible", name: "Anthropic-compatible", endpoint: "" },
];
let adding = $state(false);
let draft = $state({ ...presets[0] });
let busy = $state(false);
let message = $state("");

function matches(a: AiConnection, b: AiConnection) {
  return a.id === b.id && a.endpoint === b.endpoint && a.adapter === b.adapter;
}

const canSwitch = $derived(
  active?.endpoint && aiSettings.connections.some((connection) => !matches(active, connection)),
);

function sharedProjects(connection: AiConnection) {
  const roots = new Set<string>();
  for (const [root, current] of Object.entries(aiSettings.projectBindings)) {
    if (matches(current, connection)) roots.add(root);
  }
  for (const [root, saved] of Object.entries(aiSettings.savedBindings)) {
    if (saved.some((item) => matches(item, connection))) roots.add(root);
  }
  return [...roots];
}

async function save() {
  if (busy) return;
  busy = true;
  message = "";
  try {
    const previous = aiSettings.connections.length;
    await actions.saveConnection({ ...draft });
    if (aiSettings.connections.length === previous) message = $ui("This provider and address are already saved.");
    else {
      adding = false;
      message = active ? $ui("Provider saved. Choose Use in project when ready.") : $ui("Provider saved.");
    }
  } catch (cause) {
    message = String(cause);
  } finally {
    busy = false;
  }
}

async function select(connection: AiConnection) {
  if (busy) return;
  busy = true;
  message = "";
  try {
    await actions.selectConnection(connection);
  } catch (cause) {
    message = String(cause);
  } finally {
    busy = false;
  }
}
</script>

<div class="connections">
  {#if !active || !adding}
    <div class="heading">
      {#if !active}<strong>{$ui("AI providers")}</strong>{/if}
      {#if !adding}
        <button
          type="button"
          disabled={busy}
          onclick={() => {
            adding = true;
            message = "";
            draft = { ...presets[0] };
          }}>
          <Plus size={14} />
          {$ui("Add provider")}
        </button>
      {/if}
    </div>
  {/if}
  {#if !active}
    <p>{$ui("Save connections on this computer. Each project chooses its own provider and controls remote access.")}</p>
  {:else if canSwitch}
    <p>
      {$ui(
        "Switching stops current AI work and turns off automatic indexing. Your model choices are saved for each provider.",
      )}
    </p>
  {/if}
  {#if adding}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void save();
      }}>
      <label
        >{$ui("Provider")}
        <select value={draft.id} onchange={(e) => (draft = { ...presets[e.currentTarget.selectedIndex] })}>
          {#each presets as preset}<option value={preset.id}>{preset.name}</option>{/each}
        </select>
      </label>
      <label>{$ui("Display name")} <input bind:value={draft.name} required maxlength="100" /></label>
      <label class="wide"
        >{$ui("API base address")}
        <input
          type="url"
          bind:value={draft.endpoint}
          readonly={draft.id === "anthropic"}
          spellcheck="false"
          required
          placeholder={$ui("https://example.org/v1")} />
      </label>
      <p class="wide">
        {#if draft.id === "anthropic"}
          {$ui("Choose Anthropic-compatible to use another Messages server.")}
        {:else if draft.adapter === "anthropic-compatible"}
          {$ui(
            "Enter the API base including its version path, without /messages. Remote services use HTTPS and x-api-key. Loopback HTTP uses no key.",
          )}
        {:else}
          {$ui(
            "Use HTTPS for remote services or HTTP for loopback. Save the address first, then add the key separately.",
          )}
        {/if}
      </p>
      <div class="wide">
        <button class="save" type="submit" disabled={busy || !draft.name.trim() || !draft.endpoint.trim()}
          >{$ui("Save provider")}</button>
        <button
          type="button"
          disabled={busy}
          onclick={() => {
            adding = false;
            message = "";
          }}>{$ui("Cancel")}</button>
      </div>
    </form>
  {/if}
  {#if message}<p role="status">{$nativeErrorText(message)}</p>{/if}
  {#each aiSettings.connections as connection (JSON.stringify( [connection.id, connection.adapter, connection.endpoint] ))}
    <ProviderRow
      {connection}
      projects={sharedProjects(connection)}
      selected={active && matches(active, connection)}
      onSelect={active ? select : undefined}
      {busy}
      onKeyChange={actions.keyChanged} />
  {:else}
    {#if !adding}<p>{$ui("No providers saved yet.")}</p>{/if}
  {/each}
</div>

<style>
.connections {
  display: grid;
  gap: 10px;
  min-width: 0;
  color: var(--ink);
}
.heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  font-size: 14px;
}
p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12.5px;
  line-height: 1.5;
}
form {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
  padding: 14px;
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 10px;
}
.wide {
  grid-column: 1 / -1;
}
label {
  display: grid;
  gap: 5px;
  font-size: 12px;
  font-weight: 600;
  min-width: 0;
}
input,
select,
button {
  --control-min-height: 34px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  min-width: 0;
  padding: 8px 10px;
  font: inherit;
}
button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  font-size: 12px;
  font-weight: 600;
}
button:hover {
  border-color: var(--accent);
}
button:disabled {
  opacity: 0.55;
  cursor: default;
}
button.save {
  background: var(--accent-dark);
  color: var(--on-accent);
}
</style>
