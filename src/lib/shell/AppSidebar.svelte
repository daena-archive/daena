<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { messages } from "$lib/i18n";
import type { WorkspaceSection } from "$lib/modules/workspace";
import { ENTITY_ACTIONS } from "$lib/entity-lifecycle/vocabulary";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";
import ProjectSwitcher from "./ProjectSwitcher.svelte";
import RailContextMenu from "./RailContextMenu.svelte";
import { workspaceIcon } from "./workspace-icons";
import {
  ArrowUpCircle,
  Boxes,
  Home,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Puzzle,
  Settings as SettingsIcon,
  X,
} from "@lucide/svelte";
import "./AppSidebar.css";

export interface SidebarRecentProject {
  name: string;
  root: string;
}

export interface SidebarWorkspaceItem {
  key: string;
  section: WorkspaceSection;
  title: string;
  beta: boolean;
  active: boolean;
}

export interface SidebarToolItem {
  key: string;
  title: string;
  ariaLabel: string;
  active: boolean;
}

let {
  ready,
  isMac,
  collapsed,
  projectMenuOpen,
  projectName,
  recentProjects,
  workspaces,
  tools,
  homeActive,
  createOpen,
  projectCenterActive,
  settingsActive,
  updateNotice,
  onOpenUpdates,
  onDismissUpdate,
  version,
  onCreateProject,
  onOpenProject,
  onOpenRecent,
  onRemoveRecent,
  onProjectMenuChange,
  onOpenProjectCenter,
  onOpenSettings,
  onCloseProject,
  onOpenHome,
  onCreate,
  onOpenWorkspace,
  onOpenTool,
  onCollapsedChange,
  menuOpen = $bindable(false),
}: {
  ready: boolean;
  isMac: boolean;
  collapsed: boolean;
  projectMenuOpen: boolean;
  projectName: string;
  recentProjects: SidebarRecentProject[];
  workspaces: SidebarWorkspaceItem[];
  tools: SidebarToolItem[];
  homeActive: boolean;
  createOpen: boolean;
  projectCenterActive: boolean;
  settingsActive: boolean;
  updateNotice: string;
  onOpenUpdates: () => void;
  onDismissUpdate: () => void;
  version: string;
  onCreateProject: () => void;
  onOpenProject: () => void;
  onOpenRecent: (root: string) => void;
  onRemoveRecent: (root: string) => void;
  onProjectMenuChange: (open: boolean) => void;
  onOpenProjectCenter: (intent: OpenIntent) => void;
  onOpenSettings: (intent: OpenIntent) => void;
  onCloseProject: () => void;
  onOpenHome: (intent: OpenIntent) => void;
  onCreate: () => void;
  onOpenWorkspace: (key: string, intent: OpenIntent) => void;
  onOpenTool: (key: string, intent: OpenIntent) => void;
  onCollapsedChange: (collapsed: boolean) => void;
  /** True while a rail context menu is shown. Setting it to false from outside closes that menu. */
  menuOpen?: boolean;
} = $props();

type RailMenu = {
  x: number;
  y: number;
  label: string;
  returnFocus: HTMLElement;
  items: Array<{ label: string; action: () => void }>;
};

let tooltip = $state<{ text: string; x: number; y: number } | null>(null);
let railMenu = $state<RailMenu | null>(null);
let settingsButton: HTMLButtonElement;

function showTooltip(event: Event, title: string) {
  if (!collapsed || !ready || !title || railMenu) return;
  const target = event.currentTarget as HTMLElement | null;
  if (!target) return;
  const rect = target.getBoundingClientRect();
  const x = rect.right + 8;
  let y = rect.top + rect.height / 2;
  if (typeof window !== "undefined") {
    const margin = 12;
    const maxY = window.innerHeight - 40;
    y = Math.max(margin, Math.min(y, maxY));
  }
  tooltip = { text: title, x, y };
}

function hideTooltip() {
  tooltip = null;
}

function railIntent(event: MouseEvent): OpenIntent {
  return openIntent(event, isMac);
}

