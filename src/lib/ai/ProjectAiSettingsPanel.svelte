<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { Bot, Plus, Sparkles, Trash2 } from "@lucide/svelte";
import ImageProviderSettingsCard from "$lib/ai/ImageProviderSettingsCard.svelte";
import {
  mergePromptTemplates,
  promptTemplateCopy,
  promptNameConflict,
  promptDisplayName,
  overlayFromTemplates,
  type PromptKind,
  type PromptTemplate,
} from "$lib/ai/promptTemplates";
import type { AiProviderSettings, AiProviderStatus, ImageProviderSettings } from "$lib/project/types";

import { providerError } from "./remote";
import ProviderConnections from "./ProviderConnections.svelte";
import type { AiSettings, ConnectionActions } from "$lib/project/types";

let {
  enabled,
  provider,
  imageProvider,
  aiStatus,
  aiModels,
  aiStructuredModels = [],
  aiModelsBusy,
  aiModelsMessage,
  aiSettings,
  actions,
  remoteConsent,
  aiIndexStatus,
  aiIndexBusy,
  aiIndexMessage,
  templates,
  onToggleAi,
  onProviderChange,
  onImageChange,
  onConnect,
  onRemoteConsent,
  onAiIndexRefresh,
  onAiIndexRebuild,
  onAiIndexCancel,
  onTemplatesChange,
}: {
  enabled: boolean;
  provider: AiProviderSettings;
  imageProvider: ImageProviderSettings;
  aiStatus: AiProviderStatus | null;
  aiModels: string[];
  aiStructuredModels?: string[];
  aiModelsBusy: boolean;
  aiModelsMessage: string;
  aiSettings: AiSettings;
  actions: ConnectionActions;
  remoteConsent: boolean;
  aiIndexStatus: { state: string | null; message: string | null } | null;
  aiIndexBusy: boolean;
  aiIndexMessage: string;
  templates: PromptTemplate[];
  onToggleAi: (enabled: boolean) => void;
  onProviderChange: (key: keyof AiProviderSettings, value: string | string[] | number | boolean) => void;
  onImageChange: (key: keyof ImageProviderSettings, value: string | boolean) => void;
  onConnect: () => void;
  onRemoteConsent: (allowed: boolean) => void;
  onAiIndexRefresh: () => void;
  onAiIndexRebuild: () => void;
  onAiIndexCancel: () => void;
  onTemplatesChange: (templates: PromptTemplate[]) => void;
} = $props();

const messages = $derived(provider.adapter === "anthropic-compatible");
const nativeStructured = $derived(provider.capabilities.includes("text.generate.structured"));
const canUseSchema = $derived(!messages || nativeStructured || aiStructuredModels.includes(provider.model.trim()));
const updating = $derived(aiIndexBusy || aiIndexStatus?.state === "indexing");
const needsRetry = $derived(aiIndexStatus?.state === "failed");
const automatic = $derived(provider.automaticIndex === true);

$effect(() => {
  if (!enabled || messages) return;
  const refresh = onAiIndexRefresh;
  const timer = window.setInterval(refresh, updating ? 600 : 3000);
  return () => window.clearInterval(timer);
});

let selectedTemplateId = $state("rewrite");
let customLabel = $state("");
let customInstruction = $state("");

const remote = $derived(provider.endpoint.trim().toLowerCase().startsWith("https://"));
const indexProblem = $derived(
  !provider.capabilities.includes("text.embed")
    ? "Enable Embeddings to build the semantic index."
    : !provider.model.trim() || !provider.endpoint.trim()
      ? "Choose a provider and model to build the semantic index."
      : remote && !remoteConsent
        ? "Allow remote provider access to build the semantic index."
        : "",
);
let renameError = $state("");
const duplicateName = "This name is already in use. Choose a different name.";
const duplicateCustom = $derived(
  promptNameConflict(
    templates.filter((item) => item.kind === "editor"),
    customLabel,
  ),
);
const selectedTemplate = $derived(templates.find((template) => template.id === selectedTemplateId) ?? templates[0]);
const statusReady = $derived(Boolean(aiStatus?.available && aiStatus?.modelAvailable && aiStatus?.credentialAvailable));
const templateGroups = $derived(
  (
    [
      { kind: "editor" as PromptKind, label: $ui("Editor") },
      { kind: "git" as PromptKind, label: $ui("Snapshots") },
      { kind: "image" as PromptKind, label: $ui("Images") },
    ] as const
  )
    .map((group) => ({ ...group, items: templates.filter((template) => template.kind === group.kind) }))
    .filter((group) => group.items.length > 0),
);

