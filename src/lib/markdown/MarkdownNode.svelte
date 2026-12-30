<script lang="ts">
import { ui } from "$lib/i18n/ui";
import MarkdownNode from "./MarkdownNode.svelte";
import { normalizeHexColor } from "./color.ts";
import { nodeText } from "./text.ts";
import { safeHref } from "./urls.ts";
import AssetImage from "./AssetImage.svelte";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";

type MdNode = {
  type: string;
  children?: MdNode[];
  value?: string;
  depth?: number;
  align?: string;
  dir?: string;
  lang?: string | null;
  url?: string;
  alt?: string;
  title?: string;
  width?: string;
  height?: string;
  entityId?: string;
  color?: string;
  isCustom?: boolean;
  ordered?: boolean;
  start?: number | null;
  checked?: boolean | null;
  data?: {
    hProperties?: { id?: string; dir?: string; style?: string; width?: string; height?: string; title?: string };
  };
};

export let node: MdNode;
export let entityIds: Set<string> = new Set();
export let entities: Array<{ id: string; name: string; deleted?: boolean }> = [];
export let onOpenEntity: (id: string, intent?: OpenIntent) => void = () => {};

function headingId(): string {
  return node.data?.hProperties?.id ?? "";
}

function headingTag(): "h1" | "h2" | "h3" | "h4" | "h5" | "h6" {
  const depth = Number(node.depth ?? 1);
  return `h${Math.min(6, Math.max(1, depth))}` as "h1" | "h2" | "h3" | "h4" | "h5" | "h6";
}

function children(): MdNode[] {
  return node.children ?? [];
}

function alignStyle(): string {
  if (node.data?.hProperties?.style && /^text-align\s*:\s*(?:left|center|right)/i.test(node.data.hProperties.style))
    return node.data.hProperties.style;
  return node.align === "center" || node.align === "right" ? `text-align: ${node.align}` : "";
}

function dir(): string {
  const fromData = node.data?.hProperties?.dir;
  if (fromData === "rtl" || fromData === "ltr") return fromData;
  const direct = (node as { dir?: string }).dir;
  if (direct === "rtl" || direct === "ltr") return direct;
  return "";
}

function language(): string {
  return node.lang ?? "";
}

function value(): string {
  return node.value ?? "";
}

function url(): string {
  return node.url ?? "";
}

function alt(): string {
  return node.alt ?? "";
}

function title(): string {
  const t = (node as any).title ?? node.data?.hProperties?.title;
  return t != null ? String(t) : "";
}

function width(): string {
  const w = (node as any).width ?? node.data?.hProperties?.width;
  return w != null && /^\d+$/.test(String(w).trim()) ? String(w).trim() : "";
}

function height(): string {
  const h = (node as any).height ?? node.data?.hProperties?.height;
  return h != null && /^\d+$/.test(String(h).trim()) ? String(h).trim() : "";
}

function entityId(): string {
  return node.entityId ?? "";
}

function textColor(): string {
  return normalizeHexColor(node.color ?? "") ?? "";
}

function ordered(): boolean {
  return Boolean(node.ordered);
}

function start(): number | undefined {
  return node.start == null ? undefined : node.start;
}

function checked(): boolean | null {
  return node.checked ?? null;
}

function isCustomEntity(): boolean {
  const flag = (node as any).isCustom;
  if (typeof flag === "boolean") return flag;
  return children().length > 0 && nodeText(node).trim().length > 0;
}

// Only an overflowing table needs its own keyboard stop.
function scrollTable(wrapper: HTMLElement) {
  const update = () => {
    if (wrapper.scrollWidth > wrapper.clientWidth) wrapper.tabIndex = 0;
    else wrapper.removeAttribute("tabindex");
  };
  const observer = new ResizeObserver(update);
  observer.observe(wrapper);
  observer.observe(wrapper.querySelector("table")!);
  return { destroy: () => observer.disconnect() };
}

function entityDisplayName(id: string, entries: typeof entities, missingLabel: string): string {
  const ent = entries.find((e) => e.id === id);
  if (ent) return ent.name;
  const txt = nodeText(node).trim();
  return txt && txt !== id ? txt : missingLabel;
}

function platformIsMac(): boolean {
  return typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
}

function openEntity(event: MouseEvent) {
  // A right-click is not an open. Middle-click (auxclick button 1) is a new tab.
  if (event.type === "auxclick" && event.button !== 1) return;
  event.preventDefault();
  const id = entityId();
  if (id) onOpenEntity(id, openIntent(event, platformIsMac()));
}
</script>

