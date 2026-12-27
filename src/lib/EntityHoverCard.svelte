<script lang="ts">
import { schemaLabels } from "$lib/i18n/manifest-copy";
import { ui } from "$lib/i18n/ui";
import { onMount, tick } from "svelte";
import { project, type Entity } from "$lib/project/client";
import { htmlToMarkdown, markdownToPlainText } from "$lib/markdown";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";

// A fields dialog owns its preview so its focus trap includes Open fully.
export let owner: HTMLElement | null = null;
export let entities: Entity[] = [];
export let isMac = false;
export let onOpen: (entity: Entity, intent: OpenIntent, originTabId?: string) => void = () => {};

let trigger: HTMLElement | null = null;
let card: HTMLElement | undefined;
let unavailable = false;
let restoring = false;
let activeEntity: Entity | null = null;
let originTabId: string | undefined;
let position = { top: 0, left: 0 };
let previewById: Record<string, string> = {};
let hideTimer: number | null = null;

function previewText(body: string, format: string): string {
  const markdown = format === "rich-text" ? htmlToMarkdown(body) : body;
  const plainText = markdownToPlainText(markdown);
  return plainText.length > 240 ? `${plainText.slice(0, 237).trimEnd()}...` : plainText;
}

function cancelHide() {
  if (hideTimer !== null) window.clearTimeout(hideTimer);
  hideTimer = null;
}

function hide() {
  cancelHide();
  trigger = null;
  activeEntity = null;
  unavailable = false;
}

function scheduleHide() {
  cancelHide();
  hideTimer = window.setTimeout(() => {
    if (!owner || !card?.contains(document.activeElement)) hide();
  }, 150);
}

function openActiveEntity(event: MouseEvent) {
  const entity = activeEntity;
  hide();
  if (entity) onOpen(entity, openIntent(event, isMac), originTabId);
}

function openActiveEntityAux(event: MouseEvent) {
  if (event.button !== 1) return;
  const entity = activeEntity;
  hide();
  if (entity) onOpen(entity, "new-tab", originTabId);
}

function blockMiddleClickScroll(event: MouseEvent) {
  if (event.button === 1) event.preventDefault();
}

function place() {
  if (!trigger || !card) return;
  const bounds = trigger.getBoundingClientRect();
  const below = bounds.bottom + 8;
  const above = bounds.top - card.offsetHeight - 8;
  position = {
    top: Math.max(12, below + card.offsetHeight <= window.innerHeight - 12 ? below : above),
    left: Math.max(12, Math.min(window.innerWidth - card.offsetWidth - 12, bounds.left)),
  };
}

function positionCard(node: HTMLElement) {
  if (owner) node.showPopover?.();
  const observer = new ResizeObserver(place);
  observer.observe(node);
  window.addEventListener("resize", place);
  return {
    destroy() {
      observer.disconnect();
      window.removeEventListener("resize", place);
    },
  };
}

async function showFor(target: HTMLElement, activate = false) {
  const id = target.dataset.entityId;
  if (!id || restoring) return;
  cancelHide();
  if (target !== trigger) hide();
  trigger = target;
  originTabId = target.closest<HTMLElement>(".location-view")?.dataset.tabId;
  const known = entities.find((candidate) => candidate.id === id);
  const entity = known ?? (owner ? await project.getEntity(id).catch(() => null) : null);
  if (trigger !== target || !target.isConnected) return;
  activeEntity = entity && !entity.deleted ? entity : null;
  unavailable = !!owner && !activeEntity;
  await tick();
  if (trigger !== target) return;
  place();
  if (activate) (card?.querySelector("button") ?? card)?.focus({ preventScroll: true });
  if (!entity || entity.deleted) return;
  if (Object.hasOwn(previewById, entity.id)) return;
  previewById = { ...previewById, [entity.id]: "" };
  try {
    const [fields, document] = await Promise.all([project.listFields(entity.id), project.listDocuments(entity.id)]);
    const summary = fields.find(
      (field) => field.key === "summary" && typeof field.value === "string" && field.value.trim(),
    );
    const source = summary
      ? String(summary.value)
      : document[0]
        ? previewText(document[0].body, document[0].format)
        : "";
    previewById = { ...previewById, [entity.id]: previewText(source, "markdown") };
  } catch {
    previewById = { ...previewById, [entity.id]: "" };
  }
}