function railAux(event: MouseEvent, open: (intent: OpenIntent) => void) {
  if (event.button === 1) open("new-tab");
}

function blockMiddleClickScroll(event: MouseEvent) {
  if (event.button === 1) event.preventDefault();
}

function railMenuItems(open: (intent: OpenIntent) => void): RailMenu["items"] {
  const current = { label: ENTITY_ACTIONS.open, action: () => open("current") };
  if (!ready) return [current];
  return [
    current,
    { label: ENTITY_ACTIONS.openInNewTab, action: () => open("new-tab") },
    { label: ENTITY_ACTIONS.openToSide, action: () => open("side") },
  ];
}

function showRailMenu(anchor: HTMLElement, x: number, y: number, title: string, open: (intent: OpenIntent) => void) {
  hideTooltip();
  railMenu = { x, y, label: $messages.workspace.actionsFor(title), returnFocus: anchor, items: railMenuItems(open) };
  menuOpen = true;
}

function onRailContextMenu(event: MouseEvent, title: string, open: (intent: OpenIntent) => void) {
  event.preventDefault();
  showRailMenu(event.currentTarget as HTMLElement, event.clientX, event.clientY, title, open);
}

function onRailMenuKey(event: KeyboardEvent, title: string, open: (intent: OpenIntent) => void) {
  const contextKey = event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey);
  if (!contextKey || event.altKey || event.metaKey || event.ctrlKey) return;
  event.preventDefault();
  const anchor = event.currentTarget as HTMLElement;
  const rect = anchor.getBoundingClientRect();
  showRailMenu(anchor, rect.left, rect.bottom + 4, title, open);
}

function closeRailMenu() {
  railMenu = null;
  menuOpen = false;
}

$effect(() => {
  if (!collapsed || !ready) tooltip = null;
});

$effect(() => {
  // The parent clears menuOpen from outside: close the rail menu here as well.
  if (!menuOpen && railMenu) railMenu = null;
});

$effect(() => {
  if (typeof window === "undefined") return;
  const onWindowChange = () => hideTooltip();
  window.addEventListener("resize", onWindowChange);
  window.addEventListener("scroll", onWindowChange, true);
  return () => {
    window.removeEventListener("resize", onWindowChange);
    window.removeEventListener("scroll", onWindowChange, true);
  };
});
</script>

