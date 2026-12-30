<script lang="ts">
import "$lib/shell/dialog-controls.css";
import { ui } from "$lib/i18n/ui";
import { messages } from "$lib/i18n";
import { X } from "@lucide/svelte";
import { dialogState, resolveDialog } from "./dialogs.svelte";

let promptInput = $state<HTMLInputElement | null>(null);
let confirmButton = $state<HTMLButtonElement | null>(null);
let cancelButton = $state<HTMLButtonElement | null>(null);
let card = $state<HTMLDivElement | null>(null);
let lastFocused: Element | null = null;

$effect(() => {
  const open = dialogState.open;
  const current = dialogState.current;
  if (!open || !current || current.kind === "draft" || current.kind === "recent") return;
  lastFocused = document.activeElement;
  const frame = window.requestAnimationFrame(() => {
    if (current.kind === "prompt") promptInput?.focus();
    else if (current.kind === "save" || current.danger) cancelButton?.focus();
    else confirmButton?.focus();
  });
  return () => window.cancelAnimationFrame(frame);
});

$effect(() => {
  if (!dialogState.open || dialogState.current?.kind === "draft" || dialogState.current?.kind === "recent") return;
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      settle(null);
    } else if (event.key === "Tab" && card) {
      const items = card.querySelectorAll<HTMLElement>("button, input");
      const first = items[0];
      const last = items[items.length - 1];
      if (document.activeElement === (event.shiftKey ? first : last)) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
      }
    }
  };
  window.addEventListener("keydown", onKey, true);
  return () => window.removeEventListener("keydown", onKey, true);
});

function settle(value: boolean | string | null) {
  resolveDialog(value);
  if (dialogState.open) return;
  const focused = lastFocused;
  lastFocused = null;
  window.requestAnimationFrame(() => {
    // A completed action may already have focused the replacement row or heading.
    if (document.activeElement === document.body && focused instanceof HTMLElement && focused.isConnected)
      focused.focus();
  });
}

// A draft can belong to another modal (including Customize Home). Keep
// the decision in the top layer and let the browser restore its opener.
function showDraft(node: HTMLDialogElement) {
  node.showModal();
  return () => node.close();
}

function submitPrompt() {
  const value = promptInput?.value ?? "";
  settle(value);
}
</script>

