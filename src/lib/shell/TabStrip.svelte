<script lang="ts">
import { ui } from "$lib/i18n/ui";
import type { Snippet } from "svelte";
import { onDestroy, tick } from "svelte";
import { Check, ChevronDown, Pin, Plus, X } from "@lucide/svelte";
import { TAB_GROUP_LIMIT, type TabIcon } from "$lib/navigation/tabs";
import { tabDropIndex, tabDropTarget, type TabDropTarget } from "$lib/shell/tab-drag";
import { focusTabControl } from "$lib/shell/tab-strip-focus.svelte";

type TabModel = {
  id: string;
  title: string;
  tooltip: string;
  icon: TabIcon;
  active: boolean;
  pinned: boolean;
};

type Anchor = { left: number; right: number; top: number; bottom: number; align: "left" | "right" };

type DragState = {
  id: string;
  fromIndex: number;
  startX: number;
  startY: number;
  pointerId: number;
  dragging: boolean;
  dropIndex: number;
  barStyle: string;
  captureEl: HTMLElement | null;
};

let {
  tabs,
  panelId,
  onActivate,
  onClose,
  onNew,
  onDuplicate,
  canDuplicate,
  busy = false,
  icon,
  canReopen,
  onPin,
  onMove,
  onMoveToSide,
  onCloseSide,
  canCloseSide,
  peerTabCount,
  focused,
  onFocusGroup,
  onDragTarget,
  onCloseOthers,
  onCloseToRight,
  onCloseAll,
  onReopen,
  popoverOpen = $bindable(false),
}: {
  tabs: TabModel[];
  panelId: string;
  onActivate: (id: string) => void;
  onClose: (id: string) => void;
  onNew: () => void;
  onDuplicate: (id: string) => void;
  canDuplicate: (id: string) => boolean;
  busy?: boolean;
  icon: Snippet<[TabIcon]>;
  canReopen: boolean;
  onPin: (id: string, pinned: boolean) => void;
  onMoveToSide: (id: string) => Promise<boolean>;
  onCloseSide: () => void;
  canCloseSide: boolean;
  peerTabCount: number;
  focused: boolean;
  onFocusGroup: () => void;
  onDragTarget: (target: TabDropTarget) => void;
  onMove: (id: string, toIndex: number) => void;
  onCloseOthers: (id: string) => void;
  onCloseToRight: (id: string) => void;
  onCloseAll: (id: string) => void;
  onReopen: () => void;
  popoverOpen?: boolean;
} = $props();

let strip: HTMLDivElement;
let tabListEl = $state<HTMLDivElement | null>(null);
let allTabsButton = $state<HTMLButtonElement | null>(null);
let narrowButton = $state<HTMLButtonElement | null>(null);
let menuEl = $state<HTMLDivElement | null>(null);
let overflows = $state(false);
let narrow = $state(false);
let popoverKind = $state<"menu" | "list" | null>(null);
let menuTabId = $state<string | null>(null);
let anchor = $state<Anchor | null>(null);
let anchorEl = $state<HTMLElement | null>(null);
let returnFocus = $state<HTMLElement | null>(null);
let menuStyle = $state("");
let focusOnOpen = $state(false);
let drag = $state<DragState | null>(null);
let suppressClick = false;
let dragListening = false;
let scrollFrame = 0;
let scrollDir = 0;
let lastPointerX = 0;

const activeTabId = $derived(tabs.find((tab) => tab.active)?.id ?? "");
const activeTabModel = $derived(tabs.find((tab) => tab.active) ?? tabs[0] ?? null);
const actionTabId = $derived(narrow && popoverKind === "list" ? activeTabId : menuTabId);
const menuIndex = $derived(tabs.findIndex((tab) => tab.id === actionTabId));
const menuTab = $derived(tabs[menuIndex] ?? null);
const hasSide = $derived(peerTabCount > 0);
const moveSideDisabled = $derived(hasSide ? peerTabCount >= TAB_GROUP_LIMIT : tabs.length === 1);

function tabButtons(list: HTMLElement) {
  return [...list.querySelectorAll<HTMLButtonElement>('[role="tab"]')];
}

function enabledMenuItems(root: HTMLElement) {
  return [...root.querySelectorAll<HTMLButtonElement>("button[role='menuitem'], button[role='menuitemradio']")].filter(
    (button) => button.getAttribute("aria-disabled") !== "true",
  );
}