onMount(() => {
  const relatedTargetIsCard = (target: EventTarget | null) => target instanceof Node && card?.contains(target);
  const resolveTarget = (target: EventTarget | null) => {
    if (!(target instanceof Element)) return null;
    if (owner)
      return owner.contains(target) ? target.closest<HTMLElement>(".related-item-trigger[data-entity-id]") : null;
    return target.closest<HTMLElement>("a[data-entity-id], .relationship-chip[data-entity-id]");
  };
  const activate = (event: MouseEvent) => {
    const target = resolveTarget(event.target);
    if (target) void showFor(target, true);
  };
  const dismiss = (event: KeyboardEvent) => {
    if (!trigger || event.key !== "Escape" || event.isComposing) return;
    event.preventDefault();
    event.stopPropagation();
    const row = trigger;
    hide();
    restoring = true;
    row.focus({ preventScroll: true });
    restoring = false;
  };
  const onMouseOver = (event: MouseEvent) => {
    const target = resolveTarget(event.target);
    if (target && !card?.contains(document.activeElement)) void showFor(target);
  };
  const onMouseOut = (event: MouseEvent) => {
    const target = resolveTarget(event.target);
    if (target && !target.contains(event.relatedTarget as Node | null) && !relatedTargetIsCard(event.relatedTarget))
      scheduleHide();
  };
  const onFocusIn = (event: FocusEvent) => {
    const target = resolveTarget(event.target);
    if (target) void showFor(target);
    else if (owner && !relatedTargetIsCard(event.target)) hide();
  };
  owner?.addEventListener("click", activate);
  owner?.addEventListener("keydown", dismiss, true);
  document.addEventListener("mouseover", onMouseOver);
  document.addEventListener("mouseout", onMouseOut);
  document.addEventListener("focusin", onFocusIn);
  return () => {
    owner?.removeEventListener("click", activate);
    owner?.removeEventListener("keydown", dismiss, true);
    document.removeEventListener("mouseover", onMouseOver);
    document.removeEventListener("mouseout", onMouseOut);
    document.removeEventListener("focusin", onFocusIn);
    hide();
  };
});
</script>

{#if activeEntity || unavailable}
  <section
    bind:this={card}
    use:positionCard
    popover={owner ? "manual" : undefined}
    tabindex="-1"
    class="entity-hover-card"
    style={`top: ${position.top}px; left: ${position.left}px;`}
    aria-label={activeEntity ? $ui("{0} preview", activeEntity.name) : $ui("Entry unavailable")}
    onmouseenter={cancelHide}
    onmouseleave={scheduleHide}>
    {#if activeEntity}
      <span>{$schemaLabels.type(activeEntity.entity_type)}</span>
      <strong>{activeEntity.name}</strong>
      {#if previewById[activeEntity.id]}
        <p>{previewById[activeEntity.id]}</p>
      {:else}
        <p class="entity-hover-empty">{$ui("No document preview available.")}</p>
      {/if}
      <button
        type="button"
        onclick={openActiveEntity}
        onauxclick={openActiveEntityAux}
        onmousedown={blockMiddleClickScroll}>{$ui("Open fully")}</button>
    {:else}
      <strong role="status">{$ui("Entry unavailable")}</strong>
    {/if}
  </section>
{/if}

<style>
.entity-hover-card {
  position: fixed;
  z-index: 70;
  margin: 0;
  inset: auto;
  box-sizing: border-box;
  overflow-wrap: anywhere;
  max-height: calc(100vh - 24px);
  overflow: auto;
  width: min(300px, calc(100vw - 24px));
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: 0 14px 34px rgba(38, 42, 33, 0.16);
}
.entity-hover-card > span {
  display: block;
  margin-bottom: 4px;
  color: var(--link-ink);
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.entity-hover-card strong {
  display: block;
  color: var(--ink);
  font: 700 15px/1.2 var(--font-display, Georgia, serif);
}
.entity-hover-card p {
  display: -webkit-box;
  margin: 7px 0 10px;
  overflow: hidden;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.45;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
  line-clamp: 3;
}
.entity-hover-card p.entity-hover-empty {
  color: var(--secondary-ink);
}
.entity-hover-card button {
  border: 0;
  padding: 0;
  background: transparent;
  color: var(--link-ink);
  min-height: 36px;
  font: 700 13px/1.2 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.entity-hover-card button:hover,
.entity-hover-card button:focus-visible {
  color: var(--link-ink);
  outline-color: var(--focus-ring-strong);
  text-decoration: underline;
}
</style>
