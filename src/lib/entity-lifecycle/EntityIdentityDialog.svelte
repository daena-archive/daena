<script lang="ts">
import "$lib/shell/dialog-controls.css";
import { ui } from "$lib/i18n/ui";
import type { Snippet } from "svelte";
import { X } from "@lucide/svelte";
import { ENTITY_ACTIONS, MUTATION_STATUS } from "./vocabulary.ts";
import { trapModalTab } from "$lib/shell/modalFocus";

export type IdentityTypeGroup = { heading: string; types: string[] };

let {
  entityName,
  name = $bindable(""),
  entityType = $bindable<string | null>(null),
  originalType = null,
  typeGroups,
  typeLabel,
  workspaceLabel,
  warning = null,
  busy = false,
  allowUncategorized = false,
  mutation,
  onSave,
  onClose,
}: {
  entityName: string;
  name?: string;
  entityType?: string | null;
  originalType?: string | null;
  typeGroups: IdentityTypeGroup[];
  typeLabel: (type: string | null) => string;
  workspaceLabel: (type: string | null) => string;
  warning?: string | null;
  busy?: boolean;
  allowUncategorized?: boolean;
  mutation?: Snippet;
  onSave: () => void;
  onClose: () => void;
} = $props();

let dialogEl = $state<HTMLElement | null>(null);
const unchanged = $derived(name.trim() === entityName && (entityType ?? null) === (originalType ?? null));

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && !busy) {
    event.preventDefault();
    onClose();
    return;
  }
  if (event.key === "Enter" && !busy && name.trim() && !unchanged) {
    const target = event.target as HTMLElement | null;
    if (target?.tagName === "INPUT") {
      event.preventDefault();
      onSave();
    }
  }
  trapModalTab(event, dialogEl);
}
</script>

<div
  class="modal-backdrop"
  role="presentation"
  onclick={() => {
    if (!busy) onClose();
  }}
  onkeydown={(event) => {
    if (event.key === "Escape" && !busy) onClose();
  }}
  tabindex="-1">
  <div
    class="dialog entity-identity-dialog form-dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="entity-identity-title"
    tabindex="-1"
    bind:this={dialogEl}
    onclick={(event) => event.stopPropagation()}
    onkeydown={onKeydown}>
    <div class="new-form-heading form-heading">
      <strong id="entity-identity-title">{ENTITY_ACTIONS.editIdentity}: {entityName}</strong>
      <button
        type="button"
        class="new-form-close"
        aria-label={$ui("Close edit dialog")}
        onclick={onClose}
        disabled={busy}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
    </div>
    <p class="dialog-body-copy">{$ui("You can change the name or type. Links and assets stay with this entry.")}</p>
    <label class="create-input-field" for="entity-edit-name"
      ><span>{$ui("Name")}</span><input
        id="entity-edit-name"
        class="control-field"
        type="text"
        bind:value={name}
        placeholder={$ui("Entity name")}
        disabled={busy} /></label>
    <label class="create-input-field" for="entity-edit-type"
      ><span>{$ui("Type")}</span><select
        id="entity-edit-type"
        class="control-field"
        bind:value={entityType}
        disabled={busy}
        aria-label={$ui("Entity type")}>
        {#if allowUncategorized || originalType == null}<option value={null}
            >{$ui("Uncategorized — no template")}</option
          >{/if}
        {#each typeGroups as group}
          <optgroup label={group.heading.toUpperCase()}>
            {#each group.types as type}<option value={type}>{typeLabel(type)}</option>{/each}
          </optgroup>
        {/each}
      </select>
      <small class="field-hint">{$ui("Workspace: {0}", workspaceLabel(entityType))}</small></label>
    {#if warning}<p class="plugin-warning entity-edit-warning" role="note">{warning}</p>{/if}
    {#if mutation}
      <div class="identity-mutation">
        {@render mutation()}
      </div>
    {/if}
    <div class="new-form-actions form-actions">
      <button type="button" class="quiet-button" onclick={onClose} disabled={busy}>{$ui("Cancel")}</button>
      <button type="button" class="primary-button" onclick={onSave} disabled={busy || !name.trim() || unchanged}
        >{busy ? MUTATION_STATUS.saving : $ui("Save")}</button>
    </div>
  </div>
</div>

<style>
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(28, 26, 22, 0.42);
}
.dialog {
  width: min(480px, 100%);
  min-width: 0;
  overflow-wrap: anywhere;
  max-height: min(90vh, 720px);
  overflow: auto;
  padding: 24px;
  border: 1px solid var(--line);
  border-radius: var(--control-radius);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.new-form-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.new-form-heading strong {
  color: var(--ink);
  font: var(--type-subject);
}
.new-form-close {
  display: grid;
  flex: none;
  width: var(--control-min-height);
  height: var(--control-min-height);
  place-items: center;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
.new-form-close:enabled:hover {
  background: var(--selection-bg);
}
.dialog-body-copy {
  margin: 12px 0 24px;
  color: var(--secondary-ink);
  font: var(--type-row);
  font-weight: 400;
  line-height: 1.5;
}
.create-input-field {
  display: grid;
  gap: 6px;
  color: var(--ink);
  font: var(--type-control);
}
.create-input-field + .create-input-field,
.entity-edit-warning,
.identity-mutation:not(:empty) {
  margin-top: 16px;
}
.control-field {
  background-color: var(--surface);
  padding-block: 7px;
}
.field-hint {
  font: var(--type-control);
  color: var(--secondary-ink);
}
.new-form-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 24px;
}
</style>
