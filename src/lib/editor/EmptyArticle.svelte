<script lang="ts">
import { ui } from "$lib/i18n/ui";
let { onEdit, editable }: { onEdit: () => void; editable: boolean } = $props();
</script>

<div class="empty-article">
  <p>{$ui("This article has no text yet.")}</p>
  {#if editable}<button type="button" class="quiet-button" onclick={onEdit}>{$ui("Start writing")}</button>{/if}
</div>

<style>
.empty-article {
  padding: 24px 0;
  color: var(--secondary-ink);
  font: var(--type-row);
}
.empty-article p {
  margin: 0 0 12px;
}
</style>