function toggleCapability(capability: string, on: boolean) {
  const capabilities = new Set(provider.capabilities);
  if (on) capabilities.add(capability);
  else capabilities.delete(capability);
  onProviderChange("capabilities", [...capabilities]);
}

function updateSelected(patch: Partial<PromptTemplate>) {
  if (!selectedTemplate) return;
  onTemplatesChange(
    templates.map((template) => (template.id === selectedTemplate.id ? { ...template, ...patch } : template)),
  );
}

function renameSelected(input: HTMLInputElement) {
  if (!selectedTemplate) return;
  const label = input.value.trim();
  const group = templates.filter((item) => item.kind === selectedTemplate.kind);
  renameError = !label
    ? "Enter a name. Your previous name was kept."
    : promptNameConflict(group, label, selectedTemplate.id)
      ? duplicateName
      : "";
  const displayed = promptTemplateCopy($ui, selectedTemplate, "label");
  input.value = renameError ? displayed : label;
  if (!renameError && label !== displayed && label !== selectedTemplate.label) updateSelected({ label });
}

function restoreSelected() {
  if (!selectedTemplate?.bundled) return;
  const restored = mergePromptTemplates({
    templates: overlayFromTemplates(templates).templates?.filter((item) => item.id !== selectedTemplate.id),
  });
  renameError = "";
  onTemplatesChange(restored);
  selectedTemplateId = selectedTemplate.id;
}

function removeSelected() {
  if (!selectedTemplate || selectedTemplate.bundled) return;
  const next = templates.filter((template) => template.id !== selectedTemplate.id);
  renameError = "";
  onTemplatesChange(next);
  selectedTemplateId = next[0]?.id ?? "rewrite";
}

function addCustom() {
  const label = customLabel.trim();
  const instruction = customInstruction.trim();
  if (!label || !instruction || duplicateCustom) return;
  const id = `custom-${crypto.randomUUID().slice(0, 8)}`;
  onTemplatesChange([
    ...templates,
    { id, label, instruction, kind: "editor" as PromptKind, requiresSelection: false, enabled: true, bundled: false },
  ]);
  renameError = "";
  selectedTemplateId = id;
  customLabel = "";
  customInstruction = "";
}

function statusCopy() {
  if (!aiStatus) return aiModelsMessage;
  if (aiStatus.error) return providerError(aiStatus.error);
  if (aiStatus.available && !aiStatus.credentialAvailable) return "Provider reachable · Add a key to generate text";
  if (aiStatus.available && aiStatus.modelAvailable) {
    if (messages) return "Model listed · Anthropic Messages";
    return `Model listed · Embeddings ${aiStatus.embeddingAvailable ? "available" : "not configured"}`;
  }
  if (aiStatus.available)
    return provider.model.trim() ? "Server found; selected model was not found" : "Server found; choose a model";
  return aiStatus.error ?? "Provider unavailable";
}
</script>

