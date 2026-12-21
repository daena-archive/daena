<script lang="ts">
import InventoryEditor from "../../packages/modules/language/src/editor/forms/InventoryEditor.svelte";
import ParadigmEditor from "../../packages/modules/language/src/editor/forms/ParadigmEditor.svelte";
import type { GrammarSystemRecord } from "../../packages/modules/language/src/grammar/types";
let { initial }: { initial: GrammarSystemRecord } = $props();
// svelte-ignore state_referenced_locally
let draft = $state(initial);
const confirm = async () => false;
const referencedIds = new Set<string>();
</script>

{#if draft.systemId === "nouns.case"}
  <InventoryEditor {draft} {confirm} {referencedIds} />
{:else}
  <ParadigmEditor {draft} {confirm} {referencedIds} agreements={[]} />
{/if}
