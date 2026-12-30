<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { Activity, AlertTriangle, Check, ChevronRight, History, LoaderCircle, RefreshCw, X } from "@lucide/svelte";

export type StatusCenterTone = "neutral" | "success" | "busy" | "warning" | "danger";
export type StatusCenterItem = {
  id: string;
  label: string;
  detail: string;
  tone: StatusCenterTone;
  popoverOnly?: boolean;
  actionLabel?: string;
  onAction?: () => void;
};

let {
  open = $bindable(false),
  summary,
  tone = "neutral",
  items = [],
  onOpenChange,
  onRefresh,
}: {
  open?: boolean;
  summary: string;
  tone?: StatusCenterTone;
  items?: StatusCenterItem[];
  onOpenChange?: (open: boolean) => void;
  onRefresh?: () => void | Promise<void>;
} = $props();

let trigger = $state<HTMLButtonElement | null>(null);
let popoverEl = $state<HTMLDivElement | null>(null);
let refreshing = $state(false);
const iconOnly = $derived(tone === "neutral" || tone === "success");

function setOpen(next: boolean, restoreFocus = false) {
  open = next;
  onOpenChange?.(next);
  if (!next && restoreFocus) trigger?.focus();
}

async function handleRefresh() {
  if (refreshing || !onRefresh) return;
  refreshing = true;
  try {
    await onRefresh();
  } finally {
    refreshing = false;
  }
}

$effect(() => {
  if (!open) return;

  const handleEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    setOpen(false, true);
  };

  const handlePointerDown = (event: PointerEvent) => {
    const target = event.target as Node;
    if (popoverEl?.contains(target) || trigger?.contains(target)) return;
    setOpen(false, true);
  };

  document.addEventListener("pointerdown", handlePointerDown, true);
  window.addEventListener("keydown", handleEscape, true);
  return () => {
    document.removeEventListener("pointerdown", handlePointerDown, true);
    window.removeEventListener("keydown", handleEscape, true);
  };
});
</script>

<div class="status-center">
  <button
    bind:this={trigger}
    type="button"
    class={`status-trigger ${tone}`}
    class:icon-only={iconOnly}
    aria-expanded={open}
    aria-haspopup="dialog"
    aria-controls="status-center-popover"
    aria-label={summary}
    title={summary}
    onclick={() => setOpen(!open)}>
    {#if tone === "busy"}<LoaderCircle
        class="spin"
        size={14}
        aria-hidden="true" />{:else if tone === "danger" || tone === "warning"}<AlertTriangle
        size={14}
        aria-hidden="true" />{:else if tone === "success"}<Check size={14} aria-hidden="true" />{:else}<Activity
        size={14}
        aria-hidden="true" />{/if}
    {#if !iconOnly}<span>{summary}</span>{/if}
  </button>
  {#if open}
    <div
      bind:this={popoverEl}
      id="status-center-popover"
      class="status-popover"
      data-shell-popover="status-center"
      role="dialog"
      aria-modal="false"
      aria-labelledby="status-center-title">
      <header>
        <div class="status-header-title">
          <span>{$ui("PROJECT STATUS")}</span><strong id="status-center-title">{$ui("What Daena is doing")}</strong>
        </div>
        <div class="status-header-actions">
          <button
            type="button"
            aria-label={$ui("Refresh project status")}
            disabled={refreshing}
            onclick={handleRefresh}>
            <RefreshCw size={15} class={refreshing ? "spin" : undefined} />
          </button>
          <button aria-label={$ui("Close project status")} onclick={() => setOpen(false, true)}><X size={15} /></button>
        </div>
      </header>
      <div class="status-items" aria-live="polite">
        {#each items as item (item.id)}
          <article class={`status-item ${item.tone}`}>
            <span class="item-mark" aria-hidden="true"
              >{#if item.tone === "busy"}<LoaderCircle
                  class="spin"
                  size={14} />{:else if item.tone === "danger" || item.tone === "warning"}<AlertTriangle
                  size={14} />{:else if item.tone === "success"}<Check size={14} />
              {:else if item.id === "snapshot"}<History size={14} />{/if}</span>
            <div>
              <strong>{item.label}</strong>
              <p>{item.detail}</p>
            </div>
            {#if item.actionLabel && item.onAction}<button class="item-action" onclick={item.onAction}
                >{item.actionLabel}<ChevronRight size={13} /></button
              >{/if}
          </article>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
.status-center {
  position: relative;
}
.status-trigger {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  max-width: 190px;
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 10px;
  cursor: pointer;
}
.status-trigger.icon-only {
  width: 28px;
  justify-content: center;
  padding: 0;
}
.status-trigger span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.status-trigger.busy {
  color: var(--accent);
}
.status-trigger.warning {
  border-color: var(--theme-warning-border);
  color: var(--theme-warning-text, var(--accent));
}
.status-trigger.danger {
  border-color: var(--danger-line);
  color: var(--danger);
}
.status-trigger.success {
  color: var(--success);
}
.status-trigger:focus-visible,
.status-popover button:focus-visible {
  outline: 3px solid var(--focus-ring);
  outline-offset: 2px;
}
.status-popover {
  position: absolute;
  z-index: 20;
  top: calc(100% + 10px);
  right: 0;
  width: min(430px, calc(100vw - 24px));
  overflow: hidden;
  border: 1px solid var(--line-strong);
  border-radius: 13px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.status-popover header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 15px;
  border-bottom: 1px solid var(--line);
  background: var(--surface-subtle);
}
.status-popover header .status-header-title {
  display: grid;
  gap: 3px;
}
.status-popover header span {
  color: var(--accent);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.12em;
}
.status-popover header strong {
  color: var(--ink);
  font: 600 15px var(--font-display);
}
.status-header-actions {
  display: flex;
  align-items: center;
  gap: 2px;
}
.status-popover header button {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-soft);
  cursor: pointer;
}
.status-items {
  display: grid;
  max-height: min(480px, calc(100vh - 120px));
  overflow: auto;
}
.status-item {
  display: grid;
  grid-template-columns: 28px minmax(0, 1fr) auto;
  gap: 9px;
  align-items: start;
  padding: 13px 15px;
}
.status-item + .status-item {
  border-top: 1px solid var(--line-soft);
}
.item-mark {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: var(--surface-warm);
  color: var(--ink-muted);
}
.item-mark:empty {
  background: transparent;
}
.status-item.success .item-mark {
  background: var(--theme-success-bg, var(--accent-bg));
  color: var(--success);
}
.status-item.busy .item-mark,
.status-item.warning .item-mark {
  background: var(--theme-warning-bg, var(--surface-warm));
  color: var(--theme-warning-text, var(--accent));
}
.status-item.danger .item-mark {
  background: var(--danger-bg);
  color: var(--danger);
}
.status-item strong {
  display: block;
  color: var(--ink);
  font-size: 12px;
}
.status-item p {
  margin: 3px 0 0;
  color: var(--ink-soft);
  font-size: 11px;
  line-height: 1.4;
}
.item-action {
  display: flex;
  align-items: center;
  gap: 2px;
  align-self: center;
  min-height: var(--control-min-height);
  padding: 6px 4px;
  border: 0;
  background: transparent;
  color: var(--accent);
  font-size: 10px;
  font-weight: 700;
  cursor: pointer;
}
.spin {
  animation: status-spin 0.9s linear infinite;
}
@keyframes status-spin {
  to {
    transform: rotate(360deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .spin {
    animation: none;
  }
}
@media (max-width: 760px) {
  .status-popover {
    position: fixed;
    top: 66px;
    right: 12px;
    left: 12px;
    width: auto;
  }
}
</style>
