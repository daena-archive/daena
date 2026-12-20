<script lang="ts">
import WikiView from "$lib/lore/WikiView.svelte";
let { props } = $props();
let refreshEpoch = $state(0);
export function refresh() {
  refreshEpoch++;
}
</script>

<WikiView {...props} {refreshEpoch} />
