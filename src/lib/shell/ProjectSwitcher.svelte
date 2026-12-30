<script lang="ts">
import { messages } from "$lib/i18n";
import { ChevronDown, FolderOpen, FolderPlus, LogOut, X } from "@lucide/svelte";

export interface ProjectSwitcherRecent {
  name: string;
  root: string;
}

interface Props {
  ready: boolean;
  collapsed: boolean;
  menuOpen: boolean;
  projectName: string;
  recentProjects: ProjectSwitcherRecent[];
  onCreateProject: () => void;
  onOpenProject: () => void;
  onOpenRecent: (root: string) => void;
  onRemoveRecent: (root: string) => void;
  onMenuChange: (open: boolean) => void;
  onCloseProject: () => void;
}

let {
  ready,
  collapsed,
  menuOpen,
  projectName,
  recentProjects,
  onCreateProject,
  onOpenProject,
  onOpenRecent,
  onRemoveRecent,
  onMenuChange,
  onCloseProject,
}: Props = $props();

let projectButton = $state<HTMLButtonElement | null>(null);

$effect(() => {
  if (!menuOpen) return;

  const handleEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    onMenuChange(false);
    projectButton?.focus();
  };

  window.addEventListener("keydown", handleEscape, true);
  return () => window.removeEventListener("keydown", handleEscape, true);
});
</script>

{#if !ready}
  <div class="startup-actions">
    <button class="rail-button startup-primary" onclick={onCreateProject}
      ><span class="rail-icon"><FolderPlus size={16} strokeWidth={1.8} /></span><span
        >{$messages.projectSwitcher.create}</span
      ></button>
    <button class="rail-button" onclick={onOpenProject}
      ><span class="rail-icon"><FolderOpen size={16} strokeWidth={1.8} /></span><span
        >{$messages.projectSwitcher.open}</span
      ></button>
  </div>
  {#if recentProjects.length === 0}
    <p class="startup-hint">{$messages.projectSwitcher.hint}</p>
  {:else}
    <div class="rail-label recent-label">{$messages.projectSwitcher.recentTitle}</div>
    <div class="recent-projects">
      {#each recentProjects as recent (recent.root)}
        <div class="recent-project">
          <button class="recent-project-open" onclick={() => onOpenRecent(recent.root)}>
            <span class="project-dot"></span>
            <span><strong>{recent.name}</strong><small>{recent.root}</small></span>
          </button>
          <button
            class="recent-project-remove"
            aria-label={$messages.projectSwitcher.removeNamedRecent(recent.name)}
            title={$messages.projectSwitcher.removeRecent}
            onclick={() => onRemoveRecent(recent.root)}><X size={12} strokeWidth={1.8} aria-hidden="true" /></button>
        </div>
      {/each}
    </div>
  {/if}
{:else}
  <div class="project-switcher">
    <button
      bind:this={projectButton}
      type="button"
      aria-expanded={menuOpen}
      aria-haspopup="menu"
      class:active={menuOpen}
      class="project-card"
      onclick={() => onMenuChange(!menuOpen)}>
      <span class:online={ready} class="project-dot"></span>
      <span class="project-copy"><strong>{projectName}</strong></span>
      <span class="project-chevron" aria-hidden="true"
        ><ChevronDown size={14} strokeWidth={1.8} aria-hidden="true" /></span>
    </button>
    {#if menuOpen}
      {#if collapsed}<button
          class="rail-backdrop"
          aria-label={$messages.projectSwitcher.closeMenu}
          onclick={() => onMenuChange(false)}></button
        >{/if}
      <div class="project-menu" role="menu" data-shell-popover="project-menu">
        <button class="rail-button" role="menuitem" onclick={onCreateProject}
          ><span class="rail-icon"><FolderPlus size={16} strokeWidth={1.8} /></span><span
            >{$messages.projectSwitcher.create}</span
          ></button>
        <button class="rail-button" role="menuitem" onclick={onOpenProject}
          ><span class="rail-icon"><FolderOpen size={16} strokeWidth={1.8} /></span><span
            >{$messages.projectSwitcher.openAnother}</span
          ></button>
        <button class="rail-button" role="menuitem" onclick={onCloseProject}
          ><span class="rail-icon"><LogOut size={16} strokeWidth={1.8} /></span><span
            >{$messages.projectSwitcher.close}</span
          ></button>
      </div>
    {/if}
  </div>
{/if}
