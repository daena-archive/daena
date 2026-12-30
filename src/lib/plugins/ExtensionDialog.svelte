<script lang="ts">
import { onMount, tick, type Snippet } from "svelte";
import { ui } from "$lib/i18n/ui";
import { X } from "@lucide/svelte";

let {
  trigger,
  title,
  intro,
  children,
  cancel,
  confirm,
  confirmLabel,
  busy = false,
  disabled = false,
  danger = false,
  error = "",
}: {
  trigger: HTMLButtonElement | null;
  title: string;
  intro: string;
  children: Snippet;
  cancel: () => void;
  confirm?: () => void;
  confirmLabel?: string;
  busy?: boolean;
  disabled?: boolean;
  danger?: boolean;
  error?: string;
} = $props();
const id = $props.id();
let dialog: HTMLDialogElement;
let cancelButton: HTMLButtonElement;

function handleKey(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    if (!busy) cancel();
    return;
  }
  if (event.key !== "Tab") return;
  event.preventDefault();
  const items = Array.from(
    dialog.querySelectorAll<HTMLElement>("button:enabled, input:enabled, summary, .body"),
  ).filter((item) => !item.matches(".body") || item.scrollHeight > item.clientHeight);
  const index = items.findIndex((item) => item === document.activeElement);
  items[(index + (event.shiftKey ? -1 : 1) + items.length) % items.length]?.focus();
}

onMount(() => {
  const opener = trigger?.isConnected ? trigger : (document.activeElement as HTMLElement | null);
  const panel = opener?.closest(".extensions");
  const action = opener?.closest<HTMLElement>("[data-extension-action]");
  const element = dialog;
  element.showModal();
  cancelButton.focus();
  return () => {
    element.close();
    void tick().then(() => {
      if (document.querySelector("dialog[open]")) return;
      if (opener?.isConnected && opener !== document.body && !opener.matches(":disabled")) opener.focus();
      else if (action?.isConnected) {
        // The same release can change from Review to Enable to a read-only status.
        (action.querySelector<HTMLButtonElement>("button:enabled") ?? action).focus();
      } else {
        const fallback = opener?.matches('[role="switch"]') ? ".filters select" : '[aria-pressed="true"]';
        panel?.querySelector<HTMLElement>(fallback)?.focus();
      }
    });
  };
});
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="{id}-title"
  aria-describedby="{id}-intro"
  onkeydown={handleKey}
  oncancel={(event) => {
    event.preventDefault();
    if (!busy) cancel();
  }}>
  <div class="body" tabindex="-1" role="region" aria-label={$ui("Review details")}>
    <header>
      <h2 id="{id}-title">{title}</h2>
      <button class="close" disabled={busy} aria-label={$ui("Close {0}", title)} onclick={cancel}
        ><X size={18} aria-hidden="true" /></button>
    </header>
    <p id="{id}-intro">{intro}</p>
    {@render children()}
  </div>
  <div role="alert">{error}</div>
  <footer>
    <button bind:this={cancelButton} disabled={busy} onclick={cancel}>{confirm ? $ui("Cancel") : $ui("Done")}</button>
    {#if confirm}
      <button class="primary" class:danger disabled={disabled || busy} onclick={confirm}>
        {busy ? $ui("Working…") : confirmLabel}
      </button>
    {/if}
  </footer>
</dialog>

<style>
dialog {
  width: min(560px, calc(100vw - 24px));
  max-height: calc(100dvh - 32px);
  padding: 0;
  margin: auto;
  border: 1px solid var(--line-strong);
  border-radius: 14px;
  background: var(--surface);
  color: var(--ink);
  font-size: 14px;
  line-height: 1.5;
  box-shadow: 0 18px 64px #0004;
  overflow-wrap: anywhere;
}
dialog[open] {
  display: flex;
  flex-direction: column;
}
dialog::backdrop {
  background: rgb(5 12 9 / 58%);
}
.body {
  overflow: auto;
  padding: clamp(14px, 4vw, 24px);
}
header,
footer {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  justify-content: space-between;
}
h2 {
  font: 600 23px/1.25 var(--font-display);
  margin: 0;
}
footer {
  flex-wrap: wrap;
  padding: 14px 20px;
  justify-content: flex-end;
  border-top: 1px solid var(--line);
}
button {
  padding: 8px 14px;
  min-height: 36px;
  border: 1px solid var(--ink-soft);
  border-radius: 8px;
  color: var(--ink);
  background: var(--surface);
  cursor: pointer;
  font: inherit;
  font-weight: 600;
}
button:hover {
  text-decoration: underline;
}
.close {
  flex: none;
  display: grid;
  place-items: center;
  padding: 8px;
  border-color: transparent;
  background: var(--surface-muted);
}
.close:hover {
  border-color: currentColor;
}
.primary {
  background: var(--accent-dark);
  color: var(--on-accent);
  border-color: transparent;
}
.danger {
  background: #923c30;
  color: white;
}
button:disabled {
  opacity: 0.6;
  cursor: default;
}
button:focus,
.body :global(:focus-visible) {
  outline: 2px solid var(--ink);
  outline-offset: 2px;
}
.body:focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: -4px;
}
[role="alert"]:not(:empty) {
  max-height: 20vh;
  overflow: auto;
  padding: 8px 20px;
  color: var(--danger);
}
.body :global(p) {
  margin: 10px 0 0;
}
.body :global(.warning) {
  padding: 12px;
  border-radius: 8px;
  color: var(--warning);
  background: var(--warning-bg);
}
.body :global(h3) {
  margin: 14px 0 6px;
  font-size: 15px;
}
.body :global(ul) {
  margin: 6px 0;
  padding-left: 20px;
}
.body :global(details) {
  margin-top: 10px;
}
.body :global(summary) {
  cursor: pointer;
}
.body :global(label[for="delete-extension-id"]) {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 10px 0;
  border-bottom: 1px solid var(--line);
}
.body :global(input[type="text"]) {
  width: 100%;
  padding: 8px;
  color: var(--ink);
  background: var(--canvas);
  border: 1px solid var(--ink-soft);
}
</style>