function moveDisabled(direction: -1 | 1): boolean {
  if (menuIndex < 0) return true;
  const pinnedCount = tabs.filter((tab) => tab.pinned).length;
  const pinned = tabs[menuIndex]?.pinned ?? false;
  const start = pinned ? 0 : pinnedCount;
  const end = pinned ? pinnedCount - 1 : tabs.length - 1;
  const next = menuIndex + direction;
  return next < start || next > end;
}

function closeOthersDisabled(): boolean {
  if (!menuTab) return true;
  return !tabs.some((tab) => !tab.pinned && tab.id !== menuTab.id);
}

function closeRightDisabled(): boolean {
  if (menuIndex < 0) return true;
  return !tabs.some((tab, index) => index > menuIndex && !tab.pinned);
}

function closeAllDisabled(): boolean {
  return !tabs.some((tab) => !tab.pinned);
}

function portal(node: HTMLElement) {
  document.body.appendChild(node);
  return {
    destroy() {
      node.remove();
    },
  };
}

function closePopover(restore: boolean) {
  const target = returnFocus;
  popoverKind = null;
  menuTabId = null;
  anchor = null;
  anchorEl = null;
  returnFocus = null;
  popoverOpen = false;
  if (restore) target?.focus();
}

function placeMenu() {
  const menu = menuEl;
  const box = anchor;
  if (!menu || !box) return;
  const margin = 8;
  const width = menu.offsetWidth;
  const height = menu.offsetHeight;
  let left = box.align === "right" ? box.right - width : box.left;
  let top = box.bottom + 4;
  left = Math.min(Math.max(left, margin), Math.max(margin, window.innerWidth - width - margin));
  const maxTop = window.innerHeight - height - margin;
  if (top > maxTop) top = Math.max(margin, maxTop);
  const next = `left:${Math.round(left)}px;top:${Math.round(top)}px`;
  if (next !== menuStyle) menuStyle = next;
}

function openPopover(kind: "menu" | "list", element: HTMLElement, align: "left" | "right", tabId: string | null) {
  if (busy) return;
  const rect = element.getBoundingClientRect();
  anchorEl = element;
  returnFocus = element;
  menuTabId = tabId;
  anchor = { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom, align };
  const left = align === "left" ? rect.left : Math.max(8, rect.right - 200);
  menuStyle = `left:${Math.round(left)}px;top:${Math.round(rect.bottom + 4)}px`;
  focusOnOpen = true;
  popoverKind = kind;
  popoverOpen = true;
}

function runItem(event: MouseEvent, disabled: boolean, action: () => void) {
  event.preventDefault();
  event.stopPropagation();
  if (disabled || busy) return;
  // Run the action first: it reads `menuTab` / `menuIndex`, which closing the popover clears.
  action();
  closePopover(true);
}

async function moveFromMenu(id: string) {
  const source = returnFocus;
  if (!(await onMoveToSide(id))) return;
  await tick();
  // A save or leave prompt can move focus elsewhere while the move is pending.
  if (
    source &&
    (document.activeElement === source || (!source.isConnected && document.activeElement === document.body))
  )
    focusTabControl(id);
}

function checkOverflow() {
  const list = tabListEl;
  if (!list) return;
  overflows = list.scrollWidth > list.clientWidth + 1;
}

function clampDrop(fromIndex: number, dropIndex: number): number {
  const tab = tabs[fromIndex];
  if (!tab) return dropIndex;
  const pinnedCount = tabs.filter((item) => item.pinned).length;
  const start = tab.pinned ? 0 : pinnedCount;
  const end = tab.pinned ? pinnedCount - 1 : tabs.length - 1;
  if (end < start) return fromIndex;
  return Math.min(Math.max(dropIndex, start), end);
}

function dragAt(current: DragState, clientX: number): DragState {
  const dropIndex = clampDrop(current.fromIndex, tabDropIndex(tabRects(), clientX, current.fromIndex));
  return { ...current, dragging: true, dropIndex, barStyle: barStyleFor(dropIndex, current.fromIndex) };
}

function tabRects() {
  const list = tabListEl;
  if (!list) return [];
  return [...list.querySelectorAll<HTMLElement>(".tab-item")].map((item) => {
    const rect = item.getBoundingClientRect();
    return { left: rect.left, width: rect.width };
  });
}

