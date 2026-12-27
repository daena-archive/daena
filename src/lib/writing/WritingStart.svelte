<script lang="ts">
import { Plus } from "@lucide/svelte";
import EntityEmptyState from "$lib/entity-lifecycle/EntityEmptyState.svelte";
import { messages } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";

let {
  reference,
  template,
  canLinkPerson,
  onCreate,
  onExtensions,
}: {
  reference: boolean;
  template: string | null;
  canLinkPerson: boolean;
  onCreate: (event: MouseEvent) => void;
  onExtensions: () => void;
} = $props();

const message = $derived.by(() => {
  if (!template) {
    return reference
      ? $ui("No reference page template is available in this project.")
      : $ui("No manuscript template is available in this project.");
  }
  return reference
    ? $ui("Keep research, notes and background material here, separate from your draft.")
    : $ui("Give it a title. You can write a single scene here or keep the whole draft together.");
});
</script>

<EntityEmptyState
  workspace
  title={reference ? $ui("Start a reference page") : $ui("Start a manuscript")}
  {message}>
  {#snippet actions()}
    {#if template}
      <button type="button" class="primary-button" onclick={onCreate}>
        <Plus size={16} strokeWidth={1.8} aria-hidden="true" />
        {$messages.workspace.newNamed(template)}
      </button>
      {#if !reference && canLinkPerson}
        {@const [before, after] = $ui("After you add a person to Lore, type @ and their name to link them here.").split("@")}
        <aside>
          <strong>{$ui("Link a character as you write")}</strong>
          <p>{before}<kbd>@</kbd>{after}</p>
        </aside>
      {/if}
    {:else}
      <button type="button" class="quiet-button" onclick={onExtensions}>{$messages.workspace.openExtensions}</button>
    {/if}
  {/snippet}
</EntityEmptyState>

<style>
button {
  min-height: max(40px, var(--control-min-height));
  padding-inline: 14px;
  max-width: 100%;
}
button :global(svg) {
  flex: none;
}
aside {
  margin-top: clamp(32px, 6cqi, 64px);
  padding-top: 20px;
  border-top: 1px solid var(--line);
  font: var(--type-row);
}
p {
  margin: 6px 0 0;
  color: var(--secondary-ink);
  font-weight: 400;
  line-height: 1.6;
}
kbd {
  padding: 0 5px;
  border: 1px solid var(--control-border);
  border-radius: 4px;
  color: var(--ink);
  font: var(--type-control);
}
</style>
