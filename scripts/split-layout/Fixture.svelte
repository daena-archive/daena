<script>
import WorkspaceViewNav from "$lib/shell/WorkspaceViewNav.svelte";
import WikiView from "$lib/lore/WikiView.svelte";
import TreeSurface from "$lib/houses/TreeSurface.svelte";
import ProjectCenter from "$lib/ProjectCenter.svelte";
import SchemaSettingsPanel from "$lib/SchemaSettingsPanel.svelte";
import manifest from "../../packages/modules/lore/manifest.json";
let { surface, person, treeContext } = $props();
const labels = $derived(surface === "tree" ? ["Houses", "Tree"] : ["Library", "Wiki", "Graph"]);
const empty = async () => ({ items: [], total: 0 });
const context = {
  relationships: { query: empty },
  modules: { list: async () => [manifest] },
  entities: { query: empty, getMany: async () => [person] },
  fields: { listShared: async () => [] },
};
</script>

{#snippet nav()}
  <WorkspaceViewNav
    label="Views"
    views={labels.map((label) => ({ id: label, label }))}
    activeView={labels[1]}
    onSelect={() => {}} />
{/snippet}
{#if surface === "wiki" || surface === "home"}
  <WikiView {manifest} {nav} projectId="p" projectName="Eldermere"
    projectEntries={[{ ...person, entity_type: "person" }]}
    iconForType={() => ({ icon: "user" })}
    initialEntityId={surface === "wiki" ? person.id : null} />
{:else if surface === "tree"}
  <TreeSurface {nav} context={treeContext ?? context} projectId="p" initialRootId={person.id} />
{:else}
  <ProjectCenter section="fields" summary={{ name: "Project", sync: {} }}>
    {#snippet fields()}
      <SchemaSettingsPanel
        projectOpen
        candidates={[manifest]}
        selectedPluginId={manifest.id}
        selectedPluginName="Lore"
        packageManifest={manifest}
        overlay={{ version: 1 }} />
    {/snippet}
  </ProjectCenter>
{/if}