function barStyleFor(dropIndex: number, fromIndex: number): string {
  const list = tabListEl;
  if (!list) return "display:none";
  const items = [...list.querySelectorAll<HTMLElement>(".tab-item")];
  if (items.length === 0) return "display:none";
  const visual = dropIndex <= fromIndex ? dropIndex : Math.min(dropIndex + 1, items.length);
  const listRect = list.getBoundingClientRect();
  const edge =
    visual >= items.length
      ? items[items.length - 1].getBoundingClientRect().right
      : items[visual].getBoundingClientRect().left;
  return `left:${Math.round(edge - 1)}px;top:${Math.round(listRect.top)}px;height:${Math.round(listRect.height)}px`;
}

function stopAutoScroll() {
  scrollDir = 0;
  if (scrollFrame) cancelAnimationFrame(scrollFrame);
  scrollFrame = 0;
}

function stepScroll() {
  scrollFrame = 0;
  const current = drag;
  const list = tabListEl;
  if (!current?.dragging || !list || scrollDir === 0) return;
  list.scrollLeft += scrollDir * 8;
  if (drag !== current) return;
  drag = dragAt(current, lastPointerX);
  scrollFrame = requestAnimationFrame(stepScroll);
}

function autoScroll(clientX: number) {
  lastPointerX = clientX;
  const list = tabListEl;
  if (!list) return;
  const rect = list.getBoundingClientRect();
  const edge = 28;
  if (clientX < rect.left + edge) scrollDir = -1;
  else if (clientX > rect.right - edge) scrollDir = 1;
  else scrollDir = 0;
  if (scrollDir !== 0 && scrollFrame === 0) scrollFrame = requestAnimationFrame(stepScroll);
  if (scrollDir === 0 && scrollFrame) stopAutoScroll();
}

function silenceDrag() {
  if (!dragListening) return;
  onDragTarget(null);
  dragListening = false;
  window.removeEventListener("pointermove", onWindowPointerMove);
  window.removeEventListener("pointerup", onWindowPointerUp);
  window.removeEventListener("pointercancel", onWindowPointerCancel);
  window.removeEventListener("blur", cancelDrag);
  window.removeEventListener("keydown", onDragKeydown, true);
  stopAutoScroll();
}

function releaseCapture(current: DragState) {
  if (!current.dragging || !current.captureEl) return;
  try {
    current.captureEl.releasePointerCapture(current.pointerId);
  } catch {
    // The pointer is already gone.
  }
}

function cancelDrag() {
  const current = drag;
  if (current) releaseCapture(current);
  silenceDrag();
  drag = null;
}

function finishDrag(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId) return;
  const current = drag;
  releaseCapture(current);
  silenceDrag();
  drag = null;
  if (!current.dragging) return;
  suppressClick = true;
  window.setTimeout(() => {
    suppressClick = false;
  }, 0);
  if (busy) return;
  const target = dropTarget(event);
  if (target === "other" || target === "new-right") onMoveToSide(current.id);
  else if (target === "strip" && current.dropIndex !== current.fromIndex) onMove(current.id, current.dropIndex);
}

function dropTarget(event: PointerEvent) {
  const peer =
    !moveSideDisabled &&
    Array.from(document.querySelectorAll<HTMLElement>(".tab-strip")).find((el) => el !== strip && el.offsetWidth > 0);
  const content = !hasSide && tabs.length > 1 ? document.querySelector(".location-view") : null;
  return tabDropTarget(
    event.clientX,
    event.clientY,
    strip.getBoundingClientRect(),
    peer ? peer.getBoundingClientRect() : null,
    content?.getBoundingClientRect() ?? null,
  );
}

function onWindowPointerMove(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId || busy) return;
  if (!drag.dragging && Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) <= 4) return;
  if (!drag.dragging) {
    try {
      drag.captureEl?.setPointerCapture(event.pointerId);
    } catch {
      // Capture can fail once the pointer is gone.
    }
  }
  const target = dropTarget(event);
  onDragTarget(target);
  if (target !== "strip") {
    stopAutoScroll();
    drag = { ...drag, dragging: true, barStyle: "display:none" };
    return;
  }
  drag = dragAt(drag, event.clientX);
  autoScroll(event.clientX);
}

function onWindowPointerUp(event: PointerEvent) {
  finishDrag(event);
}

