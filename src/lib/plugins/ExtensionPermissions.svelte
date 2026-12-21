<script lang="ts">
import {
  BookOpen,
  Check,
  ChevronDown,
  CircleHelp,
  Clipboard,
  Database,
  Globe,
  Minus,
  PencilLine,
  Plug,
  Sparkles,
} from "@lucide/svelte";
import { ui } from "$lib/i18n/ui";
import { capabilityDescription, groupPermissions, type PermissionScope } from "./labels";

let {
  capabilities,
  granted,
  enabled = true,
  toggle,
  busy = false,
}: {
  capabilities: string[];
  granted?: string[];
  enabled?: boolean;
  toggle?: (capability: string) => void;
  busy?: boolean;
} = $props();

const sections = {
  change: { title: "Changes to shared work", icon: PencilLine },
  read: { title: "Reading this project", icon: BookOpen },
  own: { title: "This extension’s own data", icon: Database },
  connect: { title: "Daena and other extensions", icon: Plug },
  ai: { title: "AI assistance", icon: Sparkles },
  clipboard: { title: "System clipboard", icon: Clipboard },
  network: { title: "External websites", icon: Globe },
  other: { title: "Other access", icon: CircleHelp },
} satisfies Record<PermissionScope, { title: string; icon: typeof BookOpen }>;

const groups = $derived(groupPermissions(capabilities));
const collapsible = $derived(granted !== undefined && !toggle && capabilities.length > 6);
const id = $props.id();
</script>

{#snippet lines(scope: PermissionScope, items: string[])}
  {#each items as cap, i}
    {@const allowed = granted?.includes(cap) ?? false}
    {@const control = `${id}-${scope}-${i}`}
    <div class="permission" class:choice={!!toggle}>
      {#snippet explanation()}
        {capabilityDescription(cap)}
        {#if scope === "connect" && cap.includes(":")}
          <code>{cap.slice(cap.indexOf(":") + 1)}</code>
        {/if}
      {/snippet}
      {#if toggle}
        <label for={control}>
          <input type="checkbox" id={control} checked={allowed} disabled={busy} onchange={() => toggle?.(cap)} />
          <span>{@render explanation()}</span>
        </label>
      {:else}
        <span>{@render explanation()}</span>
        {#if granted}
          <span class="state" class:allowed={enabled && allowed}>
            {#if enabled && allowed}<Check size={14} aria-hidden="true" /> {$ui("Granted")}
            {:else}<Minus size={14} aria-hidden="true" /> {enabled ? $ui("Not granted") : $ui("Inactive")}{/if}
          </span>
        {/if}
      {/if}
    </div>
  {/each}
{/snippet}

<div class="permissions">
  {#each groups as { scope, items } (scope)}
    {@const Icon = sections[scope].icon}
    {@const count = items.filter((cap) => granted?.includes(cap)).length}
    {#snippet heading()}
      <Icon size={16} aria-hidden="true" />
      <strong>{$ui(sections[scope].title)}</strong>
      {#if granted}
        <span class="count"
          >{enabled
            ? $ui(toggle ? "{0} of {1} selected" : "{0} of {1} granted", count, items.length)
            : $ui("Inactive")}</span>
      {/if}
    {/snippet}
    <div class="group" class:change={scope === "change"}>
      {#if collapsible}
        <details>
          <summary>{@render heading()}<ChevronDown size={15} aria-hidden="true" /></summary>
          {@render lines(scope, items)}
        </details>
      {:else}
        <div role="group" aria-labelledby="{id}-{scope}">
          <div class="heading" id="{id}-{scope}">{@render heading()}</div>
          {@render lines(scope, items)}
        </div>
      {/if}
    </div>
  {:else}
    <span>{$ui("No permissions requested.")}</span>
  {/each}
</div>

<style>
.permissions {
  display: grid;
  gap: 9px;
  font-size: 13px;
  line-height: 1.5;
  margin-top: 10px;
  min-width: 0;
  overflow-wrap: anywhere;
}
.group {
  border-radius: 10px;
  border: 1px solid var(--line);
  background: var(--surface);
  min-width: 0;
}
.heading,
summary,
.permission,
.state,
label {
  display: flex;
  align-items: center;
  gap: 8px;
}
.heading,
summary {
  padding: 10px 12px;
  background: var(--surface-muted);
  border-radius: 9px;
  flex-wrap: wrap;
}
.heading,
details[open] summary {
  border-radius: 9px 9px 0 0;
}
.heading :global(svg),
summary :global(svg) {
  color: var(--accent-text);
  flex-shrink: 0;
}
.change {
  border-color: var(--warning-line);
}
.change .heading,
.change summary {
  background: var(--warning-bg);
  color: var(--warning);
}
.change :global(svg:first-child) {
  color: inherit;
}
.count {
  margin-left: auto;
  font-size: 12px;
  color: var(--ink-soft);
}
summary {
  cursor: pointer;
  list-style: none;
}
summary::-webkit-details-marker {
  display: none;
}
summary:hover strong {
  text-decoration: underline;
}
summary:focus-visible,
input:focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: 2px;
}
details[open] summary :global(svg:last-child) {
  transform: rotate(180deg);
}
.permission {
  padding: 9px 12px;
  flex-wrap: wrap;
}
.permission + .permission {
  border-top: 1px solid var(--line);
}
.permission > span:first-child {
  flex: 1 1 200px;
  min-width: 0;
}
.state {
  gap: 4px;
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-soft);
}
.allowed {
  color: var(--ink);
}
.allowed :global(svg) {
  color: var(--success);
}
code {
  display: block;
  color: var(--ink-soft);
  font-size: 12px;
}
.choice {
  padding: 0;
}
.choice:hover {
  background: var(--surface-subtle);
}
label {
  flex: 1;
  cursor: pointer;
  align-items: flex-start;
  padding: 11px 12px;
  gap: 10px;
}
input {
  width: 17px;
  height: 17px;
  flex: none;
  margin: 1px 0;
  accent-color: var(--accent-dark);
}
</style>
