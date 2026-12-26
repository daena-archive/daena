<script lang="ts">
import { ui } from "$lib/i18n/ui";
import type { Entity } from "$lib/project/client";
import type { OpenIntent } from "$lib/navigation/open-intent";
import { headingOutlineFromTree, parseMarkdown } from "./index.ts";
import MarkdownNode from "./MarkdownNode.svelte";

export let markdown = "";
export let entities: Pick<Entity, "id" | "name" | "deleted">[] = [];
export let onOpenEntity: (id: string, intent?: OpenIntent) => void = () => {};
export let showOutline = true;
export let embedded = false;

$: tree = parseMarkdown(markdown);
$: outline = headingOutlineFromTree(tree);
$: entityIds = new Set(entities.filter((entity) => !entity.deleted).map((entity) => entity.id));
</script>

<div class="markdown-article" class:standalone={!embedded}>
  {#if showOutline && outline.length > 1}
    <nav class="markdown-toc" aria-label={$ui("Table of contents")}>
      <strong>{$ui("On this page")}</strong>
      <ol>
        {#each outline as item}
          <li class={`depth-${item.depth}`}><a href={`#${item.id}`}>{item.text}</a></li>
        {/each}
      </ol>
    </nav>
  {/if}
  <div class="markdown-body">
    {#each tree.children as node}
      <MarkdownNode node={node as never} {entityIds} {entities} {onOpenEntity} />
    {/each}
  </div>
</div>

<style>
.markdown-article {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 24px;
  min-width: 0;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.standalone {
  max-width: 63ch;
  margin-inline: auto;
  padding-block-start: 32px;
  font: var(--type-article);
}
.markdown-toc {
  padding-block: 0 16px;
  border-bottom: 1px solid var(--line);
  font: var(--type-control);
}
.markdown-toc strong {
  display: block;
  margin-bottom: 8px;
  color: var(--secondary-ink);
}
.markdown-toc ol {
  margin: 0;
  padding: 0;
  list-style: none;
}
.markdown-toc li {
  margin: 4px 0;
}
.markdown-toc li.depth-2 {
  padding-inline-start: 12px;
}
.markdown-toc li.depth-3,
.markdown-toc li.depth-4,
.markdown-toc li.depth-5,
.markdown-toc li.depth-6 {
  padding-inline-start: 24px;
}
.markdown-body {
  min-width: 0;
}
.markdown-body :global(p) {
  margin: 0 0 1em;
}
.markdown-body :global(:is(h1, h2, h3, h4, h5, h6)) {
  margin-block: 1.25em 0.5em;
  color: var(--ink);
  font-family: var(--font-display);
  line-height: 1.25;
  scroll-margin-block-start: 32px;
}
.markdown-body > :global(:first-child) {
  margin-block-start: 0;
}
.markdown-toc a,
.markdown-body :global(a) {
  color: var(--link-ink);
  text-decoration: underline;
  text-decoration-thickness: 0.075em;
  text-underline-offset: 0.17em;
  cursor: pointer;
}
.markdown-body :global(a.entity-reference-missing) {
  text-decoration-style: dashed;
  color: var(--unavailable-ink);
}
.markdown-body :global(a.entity-reference-archived) {
  text-decoration-style: dotted;
  color: var(--secondary-ink);
}
.markdown-toc a:hover,
.markdown-body :global(a:hover) {
  text-decoration-thickness: 0.13em;
}
.markdown-toc a:focus-visible,
.markdown-body :global(:is(a, span.spoiler, .table-scroll):focus-visible) {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 2px;
  border-radius: 2px;
}
.markdown-body :global(blockquote) {
  margin: 0 0 1em;
  padding-inline-start: 16px;
  border-inline-start: 3px solid var(--line);
  color: var(--secondary-ink);
}
.markdown-body :global(span.spoiler) {
  background: var(--ink);
  color: transparent;
  border-radius: 3px;
  padding: 0 4px;
  cursor: pointer;
  user-select: none;
}
.markdown-body :global(span.spoiler.revealed) {
  background: var(--canvas);
  color: var(--ink);
}
.markdown-body :global(pre) {
  overflow: auto;
  padding: 12px;
  border-radius: var(--control-radius);
  background: var(--canvas);
}
.markdown-body :global(.table-scroll) {
  overflow-x: auto;
  margin-block-end: 1em;
}
.markdown-body :global(table) {
  width: 100%;
  border-collapse: collapse;
  font: 400 0.875rem/1.5 var(--font-sans);
  font-variant-numeric: tabular-nums;
}
.markdown-body :global(td),
.markdown-body :global(th) {
  min-width: 9ch;
  padding: 6px 8px;
  border: 1px solid var(--line);
}
</style>