function onWindowPointerCancel(event: PointerEvent) {
  if (!drag || event.pointerId !== drag.pointerId) return;
  cancelDrag();
}

function onDragKeydown(event: KeyboardEvent) {
  if (event.key !== "Escape" || !drag) return;
  event.preventDefault();
  event.stopPropagation();
  if (drag.dragging) {
    suppressClick = true;
    window.setTimeout(() => {
      suppressClick = false;
    }, 0);
  }
  cancelDrag();
}

function onPointerDown(event: PointerEvent, tab: TabModel, index: number) {
  if (busy || event.button !== 0) return;
  const target = event.target;
  if (!(target instanceof Element) || target.closest(".tab-close")) return;
  drag = {
    id: tab.id,
    fromIndex: index,
    startX: event.clientX,
    startY: event.clientY,
    pointerId: event.pointerId,
    dragging: false,
    dropIndex: index,
    barStyle: "",
    captureEl: event.currentTarget instanceof HTMLElement ? event.currentTarget : null,
  };
  if (dragListening) return;
  dragListening = true;
  window.addEventListener("pointermove", onWindowPointerMove);
  window.addEventListener("pointerup", onWindowPointerUp);
  window.addEventListener("pointercancel", onWindowPointerCancel);
  window.addEventListener("blur", cancelDrag);
  window.addEventListener("keydown", onDragKeydown, true);
}

function moveTabFocus(event: KeyboardEvent) {
  if (event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return;
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight" && event.key !== "Home" && event.key !== "End") return;
  const list = event.currentTarget;
  if (!(list instanceof HTMLElement)) return;
  const buttons = tabButtons(list);
  const index = buttons.findIndex((button) => button === document.activeElement);
  if (index < 0 || buttons.length === 0) return;
  event.preventDefault();
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? buttons.length - 1
        : event.key === "ArrowLeft"
          ? (index - 1 + buttons.length) % buttons.length
          : (index + 1) % buttons.length;
  buttons[next]?.focus();
}

function contextMenuKey(event: KeyboardEvent) {
  return (
    (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) &&
    !event.altKey &&
    !event.metaKey &&
    !event.ctrlKey
  );
}

function openFocusedTabMenu(event: KeyboardEvent): boolean {
  if (!contextMenuKey(event)) return false;
  const list = event.currentTarget;
  if (!(list instanceof HTMLElement)) return false;
  const buttons = tabButtons(list);
  const index = buttons.findIndex((button) => button === document.activeElement);
  if (index < 0) return false;
  event.preventDefault();
  openPopover("menu", buttons[index], "left", tabs[index].id);
  return true;
}

function onTablistKeydown(event: KeyboardEvent) {
  if (busy) return;
  if (openFocusedTabMenu(event)) return;
  if (
    (event.key === "Delete" || event.key === "Backspace") &&
    !event.altKey &&
    !event.metaKey &&
    !event.ctrlKey &&
    !event.shiftKey
  ) {
    const list = event.currentTarget;
    if (!(list instanceof HTMLElement)) return;
    const buttons = tabButtons(list);
    const index = buttons.findIndex((button) => button === document.activeElement);
    if (index < 0) return;
    event.preventDefault();
    onClose(tabs[index].id);
    return;
  }
  moveTabFocus(event);
}

function selectTab(tab: TabModel) {
  if (busy || tab.active) return;
  onActivate(tab.id);
}

function onTabClick(event: MouseEvent, tab: TabModel) {
  if (suppressClick) {
    suppressClick = false;
    event.preventDefault();
    event.stopPropagation();
    return;
  }
  selectTab(tab);
}

function closeTab(id: string) {
  if (busy) return;
  onClose(id);
}

function newTab() {
  if (busy) return;
  onNew();
}

function toggleTabList(element: HTMLElement | null) {
  if (!element || busy) return;
  if (popoverKind === "list") {
    closePopover(true);
    return;
  }
  onFocusGroup();
  openPopover("list", element, narrow ? "left" : "right", null);
}

function openNarrowActions(event: MouseEvent | KeyboardEvent, id: string) {
  if (!narrow || !narrowButton || busy) return;
  if (event instanceof KeyboardEvent && !contextMenuKey(event)) return;
  event.preventDefault();
  event.stopPropagation();
  onFocusGroup();
  // A row disappears when the actions replace the list. Keep the button as the focus return target.
  openPopover("menu", narrowButton, "left", id);
}

function onContextMenu(event: MouseEvent, tab: TabModel) {
  event.preventDefault();
  if (busy) return;
  onFocusGroup();
  const host = event.currentTarget;
  const button = host instanceof HTMLElement ? host.querySelector<HTMLElement>('[role="tab"]') : null;
  openPopover("menu", button ?? (host instanceof HTMLElement ? host : document.body), "left", tab.id);
}

function blockMiddleClick(event: MouseEvent) {
  if (event.button === 1) event.preventDefault();
}

function onPopoverKeydown(event: KeyboardEvent) {
  if (!popoverKind) return;
  if (event.key === "Escape" || event.key === "Tab") {
    event.preventDefault();
    event.stopPropagation();
    closePopover(true);
    return;
  }
  const root = menuEl;
  if (!root?.contains(document.activeElement)) return;
  const items = enabledMenuItems(root);
  if (items.length === 0) return;
  const current = items.findIndex((item) => item === document.activeElement);
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    const delta = event.key === "ArrowDown" ? 1 : -1;
    const next = current < 0 ? (delta === 1 ? 0 : items.length - 1) : (current + delta + items.length) % items.length;
    items[next]?.focus();
    return;
  }
  if (event.key === "Home") {
    event.preventDefault();
    items[0]?.focus();
    return;
  }
  if (event.key === "End") {
    event.preventDefault();
    items[items.length - 1]?.focus();
    return;
  }
  if ((event.key === "Enter" || event.key === " ") && current >= 0) {
    event.preventDefault();
    items[current]?.click();
  }
}