{#if node.type === "heading"}
  <svelte:element
    this={headingTag()}
    id={headingId()}
    dir={(dir() as any) || "auto"}
    style={alignStyle() || (node.data?.hProperties?.style as string) || undefined}>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </svelte:element>
{:else if node.type === "paragraph" || node.type === "alignedParagraph"}
  <p style={alignStyle()} dir={(dir() as any) || "auto"}>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </p>
{:else if node.type === "blockquote"}
  <blockquote>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </blockquote>
{:else if node.type === "list"}
  {#if ordered()}
    <ol start={start()}>
      {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
    </ol>
  {:else}
    <ul>
      {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
    </ul>
  {/if}
{:else if node.type === "listItem"}
  <li id={node.data?.hProperties?.id}>
    {#if checked() !== null}<input type="checkbox" checked={checked() === true} disabled />{/if}
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </li>
{:else if node.type === "thematicBreak"}
  <hr />
{:else if node.type === "code"}
  <pre><code class={language() ? `language-${language()}` : ""}>{value()}</code></pre>
{:else if node.type === "table"}
  <div class="table-scroll" role="group" aria-label={$ui("Article table")} use:scrollTable>
    <table>
      <tbody>
        {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
      </tbody>
    </table>
  </div>
{:else if node.type === "tableRow"}
  <tr>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </tr>
{:else if node.type === "tableCell"}
  <td>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </td>
{:else if node.type === "text"}
  {value()}
{:else if node.type === "break"}
  <br />
{:else if node.type === "strong"}
  <strong>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </strong>
{:else if node.type === "emphasis"}
  <em>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </em>
{:else if node.type === "delete"}
  <s>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </s>
{:else if node.type === "underline"}
  <u>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </u>
{:else if node.type === "textColor"}
  {@const color = textColor()}
  {#if color}
    <span style={`color: ${color}`}>
      {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
    </span>
  {:else}
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  {/if}
{:else if node.type === "spoiler"}
  <span
    class="spoiler"
    data-spoiler
    role="button"
    tabindex="0"
    title={$ui("Click to reveal spoiler")}
    aria-label={$ui("Spoiler, click to reveal")}
    onclick={(event: MouseEvent) => (event.currentTarget as HTMLElement).classList.toggle("revealed")}
    onkeydown={(event: KeyboardEvent) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        (event.currentTarget as HTMLElement).classList.toggle("revealed");
      }
    }}>
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  </span>
{:else if node.type === "inlineCode"}
  <code>{value()}</code>
{:else if node.type === "link"}
  {@const href = safeHref(url())}
  {#if href}
    <a
      {href}
      id={node.data?.hProperties?.id}
      rel="noreferrer"
      onclick={(event) => {
        if (!href.startsWith("#user-content-fn")) return;
        const article = event.currentTarget.closest(".markdown-article");
        const target = Array.from(article?.querySelectorAll("[id]") ?? []).find(
          (element) => element.id === href.slice(1),
        );
        if (target) {
          event.preventDefault();
          target.scrollIntoView({ block: "nearest" });
        }
      }}>
      {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
    </a>
  {:else}
    {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  {/if}
{:else if node.type === "entityReference"}
  {@const id = entityId()}
  {@const missing = !entityIds.has(id)}
  {@const archived = missing && entities.some((entry) => entry.id === id && entry.deleted)}
  {@const custom = isCustomEntity()}
  {@const label = custom ? nodeText(node) : entityDisplayName(id, entities, $ui("Missing entity"))}
  {@const status = archived
    ? $ui("Archived entry. Restore it from Quick Open → Open Archive.")
    : missing
      ? $ui("Missing entity")
      : undefined}
  <a
    href={`daena://entity/${encodeURIComponent(id)}`}
    class="entity-reference"
    class:entity-reference-missing={missing && !archived}
    class:entity-reference-archived={archived}
    data-entity-id={id}
    data-is-custom={custom ? "true" : undefined}
    title={status}
    aria-label={archived
      ? $ui("{0} · Archived", label)
      : missing && custom
        ? $ui("{0} · Missing entry", label)
        : undefined}
    onclick={openEntity}
    onauxclick={openEntity}>
    {#if custom}
      {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
    {:else}
      {label}
    {/if}
  </a>
{:else if node.type === "image"}
  <AssetImage src={url()} alt={alt()} title={title()} width={width()} height={height()} />
{:else}
  {#each children() as child}<MarkdownNode node={child} {entityIds} {entities} {onOpenEntity} />{/each}
  {#if !children().length}{nodeText(node)}{/if}
{/if}
