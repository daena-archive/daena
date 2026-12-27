<script>
import WorkspaceHeader from "$lib/shell/WorkspaceHeader.svelte";
import WorkspaceViewNav from "$lib/shell/WorkspaceViewNav.svelte";
import CollectionPane from "$lib/shell/CollectionPane.svelte";
import EntityEmptyState from "$lib/entity-lifecycle/EntityEmptyState.svelte";
import WritingStart from "$lib/writing/WritingStart.svelte";
import MapCreationOptions from "$lib/maps/MapCreationOptions.svelte";

let { title, tabs, entry, populated, guide } = $props();
let hidden = $state(false);
const noop = () => {};
</script>

{#snippet nav()}
  <WorkspaceViewNav
    label="Views"
    views={tabs.map((label) => ({ id: label, label }))}
    activeView={tabs[0]}
    onSelect={noop} />
{/snippet}
{#snippet create()}
  <button type="button" class="primary-button">New {entry}</button>
{/snippet}
<WorkspaceHeader
  {title}
  description=""
  nav={tabs.length ? nav : undefined}
  actions={populated ? create : undefined}
  onGuide={guide ? noop : undefined} />

{#if populated}
  <div style="width: 245px">
    <CollectionPane
      count={1}
      singularLabel={entry}
      label={entry + "s"}
      viewMode="flat"
      {hidden}
      onViewModeChange={noop}
      onScroll={noop}>
      {#snippet controls()}<input type="search" aria-label="Search" />{/snippet}
      <button type="button">A row</button>
    </CollectionPane>
  </div>
  <button type="button" class="toggle" onclick={() => (hidden = !hidden)}>Toggle list</button>
{:else if title === "Writing Studio"}
  <WritingStart reference={entry === "reference page"} template={entry} canLinkPerson onCreate={noop} onExtensions={noop} />
{:else if title === "Maps"}
  <EntityEmptyState workspace choices title="Create a map">
    {#snippet actions()}<MapCreationOptions unavailable="" onChoose={noop} />{/snippet}
  </EntityEmptyState>
{:else}
  <EntityEmptyState workspace title={title} message="Start with a name." actions={create} />
{/if}