function onPopoverPointerDown(event: PointerEvent) {
  const target = event.target;
  if (!(target instanceof Node)) return;
  if (menuEl?.contains(target)) return;
  if (allTabsButton?.contains(target) || narrowButton?.contains(target)) return;
  // The pointer is going somewhere else; let it take focus instead of pulling focus back to the tab.
  closePopover(false);
}

$effect(() => {
  if (popoverOpen || !popoverKind) return;
  popoverKind = null;
  menuTabId = null;
  anchor = null;
  anchorEl = null;
  returnFocus = null;
});

$effect(() => {
  if (popoverKind !== "menu" || !menuTabId) return;
  if (!tabs.some((tab) => tab.id === menuTabId)) closePopover(false);
});

$effect(() => {
  if (!popoverKind || !anchor || !menuEl) return;
  placeMenu();
});

$effect(() => {
  if (!focusOnOpen || !menuEl || !popoverKind) return;
  focusOnOpen = false;
  const checked = narrow && popoverKind === "list" ? menuEl.querySelector<HTMLElement>('[aria-checked="true"]') : null;
  // At capacity New tab is disabled. Focusing row one would scroll the active row back out of view.
  const target = checked && tabs.length >= TAB_GROUP_LIMIT ? checked : enabledMenuItems(menuEl)[0];
  target?.focus();
  checked?.scrollIntoView({ block: "nearest" });
});

$effect(() => {
  if (!popoverKind) return;
  const onResize = () => {
    if (!anchorEl?.isConnected) {
      closePopover(false);
      return;
    }
    const rect = anchorEl.getBoundingClientRect();
    if (!anchor) return;
    anchor = { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom, align: anchor.align };
    placeMenu();
  };
  window.addEventListener("resize", onResize);
  window.addEventListener("keydown", onPopoverKeydown, true);
  document.addEventListener("pointerdown", onPopoverPointerDown, true);
  return () => {
    window.removeEventListener("resize", onResize);
    window.removeEventListener("keydown", onPopoverKeydown, true);
    document.removeEventListener("pointerdown", onPopoverPointerDown, true);
  };
});

$effect(() => {
  const list = tabListEl;
  if (!list) return;
  let frame = 0;
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(checkOverflow);
  });
  observer.observe(list);
  checkOverflow();
  return () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
  };
});

$effect(() => {
  for (const tab of tabs) (void tab.id, void tab.pinned, void tab.title, void tab.active);
  void tick().then(() => checkOverflow());
});

$effect(() => {
  const id = activeTabId;
  const list = tabListEl;
  if (!id || !list || narrow) return;
  list.querySelector<HTMLElement>(`#shell-tab-${CSS.escape(id)}`)?.scrollIntoView({
    inline: "nearest",
    block: "nearest",
  });
});