<aside
  class:startup-rail={!ready}
  class:rail-collapsed={collapsed && ready}
  class:menu-open={collapsed && ready && projectMenuOpen}
  class="rail">
  <div class="rail-scroll" class:menu-open={collapsed && ready && projectMenuOpen} onscroll={hideTooltip}>
    <div class="brand">
      {#if collapsed && ready}
        <img class="brand-icon" src="/branding/icon.png" alt={$ui("Daena")} />
      {:else}
        <img class="brand-logo" src="/branding/logo.png" alt={$ui("Daena Archive")} />
      {/if}
    </div>

    <ProjectSwitcher
      {ready}
      {collapsed}
      menuOpen={projectMenuOpen}
      {projectName}
      {recentProjects}
      {onCreateProject}
      {onOpenProject}
      {onOpenRecent}
      {onRemoveRecent}
      onMenuChange={onProjectMenuChange}
      {onCloseProject} />

    {#if ready}
      <button
        type="button"
        aria-current={homeActive ? "page" : undefined}
        class:active={homeActive}
        class="rail-button rail-home-button"
        title={$messages.workspace.home}
        onclick={(event) => onOpenHome(railIntent(event))}
        onauxclick={(event) => railAux(event, onOpenHome)}
        onmousedown={blockMiddleClickScroll}
        oncontextmenu={(event) => onRailContextMenu(event, $messages.workspace.home, onOpenHome)}
        onkeydown={(event) => onRailMenuKey(event, $messages.workspace.home, onOpenHome)}
        onmouseenter={(e) => showTooltip(e, $messages.workspace.home)}
        onmouseleave={hideTooltip}
        onfocus={(e) => showTooltip(e, $messages.workspace.home)}
        onblur={hideTooltip}>
        <span class="rail-icon"><Home size={16} strokeWidth={1.8} aria-hidden="true" /></span><span
          >{$messages.workspace.home}</span>
      </button>

      {#if workspaces.length > 0}
        <button
          aria-expanded={createOpen}
          class="rail-create-button"
          title={$messages.workspace.newEntry}
          onclick={onCreate}
          onmouseenter={(e) => showTooltip(e, $messages.workspace.newEntry)}
          onmouseleave={hideTooltip}
          onfocus={(e) => showTooltip(e, $messages.workspace.newEntry)}
          onblur={hideTooltip}>
          <span class="rail-icon"><Plus size={16} strokeWidth={1.8} /></span><span>{$messages.workspace.newEntry}</span
          ></button>
        <div class="rail-label">{$messages.workspace.workspaces}</div>
        <nav class="workspace-nav" aria-label={$messages.workspace.workspaceSections}>
          {#each workspaces as item (item.key)}
            {@const Icon = workspaceIcon(item.section)}
            {@const wsTitle = item.beta ? $messages.workspace.betaWarning(item.title) : item.title}
            <button
              title={wsTitle}
              aria-current={item.active ? "page" : undefined}
              class:active={item.active}
              class="rail-button"
              onclick={(event) => onOpenWorkspace(item.key, railIntent(event))}
              onauxclick={(event) => railAux(event, (intent) => onOpenWorkspace(item.key, intent))}
              onmousedown={blockMiddleClickScroll}
              oncontextmenu={(event) =>
                onRailContextMenu(event, item.title, (intent) => onOpenWorkspace(item.key, intent))}
              onkeydown={(event) => onRailMenuKey(event, item.title, (intent) => onOpenWorkspace(item.key, intent))}
              onmouseenter={(e) => showTooltip(e, wsTitle)}
              onmouseleave={hideTooltip}
              onfocus={(e) => showTooltip(e, wsTitle)}
              onblur={hideTooltip}>
              <span class="rail-icon"><Icon size={16} strokeWidth={1.8} /></span>
              <span
                >{item.title}{#if item.beta}<em class="workspace-beta">{$messages.workspace.beta}</em>{/if}</span>
            </button>
          {/each}
        </nav>
      {/if}

      {#if tools.length > 0}
        <div class="rail-label plugin-views-label">{$messages.workspace.tools}</div>
        <nav class="workspace-nav" aria-label={$messages.workspace.pluginViews}>
          {#each tools as item (item.key)}
            <div class="plugin-nav-row">
              <button
                class:active={item.active}
                class="rail-button"
                title={item.title}
                aria-current={item.active ? "page" : undefined}
                aria-label={item.ariaLabel}
                onclick={(event) => onOpenTool(item.key, railIntent(event))}
                onauxclick={(event) => railAux(event, (intent) => onOpenTool(item.key, intent))}
                onmousedown={blockMiddleClickScroll}
                oncontextmenu={(event) =>
                  onRailContextMenu(event, item.title, (intent) => onOpenTool(item.key, intent))}
                onkeydown={(event) => onRailMenuKey(event, item.title, (intent) => onOpenTool(item.key, intent))}
                onmouseenter={(e) => showTooltip(e, item.title)}
                onmouseleave={hideTooltip}
                onfocus={(e) => showTooltip(e, item.title)}
                onblur={hideTooltip}>
                <span class="rail-icon"><Puzzle size={16} strokeWidth={1.8} /></span>
                <span class="plugin-nav-title">{item.title}</span>
              </button>
            </div>
          {/each}
        </nav>
      {/if}
    {/if}

    <div class="rail-spacer"></div>
    {#if ready}
      <button
        aria-current={projectCenterActive ? "page" : undefined}
        class:active={projectCenterActive}
        class="rail-button muted-button"
        title={$messages.workspace.project}
        onclick={(event) => onOpenProjectCenter(railIntent(event))}
        onauxclick={(event) => railAux(event, onOpenProjectCenter)}
        onmousedown={blockMiddleClickScroll}
        oncontextmenu={(event) => onRailContextMenu(event, $messages.workspace.project, onOpenProjectCenter)}
        onkeydown={(event) => onRailMenuKey(event, $messages.workspace.project, onOpenProjectCenter)}
        onmouseenter={(e) => showTooltip(e, $messages.workspace.project)}
        onmouseleave={hideTooltip}
        onfocus={(e) => showTooltip(e, $messages.workspace.project)}
        onblur={hideTooltip}>
        <span class="rail-icon"><Boxes size={16} strokeWidth={1.8} /></span><span>{$messages.workspace.project}</span>
      </button>
    {/if}
    <div class="rail-update" aria-live="polite">
      {#if updateNotice}
        {@const title = $messages.settings.updateAvailable(updateNotice, null)}
        <button
          type="button"
          class="rail-button"
          aria-label={title}
          {title}
          onclick={onOpenUpdates}
          onmouseenter={(e) => showTooltip(e, title)}
          onmouseleave={hideTooltip}
          onfocus={(e) => showTooltip(e, title)}
          onblur={hideTooltip}>
          <span class="rail-icon"><ArrowUpCircle size={16} aria-hidden="true" /></span>
          <span>{$messages.settings.updateNotice}<small>{updateNotice}</small></span>
        </button>
        <button
          type="button"
          class="rail-button dismiss-update"
          aria-label={$messages.settings.dismissUpdate(updateNotice)}
          title={$messages.settings.dismissUpdate(updateNotice)}
          onclick={() => {
            onDismissUpdate();
            settingsButton.focus();
          }}>
          <X size={15} aria-hidden="true" />
        </button>
      {/if}
    </div>
    <button
      bind:this={settingsButton}
      aria-expanded={settingsActive}
      class:active={settingsActive}
      class="rail-button muted-button"
      title={$messages.common.settings}
      onclick={(event) => onOpenSettings(railIntent(event))}
      onauxclick={(event) => railAux(event, onOpenSettings)}
      onmousedown={blockMiddleClickScroll}
      oncontextmenu={(event) => onRailContextMenu(event, $messages.common.settings, onOpenSettings)}
      onkeydown={(event) => onRailMenuKey(event, $messages.common.settings, onOpenSettings)}
      onmouseenter={(e) => showTooltip(e, $messages.common.settings)}
      onmouseleave={hideTooltip}
      onfocus={(e) => showTooltip(e, $messages.common.settings)}
      onblur={hideTooltip}>
      <span class="rail-icon"><SettingsIcon size={16} strokeWidth={1.8} /></span><span
        >{$messages.common.settings}</span>
    </button>
    {#if ready}
      {@const collapseTitle = collapsed ? $messages.workspace.expandSidebar : $messages.workspace.collapseSidebar}
      <button
        class="rail-button muted-button rail-collapse-toggle"
        aria-label={collapseTitle}
        title={collapseTitle}
        onclick={() => onCollapsedChange(!collapsed)}
        onmouseenter={(e) => showTooltip(e, collapseTitle)}
        onmouseleave={hideTooltip}
        onfocus={(e) => showTooltip(e, collapseTitle)}
        onblur={hideTooltip}>
        <span class="rail-icon">
          {#if collapsed}<PanelLeftOpen size={16} strokeWidth={1.8} />{:else}<PanelLeftClose
              size={16}
              strokeWidth={1.8} />{/if}
        </span>
        <span>{collapsed ? $messages.workspace.expand : $messages.workspace.collapse}</span>
      </button>
    {/if}
    <div class="rail-footer">{$ui("v{0}", version)}</div>
  </div>
  {#if tooltip}
    <div class="rail-tooltip" style="left: {tooltip.x}px; top: {tooltip.y}px;">{tooltip.text}</div>
  {/if}
  {#if railMenu}
    <RailContextMenu
      x={railMenu.x}
      y={railMenu.y}
      label={railMenu.label}
      items={railMenu.items}
      returnFocus={railMenu.returnFocus}
      onClose={closeRailMenu} />
  {/if}
</aside>
