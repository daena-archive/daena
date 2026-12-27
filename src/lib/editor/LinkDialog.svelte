<script lang="ts">
import "$lib/shell/dialog-controls.css";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { tick } from "svelte";
import { X } from "@lucide/svelte";

export let open = false;
export let initialText = "";
export let initialUrl = "";
export let hasSelection = false;
export let onConfirm: (text: string, url: string) => void = () => {};
export let onCancel: () => void = () => {};
export let onRemove: (() => void) | null = null;

let text = "";
let url = "";
let wasOpen = false;
let lastFocused: Element | null = null;
let textInput: HTMLInputElement | null = null;
let urlInput: HTMLInputElement | null = null;
let urlError = "";

$: displayText = initialText.length > 120 ? initialText.slice(0, 120) + "…" : initialText;
$: urlError = validateUrl(url);

function validateUrl(value: string) {
  const candidate = value.trim();
  if (!candidate) return "";
  if (/[\u0000-\u001f\u007f]/.test(candidate)) return $ui("Links cannot contain control characters.");
  const scheme = candidate.match(/^([a-z][a-z0-9+.-]*):/i)?.[1]?.toLowerCase();
  if (scheme && !["http", "https", "ftp", "ftps", "mailto", "tel", "callto", "sms", "cid", "xmpp"].includes(scheme))
    return $ui("Use a web, email, phone, asset, or relative link.");
  return "";
}

$: {
  if (!open) {
    wasOpen = false;
  } else if (!wasOpen) {
    text = initialText;
    url = initialUrl;
    wasOpen = true;
    lastFocused = document.activeElement;
    void tick().then(() => {
      if (hasSelection) urlInput?.focus();
      else textInput?.focus();
      // select content for easy replacement
      if (hasSelection) urlInput?.select();
      else if (text) textInput?.select();
    });
  }
}

$: if (!open && lastFocused) {
  if (lastFocused instanceof HTMLElement && lastFocused.isConnected) lastFocused.focus();
  lastFocused = null;
}

function submit() {
  const trimmedUrl = url.trim();
  const trimmedText = text.trim();
  if (!trimmedUrl || urlError) return;
  // when hasSelection, text is fixed to initialText (display), but allow trimmedText fallback?
  // if hasSelection we ignore text input and use initialText
  const finalText = hasSelection ? initialText : trimmedText;
  if (!hasSelection && !finalText) return;
  onConfirm(finalText, trimmedUrl);
}

function handleKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    onCancel();
    return;
  } else if (event.key === "Tab") {
    trapFocus(event);
    return;
  } else if (event.key === "Enter") {
    if ((event.target as HTMLElement | null)?.closest("button")) return;
    event.preventDefault();
    submit();
  }
}

function trapFocus(event: KeyboardEvent) {
  const dialog = event.currentTarget as HTMLElement;
  const focusable = [
    ...dialog.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  ].filter((element) => !element.hasAttribute("hidden"));
  if (focusable.length === 0) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (!dialog.contains(document.activeElement)) {
    event.preventDefault();
    (event.shiftKey ? last : first).focus();
  } else if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}
</script>

{#if open}
  <div class="link-dialog-backdrop" role="presentation" onclick={onCancel}>
    <div
      class="link-dialog form-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="link-dialog-title"
      tabindex="-1"
      onclick={(event) => event.stopPropagation()}
      onkeydown={handleKeydown}>
      <header class="form-heading">
        <div>
          <h2 id="link-dialog-title">{initialUrl ? $ui("Edit link") : $ui("Insert link")}</h2>
        </div>
        <button type="button" aria-label={$ui("Close link dialog")} onclick={onCancel}
          ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
      </header>

      {#if hasSelection}
        <div class="link-preview">
          <span>{$ui("Selected text")}</span>
          <p title={initialText}>{displayText}</p>
        </div>
        <label class="link-field">
          <span>{$ui("Link URL")}</span>
          <input
            bind:this={urlInput}
            bind:value={url}
            placeholder={$ui("https://…")}
            autocomplete="off"
            spellcheck="false"
            aria-invalid={Boolean(urlError)}
            aria-describedby={urlError ? "link-url-error" : undefined} />
        </label>
      {:else}
        <label class="link-field">
          <span>{$ui("Display text")}</span>
          <input bind:this={textInput} bind:value={text} placeholder={$ui("Text to display")} autocomplete="off" />
        </label>
        <label class="link-field">
          <span>{$ui("Link URL")}</span>
          <input
            bind:this={urlInput}
            bind:value={url}
            placeholder={$ui("https://…")}
            autocomplete="off"
            spellcheck="false"
            aria-invalid={Boolean(urlError)}
            aria-describedby={urlError ? "link-url-error" : undefined} />
        </label>
      {/if}
      {#if urlError}<p id="link-url-error" class="link-error" role="alert">{$nativeErrorText(urlError)}</p>{/if}

      <footer class="form-actions">
        {#if initialUrl && onRemove}
          <button type="button" class="quiet danger" onclick={onRemove}>{$ui("Remove link")}</button>
          <span style="flex:1"></span>
        {/if}
        <button type="button" class="quiet" onclick={onCancel}>{$ui("Cancel")}</button>
        <button
          type="button"
          class="primary"
          disabled={Boolean(urlError) || (hasSelection ? !url.trim() : !text.trim() || !url.trim())}
          onclick={submit}>
          {initialUrl ? $ui("Update link") : $ui("Insert link")}
        </button>
      </footer>
    </div>
  </div>
{/if}

<style>
.link-dialog-backdrop {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: grid;
  place-items: center;
  padding: 18px;
  background: var(--modal-scrim);
}
.link-dialog {
  width: min(440px, 100%);
  display: grid;
  gap: 14px;
  padding: 20px;
  border: 1px solid var(--control-border);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: 0 24px 64px rgba(38, 42, 33, 0.24);
}
.link-preview {
  display: grid;
  gap: 6px;
  padding: 10px 12px;
  border: 1px solid var(--control-border);
  border-radius: 8px;
  background: var(--canvas);
}
.link-preview span {
  color: var(--secondary-ink);
  font: var(--type-control);
}
.link-preview p {
  margin: 0;
  color: var(--ink);
  font: 500 13px/1.4 var(--font-body, system-ui, sans-serif);
  word-break: break-word;
  font-style: italic;
}
.link-field {
  display: grid;
  gap: 6px;
}
.link-field span {
  color: var(--secondary-ink);
  font: var(--type-control);
}
.link-field input {
  width: 100%;
  height: 38px;
  padding: 0 10px;
  border: 1px solid var(--control-border);
  border-radius: 7px;
  background: var(--canvas);
  color: var(--ink);
  font: 500 13px/1 var(--font-body, system-ui, sans-serif);
  outline: 0;
}
.link-field input:focus {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px rgba(180, 119, 63, 0.1);
}
.link-field input[aria-invalid="true"] {
  border-color: var(--theme-danger-border, #b65b4b);
}
.link-error {
  margin: -6px 0 0;
  color: var(--theme-danger-text, #9b4538);
  font: 500 11px/1.4 var(--font-body, system-ui, sans-serif);
}
</style>
