<script lang="ts">
let {
  title,
  description,
  element = $bindable(),
}: {
  title: string;
  description?: string;
  element?: HTMLElement;
} = $props();
</script>

<div class="project-section-heading">
  <h2 bind:this={element} tabindex="-1">{title}</h2>
  {#if description}<p>{description}</p>{/if}
</div>

<style>
.project-section-heading {
  min-width: 0;
  overflow-wrap: anywhere;
}
h2 {
  margin: 0;
  font: var(--type-section);
  color: var(--ink);
}
p {
  margin: 5px 0 0;
  font: var(--type-row);
  color: var(--secondary-ink);
}
</style>
