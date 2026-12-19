import { Node } from "@tiptap/core";
import remarkGfm from "remark-gfm";
import remarkParse from "remark-parse";
import { unified } from "unified";
import { visit } from "unist-util-visit";
import { yamlFrontmatter } from "../markdown/index.ts";
import { safeSrc } from "../markdown/urls.ts";

// The rich-text schema has no equivalent for YAML, wikilinks or templates.
// Keep their source editable without interpreting it as HTML or a file URL.
export const ImportSource = Node.create({
  name: "importSource",
  group: "block",
  content: "text*",
  marks: "",
  defining: true,
  code: true,
  whitespace: "pre",
  parseHTML() {
    return [{ tag: "pre[data-import-source]", priority: 100, preserveWhitespace: "full" }];
  },
  renderHTML() {
    return ["pre", { "data-import-source": "" }, 0];
  },
  addKeyboardShortcuts() {
    return {
      Enter: () => {
        const { $from, empty } = this.editor.state.selection;
        return (
          empty &&
          $from.parent.type === this.type &&
          $from.parentOffset === $from.parent.content.size &&
          this.editor.commands.exitCode()
        );
      },
    };
  },
});

const parser = unified().use(remarkParse).use(remarkGfm);

function sourceBlock(source: string) {
  const block = document.createElement("pre");
  block.setAttribute("data-import-source", "");
  block.textContent = source;
  return block.outerHTML;
}

export function sourceAwareHtml(markdown: string, render: (value: string) => string): string {
  if (!/^---\r?\n|\[\[|\{\{|!\[|<!--|\[\^/.test(markdown)) return render(markdown);
  markdown = markdown.replace(/\r\n?/g, "\n");
  const frontmatter = yamlFrontmatter(markdown);
  const body = markdown.slice(frontmatter.length);
  // The serializer supplies one newline after the header. Keep additional blank lines.
  const gap = body.match(/^\n+/)?.[0].slice(1) ?? "";
  let html = frontmatter ? sourceBlock(frontmatter + gap) : "";
  let cursor = 0;
  for (const node of parser.parse(body).children) {
    const start = node.position?.start.offset;
    const end = node.position?.end.offset;
    if (start == null || end == null) continue;
    let preserve = false;
    visit(node, (child) => {
      if (child.type === "text" && /\[\[[^\n]*?\]\](?!\()|\{\{/.test(child.value)) preserve = true;
      if (child.type === "footnoteReference" || child.type === "footnoteDefinition") preserve = true;
      if (child.type === "html" && child.value.startsWith("<!--")) preserve = true;
      // Older imports may still have source-relative image destinations.
      if (child.type === "image" && !safeSrc(child.url)) preserve = true;
    });
    if (!preserve) continue;
    if (start > cursor) html += render(body.slice(cursor, start));
    html += sourceBlock(body.slice(start, end));
    cursor = end;
  }
  return cursor === body.length ? html : html + render(body.slice(cursor));
}

export function sourceAwareMarkdown(html: string, convert: (value: string) => string): string {
  if (!html.includes("data-import-source")) return convert(html);
  const template = document.createElement("template");
  template.innerHTML = html;
  const parts: string[] = [];
  let normal = "";
  function flush() {
    const markdown = normal && convert(normal).trimEnd();
    if (markdown) parts.push(markdown);
    normal = "";
  }
  for (const block of template.content.children) {
    if (!block.matches("pre[data-import-source]")) {
      normal += block.outerHTML;
      continue;
    }
    flush();
    parts.push(block.textContent ?? "");
  }
  flush();
  const first = parts[0]?.startsWith("---\n") ? parts.shift() + "\n" : "";
  return first + (parts.length ? parts.join("\n\n") + "\n" : "");
}
