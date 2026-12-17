<script>
import { untrack } from "svelte";
import TabStrip from "$lib/shell/TabStrip.svelte";
import { watchTabStripLayout } from "$lib/shell/tab-strip-focus.svelte";

let { callbacks, left, right } = $props();
let groups = $state(untrack(() => [left, right]));
let active = $state(0);
let folded = $state(false);
let owner = $state(null);

watchTabStripLayout(
  () => folded,
  () => groups[active].find((tab) => tab.active).id,
  () => {
    owner = null;
  },
);

export function fold(value) {
  folded = value;
}
export function status() {
  return { active, owner };
}
async function move(id) {
  const [tab] = groups[0].splice(
    groups[0].findIndex((tab) => tab.id === id),
    1,
  );
  groups[0][0].active = true;
  groups[1][0].active = false;
  groups[1].push(tab);
  active = 1;
  return true;
}
</script>

{#snippet strip(index)}
  <TabStrip
    {...callbacks}
    tabs={groups[index]}
    panelId={`panel-${index}`}
    peerTabCount={groups[1 - index].length}
    focused={active === index}
    onFocusGroup={() => (active = index)}
    onMoveToSide={move}
    onReopen={() => callbacks.onReopen(active)}
    bind:popoverOpen={
      () => owner === index,
      (open) => {
        if (open || owner === index) owner = open ? index : null;
      }
    } />
{/snippet}
{@render strip(folded ? active : 0)}
{#if !folded}{@render strip(1)}{/if}