$effect(() => {
  const list = tabListEl;
  if (!list) return;
  const onWheel = (event: WheelEvent) => {
    if (Math.abs(event.deltaY) <= Math.abs(event.deltaX)) return;
    list.scrollLeft += event.deltaY;
    event.preventDefault();
  };
  list.addEventListener("wheel", onWheel, { passive: false });
  return () => list.removeEventListener("wheel", onWheel);
});

$effect(() => {
  // The desktop window can shrink to 1100px. Match the workbench's compact breakpoint.
  const query = window.matchMedia("(max-width: 1180px)");
  const update = () => {
    if (narrow === query.matches) return;
    const restore = strip.contains(document.activeElement) || menuEl?.contains(document.activeElement);
    if (popoverKind) closePopover(false);
    cancelDrag();
    narrow = query.matches;
    if (restore)
      void tick().then(() => {
        const target = narrow ? narrowButton : tabListEl?.querySelector<HTMLElement>('[aria-selected="true"]');
        target?.focus({ preventScroll: true });
      });
  };
  narrow = query.matches;
  query.addEventListener("change", update);
  return () => query.removeEventListener("change", update);
});

onDestroy(() => cancelDrag());
</script>

{#snippet actionItem(label: string, disabled: boolean, action: () => void)}
  <button
    type="button"
    role="menuitem"
    tabindex="-1"
    aria-disabled={disabled}
    onclick={(event) => runItem(event, disabled, action)}>{label}</button>
{/snippet}

<div
  bind:this={strip}
  class="tab-strip"
  class:narrow
  role="presentation"
  onpointerdowncapture={onFocusGroup}
  onfocusin={onFocusGroup}
  class:focused={hasSide && focused}>
  <div
    role="tablist"
    aria-label={$ui("Open tabs")}
    class="tab-list"
    tabindex="-1"
    bind:this={tabListEl}
    onkeydown={onTablistKeydown}>
    {#each tabs as tab, index (tab.id)}
      <div
        role="presentation"
        class="tab-item"
        class:active={tab.active}
        class:pinned={tab.pinned}
        class:dragging={drag?.dragging && drag.id === tab.id}
        onpointerdown={(event) => onPointerDown(event, tab, index)}
        onmousedown={blockMiddleClick}
        oncontextmenu={(event) => onContextMenu(event, tab)}
        onauxclick={(event) => {
          if (event.button === 1) closeTab(tab.id);
        }}>
        <button
          role="tab"
          type="button"
          id="shell-tab-{tab.id}"
          class="tab"
          aria-selected={tab.active}
          aria-controls={panelId}
          aria-label={tab.pinned ? tab.title : undefined}
          title={tab.tooltip}
          tabindex={tab.active ? 0 : -1}
          onclick={(event) => onTabClick(event, tab)}>
          <span class="tab-icon" aria-hidden="true">{@render icon(tab.icon)}</span>
          {#if !tab.pinned}<span class="tab-title">{tab.title}</span>{/if}
        </button>
        {#if !tab.pinned}<button
            type="button"
            class="tab-close"
            tabindex="-1"
            aria-label={$ui("Close {0}", tab.title)}
            title={$ui("Close tab")}
            onclick={() => closeTab(tab.id)}><X size={12} strokeWidth={1.8} aria-hidden="true" /></button
          >{/if}
      </div>
    {/each}
  </div>
  <button
    type="button"
    class="tab-new"
    aria-label={$ui("New tab")}
    title={$ui("New tab")}
    disabled={tabs.length >= TAB_GROUP_LIMIT}
    onclick={newTab}>
    <Plus size={14} strokeWidth={1.8} aria-hidden="true" />
  </button>
  {#if overflows}<button
      bind:this={allTabsButton}
      type="button"
      class="tab-new tab-all"
      aria-label={$ui("All tabs")}
      aria-haspopup="menu"
      aria-expanded={popoverKind === "list"}
      title={$ui("All tabs")}
      onclick={() => toggleTabList(allTabsButton)}
      ><ChevronDown size={14} strokeWidth={1.8} aria-hidden="true" /></button
    >{/if}
  {#if activeTabModel}<button
      bind:this={narrowButton}
      type="button"
      class="tab-narrow"
      aria-label={$ui("Tabs: {0}", activeTabModel.title)}
      title={activeTabModel.tooltip}
      aria-haspopup="menu"
      aria-expanded={narrow && popoverKind !== null}
      oncontextmenu={(event) => openNarrowActions(event, activeTabId)}
      onkeydown={(event) => openNarrowActions(event, activeTabId)}
      onclick={() => toggleTabList(narrowButton)}>
      <span class="tab-icon" aria-hidden="true">{@render icon(activeTabModel.icon)}</span>
      <span class="tab-narrow-title">{activeTabModel.title}</span>
      {#if activeTabModel.pinned}<Pin size={12} aria-hidden="true" />{/if}
      <ChevronDown size={14} strokeWidth={1.8} aria-hidden="true" />
    </button>{/if}
</div>

{#if popoverKind === "list" || (popoverKind === "menu" && menuTab)}
  <div
    bind:this={menuEl}
    use:portal
    class="tab-popover"
    class:tab-popover-list={popoverKind === "list"}
    class:compact={narrow}
    role="menu"
    tabindex="-1"
    aria-label={popoverKind === "list" ? $ui("All tabs") : $ui("Tab actions")}
    data-shell-popover={popoverKind === "list" ? "tab-list" : "tab-menu"}
    style={menuStyle}
    oncontextmenu={(event) => event.preventDefault()}>
    {#if popoverKind === "list"}
      {#if narrow}
        {@render actionItem($ui("New tab"), tabs.length >= TAB_GROUP_LIMIT, onNew)}
        <div role="separator"></div>
      {/if}
      <div class="tab-choices" role="group" aria-label={$ui("Open tabs")}>
        {#each tabs as tab (tab.id)}
          <button
            type="button"
            role="menuitemradio"
            tabindex="-1"
            aria-checked={tab.active}
            aria-label={tab.pinned ? $ui("{0}, pinned", tab.tooltip) : tab.tooltip}
            title={tab.tooltip}
            oncontextmenu={(event) => openNarrowActions(event, tab.id)}
            onkeydown={(event) => openNarrowActions(event, tab.id)}
            onclick={(event) => runItem(event, false, () => onActivate(tab.id))}>
            <span class="tab-icon" aria-hidden="true">{@render icon(tab.icon)}</span>
            <span class="tab-popover-title">{tab.title}</span>
            {#if tab.pinned}<Pin size={12} aria-hidden="true" />{/if}
            {#if tab.active}<Check size={14} aria-hidden="true" />{/if}
          </button>
        {/each}
      </div>
      <div role="separator"></div>
    {/if}
    {#if menuTab}
      {#if narrow}
        <div class="action-heading" title={menuTab.tooltip}>{$ui("Actions for {0}", menuTab.title)}</div>
      {/if}
      {@render actionItem(menuTab.pinned ? $ui("Unpin tab") : $ui("Pin tab"), false, () =>
        onPin(menuTab.id, !menuTab.pinned),
      )}
      {@render actionItem($ui("Duplicate tab"), !canDuplicate(menuTab.id), () => onDuplicate(menuTab.id))}
      {@render actionItem($ui("Move left"), moveDisabled(-1), () => onMove(menuTab.id, menuIndex - 1))}
      {@render actionItem($ui("Move right"), moveDisabled(1), () => onMove(menuTab.id, menuIndex + 1))}
      {@render actionItem($ui("Move to other side"), moveSideDisabled, () => void moveFromMenu(menuTab.id))}
      {#if hasSide}{@render actionItem($ui("Close other side"), !canCloseSide, onCloseSide)}{/if}
      <div role="separator"></div>
      {@render actionItem($ui("Close tab"), false, () => onClose(menuTab.id))}
      {@render actionItem($ui("Close other tabs"), closeOthersDisabled(), () => onCloseOthers(menuTab.id))}
      {@render actionItem($ui("Close tabs to the right"), closeRightDisabled(), () => onCloseToRight(menuTab.id))}
      {@render actionItem($ui("Close all tabs"), closeAllDisabled(), () => onCloseAll(menuTab.id))}
      <div role="separator"></div>
    {/if}
    {@render actionItem($ui("Reopen closed tab"), !canReopen, () => onReopen())}
  </div>
{/if}

{#if drag?.dragging}<div class="insert-bar" use:portal style={drag.barStyle}></div>{/if}

<style>
.tab-strip,
.tab-list {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}
.tab-list {
  overflow-x: auto;
  scrollbar-width: none;
  scroll-behavior: smooth;
}
.tab-list::-webkit-scrollbar {
  display: none;
}
.tab-item {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 30px;
  flex: 0 1 auto;
  min-width: 96px;
  max-width: 220px;
  padding: 0 4px 0 10px;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-soft);
  user-select: none;
}
.focused .tab-item.active,
.focused .tab-narrow {
  border-color: var(--accent);
  box-shadow: inset 0 0 0 1px var(--accent);
}
.tab-item.pinned {
  flex: none;
  min-width: 0;
  padding: 0 8px;
}
.tab-item.dragging {
  opacity: 0.6;
}
.tab-item:hover:not(.active) {
  background: var(--surface-muted);
  color: var(--ink);
}
.tab-item.active {
  border-color: var(--line);
  background: var(--surface);
  color: var(--ink);
}
.tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex: 1;
  min-width: 0;
  height: 100%;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: inherit;
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.tab-item.active .tab {
  cursor: default;
}
.tab:focus-visible,
.tab-new:focus-visible,
.tab-narrow:focus-visible,
.tab-popover button:focus-visible {
  outline: 3px solid var(--focus-ring);
  outline-offset: 2px;
}

@media (forced-colors: active) {
  .tab:focus-visible,
  .tab-new:focus-visible,
  .tab-narrow:focus-visible,
  .tab-popover button:focus-visible {
    outline: 3px solid Highlight;
  }
}
.tab-icon {
  display: grid;
  width: 16px;
  height: 16px;
  flex: 0 0 auto;
  place-items: center;
}
.tab-title,
.tab-narrow-title,
.tab-popover-title {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tab-close {
  display: grid;
  width: 18px;
  height: 18px;
  flex: 0 0 auto;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  opacity: 0;
  cursor: pointer;
}
.tab-item.active .tab-close,
.tab-item:hover .tab-close,
.tab-close:focus-visible {
  opacity: 1;
}
.tab-close:hover {
  background: var(--surface-muted);
}
.tab-new {
  display: grid;
  width: 28px;
  height: 28px;
  flex: 0 0 auto;
  place-items: center;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--ink-soft);
  cursor: pointer;
}
.tab-new:hover {
  border-color: var(--line);
  background: var(--surface-muted);
  color: var(--ink);
}
.tab-narrow {
  display: none;
  align-items: center;
  gap: 6px;
  min-width: 0;
  max-width: min(240px, 70vw);
  height: 28px;
  padding: 0 8px;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.tab-narrow:hover {
  border-color: var(--line);
  background: var(--surface-muted);
}
.tab-popover {
  position: fixed;
  z-index: 400;
  box-sizing: border-box;
  min-width: 188px;
  max-width: min(360px, calc(100vw - 16px));
  max-height: calc(100vh - 16px);
  overflow-y: auto;
  padding: 4px;
  border: 1px solid var(--line-strong);
  border-radius: 13px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.tab-popover-list {
  max-height: 60vh;
}
.tab-popover.compact {
  width: min(268px, calc(100vw - 16px));
  max-height: calc(100vh - var(--shell-topbar-height, 44px) - 16px);
}
.compact .tab-choices {
  max-height: min(196px, 30vh);
  overflow-y: auto;
}
.tab-popover-title {
  flex: 1;
}
.action-heading {
  color: var(--ink-soft);
  font-size: 11px;
  font-weight: 600;
  padding: 4px 10px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.tab-popover button {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 28px;
  padding: 0 10px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}
.tab-popover button[aria-checked="true"] {
  font-weight: 700;
}
.tab-popover button[aria-disabled="true"] {
  color: var(--ink-faint);
  cursor: default;
}
.tab-popover button:hover:not([aria-disabled="true"]) {
  background: var(--surface-muted);
}
.tab-popover [role="separator"] {
  height: 1px;
  margin: 4px 6px;
  background: var(--line);
}
.insert-bar {
  position: fixed;
  z-index: 80;
  width: 2px;
  background: var(--accent);
  pointer-events: none;
}

.narrow .tab-list,
.narrow .tab-new {
  display: none;
}
.narrow .tab-narrow {
  display: inline-flex;
}
</style>