<div class="ai-panel">
  <div class="section-heading">
    <span class="heading-icon"><Sparkles size={17} /></span>
    <div>
      <span class="kicker">{$ui("INTELLIGENCE")}</span>
      <h2>{$ui("AI")}</h2>
      <p>{$ui("Provider, models, and prompt templates for this project. Choose a saved provider or add a new connection.")}</p>
    </div>
  </div>

  <section class="operation-card">
    <div class="split-heading">
      <div>
        <strong>{$ui("Use AI in this project")}</strong>
        <p> {$ui("Requests run through this project's provider. Remote providers still need consent before context leaves this machine.")} </p>
      </div>
      <span class:ok={enabled} class="state-pill">{enabled ? $ui("Enabled") : $ui("Off")}</span>
    </div>
    <div class="action-row">
      <button type="button" class={enabled ? "quiet-button" : "primary-button"} onclick={() => onToggleAi(!enabled)}>
        <Bot size={14} />
        {enabled ? $ui("Disable AI") : $ui("Enable AI")}
      </button>
    </div>
    {#if remote && enabled}
      {@const remoteAccessCopy = $ui("Allow {0} at {1} to receive this project's instructions, selections, snapshot changes and retrieved text.", provider.name || provider.id, "\u0000").split("\u0000")}
      <div class="sub-operation">
        <div class="split-heading">
          <div>
            <strong>{$ui("Remote access")}</strong>
            <p>
              {remoteAccessCopy[0]}<bdi>{provider.endpoint}</bdi>{remoteAccessCopy[1] ?? ""}
              {$ui("The selected model is {0}.", provider.model || $ui("not yet set"))}
              {#if !messages}{$ui("Building the semantic index sends eligible passages for embedding.")}{/if}
              {$ui("This permission excludes images. Approving another address for the same provider replaces this grant.")}
            </p>
          </div>
          <span class:ok={remoteConsent} class="state-pill">{remoteConsent ? $ui("Allowed") : $ui("Not allowed")}</span>
        </div>
        <div class="action-row">
          {#if remoteConsent}
            <button type="button" class="quiet-button" onclick={() => onRemoteConsent(false)}>{$ui("Revoke")}</button>
          {:else}
            <button type="button" class="quiet-button" onclick={() => onRemoteConsent(true)}
              >{$ui("Allow remote provider")}</button>
          {/if}
        </div>
      </div>
    {/if}
  </section>

  <section class="operation-card">
    <ProviderConnections {aiSettings} {actions} active={provider} />
    {#if provider.endpoint}
      <div class="field-row">
        <label class="field"
          >{$ui("Chat model")}
          <input
            value={provider.model}
            list="ai-model-options"
            placeholder={messages ? $ui("Enter model ID or connect to list models") : $ui("Connect to list models")}
            oninput={(event) => onProviderChange("model", event.currentTarget.value)} />
        </label>
        {#if !messages}
          <label class="field"
            >{$ui("Embedding model")}
            <input
              value={provider.embeddingModel}
              list="ai-model-options"
              placeholder={$ui("Leave blank to reuse chat")}
              oninput={(event) => onProviderChange("embeddingModel", event.currentTarget.value)} />
          </label>
        {/if}
      </div>
      <label class="field"
        >{$ui("Chat context window (tokens)")}
        <input
          type="number"
          min="1"
          max="10000000"
          step="1"
          placeholder={$ui("Unknown · use host limit")}
          value={provider.contextWindow || ""}
          onchange={(event) => {
            const input = event.currentTarget;
            if (input.reportValidity()) onProviderChange("contextWindow", input.valueAsNumber || 0);
          }} />
        <small>{$ui("Use the loaded model’s window. Changing the chat model or endpoint clears this limit.")}</small>
      </label>
      <datalist id="ai-model-options">
        {#each aiModels as model}<option value={model}></option>{/each}
      </datalist>
      <div class="capability-row">
        {#if !messages}
          <label class="check-chip">
            <input
              type="checkbox"
              checked={provider.capabilities.includes("text.embed")}
              onchange={(event) => toggleCapability("text.embed", event.currentTarget.checked)} />
            {$ui("Embeddings")}
          </label>
        {/if}
        <label class="check-chip">
          <input
            type="checkbox"
            checked={nativeStructured}
            disabled={!canUseSchema}
            onchange={(event) => toggleCapability("text.generate.structured", event.currentTarget.checked)} />
          {$ui("Structured output")}
        </label>
        {#if messages && !canUseSchema}
          <p>
            {$ui("Connect to check for native structured output. Daena still validates suggestions when using a JSON prompt.")}
          </p>
        {/if}
      </div>
      <div class="action-row">
        <button
          type="button"
          class="primary-button"
          disabled={aiModelsBusy || !provider.endpoint.trim()}
          onclick={onConnect}>
          {aiModelsBusy ? $ui("Connecting…") : $ui("Connect")}
        </button>
        {#if aiStatus || aiModelsMessage}
          <span class="status-badge" class:ok={statusReady} role="status">{statusCopy()}</span>
        {/if}
      </div>
    {/if}
  </section>

  {#if enabled && messages}
    <section class="operation-card">
      <div>
        <strong>{$ui("Keyword retrieval")}</strong>
        <p>{$ui("Anthropic Messages uses keyword search for project context. Semantic indexing is unavailable.")}</p>
        {#if aiIndexMessage}<p role="status">{aiIndexMessage}</p>{/if}
      </div>
    </section>
  {:else if enabled}
    <section class="operation-card">
      <div>
        <strong>{$ui("Semantic retrieval")}</strong>
        <label class="check-chip">
          <input
            type="checkbox"
            checked={automatic}
            disabled={!automatic && !!indexProblem}
            onchange={(event) => onProviderChange("automaticIndex", event.currentTarget.checked)} />
          {$ui("Update automatically after saves")}
        </label>
        {#if remote}
          <p>{$ui("Automatic updates send changed text to this provider and may incur charges. Remote consent is required.")}</p>
        {/if}
        {#if indexProblem}<p>{$ui(indexProblem)}</p>{/if}
        <p role="status">
          {aiIndexStatus?.message ?? aiIndexStatus?.state ?? $ui("Status not checked")}{aiIndexMessage
            ? ` · ${aiIndexMessage}`
            : ""}
        </p>
      </div>
      <div class="action-row">
        <button type="button" class="quiet-button" onclick={onAiIndexRefresh}>{$ui("Refresh")}</button>
        <button type="button" class="primary-button" disabled={updating || !!indexProblem} onclick={onAiIndexRebuild}
          >{updating ? $ui("Building index…") : needsRetry ? $ui("Retry indexing") : $ui("Build semantic index")}</button>
        {#if updating}<button type="button" class="quiet-button" onclick={onAiIndexCancel}>{$ui("Cancel")}</button>{/if}
      </div>
    </section>
  {/if}

  <ImageProviderSettingsCard settings={imageProvider} onChange={(key, value) => onImageChange(key, value)} />

  <section class="operation-card">
    <div>
      <strong>{$ui("Prompt templates")}</strong>
      <p>{$ui("Task instructions sent with each action. Host safety rules stay in Daena and are not editable.")}</p>
    </div>
    <div class="template-layout">
      <nav class="template-list" aria-label={$ui("Prompt templates")}>
        {#each templateGroups as group}
          <p class="list-kicker">{group.label}</p>
          {#each group.items as template}
            <button
              type="button"
              class:active={template.id === selectedTemplateId}
              onclick={() => {
                selectedTemplateId = template.id;
                renameError = "";
              }}>
              <span>{promptDisplayName(group.items, template, $ui)}</span>
              {#if template.enabled === false}<small>{$ui("off")}</small>{/if}
            </button>
          {/each}
        {/each}
      </nav>
      {#if selectedTemplate}
        <div class="template-editor">
          <label class="field"
            >{$ui("Name")}
            <input value={promptTemplateCopy($ui, selectedTemplate, "label")} onchange={(event) => renameSelected(event.currentTarget)} />
          </label>
          {#if renameError}<p role="alert">{$ui(renameError)}</p>{/if}
          <label class="field"
            >{$ui("Instruction")} <textarea
              rows="7"
              value={promptTemplateCopy($ui, selectedTemplate, "instruction")}
              oninput={(event) => updateSelected({ instruction: event.currentTarget.value })}></textarea>
          </label>
          <div class="capability-row">
            <label class="check-chip">
              <input
                type="checkbox"
                checked={selectedTemplate.enabled !== false}
                onchange={(event) => updateSelected({ enabled: event.currentTarget.checked })} /> {$ui("Show in menus")} </label>
            {#if selectedTemplate.kind === "editor"}
              <label class="check-chip">
                <input
                  type="checkbox"
                  checked={selectedTemplate.requiresSelection === true}
                  onchange={(event) => updateSelected({ requiresSelection: event.currentTarget.checked })} /> {$ui("Requires a selection")} </label>
            {/if}
          </div>
          <div class="action-row">
            {#if selectedTemplate.bundled}
              <button type="button" class="quiet-button" onclick={restoreSelected}>{$ui("Restore default")}</button>
            {:else}
              <button type="button" class="quiet-button" onclick={removeSelected}><Trash2 size={14} /> {$ui("Remove")}</button>
            {/if}
          </div>
        </div>
      {/if}
    </div>
    <div class="add-custom">
      <strong>{$ui("Add a template")}</strong>
      <div class="field-row">
        <label class="field">{$ui("Name")} <input bind:value={customLabel} placeholder={$ui("House voice")} /></label>
      </div>
      {#if duplicateCustom}<p role="alert">{$ui(duplicateName)}</p>{/if}
      <label class="field"
        >{$ui("Instruction")} <textarea rows="3" bind:value={customInstruction} placeholder={$ui("Write in this project's voice.")}
        ></textarea
        ></label>
      <button
        type="button"
        class="quiet-button"
        disabled={!customLabel.trim() || !customInstruction.trim() || duplicateCustom}
        onclick={addCustom}><Plus size={14} /> {$ui("Add template")}</button>
    </div>
  </section>
</div>

<style>
.ai-panel {
  display: grid;
  gap: 16px;
}
.section-heading {
  display: flex;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
}
.heading-icon {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  border-radius: 10px;
  background: var(--surface-warm);
  color: var(--accent-dark);
}
.kicker,
.list-kicker {
  color: var(--accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.1em;
}
.section-heading h2 {
  margin: 4px 0 6px;
  color: var(--ink);
  font: 600 19px var(--font-display);
}
.section-heading p,
.operation-card p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12.5px;
  line-height: 1.5;
}
.operation-card {
  display: grid;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface-subtle);
}
.operation-card > div > strong,
.add-custom > strong {
  display: block;
  margin-bottom: 4px;
  color: var(--ink);
  font-size: 14px;
}
.split-heading {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 16px;
}
.state-pill,
.status-badge {
  display: inline-flex;
  align-items: center;
  align-self: start;
  min-height: 24px;
  padding: 4px 8px;
  border-radius: 999px;
  background: var(--surface-warm);
  color: var(--ink-muted);
  font-size: 10px;
  font-weight: 700;
  line-height: 1.3;
}
.state-pill.ok,
.status-badge.ok {
  background: var(--theme-success-bg, var(--accent-bg));
  color: var(--success);
}
.status-badge {
  max-width: 42rem;
  background: var(--surface);
  border: 1px solid var(--line);
  font-weight: 600;
  color: var(--ink-soft);
}
.action-row,
.capability-row,
.field-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.field-row {
  align-items: stretch;
}
.sub-operation {
  display: grid;
  gap: 10px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
.field {
  display: grid;
  gap: 6px;
  flex: 1;
  min-width: 0;
  color: var(--ink-soft);
  font-size: 11px;
  font-weight: 700;
}
.field input {
  width: 100%;
  min-height: 36px;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font: 400 12.5px var(--font-body, Inter, sans-serif);
  box-sizing: border-box;
}
.field input:focus,
.field textarea:focus {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 16%, transparent);
  outline: none;
}
.check-chip {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-height: 34px;
  padding: 6px 10px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.primary-button,
.quiet-button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 34px;
  padding: 8px 12px;
  border-radius: 8px;
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
}
.primary-button {
  border: 1px solid var(--accent-dark);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.quiet-button {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-soft);
}
.primary-button:hover:not(:disabled) {
  filter: brightness(1.05);
}
.quiet-button:hover:not(:disabled) {
  border-color: var(--accent-soft, var(--line-strong, var(--line)));
  background: var(--surface-warm);
}
button:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
.template-layout {
  display: grid;
  grid-template-columns: 200px minmax(0, 1fr);
  gap: 12px;
  align-items: start;
}
.template-list {
  display: grid;
  gap: 4px;
  align-content: start;
  padding: 8px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
}
.list-kicker {
  margin: 8px 8px 2px;
  color: var(--ink-faint);
}
.list-kicker:first-child {
  margin-top: 2px;
}
.template-list button {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 8px 10px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-soft);
  font-size: 12.5px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}
.template-list button:hover {
  background: var(--surface-warm);
  color: var(--ink);
}
.template-list button.active {
  border-color: var(--accent);
  background: var(--accent-bg);
  color: var(--ink);
}
.template-list small {
  color: var(--ink-faint);
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
}
.template-editor,
.add-custom {
  display: grid;
  gap: 10px;
}
.template-editor {
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
}
.add-custom {
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
@media (max-width: 860px) {
  .template-layout {
    grid-template-columns: 1fr;
  }
}
</style>
