import type { Root as HastRoot } from "hast";
import type { Root } from "mdast";
import rehypeParse from "rehype-parse";
import rehypeRaw from "rehype-raw";
import rehypeRemark from "rehype-remark";
import rehypeStringify from "rehype-stringify";
import remarkGfm from "remark-gfm";
import remarkParse from "remark-parse";
import remarkRehype from "remark-rehype";
import remarkStringify from "remark-stringify";
import { unified } from "unified";
import { visit } from "unist-util-visit";
import { hastToMdastHandlers, rehypeEntityReferenceGap } from "./from-html.ts";
import { remarkDaenaAssets } from "./plugins/assets.ts";
import { entityReferenceToMarkdown, remarkDaenaEntities } from "./plugins/entities.ts";
import {
  alignedParagraphToMarkdown,
  headingToMarkdown,
  imageToMarkdown,
  paragraphToMarkdown,
  spoilerToMarkdown,
  textColorToMarkdown,
  underlineToMarkdown,
} from "./plugins/html.ts";
import {
  daenaSanitizeSchema,
  rehypeEntityReferenceClass,
  rehypeNormalizeCodeLanguage,
  rehypeSafeInlineStyle,
  rehypeSanitize,
} from "./sanitize.ts";
import { nodeText, slugify } from "./text.ts";
import type { EntityReferenceInfo, HeadingOutlineItem } from "./types.ts";

const stringifyHandlers = {
  entityReference: entityReferenceToMarkdown,
  underline: underlineToMarkdown,
  spoiler: spoilerToMarkdown,
  textColor: textColorToMarkdown,
  alignedParagraph: alignedParagraphToMarkdown,
  paragraph: paragraphToMarkdown,
  heading: headingToMarkdown,
  image: imageToMarkdown,
};

function rehypeAlignedDivs() {
  return (tree: HastRoot) => {
    visit(tree, "element", (node) => {
      if (node.tagName !== "div") return;
      const align = String(node.properties?.align ?? "").toLowerCase();
      if (align !== "left" && align !== "center" && align !== "right") return;
      node.tagName = "p";
      node.properties = { ...node.properties, style: `text-align: ${align}` };
      if (node.properties) delete node.properties.align;
    });
  };
}

const toHast = unified()
  .use(remarkParse)
  .use(remarkGfm)
  .use(remarkDaenaEntities)
  .use(remarkDaenaAssets)
  .use(remarkRehype, { allowDangerousHtml: true })
  .use(rehypeRaw)
  .use(rehypeAlignedDivs)
  .use(rehypeNormalizeCodeLanguage);

const htmlProcessor = unified()
  .use(remarkParse)
  .use(remarkGfm)
  .use(remarkDaenaEntities)
  .use(remarkDaenaAssets)
  .use(remarkRehype, { allowDangerousHtml: true })
  .use(rehypeRaw)
  .use(rehypeAlignedDivs)
  .use(rehypeNormalizeCodeLanguage)
  .use(rehypeSanitize, daenaSanitizeSchema as never)
  .use(rehypeSafeInlineStyle)
  .use(rehypeEntityReferenceClass)
  .use(rehypeStringify);

const fromHast = unified()
  .use(rehypeEntityReferenceGap)
  .use(rehypeRemark, { handlers: hastToMdastHandlers as never });

// rehype-remark collapses HTML whitespace. Escape repeated spaces in prose
// while it runs, including the escape character itself if the author used it.
function preserveProseSpaces() {
  return (tree: HastRoot) => {
    visit(tree, "text", (node, _index, parent) => {
      if (parent?.type !== "element" || ["code", "pre"].includes(parent.tagName)) return;
      node.value = node.value.replaceAll("\uE000", "\uE000e").replace(/ {2,}/g, (run) => "\uE000s".repeat(run.length));
    });
  };
}

function restoreProseSpaces() {
  return (tree: Root) => {
    visit(tree, "text", (node) => {
      node.value = node.value.replace(/\uE000[es]/g, (token) => (token.endsWith("s") ? " " : "\uE000"));
    });
  };
}

const markdownProcessor = unified()
  .use(rehypeParse, { fragment: true })
  .use(rehypeNormalizeCodeLanguage)
  .use(rehypeSanitize, daenaSanitizeSchema as never)
  .use(rehypeSafeInlineStyle)
  .use(rehypeEntityReferenceGap)
  .use(preserveProseSpaces)
  .use(rehypeRemark, { handlers: hastToMdastHandlers as never })
  .use(restoreProseSpaces)
  .use(remarkGfm)
  .use(remarkStringify, {
    bullet: "-",
    emphasis: "*",
    strong: "*",
    fences: true,
    handlers: stringifyHandlers,
  } as never);

function applyHeadingIds(tree: Root): void {
  const seen = new Map<string, number>();
  visit(tree, "heading", (node) => {
    const base = slugify(nodeText(node));
    const count = seen.get(base) ?? 0;
    seen.set(base, count + 1);
    const id = count ? `${base}-${count}` : base;
    node.data = {
      ...node.data,
      hProperties: { ...(node.data?.hProperties ?? {}), id },
    };
  });
}

/** Keep the closing YAML delimiter from turning metadata into a Setext heading. */
export function yamlFrontmatter(markdown: string): string {
  const block = markdown.match(/^---\r?\n[\s\S]*?\r?\n(?:---|\.\.\.)(?=\r?\n|$)/)?.[0];
  return block && /^[^\s:]+:/m.test(block) ? block : "";
}

export function parseMarkdown(markdown: string): Root {
  const source = markdown.replace(/\r\n?/g, "\n");
  const header = yamlFrontmatter(source);
  const hast = toHast.runSync(toHast.parse(source.slice(header.length))) as HastRoot;
  const tree = fromHast.runSync(hast) as Root;
  if (header) tree.children.unshift({ type: "code", lang: "yaml", value: header });
  applyHeadingIds(tree);
  return tree;
}

export function markdownToHtml(markdown: string): string {
  return String(htmlProcessor.processSync(markdown.replace(/\r\n?/g, "\n")));
}

export function htmlToMarkdown(html: string): string {
  const markdown = String(markdownProcessor.processSync(html))
    .replace(/\n{3,}/g, "\n\n")
    .trim();
  if (!markdown || markdown === "<p></p>") return "";
  return `${markdown}\n`;
}

export function extractEntityReferences(markdown: string): EntityReferenceInfo[] {
  const references: EntityReferenceInfo[] = [];
  visit(parseMarkdown(markdown), "entityReference", (node) => {
    const reference = node as { entityId: string };
    references.push({ entityId: reference.entityId, label: nodeText(node) });
  });
  return references;
}

export function headingOutlineFromTree(tree: Root): HeadingOutlineItem[] {
  const items: HeadingOutlineItem[] = [];
  visit(tree, "heading", (node) => {
    const text = nodeText(node);
    const id = String((node.data?.hProperties as { id?: string } | undefined)?.id ?? slugify(text));
    items.push({ depth: node.depth, text, id });
  });
  return items;
}

export function headingOutline(markdown: string): HeadingOutlineItem[] {
  return headingOutlineFromTree(parseMarkdown(markdown));
}

export function markdownToPlainText(markdown: string): string {
  return nodeText(parseMarkdown(markdown)).replace(/\s+/g, " ").trim();
}

export type { Root };
export type { EntityReferenceInfo, HeadingOutlineItem } from "./types.ts";