{#if dialogState.current?.kind === "draft" || dialogState.current?.kind === "recent"}
  {@const draft = dialogState.current}
  <dialog
    class="dialog-card draft form-dialog"
    aria-labelledby="draft-title"
    aria-describedby="draft-message"
    {@attach showDraft}
    oncancel={(event) => {
      event.preventDefault();
      resolveDialog(null);
    }}>
    <div class="dialog-heading form-heading"><strong id="draft-title">{draft.title}</strong></div>
    <p class="dialog-message" id="draft-message">{draft.message}</p>
    <div class="dialog-actions form-actions">
      {#if draft.kind === "recent"}
        <button type="button" class="dialog-cancel" onclick={() => resolveDialog(null)}
          >{$messages.dialog.cancel}</button>
        <button type="button" class="dialog-cancel" onclick={() => resolveDialog("remove")}
          >{$ui("Remove from recent")}</button>
        <button type="button" class="dialog-confirm" onclick={() => resolveDialog("locate")}
          >{$ui("Locate project")}</button>
      {:else}
        <button type="button" class="dialog-cancel" onclick={() => resolveDialog(null)}>{$ui("Keep editing")}</button>
        <button type="button" class="dialog-cancel discard" onclick={() => resolveDialog("discard")}
          >{draft.discardLabel}</button>
        {#if draft.saveLabel}
          <button type="button" class="dialog-confirm" onclick={() => resolveDialog("save")}>{draft.saveLabel}</button>
        {/if}
      {/if}
    </div>
  </dialog>
{:else if dialogState.open && dialogState.current}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="dialog-backdrop" role="presentation" onclick={() => settle(null)}>
    <div
      bind:this={card}
      class="dialog-card form-dialog"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="shared-dialog-title"
      aria-describedby="shared-dialog-message"
      tabindex="-1"
      onclick={(event) => event.stopPropagation()}>
      <div class="dialog-heading form-heading">
        <div>
          <strong id="shared-dialog-title">{dialogState.current.title}</strong>
        </div>
        <button
          type="button"
          class="dialog-close"
          aria-label={$messages.dialog.cancelDialog}
          onclick={() => settle(null)}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
      </div>
      <p id="shared-dialog-message" class="dialog-message">{dialogState.current.message}</p>
      {#if dialogState.current.kind === "prompt"}
        {@const prompt = dialogState.current}
        <input
          class="dialog-input"
          aria-label={prompt.title}
          placeholder={prompt.placeholder}
          value={prompt.value}
          bind:this={promptInput}
          oninput={(event) => (prompt.value = (event.currentTarget as HTMLInputElement).value)}
          onkeydown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              submitPrompt();
            }
          }} />
      {/if}
      <div class="dialog-actions form-actions">
        {#if dialogState.current.kind === "save"}
          <button type="button" class="dialog-cancel discard" onclick={() => settle("discard")}
            >{$ui("Discard")}</button>
        {/if}
        <button type="button" class="dialog-cancel" bind:this={cancelButton} onclick={() => settle(null)}>
          {dialogState.current.kind === "confirm" ? $ui(dialogState.current.cancelLabel) : $messages.dialog.cancel}
        </button>
        <button
          type="button"
          class:dialog-danger={dialogState.current.kind === "confirm" && dialogState.current.danger}
          class="dialog-confirm"
          bind:this={confirmButton}
          onclick={() => {
            if (dialogState.current?.kind === "prompt") submitPrompt();
            else settle(dialogState.current?.kind === "save" ? "save" : true);
          }}>
          {dialogState.current.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
.dialog-backdrop {
  position: fixed;
  inset: 0;
  z-index: 300;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--modal-scrim);
}
.dialog-card {
  width: min(440px, 100%);
  margin: 0;
  padding: 22px;
  border: 1px solid var(--theme-warning-border, #e3d9ca);
  border-radius: 14px;
  background: var(--surface);
  color: var(--ink);
  box-shadow: 0 22px 70px rgba(37, 37, 31, 0.2);
  outline: none;
}
.dialog-card.draft {
  margin: auto;
  width: min(460px, calc(100vw - 32px));
  box-sizing: border-box;
  border-color: var(--line);
}
.draft::backdrop {
  background: var(--modal-scrim);
}
.draft .dialog-cancel {
  border-color: var(--control-border);
}
.draft .discard {
  color: var(--unavailable-ink);
  margin-right: 0;
}
.draft .dialog-confirm {
  color: var(--action-ink);
  background: var(--action-bg);
  border-color: var(--action-bg);
}
.draft button:focus-visible {
  outline-color: var(--focus-ring-strong);
}
.dialog-heading {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 14px;
}
.dialog-heading strong {
  display: block;
  font-size: 20px;
  line-height: 1.25;
}
.dialog-close {
  width: 30px;
  height: 30px;
  flex: none;
  border: 0;
  border-radius: 7px;
  background: var(--surface-muted);
  color: var(--ink-soft);
  font-size: 20px;
  line-height: 1;
  cursor: pointer;
}
.dialog-close:hover {
  background: var(--theme-warning-bg, #ebe6dd);
  color: var(--ink);
}
.dialog-message {
  margin: 0;
  white-space: pre-line;
  overflow-wrap: anywhere;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.55;
}
.dialog-input {
  width: 100%;
  box-sizing: border-box;
  margin-top: 14px;
  padding: 9px 11px;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font-size: 13px;
}
.dialog-input:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.dialog-actions {
  display: flex;
  justify-content: flex-end;
  flex-wrap: wrap;
  gap: 7px;
  margin-top: 20px;
}
.dialog-cancel,
.dialog-confirm {
  padding: 9px 14px;
  border: 1px solid var(--accent-dark);
  border-radius: 9px;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
.dialog-cancel {
  background: transparent;
  color: var(--ink);
}
.dialog-cancel.discard {
  margin-right: auto;
  color: var(--danger);
  border-color: var(--danger-line);
}
.dialog-cancel:hover {
  background: var(--surface-muted);
}
.dialog-confirm {
  background: var(--accent-dark);
  color: #fff;
}
.dialog-confirm:hover {
  filter: brightness(1.06);
}
.dialog-confirm.dialog-danger {
  border-color: var(--danger);
  background: var(--danger);
  color: var(--on-bright-accent);
}
.dialog-confirm:focus-visible,
.dialog-cancel:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
</style>
