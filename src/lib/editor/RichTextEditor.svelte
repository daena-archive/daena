<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { messages } from "$lib/i18n";
import { aiActionRequest, promptDisplayName } from "../ai/promptTemplates.ts";
import { Editor, Mark, getMarkRange } from "@tiptap/core";
import { DOMParser as ProseMirrorParser } from "@tiptap/pm/model";
import { PluginKey, Selection } from "@tiptap/pm/state";
import type { Transaction } from "@tiptap/pm/state";
import Code from "@tiptap/extension-code";
import Blockquote from "@tiptap/extension-blockquote";
import Bold from "@tiptap/extension-bold";
import Document from "@tiptap/extension-document";
import Heading from "@tiptap/extension-heading";
import HorizontalRule from "@tiptap/extension-horizontal-rule";
import HardBreak from "@tiptap/extension-hard-break";
import Italic from "@tiptap/extension-italic";
import Link from "@tiptap/extension-link";
import { BulletList, ListItem, OrderedList } from "@tiptap/extension-list";
import Paragraph from "@tiptap/extension-paragraph";
import Strike from "@tiptap/extension-strike";
import { Table, TableRow } from "@tiptap/extension-table";
import TaskItem from "@tiptap/extension-task-item";
import TaskList from "@tiptap/extension-task-list";
import TextAlign from "@tiptap/extension-text-align";
import Text from "@tiptap/extension-text";
import Underline from "@tiptap/extension-underline";
import { UndoRedo } from "@tiptap/extensions";
import TextDirection from "tiptap-text-direction";
import {
  TextAlignStart,
  TextAlignCenter,
  TextAlignEnd,
  ArrowRightToLine,
  ArrowLeftToLine,
  Undo2,
  Redo2,
  Bold as BoldIcon,
  Italic as ItalicIcon,
  Underline as UnderlineIcon,
  Strikethrough as StrikethroughIcon,
  EyeOff,
  AtSign,
  List,
  ListOrdered,
  Quote as QuoteIcon,
  SeparatorHorizontal,
  Eraser,
  Sparkles as SparklesIcon,
  Maximize2,
  Minimize2,
  X as XIcon,
  Link as LinkIcon,
  Search as SearchIcon,
  ChevronUp,
  ChevronDown,
  Replace as ReplaceIcon,
  Image as ImageIcon,
  Paperclip,
  Palette,
  Table as TableIcon,
  BetweenHorizontalEnd,
  BetweenVerticalEnd,
  BetweenHorizontalStart,
  BetweenVerticalStart,
  Trash2,
} from "@lucide/svelte";
import { onMount, tick, untrack } from "svelte";
import { insideReactiveUpdate } from "$lib/editor/reactive-context.svelte.ts";
import { htmlToMarkdown, markdownToHtml } from "$lib/markdown";
import type { Asset, Entity } from "$lib/project/client";
import type { AsyncEntityOption, AsyncEntitySearchFn } from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import EntityReferenceDialog from "$lib/editor/EntityReferenceDialog.svelte";
import EntityMentionMenu from "$lib/editor/EntityMentionMenu.svelte";
import LinkDialog from "$lib/editor/LinkDialog.svelte";
import InsertAssetDialog from "$lib/editor/InsertAssetDialog.svelte";
import TableInsertDialog from "$lib/editor/TableInsertDialog.svelte";
import {
  findMentionTrigger,
  mentionLabelForInsert,
  mentionRangeStillSelected,
  mentionTriggerDocRange,
} from "$lib/editor/entity-mentions";
import { looksLikeWebUrl, normalizeHref } from "$lib/editor/link-href";
import { AssetImage } from "$lib/editor/AssetImageExtension";
import { directionsForEditor, taskListsForEditor, taskListsForMarkdown } from "$lib/editor/markdownRoundTrip";
import { AlignedTableCell, AlignedTableHeader } from "$lib/editor/editorTable";
import { ImportSource, sourceAwareHtml } from "./importSource";
import { LanguageCodeBlock } from "$lib/editor/editorCodeBlock";
import { DEFAULT_TEXT_COLOR, TextColor } from "$lib/editor/textColor";
import { normalizeHexColor } from "$lib/markdown/color.ts";
import { clampDim } from "$lib/editor/image-attrs";
import { editorHtml, editorPlainText, markdownFromEditorHtml, sanitizeHtml } from "./html-convert";
import { getExternalLinkAnchor, getSpoilerEl } from "./event-targets";
import { buildSearchRegex, SearchAndReplace, searchPluginKey } from "./search-plugin";
import { denormalizeAssetHtml, resolveAssetSrc } from "$lib/assets/resolve";
import { defaultEditorHost, type EditorHost } from "$lib/editor/host";
const EntityReference = Mark.create({
  name: "entityReference",
  inclusive: false,
  addAttributes() {
    return {
      entityId: {
        default: null,
        parseHTML: (element) => element.getAttribute("data-entity-id"),
        renderHTML: (attributes) => (attributes.entityId ? { "data-entity-id": attributes.entityId } : {}),
      },
      isCustom: {
        default: false,
        parseHTML: (element) => element.getAttribute("data-is-custom") === "true",
        renderHTML: (attributes) => ({ "data-is-custom": attributes.isCustom ? "true" : "false" }),
      },
    };
  },
  parseHTML() {
    return [{ tag: "a[data-entity-id]" }];
  },
  renderHTML({ HTMLAttributes }) {
    return ["a", { ...HTMLAttributes, class: "entity-reference" }, 0];
  },
});

const ExternalLink = Link.extend({
  inclusive() {
    return false;
  },
  parseHTML() {
    return [{ tag: "a[href]:not([data-entity-id])" }];
  },
});

const Spoiler = Mark.create({
  name: "spoiler",
  addOptions() {
    return { HTMLAttributes: {} };
  },
  parseHTML() {
    return [{ tag: "span[data-spoiler]" }, { tag: "span.spoiler" }];
  },
  renderHTML({ HTMLAttributes }) {
    return [
      "span",
      {
        "data-spoiler": "",
        class: "spoiler",
        role: "button",
        tabindex: "0",
        title: $ui("Click to reveal spoiler"),
        ...HTMLAttributes,
      },
      0,
    ];
  },
  addCommands() {
    return {
      toggleSpoiler:
        () =>
        ({ commands }: any) =>
          commands.toggleMark("spoiler"),
    } as any;
  },
});

export let value = "";
export let embedded = false;
export let placeholder = $ui("Start writing…");
export let onChange: (value: string) => void = () => {};
export let onSelectionChange: (markdown: string, plainText: string) => void = () => {};
export let onAiRequest: (action: string, markdown: string, plainText: string, context: string) => void = () => {};
export let aiTemplates: Array<{ id: string; label: string; requiresSelection?: boolean; enabled?: boolean }> = [];
export let editable = true;
export let fullscreen = false;
/** Project-level AI opt-in; hides the Ask-AI toolbar entry when false. */
export let aiEnabled = false;
export let onFullscreenChange: (value: boolean) => void = () => {};
export let onSaveRequest: () => void = () => {};
export let entities: Entity[] = [];
export let referenceLabels: Pick<Entity, "id" | "name" | "deleted">[] = [];
export let searchEntities: AsyncEntitySearchFn | null = null;
export let entityId: string | null = null;
export let defaultNamespace: string | null = null;
/** Host services for external links and project assets; defaults to the installed host. */
export let host: EditorHost | null = null;
$: effectiveHost = host ?? defaultEditorHost();
/** Null when the effective host offers no assets: the insert/replace UI is hidden. */
$: effectiveAssets = effectiveHost?.assets ?? null;
/** Explicit `searchEntities` prop first, then the host's search; null when neither offers one. */
$: effectiveSearchEntities = searchEntities ?? effectiveHost?.searchEntities ?? null;

let editorElement: HTMLDivElement;
let editor: Editor | null = null;
let editorState: Editor | null = null;
let currentMarkdown = "";
let editorText = "";
let selectionText = "";
let selectionMarkdown = "";
let aiMenuOpen = false;
let entityReferenceMenuOpen = false;
let explicitMentionStart: number | null = null;
let entityReferenceQuery = "";
let entityReferenceRange: { from: number; to: number } | null = null;
let entityReferenceKeepLabel = false;
let entityReferenceMenuPosition = { top: 0, left: 0 };
let entityReferenceSuppressedRange: { from: number; to: number } | null = null;
let entityMentionMenu: { moveActive: (delta: number) => void; confirmActive: () => boolean } | undefined;
let entityReferenceDialogOpen = false;
let entityReferenceDialogMode: "insert" | "edit" = "insert";
let entityReferenceEdit: {
  entityId: string;
  label: string;
  isCustom: boolean;
  from: number;
  to: number;
  top: number;
  left: number;
} | null = null;
/** Grace period before an unhovered reference popover closes, so the pointer can cross the gap into it. */
const ENTITY_REFERENCE_HIDE_DELAY_MS = 200;
let entityReferenceHideTimer: number | null = null;
let entityReferencePopoverEl: HTMLDivElement | null = null;
let entityReferenceDismissOff: (() => void) | null = null;
let aiRequestRange: { from: number; to: number } | null = null;
let aiRequestText = "";
let linkDialogOpen = false;
let linkDialogInitialText = "";
let linkDialogInitialUrl = "";
let linkDialogHasSelection = false;
let linkDialogRange: { from: number; to: number } | null = null;
let linkPopover: { href: string; text: string; from: number; to: number; top: number; left: number } | null = null;
let linkPopoverEl: HTMLDivElement | null = null;
let insertAssetOpen = false;
let insertAssetRange: { from: number; to: number } | null = null;
let insertAssetInitialAlign: "" | "left" | "center" | "right" = "";
let tableInsertOpen = false;
let imagePopover: {
  from: number;
  to: number;
  src: string;
  alt: string;
  title: string;
  width: string;
  height: string;
  top: number;
  left: number;
} | null = null;
let imagePopoverEl: HTMLDivElement | null = null;
let imageDraftAlt = "";
let imageDraftTitle = "";
let imageDraftWidth = "";
let imageDraftHeight = "";
let imageTitleCustom = false;
let imagePreserveAspect = true;
let imageNaturalWidth = 0;
let imageNaturalHeight = 0;
let imageNaturalCache = new Map<string, { w: number; h: number }>();
let imageAltInputEl: HTMLInputElement | null = null;
let imageReplaceMode = false;
let isFullscreen = false;
let searchOpen = false;
let searchReplaceOpen = false;
let searchQuery = "";
let replaceQuery = "";
let searchCaseSensitive = false;
let searchWholeWord = false;
let searchUseRegex = false;
let searchMatchCount = 0;
let protectedMatchCount = 0;
let activeMatchProtected = false;
let searchActiveIndex = -1;
let searchInputEl: HTMLInputElement | null = null;
let replaceInputEl: HTMLInputElement | null = null;
let pendingChangeTimer: number | null = null;
let changeDeadline: number | null = null;
$: wordCountValue = editorText.trim() ? editorText.trim().split(/\s+/).length : 0;
$: characterCountValue = editorText.length;
$: if (fullscreen !== isFullscreen) isFullscreen = fullscreen;
$: if (typeof window !== "undefined") {
  try {
    localStorage.setItem("daena:imagePreserveAspect", String(imagePreserveAspect));
  } catch {}
}

function editorHtmlFromMarkdown(markdown: string) {
  return sourceAwareHtml(markdown, (body) =>
    hydrateEntityReferences(directionsForEditor(taskListsForEditor(sanitizeHtml(markdownToHtml(body))))),
  );
}

function emitChange() {
  if (!editor) return;
  editorText = editorPlainText(editor);
  currentMarkdown = markdownFromEditorHtml(editorHtml(editor));
  onChange(currentMarkdown);
}

function cancelPendingChange() {
  changeDeadline = null;
  if (pendingChangeTimer === null) return;
  window.clearTimeout(pendingChangeTimer);
  pendingChangeTimer = null;
}

function scheduleChange() {
  if (pendingChangeTimer !== null) window.clearTimeout(pendingChangeTimer);
  const now = performance.now();
  changeDeadline ??= now + 500;
  pendingChangeTimer = window.setTimeout(flushPendingChanges, Math.min(120, Math.max(0, changeDeadline - now)));
}

/** Restore the current ProseMirror selection without moving the caret. */
export function focusEditor() {
  if (editor?.isEditable) editor.view.focus();
}

export function flushPendingChanges() {
  if (pendingChangeTimer === null) return;
  cancelPendingChange();
  emitChange();
}

function emitSelection() {
  if (!editor) return;
  const { from, to } = editor.state.selection;
  if (from === to) {
    selectionText = "";
    selectionMarkdown = "";
    onSelectionChange("", "");
    return;
  }
  const plainText = editor.state.doc.textBetween(from, to, "\n");
  selectionText = plainText;
  try {
    const start = editor.view.domAtPos(from);
    const end = editor.view.domAtPos(to);
    const range = document.createRange();
    range.setStart(start.node, start.offset);
    range.setEnd(end.node, end.offset);
    const wrapper = document.createElement("div");
    wrapper.appendChild(range.cloneContents());
    selectionMarkdown = htmlToMarkdown(wrapper.innerHTML);
    onSelectionChange(selectionMarkdown, plainText);
  } catch {
    selectionMarkdown = plainText;
    onSelectionChange(plainText, plainText);
  }
}

function run(command: (currentEditor: Editor) => boolean) {
  if (editorState) command(editorState);
}

function currentTextColor(): string {
  const color = normalizeHexColor(String(editorState?.getAttributes("textColor")?.color ?? ""));
  return color ?? DEFAULT_TEXT_COLOR;
}

function applyTextColor(value: string) {
  const color = normalizeHexColor(value);
  if (!color) return;
  run((currentEditor) => currentEditor.chain().focus().setMark("textColor", { color }).run());
}

function clearTextColor() {
  run((currentEditor) => currentEditor.chain().focus().unsetMark("textColor").run());
}

function setFullscreen(nextValue: boolean) {
  if (isFullscreen === nextValue) return;
  isFullscreen = nextValue;
  onFullscreenChange(isFullscreen);
}

function toggleFullscreen() {
  setFullscreen(!isFullscreen);
}

let moreOpen = false;
let moreButton: HTMLButtonElement;

function handleFullscreenKeydown(event: KeyboardEvent) {
  const activeElement = document.activeElement as HTMLElement | null;
  if (!moreButton?.closest(".editor-shell")?.contains(activeElement)) return;
  const blockingDialogOpen = entityReferenceDialogOpen || linkDialogOpen || insertAssetOpen || tableInsertOpen;
  if (blockingDialogOpen && event.key !== "Escape") return;
  const isMod = event.metaKey || event.ctrlKey;
  if (isMod && event.key.toLowerCase() === "s") {
    event.preventDefault();
    flushPendingChanges();
    onSaveRequest();
    return;
  }
  if (isMod && event.key.toLowerCase() === "f") {
    event.preventDefault();
    openSearch(false);
    return;
  }
  if (
    (event.ctrlKey && !event.metaKey && event.key.toLowerCase() === "h") ||
    (event.metaKey && event.altKey && event.key.toLowerCase() === "f")
  ) {
    event.preventDefault();
    openSearch(true);
    return;
  }
  if (isMod && event.key.toLowerCase() === "g") {
    event.preventDefault();
    if (searchOpen) goSearch(event.shiftKey ? -1 : 1);
    return;
  }
  if (event.key === "Escape" && entityReferenceDialogOpen) {
    event.preventDefault();
    cancelEntityReference();
    return;
  }
  if (event.key === "Escape" && entityReferenceMenuOpen) {
    event.preventDefault();
    cancelEntityReference();
    return;
  }
  if (event.key === "Escape" && imagePopover) {
    event.preventDefault();
    hideImagePopover();
    return;
  }
  if (event.key === "Escape" && linkPopover) {
    event.preventDefault();
    hideLinkPopover();
    return;
  }
  if (event.key === "Escape" && linkDialogOpen) {
    event.preventDefault();
    cancelLink();
    return;
  }
  if (event.key === "Escape" && searchOpen) {
    event.preventDefault();
    closeSearch();
    return;
  }
  if (event.key === "Escape" && insertAssetOpen) {
    event.preventDefault();
    cancelInsertAsset();
    return;
  }
  if (event.key === "Escape" && tableInsertOpen) {
    event.preventDefault();
    cancelInsertTable();
    return;
  }
  if (event.key === "Escape" && moreOpen) {
    event.preventDefault();
    moreOpen = false;
    moreButton.focus();
    return;
  }
  if (event.key === "Escape" && isFullscreen) {
    event.preventDefault();
    setFullscreen(false);
  }
}

function portal(node: HTMLElement) {
  if (typeof document !== "undefined" && document.body) {
    document.body.appendChild(node);
  }
  return {
    destroy() {
      if (node.parentNode) node.remove();
    },
  };
}

function focusEditorSurface(event: MouseEvent) {
  if (event.target === event.currentTarget) editor?.commands.focus();
}

function editorAiTemplates() {
  return (
    aiTemplates.length
      ? aiTemplates
      : [
          { id: "rewrite", label: $ui("Rewrite selection"), requiresSelection: true },
          { id: "generate", label: $ui("Generate text") },
          { id: "concise", label: $ui("Make concise"), requiresSelection: true },
          { id: "expand", label: $ui("Expand"), requiresSelection: true },
          { id: "grammar", label: $ui("Fix grammar"), requiresSelection: true },
          { id: "tone", label: $ui("Change tone"), requiresSelection: true },
          { id: "custom", label: $ui("Custom instruction") },
        ]
  ).filter((template) => template.enabled !== false);
}

function requestAi(action: string) {
  const templates = editorAiTemplates();
  const template = templates.find((item) => item.id === action);
  if (!editor || (template?.requiresSelection && !selectionText.trim())) return;
  const { from, to } = editor.state.selection;
  // Select All can end outside the last paragraph. Resolve an inline insertion point.
  const generate = aiActionRequest(templates, action, selectionMarkdown, selectionText, "")?.mode === "generate";
  const start = generate ? Selection.near(editor.state.doc.resolve(to), -1).to : from;
  aiRequestRange = { from: start, to: generate ? start : to };
  aiRequestText = selectionText;
  aiMenuOpen = false;
  const beforeCursor = editor.state.doc.textBetween(0, start, "\n").slice(-8000);
  const afterCursor = editor.state.doc
    .textBetween(aiRequestRange.to, editor.state.doc.content.size, "\n")
    .slice(0, 8000);
  const cursorContext = `${beforeCursor}\n[CURSOR]\n${afterCursor}`.trim();
  onAiRequest(
    action,
    selectionMarkdown,
    selectionText,
    template?.requiresSelection ? selectionMarkdown : cursorContext,
  );
}

function aiContent(editor: Editor, value: string) {
  // Markdown trims boundary spaces. Keep them outside the parsed inline marks.
  const wrapper = document.createElement("div");
  wrapper.innerHTML = hydrateEntityReferences(sanitizeHtml(markdownToHtml(value.trim()))).trim();
  const first = wrapper.firstElementChild;
  const last = wrapper.lastElementChild;
  (first?.tagName === "P" ? first : wrapper).prepend(value.slice(0, value.length - value.trimStart().length));
  (last?.tagName === "P" ? last : wrapper).append(value.slice(value.trimEnd().length));
  if (first?.tagName === "P" && first === last) wrapper.replaceChildren(...Array.from(first.childNodes));
  return ProseMirrorParser.fromSchema(editor.schema).parseSlice(wrapper, { preserveWhitespace: "full" }).content;
}

function resolvedAiRange() {
  if (!editor || !aiRequestRange) return null;
  const size = editor.state.doc.content.size;
  const from = Math.max(0, Math.min(aiRequestRange.from, size));
  const to = Math.max(from, Math.min(aiRequestRange.to, size));
  return { from, to };
}

function clearAiRequest() {
  aiRequestRange = null;
  aiRequestText = "";
}

export function insertAiTextAtRequest(value: string): string | null {
  const range = resolvedAiRange();
  if (!editor || !range) return null;
  try {
    editor.setEditable(true);
    const inserted = editor.chain().focus().insertContentAt(range, aiContent(editor, value)).run();
    clearAiRequest();
    if (!inserted) return null;
    emitChange();
    return currentMarkdown;
  } catch {
    clearAiRequest();
    return null;
  }
}

/**
 * Replaces the selection captured at request time with rewritten Markdown.
 * Uses the captured ProseMirror range so the exact occurrence is rewritten;
 * returns null if the document no longer contains the original selection.
 */
export function replaceAiTextWithMarkdown(value: string): string | null {
  if (!editor || !aiRequestRange || !aiRequestText) return null;
  const size = editor.state.doc.content.size;
  const { from, to } = aiRequestRange;
  if (from < 0 || to < 0 || from > size || to > size || from > to) return null;
  if (editor.state.doc.textBetween(from, to, "\n") !== aiRequestText) return null;
  try {
    editor.setEditable(true);
    const ok = editor.chain().focus().insertContentAt({ from, to }, aiContent(editor, value)).run();
    if (!ok) return null;
    clearAiRequest();
    currentMarkdown = markdownFromEditorHtml(editorHtml(editor));
    editorText = editorPlainText(editor);
    return currentMarkdown;
  } catch {
    return null;
  }
}

function blockStyle(): string {
  if (!editorState) return "paragraph";
  if (editorState.isActive("heading", { level: 1 })) return "heading-1";
  if (editorState.isActive("heading", { level: 2 })) return "heading-2";
  if (editorState.isActive("heading", { level: 3 })) return "heading-3";
  if (editorState.isActive("blockquote")) return "blockquote";
  if (editorState.isActive("codeBlock")) return "codeBlock";
  return "paragraph";
}

function changeBlockStyle(event: Event) {
  const nextStyle = (event.currentTarget as HTMLSelectElement).value;
  run((currentEditor) => {
    const chain = currentEditor.chain().focus();
    if (nextStyle === "paragraph") return chain.setParagraph().run();
    if (nextStyle === "heading-1") return chain.setHeading({ level: 1 }).run();
    if (nextStyle === "heading-2") return chain.setHeading({ level: 2 }).run();
    if (nextStyle === "heading-3") return chain.setHeading({ level: 3 }).run();
    if (nextStyle === "blockquote") return chain.toggleBlockquote().run();
    return chain.toggleCodeBlock().run();
  });
}

function openWebLinkDialog(from: number, to: number, selectedText: string, previousUrl: string) {
  linkDialogInitialText = selectedText;
  linkDialogInitialUrl = previousUrl;
  linkDialogHasSelection = selectedText.trim().length > 0;
  linkDialogRange = { from, to };
  linkDialogOpen = true;
}

function setLink() {
  if (!editorState || !editor) return;
  const { from, to, empty } = editor.state.selection;
  const previousUrl = editorState.getAttributes("link").href ?? "";

  if (!empty) {
    const selectedText = editor.state.doc.textBetween(from, to, " ");
    if (selectedText.trim()) {
      if (previousUrl || looksLikeWebUrl(selectedText)) {
        openWebLinkDialog(from, to, selectedText, previousUrl || selectedText.trim());
        return;
      }
      openEntityMentionForRange({ from, to }, selectedText.trim(), true);
      return;
    }
  }

  const $pos = editor.state.doc.resolve(from);
  const linkType = editor.state.schema.marks.link;
  const linkRange = linkType ? getMarkRange($pos, linkType) : null;
  if (linkRange) {
    const linkText = editor.state.doc.textBetween(linkRange.from, linkRange.to, " ");
    const href = editorState.getAttributes("link").href ?? "";
    linkDialogInitialText = linkText;
    linkDialogInitialUrl = href;
    linkDialogHasSelection = false;
    linkDialogRange = { from: linkRange.from, to: linkRange.to };
    linkDialogOpen = true;
    return;
  }

  linkDialogInitialText = "";
  linkDialogInitialUrl = "";
  linkDialogHasSelection = false;
  linkDialogRange = { from, to };
  linkDialogOpen = true;
}

function confirmLink(displayText: string, url: string) {
  if (!editorState || !editor || !linkDialogRange) return;
  const href = normalizeHref(url);
  if (!href) return;
  const range = linkDialogRange;
  const wasSelection = linkDialogHasSelection;
  const attrs = { href, target: "_blank", rel: "noopener noreferrer" };
  let applied = false;
  if (wasSelection) {
    applied = editorState.chain().focus().setTextSelection(range).extendMarkRange("link").setLink(attrs).run();
  } else {
    const text = displayText.trim();
    if (!text) return;
    const isEditingExisting = !!linkDialogInitialUrl && range.from !== range.to;
    applied = editorState
      .chain()
      .focus()
      .insertContentAt(isEditingExisting ? range : range.from, [
        { type: "text", text, marks: [{ type: "link", attrs }] },
      ])
      .run();
  }
  if (applied) linkDialogOpen = false;
}

function cancelLink() {
  linkDialogOpen = false;
  editor?.commands.focus();
}

function removeLink() {
  if (!editorState) {
    linkDialogOpen = false;
    return;
  }
  if (linkDialogRange && linkDialogRange.from !== linkDialogRange.to) {
    editorState.chain().focus().setTextSelection(linkDialogRange).extendMarkRange("link").unsetLink().run();
  } else {
    editorState.chain().focus().extendMarkRange("link").unsetLink().run();
  }
  linkDialogOpen = false;
}

function showLinkPopover(href: string, text: string, from: number, to: number, bounds: DOMRect) {
  linkPopover = { href, text, from, to, top: bounds.bottom + 6, left: bounds.left };
  tick().then(() => {
    if (!linkPopover || !linkPopoverEl) return;
    const rect = linkPopoverEl.getBoundingClientRect();
    let left = linkPopover.left;
    let top = linkPopover.top;
    left = Math.max(8, Math.min(left, window.innerWidth - rect.width - 8));
    if (top + rect.height > window.innerHeight - 8) top = bounds.top - rect.height - 6;
    top = Math.max(8, Math.min(top, window.innerHeight - rect.height - 8));
    if (top !== linkPopover.top || left !== linkPopover.left) linkPopover = { ...linkPopover, top, left };
  });
}

function hideLinkPopover() {
  linkPopover = null;
}

async function openLinkExternal() {
  if (!linkPopover) return;
  const rawHref = linkPopover.href.trim();
  if (!rawHref) return;
  // Internal asset paths should resolve to a blob URL, not an external https:// URL
  if (rawHref.startsWith("assets/")) {
    hideLinkPopover();
    try {
      const blobUrl = await resolveAssetSrc(rawHref);
      if (blobUrl) {
        window.open(blobUrl, "_blank", "noopener,noreferrer");
        return;
      }
    } catch {}
    console.warn("Failed to open asset link", rawHref);
    return;
  }
  const href =
    /^https?:\/\//i.test(rawHref) || /^mailto:/i.test(rawHref) || /^ftp:/i.test(rawHref)
      ? rawHref
      : `https://${rawHref}`;
  hideLinkPopover();
  try {
    if (effectiveHost) {
      await effectiveHost.openExternal(href);
    } else {
      window.open(href, "_blank", "noopener,noreferrer");
    }
  } catch (e) {
    console.warn("openExternal failed", e);
  }
}

function editLinkFromPopover() {
  if (!linkPopover) return;
  const { href, text, from, to } = linkPopover;
  hideLinkPopover();
  linkDialogInitialText = text;
  linkDialogInitialUrl = href;
  linkDialogHasSelection = false;
  linkDialogRange = { from, to };
  linkDialogOpen = true;
}

function unlinkFromPopover() {
  if (!linkPopover || !editorState) return;
  const range = { from: linkPopover.from, to: linkPopover.to };
  hideLinkPopover();
  editorState.chain().focus().setTextSelection(range).extendMarkRange("link").unsetLink().run();
}

function syncLinkPopover(nextEditor: Editor) {
  if (!linkPopover || linkDialogOpen) return;
  const { from, to } = nextEditor.state.selection;
  // hide if selection moves outside the popover link range
  if (from < linkPopover.from || from > linkPopover.to) {
    // also check if still on same link href
    const $pos = nextEditor.state.doc.resolve(from);
    const linkType = nextEditor.state.schema.marks.link;
    const range = linkType ? getMarkRange($pos, linkType) : null;
    const href = nextEditor.getAttributes("link").href ?? "";
    if (!range || range.from !== linkPopover.from || range.to !== linkPopover.to || href !== linkPopover.href) {
      hideLinkPopover();
    }
  }
}

function getImageNodeAtPos(pos: number): { node: any; pos: number } | null {
  if (!editorState) return null;
  try {
    let found: { node: any; pos: number } | null = null;
    editorState.state.doc.descendants((n: any, p: number) => {
      if (n.type.name === "image" && p <= pos && pos < p + n.nodeSize) {
        found = { node: n, pos: p };
        return false;
      }
      return true;
    });
    if (found) return found;
    const sel: any = editorState.state.selection;
    if (sel.node && sel.node.type.name === "image") return { node: sel.node, pos: sel.from };
    const $pos = editorState.state.doc.resolve(pos);
    const maybe = $pos.parent.maybeChild($pos.index());
    if (maybe && maybe.type.name === "image") {
      return { node: maybe, pos: $pos.pos - $pos.parentOffset };
    }
  } catch {}
  return null;
}

function probeNatural(src: string) {
  const cached = imageNaturalCache.get(src);
  if (cached) {
    imageNaturalWidth = cached.w;
    imageNaturalHeight = cached.h;
    return;
  }
  const tryProbe = (url: string) => {
    const img = new window.Image();
    img.onload = () => {
      const w = (img as HTMLImageElement).naturalWidth;
      const h = (img as HTMLImageElement).naturalHeight;
      if (w && h) {
        imageNaturalCache.set(src, { w, h });
        if (imagePopover && imagePopover.src === src) {
          imageNaturalWidth = w;
          imageNaturalHeight = h;
        }
      }
    };
    img.onerror = () => {};
    img.src = url;
  };
  if (src.startsWith("assets/")) {
    void resolveAssetSrc(src).then((blob) => {
      if (blob) tryProbe(blob);
      // else: asset missing or not yet available — do not fall back to
      // `assets/...` fetch which would emit `GET /assets/... 404` in the
      // webview/dev console. Natural size stays 0 until blob is available.
    });
  } else {
    tryProbe(src);
  }
}

function showImagePopover(pos: number, bounds: DOMRect) {
  if (!editorState) return;
  const info = getImageNodeAtPos(pos);
  if (!info) return;
  const node = info.node;
  const from = info.pos;
  const to = from + node.nodeSize;
  const src = String(node.attrs.src ?? "");
  const alt = String(node.attrs.alt ?? "");
  const title = String(node.attrs.title ?? "");
  const widthRaw = node.attrs.width;
  const heightRaw = node.attrs.height;
  const width = widthRaw != null && String(widthRaw).trim() !== "" ? String(widthRaw).trim() : "";
  const height = heightRaw != null && String(heightRaw).trim() !== "" ? String(heightRaw).trim() : "";
  hideLinkPopover();
  imageDraftAlt = alt;
  imageDraftTitle = title;
  imageDraftWidth = /^\d+$/.test(width) ? width : "";
  imageDraftHeight = /^\d+$/.test(height) ? height : "";
  imageTitleCustom = !!(title && title !== alt);
  imageNaturalWidth = 0;
  imageNaturalHeight = 0;
  if (src) probeNatural(src);
  imagePopover = {
    from,
    to,
    src,
    alt,
    title,
    width: imageDraftWidth,
    height: imageDraftHeight,
    top: bounds.bottom + 6,
    left: bounds.left,
  };
  tick().then(() => {
    if (!imagePopover || !imagePopoverEl) return;
    const rect = imagePopoverEl.getBoundingClientRect();
    let left = imagePopover.left;
    let top = imagePopover.top;
    left = Math.max(8, Math.min(left, window.innerWidth - rect.width - 8));
    if (top + rect.height > window.innerHeight - 8) top = bounds.top - rect.height - 6;
    top = Math.max(8, Math.min(top, window.innerHeight - rect.height - 8));
    if (top !== imagePopover.top || left !== imagePopover.left) imagePopover = { ...imagePopover, top, left };
  });
}

function hideImagePopover() {
  imagePopover = null;
}

function syncImagePopover(nextEditor: Editor, transaction?: Transaction) {
  if (!imagePopover) return;
  if (!nextEditor.isActive("image")) {
    const sel: any = nextEditor.state.selection;
    const isImageSel = sel.node && sel.node.type.name === "image";
    if (!isImageSel) {
      hideImagePopover();
      return;
    }
  }
  try {
    const mapping = transaction ? transaction.mapping : nextEditor.state.tr.mapping;
    const mappedFrom = mapping.map(imagePopover.from, -1);
    const mappedTo = mapping.map(imagePopover.to, -1);
    if (mappedFrom === mappedTo) {
      hideImagePopover();
      return;
    }
    const node = nextEditor.state.doc.nodeAt(mappedFrom);
    if (!node || node.type.name !== "image") {
      // fallback: search by src
      const currentSrc = imagePopover?.src ?? "";
      let found: any = null;
      let foundPos = -1;
      nextEditor.state.doc.descendants((n: any, p: number) => {
        if (n.type.name === "image" && String(n.attrs.src) === currentSrc) {
          found = n;
          foundPos = p;
          return false;
        }
        return true;
      });
      if (found && imagePopover) {
        imagePopover = { ...imagePopover, from: foundPos, to: foundPos + found.nodeSize };
        return;
      }
      hideImagePopover();
      return;
    }
    const src = String(node.attrs.src ?? "");
    if (src !== imagePopover?.src) {
      hideImagePopover();
      return;
    }
    // sync width/height/alt/title from node if changed externally (e.g., undo)
    const w = node.attrs.width != null ? String(node.attrs.width) : "";
    const h = node.attrs.height != null ? String(node.attrs.height) : "";
    const alt = String(node.attrs.alt ?? "");
    const title = String(node.attrs.title ?? "");
    imagePopover = { ...imagePopover, from: mappedFrom, to: mappedTo, width: w, height: h, alt, title };
    imageDraftAlt = alt;
    imageDraftTitle = title;
    imageDraftWidth = /^\d+$/.test(w) ? w : "";
    imageDraftHeight = /^\d+$/.test(h) ? h : "";
    imageTitleCustom = !!(title && title !== alt);
  } catch {
    hideImagePopover();
  }
}

function handleImageClick(target: EventTarget | null, posHint?: number): boolean {
  if (!editorState || !editorElement) return false;
  const el = target as HTMLElement | null;
  const img = el?.closest?.("img") as HTMLImageElement | null;
  if (!img || !editorElement.contains(img)) return false;
  // only for images that are part of editor (check ProseMirror-selectednode or daena-content-image)
  if (!img.classList.contains("ProseMirror-selectednode") && !img.classList.contains("daena-content-image")) {
    // still allow if inside editor
    if (!img.closest(".daena-asset-image-wrapper")) return false;
  }
  let pos: number | null = null;
  // Prefer the ProseMirror position hint from handleClickOn, which is authoritative
  if (typeof posHint === "number" && Number.isFinite(posHint)) {
    const hintInfo = getImageNodeAtPos(posHint);
    if (hintInfo) {
      pos = hintInfo.pos;
    } else {
      // posHint might be inside paragraph text offset near image; try nearby offsets
      for (const delta of [0, 1, -1, 2, -2]) {
        const probe = posHint + delta;
        if (probe >= 0) {
          const probeInfo = getImageNodeAtPos(probe);
          if (probeInfo) {
            pos = probeInfo.pos;
            break;
          }
        }
      }
      // Fallback: resolve parent index
      if (pos == null) {
        try {
          const $pos = editorState.state.doc.resolve(posHint);
          const maybe = $pos.parent.maybeChild($pos.index());
          if (maybe && maybe.type.name === "image") {
            pos = $pos.pos - $pos.parentOffset;
          } else if ($pos.parent.maybeChild($pos.index() - 1)?.type.name === "image") {
            const idx = $pos.index() - 1;
            const before = $pos.parent.maybeChild(idx);
            if (before) {
              // find its start pos by scanning
              let p = $pos.pos - $pos.parentOffset;
              // walk children before idx to sum sizes
              for (let i = 0; i < idx; i++) p += $pos.parent.child(i).nodeSize;
              pos = p;
            }
          }
        } catch {}
      }
    }
  }
  if (pos == null) {
    try {
      const wrapper = img.closest(".daena-asset-image-wrapper") as HTMLElement | null;
      const dom = wrapper ?? img;
      const rawPos = editorState.view.posAtDOM(dom, 0);
      const test = getImageNodeAtPos(rawPos);
      if (test) {
        pos = test.pos;
      } else {
        // Try offsets around rawPos as NodeView wrapper offset can be off by 1
        for (const delta of [1, -1, 2, -2]) {
          const probe = rawPos + delta;
          const probeInfo = getImageNodeAtPos(probe);
          if (probeInfo) {
            pos = probeInfo.pos;
            break;
          }
        }
        if (pos == null) pos = rawPos;
      }
    } catch {}
  }
  if (pos == null || !Number.isFinite(pos)) return false;
  const bounds = img.getBoundingClientRect();
  showImagePopover(pos, bounds);
  // Ensure NodeSelection is set so isActive('image') and styling work; ProseMirror won't auto-select when handleClick returns true
  try {
    const node = editorState.state.doc.nodeAt(pos);
    if (node && node.type.name === "image") {
      const sel: any = editorState.state.selection;
      const needsSelect = !sel.node || sel.from !== pos || sel.node.type?.name !== "image";
      if (needsSelect) {
        // Defer selection to avoid nesting dispatch inside handleClick stack
        tick().then(() => {
          try {
            if (editorState && editorState.state.doc.nodeAt(pos)?.type.name === "image") {
              editorState.chain().focus().setNodeSelection(pos).run();
            }
          } catch {}
        });
      }
    }
  } catch {}
  return true;
}

function commitImageAttributes(partial: Record<string, unknown>) {
  if (!editorState || !imagePopover) return;
  const from = imagePopover.from;
  try {
    const node = editorState.state.doc.nodeAt(from);
    if (!node || node.type.name !== "image") return;
    editorState.chain().focus().setNodeSelection(from).updateAttributes("image", partial).run();
    // update popover state to reflect new attrs
    const nextNode = editorState.state.doc.nodeAt(from);
    if (nextNode) {
      const w = nextNode.attrs.width != null ? String(nextNode.attrs.width) : "";
      const h = nextNode.attrs.height != null ? String(nextNode.attrs.height) : "";
      imagePopover = {
        ...imagePopover,
        width: w,
        height: h,
        alt: String(nextNode.attrs.alt ?? ""),
        title: String(nextNode.attrs.title ?? ""),
      };
    }
  } catch {}
}

function updateImageAlt(value: string) {
  imageDraftAlt = value;
  const alt = value;
  const title = imageTitleCustom ? imageDraftTitle : alt;
  if (!imageTitleCustom) imageDraftTitle = alt;
  commitImageAttributes({ alt, title: imageTitleCustom ? imageDraftTitle : alt });
}

function updateImageTitle(value: string) {
  imageDraftTitle = value;
  imageTitleCustom = value !== imageDraftAlt;
  commitImageAttributes({ title: value });
}

function updateImageWidth(value: string) {
  const clamped = clampDim(value);
  // if empty, user wants auto
  if (clamped === "" && value.trim() !== "") {
    // invalid, ignore
    imageDraftWidth = value;
    return;
  }
  imageDraftWidth = clamped === "" ? "" : clamped;
  if (imageDraftWidth === "") {
    // auto: clear width (and maybe height if both auto? keep height as is? plan says Auto clears both)
    // For single field edit, only clear that field; Auto button clears both
    commitImageAttributes({ width: null });
    return;
  }
  let newWidth = imageDraftWidth;
  let newHeight = imageDraftHeight;
  if (imagePreserveAspect && imageNaturalWidth && imageNaturalHeight) {
    const wNum = Number(newWidth);
    if (Number.isFinite(wNum) && wNum > 0) {
      const hNum = Math.round((wNum * imageNaturalHeight) / imageNaturalWidth);
      newHeight = String(Math.max(16, Math.min(2000, hNum)));
      imageDraftHeight = newHeight;
      commitImageAttributes({ width: Number(newWidth), height: Number(newHeight) });
      return;
    }
  }
  commitImageAttributes({ width: Number(newWidth) });
}

function updateImageHeight(value: string) {
  const clamped = clampDim(value);
  if (clamped === "" && value.trim() !== "") {
    imageDraftHeight = value;
    return;
  }
  imageDraftHeight = clamped === "" ? "" : clamped;
  if (imageDraftHeight === "") {
    commitImageAttributes({ height: null });
    return;
  }
  let newHeight = imageDraftHeight;
  let newWidth = imageDraftWidth;
  if (imagePreserveAspect && imageNaturalWidth && imageNaturalHeight) {
    const hNum = Number(newHeight);
    if (Number.isFinite(hNum) && hNum > 0) {
      const wNum = Math.round((hNum * imageNaturalWidth) / imageNaturalHeight);
      newWidth = String(Math.max(16, Math.min(2000, wNum)));
      imageDraftWidth = newWidth;
      commitImageAttributes({ width: Number(newWidth), height: Number(newHeight) });
      return;
    }
  }
  commitImageAttributes({ height: Number(newHeight) });
}

function clearImageDimensions() {
  imageDraftWidth = "";
  imageDraftHeight = "";
  commitImageAttributes({ width: null, height: null });
}

function applyImagePreset(preset: string) {
  if (!editorState || !imagePopover) return;
  if (preset === "S") {
    imageDraftWidth = "320";
    if (imagePreserveAspect && imageNaturalWidth && imageNaturalHeight) {
      const h = Math.round((320 * imageNaturalHeight) / imageNaturalWidth);
      imageDraftHeight = String(h);
      commitImageAttributes({ width: 320, height: h });
    } else {
      commitImageAttributes({ width: 320 });
    }
    return;
  }
  if (preset === "M") {
    imageDraftWidth = "640";
    if (imagePreserveAspect && imageNaturalWidth && imageNaturalHeight) {
      const h = Math.round((640 * imageNaturalHeight) / imageNaturalWidth);
      imageDraftHeight = String(h);
      commitImageAttributes({ width: 640, height: h });
    } else {
      commitImageAttributes({ width: 640 });
    }
    return;
  }
  if (preset === "L") {
    imageDraftWidth = "960";
    if (imagePreserveAspect && imageNaturalWidth && imageNaturalHeight) {
      const h = Math.round((960 * imageNaturalHeight) / imageNaturalWidth);
      imageDraftHeight = String(h);
      commitImageAttributes({ width: 960, height: h });
    } else {
      commitImageAttributes({ width: 960 });
    }
    return;
  }
  if (preset === "Original") {
    if (imageNaturalWidth && imageNaturalHeight) {
      imageDraftWidth = String(imageNaturalWidth);
      imageDraftHeight = String(imageNaturalHeight);
      commitImageAttributes({ width: imageNaturalWidth, height: imageNaturalHeight });
    }
    return;
  }
  if (preset === "Full") {
    clearImageDimensions();
    return;
  }
}

function alignImage(dir: string) {
  if (!editorState) return;
  editorState.chain().focus().setTextAlign(dir).run();
}

function removeImage() {
  if (!editorState || !imagePopover) return;
  const from = imagePopover.from;
  hideImagePopover();
  editorState.chain().focus().setNodeSelection(from).deleteSelection().run();
}

function replaceImage() {
  if (!editorState || !imagePopover || !effectiveAssets) return;
  imageReplaceMode = true;
  const from = imagePopover.from;
  insertAssetRange = { from, to: from + 1 };
  // use from/to of image node (nodeSize 1)
  const node = editorState.state.doc.nodeAt(from);
  if (node) insertAssetRange = { from, to: from + node.nodeSize };
  insertAssetInitialAlign = getCurrentAlign();
  insertAssetOpen = true;
}

function isImageActive(): boolean {
  return !!editorState?.isActive("image");
}

/** Names the host resolved for references that the `entities` prop does not list. */
const hostEntityNames = new Map<string, string>();
/** Entity ids already asked of the host, so each one is requested once per editor. */
const askedEntityIds = new Set<string>();

/** Names by entity id: the host's names, with the `entities` prop winning for each live entity it lists. */
function entityNameMap(): Map<string, string> {
  const names = new Map(hostEntityNames);
  for (const entity of referenceLabels) names.set(entity.id, entity.name);
  for (const entity of entities) if (!entity.deleted) names.set(entity.id, entity.name);
  return names;
}

/**
 * Sets each reference's label from the name map. A non-custom reference with no known name keeps its own
 * text or a readable placeholder until its name arrives. An empty label would drop the mark.
 */
function hydrateEntityReferences(html: string): string {
  if (typeof document === "undefined") return html;
  const names = entityNameMap();
  const template = document.createElement("template");
  template.innerHTML = html;
  for (const el of template.content.querySelectorAll("a[data-entity-id]")) {
    const a = el as HTMLElement;
    const id = a.getAttribute("data-entity-id") ?? "";
    const name = names.get(id);
    const isCustomAttr = a.getAttribute("data-is-custom");
    const text = (a.textContent ?? "").trim();
    const isCustom = isCustomAttr != null ? isCustomAttr === "true" : !!text;
    if (!isCustom) {
      const label = name ?? (text && text !== id ? text : "Missing entity");
      if (text !== label) a.textContent = label;
      a.setAttribute("data-is-custom", "false");
    } else {
      a.setAttribute("data-is-custom", "true");
      if (!text && name) a.textContent = name;
    }
  }
  return template.innerHTML;
}

/**
 * Asks the host for the names of referenced entities that the `entities` prop does not list. Each id is asked
 * once. A failed request is ignored, and its references keep the label they have.
 */
function resolveMissingEntityNames() {
  const host = effectiveHost;
  if (!editor || !host?.resolveEntityNames) return;
  const listed = new Set([...entities, ...referenceLabels].map((entity) => entity.id));
  const missing = new Set<string>();
  editor.state.doc.descendants((node) => {
    for (const mark of node.marks) {
      if (mark.type.name !== "entityReference") continue;
      const id = String(mark.attrs.entityId ?? "");
      if (id && !listed.has(id) && !askedEntityIds.has(id)) missing.add(id);
    }
  });
  if (missing.size === 0) return;
  for (const id of missing) askedEntityIds.add(id);
  host
    .resolveEntityNames([...missing])
    .then((names) => {
      if (!editor) return;
      for (const [id, name] of Object.entries(names)) {
        if (name) hostEntityNames.set(id, name);
      }
      updateAutoEntityReferences();
    })
    .catch(() => {});
}

function updateAutoEntityReferences() {
  if (!editor || !editorState || !entities) return;
  const names = entityNameMap();
  const doc = editor.state.doc;
  const replacements: Array<{ from: number; to: number; text: string; mark: any }> = [];
  doc.descendants((node, pos) => {
    if (!node.isText || !node.text) return;
    const erMark = node.marks.find((m) => m.type.name === "entityReference");
    if (!erMark) return;
    if (!!erMark.attrs.isCustom) return;
    const id = erMark.attrs.entityId;
    const expected = names.get(id);
    if (!expected) return;
    if (node.text !== expected)
      replacements.push({ from: pos, to: pos + node.text.length, text: expected, mark: erMark });
  });
  if (replacements.length === 0) return;
  // apply from end to start to keep positions valid
  replacements.sort((a, b) => b.from - a.from);
  let tr = editor.state.tr;
  for (const r of replacements) {
    const markType = editor.state.schema.marks.entityReference;
    const mark = markType.create({ entityId: r.mark.attrs.entityId, isCustom: false });
    tr = tr.replaceWith(r.from, r.to, editor.state.schema.text(r.text, [mark]));
  }
  if (tr.docChanged) {
    editor.view.dispatch(tr.setMeta("addToHistory", false).setMeta("preventUpdate", true));
    editorText = editorPlainText(editor);
  }
}

function openEntityMentionForRange(range: { from: number; to: number }, query: string, keepLabel: boolean) {
  if (!editor) return;
  entityReferenceKeepLabel = keepLabel;
  entityReferenceQuery = query;
  entityReferenceRange = range;
  entityReferenceSuppressedRange = null;
  entityReferenceDialogOpen = false;
  try {
    const coords = editor.view.coordsAtPos(range.to);
    entityReferenceMenuPosition = { top: coords.bottom + 6, left: coords.left };
  } catch {
    entityReferenceMenuPosition = { top: 80, left: 24 };
  }
  entityReferenceMenuOpen = true;
}

function insertEntityReference(
  entity: Pick<Entity, "id" | "name"> | AsyncEntityOption,
  label: string,
  isCustom?: boolean,
) {
  if (!editorState || !editable) return;
  const range = entityReferenceRange;
  if (!range) return;
  const selectedText = editorState.state.doc.textBetween(range.from, range.to, " ");
  const mention = mentionLabelForInsert({
    entityName: entity.name,
    selectedText,
    keepLabel: entityReferenceKeepLabel,
    requestedLabel: label,
    requestedCustom: isCustom,
  });
  editorState
    .chain()
    .focus()
    .insertContentAt(range, {
      type: "text",
      text: mention.text,
      marks: [{ type: "entityReference", attrs: { entityId: entity.id, isCustom: mention.isCustom } }],
    })
    .run();
  entityReferenceMenuOpen = false;
  entityReferenceDialogOpen = false;
  entityReferenceQuery = "";
  entityReferenceRange = null;
  entityReferenceKeepLabel = false;
  entityReferenceSuppressedRange = null;
}

function entityReferenceRangeAt(position: number) {
  if (!editorState) return null;
  const $position = editorState.state.doc.resolve(position);
  const type = editorState.state.schema.marks.entityReference;
  return type ? getMarkRange($position, type) : null;
}

function entityReferenceRangeForSelection(from: number, to: number) {
  const positions = [from, from - 1, to, to - 1].filter((position) => position >= 0);
  for (const position of positions) {
    const range = entityReferenceRangeAt(position);
    if (range && from <= range.to && to >= range.from) return range;
  }
  return null;
}

function showEntityReferenceEditor(entityId: string, label: string, position: number, bounds: DOMRect) {
  const range = entityReferenceRangeAt(position);
  if (!range || !editorState) return;
  let isCustom = false;
  try {
    const $pos = editorState.state.doc.resolve(range.from + 1);
    const mark = $pos.marks().find((m) => m.type.name === "entityReference" && m.attrs.entityId === entityId);
    if (mark) isCustom = !!mark.attrs.isCustom;
  } catch {}
  entityReferenceEdit = { entityId, label, isCustom, ...range, top: bounds.top - 36, left: bounds.left };
}

function openEntityReferenceEditor() {
  if (!entityReferenceEdit) return;
  entityReferenceDialogMode = "edit";
  entityReferenceDialogOpen = true;
}

/** Opens the entity through the host and closes the reference popover. False when the host cannot open entities. */
function openEntityReference(entityId: string, options?: { newTab?: boolean }): boolean {
  if (!effectiveHost?.openEntity) return false;
  entityReferenceEdit = null;
  effectiveHost.openEntity(entityId, options);
  return true;
}

function openEntityReferenceFromPopover() {
  if (entityReferenceEdit) openEntityReference(entityReferenceEdit.entityId);
}

function openEntityReferenceInNewTab() {
  if (entityReferenceEdit) openEntityReference(entityReferenceEdit.entityId, { newTab: true });
}

/** Closes the reference popover. An open dialog still reads the reference it edits, so the popover stays for it. */
function hideEntityReferenceEditor() {
  cancelEntityReferenceHide();
  if (entityReferenceDialogOpen) return;
  entityReferenceEdit = null;
}

function cancelEntityReferenceHide() {
  if (entityReferenceHideTimer === null) return;
  window.clearTimeout(entityReferenceHideTimer);
  entityReferenceHideTimer = null;
}

function scheduleEntityReferenceHide() {
  cancelEntityReferenceHide();
  entityReferenceHideTimer = window.setTimeout(() => {
    entityReferenceHideTimer = null;
    // Keyboard focus inside the popover keeps it open; focus leaving it closes it (see below).
    if (entityReferencePopoverEl?.contains(document.activeElement)) return;
    hideEntityReferenceEditor();
  }, ENTITY_REFERENCE_HIDE_DELAY_MS);
}

/** Closes the popover when focus leaves both the editor and the popover, so Tab into its buttons keeps it open. */
function handleEntityReferenceFocusOut(event: FocusEvent) {
  const next = event.relatedTarget as Node | null;
  if (next && (editorElement?.contains(next) || entityReferencePopoverEl?.contains(next))) return;
  // Removing the editor can dispatch this inside a reactive update, so the state write runs untracked.
  untrack(hideEntityReferenceEditor);
}

/** Closes the popover on any scroll (captured, since scroll does not bubble) or window resize while it is shown. */
function attachEntityReferenceDismiss() {
  if (entityReferenceDismissOff) return;
  const dismiss = () => hideEntityReferenceEditor();
  window.addEventListener("scroll", dismiss, { capture: true, passive: true });
  window.addEventListener("resize", dismiss);
  entityReferenceDismissOff = () => {
    window.removeEventListener("scroll", dismiss, { capture: true });
    window.removeEventListener("resize", dismiss);
    entityReferenceDismissOff = null;
  };
}

$: if (entityReferenceEdit) attachEntityReferenceDismiss();
else entityReferenceDismissOff?.();

function saveEntityReference(
  entity: Pick<Entity, "id" | "name"> | AsyncEntityOption,
  label: string,
  isCustom: boolean,
) {
  if (entityReferenceDialogMode === "edit") {
    const reference = entityReferenceEdit;
    if (!editorState || !reference) return;
    const displayText = isCustom ? label : entity.name;
    editorState
      .chain()
      .focus()
      .insertContentAt(
        { from: reference.from, to: reference.to },
        {
          type: "text",
          text: displayText,
          marks: [{ type: "entityReference", attrs: { entityId: entity.id, isCustom } }],
        },
      )
      .run();
    entityReferenceEdit = null;
    entityReferenceDialogOpen = false;
    return;
  }
  insertEntityReference(entity, label, isCustom);
}

function openEntityReferenceDialog() {
  if (!entityReferenceRange) return;
  entityReferenceMenuOpen = false;
  entityReferenceDialogMode = "insert";
  entityReferenceDialogOpen = true;
}

function cancelEntityReference() {
  if (entityReferenceDialogMode === "edit") {
    entityReferenceEdit = null;
    entityReferenceDialogOpen = false;
    return;
  }
  if (entityReferenceRange && !entityReferenceKeepLabel) entityReferenceSuppressedRange = { ...entityReferenceRange };
  entityReferenceMenuOpen = false;
  entityReferenceDialogOpen = false;
  entityReferenceQuery = "";
  entityReferenceRange = null;
  entityReferenceKeepLabel = false;
}

function openWebUrlFromMention() {
  if (!editorState || !entityReferenceRange) return;
  const range = entityReferenceRange;
  const selectedText = editorState.state.doc.textBetween(range.from, range.to, " ");
  entityReferenceMenuOpen = false;
  entityReferenceKeepLabel = false;
  entityReferenceRange = null;
  openWebLinkDialog(range.from, range.to, selectedText, "");
}

function updateEntityReferenceTrigger(nextEditor: Editor) {
  const { from, to } = nextEditor.state.selection;
  if (!editable) {
    entityReferenceMenuOpen = false;
    entityReferenceRange = null;
    entityReferenceKeepLabel = false;
    return;
  }
  if (from !== to) {
    if (mentionRangeStillSelected({ from, to }, entityReferenceRange, entityReferenceKeepLabel)) return;
    if (entityReferenceMenuOpen && entityReferenceRange && !entityReferenceKeepLabel) {
      entityReferenceSuppressedRange = { ...entityReferenceRange };
    }
    entityReferenceMenuOpen = false;
    entityReferenceRange = null;
    entityReferenceKeepLabel = false;
    return;
  }
  entityReferenceKeepLabel = false;
  const beforeCursor = nextEditor.state.doc.textBetween(Math.max(0, from - 80), from, "\n");
  const at = beforeCursor.lastIndexOf("@");
  const explicit = at >= 0 && explicitMentionStart === from - (beforeCursor.length - at);
  const trigger = findMentionTrigger(beforeCursor, explicit);
  if (!trigger || from - trigger.length !== explicitMentionStart) explicitMentionStart = null;
  if (!trigger) {
    if (entityReferenceMenuOpen && entityReferenceRange) entityReferenceSuppressedRange = { ...entityReferenceRange };
    entityReferenceMenuOpen = false;
    entityReferenceRange = null;
    return;
  }
  const newRange = mentionTriggerDocRange(from, trigger);
  if (entityReferenceSuppressedRange && newRange.from === entityReferenceSuppressedRange.from) {
    entityReferenceMenuOpen = false;
    entityReferenceRange = null;
    return;
  }
  entityReferenceSuppressedRange = null;
  const coords = nextEditor.view.coordsAtPos(from);
  entityReferenceMenuPosition = {
    top: coords.bottom + 6,
    left: coords.left,
  };
  entityReferenceQuery = trigger.query;
  entityReferenceRange = newRange;
  entityReferenceMenuOpen = true;
}

function syncEntityReferenceEditor(nextEditor: Editor) {
  // The blur transaction also arrives here with the selection still on the reference; it must not reopen the popover.
  if (!nextEditor.isFocused) return;
  const { from, to } = nextEditor.state.selection;
  if (from !== to || entityReferenceDialogOpen) return;
  const dom = nextEditor.view.domAtPos(from).node;
  const element = (dom.nodeType === Node.TEXT_NODE ? dom.parentElement : (dom as Element | null))?.closest<HTMLElement>(
    "a[data-entity-id]",
  );
  const entityId = element?.dataset.entityId;
  if (!element || !entityId) {
    entityReferenceEdit = null;
    return;
  }
  showEntityReferenceEditor(entityId, element.textContent ?? "", from, element.getBoundingClientRect());
}

function isAligned(alignment: string): boolean {
  if (!editorState) return false;
  return (
    editorState.getAttributes("paragraph").textAlign === alignment ||
    editorState.getAttributes("heading").textAlign === alignment
  );
}

function getCurrentAlign(): "" | "left" | "center" | "right" {
  if (isAligned("center")) return "center";
  if (isAligned("right")) return "right";
  if (isAligned("left")) return "left";
  return "";
}

function isDirection(direction: string): boolean {
  if (!editorState) return false;
  return (
    editorState.getAttributes("paragraph").dir === direction || editorState.getAttributes("heading").dir === direction
  );
}

function syncSearchState(nextEditor: Editor) {
  const state = searchPluginKey.getState(nextEditor.state);
  if (!state) return;
  searchMatchCount = state.matches.length;
  protectedMatchCount = state.matches.filter((match) => match.protected).length;
  activeMatchProtected = !!state.matches[state.activeIndex]?.protected;
  searchActiveIndex = state.activeIndex;
  if (state.matches.length > 0 && state.activeIndex >= 0) {
    tick().then(() => {
      try {
        const matchEl = editorElement.querySelector(".search-match-active") as HTMLElement | null;
        matchEl?.scrollIntoView({ block: "nearest", behavior: "smooth" });
      } catch {}
    });
  }
}

function dispatchSearch() {
  if (!editor) return;
  editor.view.dispatch(
    editor.view.state.tr.setMeta(searchPluginKey, {
      query: searchQuery,
      caseSensitive: searchCaseSensitive,
      wholeWord: searchWholeWord,
      useRegex: searchUseRegex,
    }),
  );
  // sync will happen via onTransaction
}

function openSearch(withReplace = false) {
  searchOpen = true;
  if (withReplace) searchReplaceOpen = true;
  tick().then(() => searchInputEl?.focus());
  if (searchQuery) dispatchSearch();
}

function closeSearch() {
  searchOpen = false;
  searchReplaceOpen = false;
  if (editor) {
    editor.view.dispatch(editor.view.state.tr.setMeta(searchPluginKey, { query: "" }));
  }
  editor?.commands.focus();
}

function goSearch(delta: number) {
  if (!editor) return;
  editor.view.dispatch(editor.view.state.tr.setMeta(searchPluginKey, { activeDelta: delta }));
  tick().then(() => editor && syncSearchState(editor));
}

function replaceOne() {
  if (!editor || !searchQuery) return;
  const state = searchPluginKey.getState(editor.state);
  if (!state || state.matches.length === 0 || state.activeIndex < 0) return;
  if (state.matches[state.activeIndex].protected) return;
  const { from, to } = state.matches[state.activeIndex];
  let replacement = replaceQuery;
  if (searchUseRegex) {
    try {
      const regex = buildSearchRegex(searchQuery, searchCaseSensitive, searchWholeWord, true);
      if (regex) {
        const text = editor.state.doc.textBetween(from, to, "\n");
        const nonGlobal = new RegExp(regex.source, regex.flags.replace(/g/g, ""));
        replacement = text.replace(nonGlobal, replaceQuery);
      }
    } catch {}
  }
  const tr = editor.state.tr.insertText(replacement, from, to);
  editor.view.dispatch(tr);
  editor.commands.focus();
}

function replaceAll() {
  if (!editor || !searchQuery) return;
  const state = searchPluginKey.getState(editor.state);
  if (!state || state.matches.length === 0) return;
  const matches = state.matches.filter((match) => !match.protected).sort((a, b) => b.from - a.from);
  if (!matches.length) return;
  let tr = editor.state.tr;
  for (const m of matches) {
    let replacement = replaceQuery;
    if (searchUseRegex) {
      try {
        const regex = buildSearchRegex(searchQuery, searchCaseSensitive, searchWholeWord, true);
        if (regex) {
          const text = editor.state.doc.textBetween(m.from, m.to, "\n");
          const nonGlobal = new RegExp(regex.source, regex.flags.replace(/g/g, ""));
          replacement = text.replace(nonGlobal, replaceQuery);
        }
      } catch {}
    }
    tr = tr.insertText(replacement, m.from, m.to);
  }
  editor.view.dispatch(tr);
  editor.commands.focus();
}

function handleSearchKeydown(event: KeyboardEvent) {
  if (event.key === "Enter") {
    event.preventDefault();
    goSearch(event.shiftKey ? -1 : 1);
  } else if (event.key === "Escape") {
    event.preventDefault();
    closeSearch();
  }
}

function openInsertAsset() {
  if (!editor || !editable || !effectiveAssets) return;
  imageReplaceMode = false;
  const { from, to } = editor.state.selection;
  insertAssetRange = { from, to };
  insertAssetInitialAlign = getCurrentAlign();
  insertAssetOpen = true;
}
function handleInsertAsset(
  asset: Asset | null,
  meta?: { alt: string; title: string; width: string; height: string; align: "" | "left" | "center" | "right" },
) {
  if (!editor || !editorState) return;
  const range = insertAssetRange ?? editor.state.selection;
  // close first to avoid focus issues
  insertAssetOpen = false;
  // Handle edit of existing image without picking new asset (meta only)
  if (imageReplaceMode && imagePopover) {
    const from = imagePopover.from;
    const node = editorState.state.doc.nodeAt(from);
    if (node && node.type.name === "image") {
      if (asset && asset.mime_type.startsWith("image/")) {
        const src = asset.path;
        const alt = meta?.alt?.trim() ? meta.alt.trim() : asset.filename;
        const title = meta?.title?.trim() ? meta.title.trim() : alt;
        const width = meta?.width && /^\d+$/.test(meta.width) ? Number(meta.width) : null;
        const height = meta?.height && /^\d+$/.test(meta.height) ? Number(meta.height) : null;
        try {
          editorState
            .chain()
            .focus()
            .setNodeSelection(from)
            .updateAttributes("image", { src, alt, title, width, height })
            .run();
          imagePopover = {
            ...imagePopover,
            src,
            alt,
            title,
            width: width ? String(width) : "",
            height: height ? String(height) : "",
          };
          imageDraftAlt = alt;
          imageDraftTitle = title;
          imageDraftWidth = width ? String(width) : "";
          imageDraftHeight = height ? String(height) : "";
          imageTitleCustom = !!(title && title !== alt);
          probeNatural(src);
          if (meta?.align === "left" || meta?.align === "center" || meta?.align === "right") {
            try {
              editorState.chain().focus().setTextAlign(meta.align).run();
            } catch {}
          }
        } catch {
          const md = `![${alt}](${src})`;
          const html = markdownToHtml(md);
          try {
            editor.chain().focus().insertContentAt(range.from, html).run();
          } catch {}
        }
      } else if (!asset && meta) {
        // meta-only edit (no new asset)
        const alt = meta.alt;
        const title = meta.title;
        const width = meta.width && /^\d+$/.test(meta.width) ? Number(meta.width) : null;
        const height = meta.height && /^\d+$/.test(meta.height) ? Number(meta.height) : null;
        try {
          editorState
            .chain()
            .focus()
            .setNodeSelection(from)
            .updateAttributes("image", { alt, title, width, height })
            .run();
          imagePopover = {
            ...imagePopover,
            alt,
            title,
            width: width ? String(width) : "",
            height: height ? String(height) : "",
          };
          imageDraftAlt = alt;
          imageDraftTitle = title;
          imageDraftWidth = width ? String(width) : "";
          imageDraftHeight = height ? String(height) : "";
          imageTitleCustom = !!(title && title !== alt);
          if (meta?.align === "left" || meta?.align === "center" || meta?.align === "right") {
            try {
              editorState.chain().focus().setTextAlign(meta.align).run();
            } catch {}
          }
        } catch {}
      } else if (asset) {
        // non-image replace? fallback to file link insertion at same position
        const src = asset.path;
        const alt = meta?.alt?.trim() ? meta.alt.trim() : asset.filename;
        try {
          editor
            .chain()
            .focus()
            .setNodeSelection(from)
            .deleteSelection()
            .setTextSelection(from)
            .insertContentAt(from, [
              { type: "text", text: alt, marks: [{ type: "link", attrs: { href: src } }] } as any,
              { type: "text", text: " " } as any,
            ])
            .run();
          hideImagePopover();
        } catch {}
      }
      imageReplaceMode = false;
      insertAssetRange = null;
      tick().then(() => editor?.commands.focus());
      return;
    }
  }
  // Normal insert (not replace mode)
  if (!asset) {
    imageReplaceMode = false;
    insertAssetRange = null;
    tick().then(() => editor?.commands.focus());
    return;
  }
  const isImg = asset.mime_type.startsWith("image/");
  const src = asset.path;
  const alt = meta?.alt?.trim() ? meta.alt.trim() : asset.filename;
  const title = meta?.title?.trim() ? meta.title.trim() : alt;
  const width = meta?.width && /^\d+$/.test(meta.width) ? Number(meta.width) : null;
  const height = meta?.height && /^\d+$/.test(meta.height) ? Number(meta.height) : null;
  imageReplaceMode = false;
  try {
    if (isImg) {
      // @ts-ignore setImage from Image extension
      const chain: any = editor.chain().focus();
      if (range.from !== range.to) chain.setTextSelection(range);
      const attrs: Record<string, unknown> = { src, alt, title };
      if (width != null) attrs.width = width;
      if (height != null) attrs.height = height;
      chain.setImage(attrs).run();
      if (meta?.align === "left" || meta?.align === "center" || meta?.align === "right") {
        try {
          editor.chain().focus().setTextAlign(meta.align).run();
        } catch {}
      }
    } else {
      editor
        .chain()
        .focus()
        .setTextSelection(range.from === range.to ? { from: range.from, to: range.to } : range)
        .insertContentAt(range, [
          { type: "text", text: alt, marks: [{ type: "link", attrs: { href: src } }] } as any,
          { type: "text", text: " " } as any,
        ])
        .run();
    }
  } catch {
    // fallback: parse markdown to HTML before inserting so tiptap creates proper nodes
    const md = isImg ? `![${alt}](${src})` : `[${alt}](${src})`;
    const html = markdownToHtml(md);
    try {
      editor.chain().focus().insertContentAt(range.from, html).run();
      if (isImg && (meta?.align === "left" || meta?.align === "center" || meta?.align === "right")) {
        try {
          editor.chain().focus().setTextAlign(meta.align).run();
        } catch {}
      }
    } catch {}
  }
  insertAssetRange = null;
  tick().then(() => editor?.commands.focus());
}
function cancelInsertAsset() {
  insertAssetOpen = false;
  insertAssetRange = null;
  imageReplaceMode = false;
  editor?.commands.focus();
}

function openInsertTable() {
  if (!editable || !editorState) return;
  tableInsertOpen = true;
}

function cancelInsertTable() {
  tableInsertOpen = false;
  editor?.commands.focus();
}

function confirmInsertTable(options: { rows: number; cols: number }) {
  tableInsertOpen = false;
  if (!editorState) return;
  editorState
    .chain()
    .focus()
    .insertTable({
      rows: options.rows,
      cols: options.cols,
      withHeaderRow: true,
    })
    .run();
}

function runTableCommand(command: (currentEditor: Editor) => boolean) {
  if (!editorState?.isActive("table")) return;
  command(editorState);
}

/**
 * Syncs component state from a ProseMirror transaction. Focus and blur transactions
 * can be dispatched synchronously while Svelte removes this editor's DOM, which is
 * inside a block update; `onTransaction` runs those through `untrack`.
 */
function syncEditorTransaction({ editor: nextEditor, transaction }: { editor: Editor; transaction: Transaction }) {
  if (entityReferenceSuppressedRange && transaction) {
    const newFrom = transaction.mapping.map(entityReferenceSuppressedRange.from, -1);
    const newTo = transaction.mapping.map(entityReferenceSuppressedRange.to, -1);
    entityReferenceSuppressedRange = { from: newFrom, to: newTo };
    try {
      const check = nextEditor.state.doc.textBetween(newFrom, newFrom + 1, "\n");
      if (check !== "@") entityReferenceSuppressedRange = null;
    } catch {
      entityReferenceSuppressedRange = null;
    }
    if (entityReferenceSuppressedRange) {
      const fromResult = transaction.mapping.mapResult(entityReferenceSuppressedRange.from, -1);
      const toResult = transaction.mapping.mapResult(entityReferenceSuppressedRange.to, -1);
      if (fromResult.deleted || toResult.deleted) entityReferenceSuppressedRange = null;
    }
  }
  editorState = nextEditor;
  emitSelection();
  if (transaction.docChanged) resolveMissingEntityNames();
  updateEntityReferenceTrigger(nextEditor);
  syncEntityReferenceEditor(nextEditor);
  syncSearchState(nextEditor);
  syncLinkPopover(nextEditor);
  syncImagePopover(nextEditor, transaction);
}

onMount(() => {
  try {
    const savedAspect = localStorage.getItem("daena:imagePreserveAspect");
    if (savedAspect !== null) imagePreserveAspect = savedAspect === "true";
  } catch {}
  window.addEventListener("keydown", handleFullscreenKeydown);
  const handleLinkPopoverOutside = (event: MouseEvent) => {
    if (!linkPopover) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest(".link-popover") || target?.closest(".link-dialog")) return;
    if (target?.closest("a[href]:not([data-entity-id])")) return;
    hideLinkPopover();
  };
  const handleEntityReferenceMenuOutside = (event: MouseEvent) => {
    if (!entityReferenceMenuOpen) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest(".entity-mention-menu") || target?.closest(".entity-reference-dialog")) return;
    cancelEntityReference();
  };
  const handleImagePopoverOutside = (event: MouseEvent) => {
    if (!imagePopover) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest(".image-popover") || target?.closest(".insert-asset-dialog")) return;
    if (target?.closest("img")) return;
    hideImagePopover();
  };
  const handleImageResize = () => {
    if (imagePopover) hideImagePopover();
  };
  window.addEventListener("mousedown", handleLinkPopoverOutside);
  window.addEventListener("mousedown", handleEntityReferenceMenuOutside);
  window.addEventListener("mousedown", handleImagePopoverOutside);
  window.addEventListener("resize", hideLinkPopover);
  window.addEventListener("resize", handleImageResize);
  editor = new Editor({
    element: editorElement,
    extensions: [
      Document,
      Paragraph,
      Text,
      Bold,
      Italic,
      Underline,
      Strike,
      Code,
      Heading,
      Blockquote,
      ImportSource,
      LanguageCodeBlock,
      HorizontalRule,
      HardBreak,
      BulletList,
      OrderedList,
      ListItem,
      TaskList,
      TaskItem.configure({ nested: true }),
      Table.configure({ resizable: false, allowTableNodeSelection: true }),
      TableRow,
      AlignedTableHeader,
      AlignedTableCell,
      Spoiler,
      TextColor,
      SearchAndReplace,
      ExternalLink.configure({
        openOnClick: false,
        autolink: true,
        linkOnPaste: true,
        // Linkify recognizes .md as a top-level domain, including in pasted file paths.
        shouldAutoLink: (url) => !/^[^:/@]+\.md(?:[?#].*)?$/i.test(url) && Link.options.shouldAutoLink(url),
      }),
      EntityReference,
      AssetImage.configure({ inline: true, allowBase64: false, HTMLAttributes: { class: "daena-content-image" } }),
      TextAlign.configure({ types: ["heading", "paragraph"], alignments: ["left", "center", "right"] }),
      TextDirection.configure({ types: ["heading", "paragraph"] }),
      UndoRedo,
    ],
    content: editorHtmlFromMarkdown(value),
    parseOptions: { preserveWhitespace: true },
    editable,
    editorProps: {
      attributes: {
        "aria-label": $ui("Document editor"),
        "aria-multiline": "true",
        spellcheck: "true",
      },
      handleClick: (_view, _position, event) => {
        const spoilerEl = getSpoilerEl(event.target);
        if (spoilerEl) {
          event.preventDefault();
          const revealed = spoilerEl.classList.toggle("revealed");
          spoilerEl.setAttribute("aria-expanded", revealed ? "true" : "false");
          return true;
        }
        if (handleImageClick(event.target, _position)) {
          event.preventDefault();
          event.stopPropagation();
          return true;
        }
        const linkAnchor = getExternalLinkAnchor(event.target);
        if (linkAnchor) {
          event.preventDefault();
          event.stopPropagation();
          const href = linkAnchor.getAttribute("href") ?? "";
          if (!href) return true;
          const targetEditor = editor ?? editorState;
          const linkType = targetEditor?.state.schema.marks.link;
          const doc = targetEditor?.state.doc;
          let from = _position;
          let to = _position;
          let text = linkAnchor.textContent ?? "";
          if (linkType && doc) {
            try {
              const $pos = doc.resolve(_position);
              const range = getMarkRange($pos, linkType);
              if (range) {
                from = range.from;
                to = range.to;
                text = doc.textBetween(range.from, range.to, " ");
              }
            } catch {}
          }
          if (linkPopover && linkPopover.href === href && linkPopover.from === from && linkPopover.to === to)
            hideLinkPopover();
          else showLinkPopover(href, text, from, to, linkAnchor.getBoundingClientRect());
          return true;
        }
        const anchor = (event.target as HTMLElement | null)?.closest<HTMLAnchorElement>("a[data-entity-id]");
        const entityId = anchor?.dataset.entityId;
        if (!entityId) return false;
        event.preventDefault();
        const modified = event.metaKey || event.ctrlKey;
        // Modifier-click stays in this tab. Shift added to it opens a new tab.
        if (modified && event.shiftKey && openEntityReference(entityId, { newTab: true })) return true;
        if (modified && openEntityReference(entityId)) return true;
        showEntityReferenceEditor(entityId, anchor.textContent ?? "", _position, anchor.getBoundingClientRect());
        return true;
      },
      handleDOMEvents: {
        mouseover: (_view, event) => {
          const anchor = (event.target as HTMLElement | null)?.closest<HTMLAnchorElement>("a[data-entity-id]");
          const entityId = anchor?.dataset.entityId;
          if (anchor && entityId) {
            cancelEntityReferenceHide();
            showEntityReferenceEditor(
              entityId,
              anchor.textContent ?? "",
              _view.posAtDOM(anchor, 0),
              anchor.getBoundingClientRect(),
            );
          }
          return false;
        },
        mouseout: (_view, event) => {
          const anchor = (event.target as HTMLElement | null)?.closest<HTMLAnchorElement>("a[data-entity-id]");
          // Moving between the link's own children is not leaving it.
          if (anchor && !anchor.contains(event.relatedTarget as Node | null)) scheduleEntityReferenceHide();
          return false;
        },
        click: (_view, event) => {
          const img = (event.target as HTMLElement | null)?.closest?.("img");
          if (img && editorElement.contains(img)) {
            // Let handleClick (handleClickOn) show the image popover; do not swallow here.
            // Only prevent default link navigation if img is inside a link – delegate to image handler.
            try {
              const targetView = _view as any;
              let posHint: number | undefined;
              try {
                const c = { left: (event as MouseEvent).clientX, top: (event as MouseEvent).clientY };
                const probe = targetView.posAtCoords?.(c);
                if (probe?.pos != null) posHint = probe.pos;
                else if (targetView.posAtDOM) posHint = targetView.posAtDOM(img, 0);
              } catch {}
              if (handleImageClick(event.target, posHint)) {
                event.preventDefault();
                event.stopPropagation();
                return true;
              }
            } catch {}
            // Fallback: at least prevent navigation, still return true to avoid double handling
            event.preventDefault();
            event.stopPropagation();
            return true;
          }
          const linkAnchor = getExternalLinkAnchor(event.target);
          if (linkAnchor) {
            event.preventDefault();
            event.stopPropagation();
            return true;
          }
          return false;
        },
        auxclick: (_view, event) => {
          const linkAnchor = getExternalLinkAnchor(event.target);
          if (linkAnchor) {
            event.preventDefault();
            event.stopPropagation();
            return true;
          }
          return false;
        },
      },
      handleKeyDown: (_view, event) => {
        if (
          (event.key === "Enter" || event.key === " ") &&
          (event.target as HTMLElement | null)?.closest("span[data-spoiler]")
        ) {
          event.preventDefault();
          const el = (event.target as HTMLElement).closest("span[data-spoiler]") as HTMLElement;
          const revealed = el.classList.toggle("revealed");
          el.setAttribute("aria-expanded", revealed ? "true" : "false");
          return true;
        }
        if (entityReferenceMenuOpen) {
          if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            event.preventDefault();
            entityMentionMenu?.moveActive(event.key === "ArrowDown" ? 1 : -1);
            return true;
          }
          if (event.key === "Enter" || event.key === "Tab") {
            event.preventDefault();
            if (!entityMentionMenu?.confirmActive()) openEntityReferenceDialog();
            return true;
          }
          if (event.key === "Escape") {
            event.preventDefault();
            cancelEntityReference();
            return true;
          }
        }
        if (event.key === "Backspace" || event.key === "Delete") {
          const { from, to } = editorState?.state.selection ?? { from: 0, to: 0 };
          const range = entityReferenceRangeForSelection(from, to);
          if (range && editorState && from === to && from === range.to) {
            event.preventDefault();
            editorState.chain().focus().deleteRange(range).run();
            entityReferenceEdit = null;
            return true;
          }
        }
        return false;
      },
    },
    onUpdate: () => scheduleChange(),
    onBlur: () => {
      // A blur that Svelte's DOM removal dispatches inside a reactive update must not call
      // onChange: the parent may already show another entity. The debounce timer keeps running,
      // and cleanup cancels it when the editor is destroyed.
      if (!insideReactiveUpdate()) flushPendingChanges();
    },
    onTransaction: (props) => {
      if (props.transaction.getMeta("focus") || props.transaction.getMeta("blur")) {
        untrack(() => syncEditorTransaction(props));
      } else {
        syncEditorTransaction(props);
      }
    },
  });
  editorState = editor;
  currentMarkdown = markdownFromEditorHtml(editorHtml(editor));
  editorText = editorPlainText(editor);
  resolveMissingEntityNames();
  const preventLinkNavigationCapture = (event: MouseEvent) => {
    const anchor = getExternalLinkAnchor(event.target);
    if (anchor) event.preventDefault();
  };
  const preventWindowLinkClickCapture = (event: MouseEvent) => {
    const anchor = getExternalLinkAnchor(event.target);
    if (anchor && editorElement.contains(anchor as Node)) event.preventDefault();
  };
  const nativeHistory = (event: Event) => {
    if (!editor?.isEditable || !editor.view.dom.contains(event.target as Node) || editor.view.dom.closest("[inert]"))
      return;
    const command: unknown = (event as CustomEvent).detail;
    if (command !== "undo" && command !== "redo") return;
    event.preventDefault();
    editor.commands[command]();
  };
  editorElement.addEventListener("daena-history", nativeHistory);
  editorElement.addEventListener("click", preventLinkNavigationCapture, true);
  editorElement.addEventListener("auxclick", preventLinkNavigationCapture, true);
  window.addEventListener("click", preventWindowLinkClickCapture, true);
  window.addEventListener("auxclick", preventWindowLinkClickCapture, true);
  const initialTextFrame = requestAnimationFrame(() => {
    editorText = editor ? editorPlainText(editor) : "";
  });

  return () => {
    // Parents flush explicitly before unmounting or navigating (the shell does this in
    // flushAutoSave). A destroy-time flush could deliver into a parent whose context has
    // already moved on, so a pending debounced edit is dropped here.
    cancelPendingChange();
    window.removeEventListener("keydown", handleFullscreenKeydown);
    window.removeEventListener("mousedown", handleLinkPopoverOutside);
    window.removeEventListener("mousedown", handleEntityReferenceMenuOutside);
    window.removeEventListener("mousedown", handleImagePopoverOutside);
    window.removeEventListener("resize", hideLinkPopover);
    window.removeEventListener("resize", handleImageResize);
    window.removeEventListener("click", preventWindowLinkClickCapture, true);
    window.removeEventListener("auxclick", preventWindowLinkClickCapture, true);
    editorElement.removeEventListener("daena-history", nativeHistory);
    editorElement.removeEventListener("click", preventLinkNavigationCapture, true);
    editorElement.removeEventListener("auxclick", preventLinkNavigationCapture, true);
    cancelAnimationFrame(initialTextFrame);
    cancelEntityReferenceHide();
    entityReferenceDismissOff?.();
    editor?.destroy();
    // Deferred callbacks (tick().then, handlers) read these; they must not reach a destroyed editor.
    editor = null;
    editorState = null;
  };
});

$: if (editor && !editor.isFocused && !aiRequestRange && value !== currentMarkdown) {
  cancelPendingChange();
  const nextHtml = editorHtmlFromMarkdown(value);
  if (nextHtml !== editorHtml(editor))
    editor.commands.setContent(nextHtml, { emitUpdate: false, parseOptions: { preserveWhitespace: true } });
  currentMarkdown = markdownFromEditorHtml(editorHtml(editor));
  editorText = editorPlainText(editor);
}
$: if (editor && entities && referenceLabels) {
  // live update auto references when entity names change
  tick().then(() => {
    // Patch labels in the current document so a pending edit and its undo history survive.
    if (editor && !aiRequestRange) updateAutoEntityReferences();
  });
}
$: if (editor) editor.view.dom.setAttribute("aria-label", $ui("Document editor"));

$: if (editor && editor.isEditable !== editable) {
  // Tiptap otherwise emits an update when a reload makes the editor read-only.
  // Writing would mistake the previous revision for an unsent edit.
  editor.setEditable(editable, false);
  if (editable) clearAiRequest();
}
$: inTable = editorState?.isActive("table") ?? false;
</script>

<div class="editor-shell" class:embedded>
  <div class="editor-toolbar" role="toolbar" aria-label={$messages.editor.formattingTools}>
    <div class="editor-toolbar-tools">
      <div class="toolbar-group" aria-label={$messages.editor.textFormatting}>
        <button
          type="button"
          title={$ui("{0} (⌘/Ctrl + B)", $messages.editor.bold)}
          aria-label={$messages.editor.bold}
          aria-pressed={editorState?.isActive("bold") ?? false}
          class:active={editorState?.isActive("bold")}
          onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleBold().run())}
          ><BoldIcon size={14} strokeWidth={1.8} /></button>
        <button
          type="button"
          title={$ui("{0} (⌘/Ctrl + I)", $messages.editor.italic)}
          aria-label={$messages.editor.italic}
          aria-pressed={editorState?.isActive("italic") ?? false}
          class:active={editorState?.isActive("italic")}
          onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleItalic().run())}
          ><ItalicIcon size={14} strokeWidth={1.8} /></button>
        <button
          type="button"
          title={$ui("{0} (⌘/Ctrl + U)", $messages.editor.underline)}
          aria-label={$messages.editor.underline}
          aria-pressed={editorState?.isActive("underline") ?? false}
          class:active={editorState?.isActive("underline")}
          onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleUnderline().run())}
          ><UnderlineIcon size={14} strokeWidth={1.8} /></button>
      </div>
      <div class="toolbar-group" aria-label={$messages.editor.linksAndMedia}>
        <button
          type="button"
          title={$messages.editor.link}
          aria-label={$messages.editor.link}
          aria-pressed={editorState?.isActive("link") ?? false}
          class:active={editorState?.isActive("link")}
          onclick={setLink}><LinkIcon size={14} strokeWidth={1.8} /></button>
        <button
          type="button"
          title={`${$messages.editor.linkLore} (@)`}
          aria-label={$messages.editor.linkLore}
          onclick={() => {
            if (!editorState || !editor) return;
            const { from, to, empty } = editor.state.selection;
            if (!empty) {
              const selectedText = editor.state.doc.textBetween(from, to, " ");
              if (selectedText.trim()) {
                openEntityMentionForRange({ from, to }, selectedText.trim(), true);
                return;
              }
            }
            explicitMentionStart = from;
            entityReferenceSuppressedRange = null;
            editorState.chain().focus().insertContent("@").run();
          }}><AtSign size={14} strokeWidth={1.8} /></button>
      </div>
    </div>
    <div class="editor-toolbar-actions">
      {#if aiEnabled}
        <div class="ai-toolbar-menu-control">
          <button
            class="ai-toolbar-button"
            type="button"
            title={$messages.editor.askAi}
            aria-label={$messages.editor.askAi}
            aria-haspopup="menu"
            aria-expanded={aiMenuOpen}
            disabled={!editable}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => (aiMenuOpen = !aiMenuOpen)}><SparklesIcon size={14} strokeWidth={1.8} /></button>
          {#if aiMenuOpen}
            <div class="ai-toolbar-menu" role="menu" aria-label={$messages.editor.askAi}>
              {#each editorAiTemplates() as template}
                <button
                  type="button"
                  role="menuitem"
                  disabled={template.requiresSelection && !selectionText.trim()}
                  onmousedown={(event) => event.preventDefault()}
                  onclick={() => requestAi(template.id)}
                  >{promptDisplayName(editorAiTemplates(), template, $ui)}</button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <button
        class="search-toggle"
        type="button"
        title={$ui("{0} (⌘/Ctrl + F)", $messages.editor.findReplace)}
        aria-label={$messages.editor.findReplace}
        aria-pressed={searchOpen}
        class:active={searchOpen}
        onclick={() => (searchOpen ? closeSearch() : openSearch(false))}
        ><SearchIcon size={14} strokeWidth={1.8} /></button>
      <button
        class="fullscreen-toggle"
        type="button"
        title={isFullscreen ? $ui("{0} (Esc)", $messages.editor.exitFullscreen) : $messages.editor.openFullscreen}
        aria-label={isFullscreen ? $messages.editor.exitFullscreen : $messages.editor.openFullscreen}
        aria-pressed={isFullscreen}
        onclick={toggleFullscreen}
        >{#if isFullscreen}<Minimize2 size={14} strokeWidth={1.8} />{:else}<Maximize2
            size={14}
            strokeWidth={1.8} />{/if}</button>
      <button
        type="button"
        bind:this={moreButton}
        aria-expanded={moreOpen}
        class:active={moreOpen}
        onclick={() => {
          moreButton.focus();
          moreOpen = !moreOpen;
        }}>
        {$ui("More")}</button>
    </div>
    {#if moreOpen}
      <div class="more-tools">
        <div class="toolbar-group toolbar-history" aria-label={$messages.editor.history}>
          <button
            class="history-button"
            type="button"
            title={$ui("{0} (⌘/Ctrl + Z)", $messages.editor.undo)}
            aria-label={$messages.editor.undo}
            disabled={!editorState?.can().undo()}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().undo().run())}
            ><Undo2 size={14} strokeWidth={1.8} /></button>
          <button
            class="history-button"
            type="button"
            title={$ui("{0} (⌘/Ctrl + Shift + Z)", $messages.editor.redo)}
            aria-label={$messages.editor.redo}
            disabled={!editorState?.can().redo()}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().redo().run())}
            ><Redo2 size={14} strokeWidth={1.8} /></button>
        </div>

        <div class="toolbar-group">
          <label class="sr-only" for="block-style">{$messages.editor.textStyle}</label>
          <select
            id="block-style"
            class="style-select"
            aria-label={$messages.editor.textStyle}
            value={blockStyle()}
            onchange={changeBlockStyle}>
            <option value="paragraph">{$messages.editor.normalText}</option>
            <option value="heading-1">{$messages.editor.heading1}</option>
            <option value="heading-2">{$messages.editor.heading2}</option>
            <option value="heading-3">{$messages.editor.heading3}</option>
            <option value="blockquote">{$messages.editor.quote}</option>
            <option value="codeBlock">{$messages.editor.codeBlock}</option>
          </select>
        </div>

        <div class="toolbar-group" aria-label={$ui("Additional formatting")}>
          <button
            type="button"
            title={$messages.editor.strikethrough}
            aria-label={$messages.editor.strikethrough}
            aria-pressed={editorState?.isActive("strike") ?? false}
            class:active={editorState?.isActive("strike")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleStrike().run())}
            ><StrikethroughIcon size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.spoilerHint}
            aria-label={$messages.editor.spoiler}
            aria-pressed={editorState?.isActive("spoiler") ?? false}
            class:active={editorState?.isActive("spoiler")}
            onclick={() => run((currentEditor) => (currentEditor.chain().focus() as any).toggleSpoiler().run())}
            ><EyeOff size={14} strokeWidth={1.8} /></button>
          <label
            class="color-control"
            class:active={editorState?.isActive("textColor")}
            title={$messages.editor.textColorHint}>
            <Palette size={14} strokeWidth={1.8} />
            <span class="color-swatch" style={`background: ${currentTextColor()}`}></span>
            <input
              type="color"
              aria-label={$messages.editor.textColor}
              value={currentTextColor()}
              disabled={!editable}
              oninput={(event) => applyTextColor(event.currentTarget.value)}
              oncontextmenu={(event) => {
                event.preventDefault();
                clearTextColor();
              }} />
          </label>
        </div>
        {#if effectiveAssets}
          <button
            type="button"
            title={$messages.editor.insertImage}
            aria-label={$messages.editor.insertImage}
            disabled={!editable}
            onclick={openInsertAsset}><ImageIcon size={14} strokeWidth={1.8} /></button>
        {/if}
        <div class="toolbar-group" aria-label={$messages.editor.textDirection}>
          <button
            type="button"
            title={$messages.editor.leftToRightHint}
            aria-label={$messages.editor.leftToRight}
            aria-pressed={isDirection("ltr")}
            class:active={isDirection("ltr")}
            onclick={() =>
              run((currentEditor) =>
                isDirection("ltr")
                  ? (currentEditor.chain().focus() as any).unsetTextDirection().run()
                  : (currentEditor.chain().focus() as any).setTextDirection("ltr").run(),
              )}><ArrowRightToLine size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.rightToLeftHint}
            aria-label={$messages.editor.rightToLeft}
            aria-pressed={isDirection("rtl")}
            class:active={isDirection("rtl")}
            onclick={() =>
              run((currentEditor) =>
                isDirection("rtl")
                  ? (currentEditor.chain().focus() as any).unsetTextDirection().run()
                  : (currentEditor.chain().focus() as any).setTextDirection("rtl").run(),
              )}><ArrowLeftToLine size={14} strokeWidth={1.8} /></button>
        </div>
        <div class="toolbar-group" aria-label={$messages.editor.textAlignment}>
          <button
            type="button"
            title={$messages.editor.alignLeft}
            aria-label={$messages.editor.alignLeft}
            aria-pressed={isAligned("left")}
            class:active={isAligned("left")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().setTextAlign("left").run())}
            ><TextAlignStart size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.alignCenter}
            aria-label={$messages.editor.alignCenter}
            aria-pressed={isAligned("center")}
            class:active={isAligned("center")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().setTextAlign("center").run())}
            ><TextAlignCenter size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.alignRight}
            aria-label={$messages.editor.alignRight}
            aria-pressed={isAligned("right")}
            class:active={isAligned("right")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().setTextAlign("right").run())}
            ><TextAlignEnd size={14} strokeWidth={1.8} /></button>
        </div>

        <div class="toolbar-group" aria-label={$messages.editor.listsAndBlocks}>
          <button
            type="button"
            title={$messages.editor.bulletedList}
            aria-label={$messages.editor.bulletedList}
            aria-pressed={editorState?.isActive("bulletList") ?? false}
            class:active={editorState?.isActive("bulletList")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleBulletList().run())}
            ><List size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.numberedList}
            aria-label={$messages.editor.numberedList}
            aria-pressed={editorState?.isActive("orderedList") ?? false}
            class:active={editorState?.isActive("orderedList")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleOrderedList().run())}
            ><ListOrdered size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.quote}
            aria-label={$messages.editor.quote}
            aria-pressed={editorState?.isActive("blockquote") ?? false}
            class:active={editorState?.isActive("blockquote")}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().toggleBlockquote().run())}
            ><QuoteIcon size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.horizontalRule}
            aria-label={$messages.editor.horizontalRule}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().setHorizontalRule().run())}
            ><SeparatorHorizontal size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.insertTable}
            aria-label={$messages.editor.insertTable}
            aria-pressed={inTable}
            class:active={inTable}
            disabled={!editable}
            onclick={openInsertTable}><TableIcon size={14} strokeWidth={1.8} /></button>
          <button
            type="button"
            title={$messages.editor.clearFormatting}
            aria-label={$messages.editor.clearFormatting}
            onclick={() => run((currentEditor) => currentEditor.chain().focus().clearNodes().unsetAllMarks().run())}
            ><Eraser size={14} strokeWidth={1.8} /></button>
        </div>
        {#if inTable}
          <div class="toolbar-group" aria-label={$messages.editor.table}>
            <button
              type="button"
              title={$messages.editor.addRow}
              aria-label={$messages.editor.addRow}
              disabled={!editable || !editorState?.can().addRowAfter()}
              onclick={() => runTableCommand((currentEditor) => currentEditor.chain().focus().addRowAfter().run())}
              ><BetweenHorizontalEnd size={14} strokeWidth={1.8} /></button>
            <button
              type="button"
              title={$messages.editor.deleteRow}
              aria-label={$messages.editor.deleteRow}
              disabled={!editable || !editorState?.can().deleteRow()}
              onclick={() => runTableCommand((currentEditor) => currentEditor.chain().focus().deleteRow().run())}
              ><BetweenHorizontalStart size={14} strokeWidth={1.8} /></button>
            <button
              type="button"
              title={$messages.editor.addColumn}
              aria-label={$messages.editor.addColumn}
              disabled={!editable || !editorState?.can().addColumnAfter()}
              onclick={() => runTableCommand((currentEditor) => currentEditor.chain().focus().addColumnAfter().run())}
              ><BetweenVerticalEnd size={14} strokeWidth={1.8} /></button>
            <button
              type="button"
              title={$messages.editor.deleteColumn}
              aria-label={$messages.editor.deleteColumn}
              disabled={!editable || !editorState?.can().deleteColumn()}
              onclick={() => runTableCommand((currentEditor) => currentEditor.chain().focus().deleteColumn().run())}
              ><BetweenVerticalStart size={14} strokeWidth={1.8} /></button>
            <button
              type="button"
              title={$messages.editor.deleteTable}
              aria-label={$messages.editor.deleteTable}
              disabled={!editable || !editorState?.can().deleteTable()}
              onclick={() => runTableCommand((currentEditor) => currentEditor.chain().focus().deleteTable().run())}
              ><Trash2 size={14} strokeWidth={1.8} /></button>
          </div>
        {/if}
      </div>
    {/if}
  </div>
  {#if searchOpen}
    <div class="search-bar" role="search" aria-label={$messages.editor.findReplace}>
      <div class="search-row">
        <div class="search-input-group">
          <SearchIcon size={12} strokeWidth={1.8} class="search-input-icon" />
          <input
            bind:this={searchInputEl}
            type="text"
            placeholder={$messages.editor.find}
            aria-label={$messages.editor.find}
            bind:value={searchQuery}
            oninput={dispatchSearch}
            onkeydown={handleSearchKeydown} />
          <div class="search-inline-options">
            <button
              type="button"
              class="search-inline-btn"
              title={$ui("{0} (Aa)", $messages.editor.matchCase)}
              aria-label={$messages.editor.matchCase}
              aria-pressed={searchCaseSensitive}
              class:active={searchCaseSensitive}
              onclick={() => {
                searchCaseSensitive = !searchCaseSensitive;
                dispatchSearch();
              }}>{$ui("Aa")}</button>
            <button
              type="button"
              class="search-inline-btn search-whole-word"
              title={$messages.editor.wholeWord}
              aria-label={$messages.editor.wholeWord}
              aria-pressed={searchWholeWord}
              class:active={searchWholeWord}
              onclick={() => {
                searchWholeWord = !searchWholeWord;
                dispatchSearch();
              }}>{$ui("wd")}</button>
            <button
              type="button"
              class="search-inline-btn"
              title={$messages.editor.regex}
              aria-label={$messages.editor.regex}
              aria-pressed={searchUseRegex}
              class:active={searchUseRegex}
              onclick={() => {
                searchUseRegex = !searchUseRegex;
                dispatchSearch();
              }}>.*</button>
          </div>
        </div>
        <button
          type="button"
          class="search-icon-btn"
          title={searchReplaceOpen
            ? $messages.editor.hideReplace
            : $ui("{0} (Ctrl+H or ⌘⌥F)", $messages.editor.showReplace)}
          aria-label={$messages.editor.toggleReplace}
          aria-pressed={searchReplaceOpen}
          class:active={searchReplaceOpen}
          onclick={() => {
            searchReplaceOpen = !searchReplaceOpen;
            tick().then(() => (searchReplaceOpen ? replaceInputEl?.focus() : searchInputEl?.focus()));
          }}><ReplaceIcon size={14} strokeWidth={1.8} /></button>
        <div class="search-nav-group">
          <button
            type="button"
            class="search-nav"
            title={$messages.editor.previousMatchHint}
            aria-label={$messages.editor.previousMatch}
            disabled={!searchMatchCount}
            onclick={() => goSearch(-1)}>‹</button>
          <button
            type="button"
            class="search-nav"
            title={$messages.editor.nextMatchHint}
            aria-label={$messages.editor.nextMatch}
            disabled={!searchMatchCount}
            onclick={() => goSearch(1)}>›</button>
          <span class="search-count"
            >{searchQuery ? `${searchMatchCount ? searchActiveIndex + 1 : 0}/${searchMatchCount}` : "0/0"}</span>
        </div>
        <button
          type="button"
          class="search-close"
          title={$messages.editor.closeSearchHint}
          aria-label={$messages.editor.closeSearch}
          onclick={closeSearch}><XIcon size={14} strokeWidth={1.8} /></button>
      </div>
      {#if searchReplaceOpen}
        <div class="search-row replace-row">
          <div class="search-input-group">
            <ReplaceIcon size={12} strokeWidth={1.8} class="search-input-icon" />
            <input
              bind:this={replaceInputEl}
              type="text"
              placeholder={$messages.editor.replace}
              aria-label={$messages.editor.replace}
              bind:value={replaceQuery}
              onkeydown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  replaceOne();
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  closeSearch();
                }
              }} />
          </div>
          <button
            type="button"
            class="search-action"
            disabled={!searchMatchCount || activeMatchProtected}
            onclick={replaceOne}>{$messages.editor.replace}</button>
          <button
            type="button"
            class="search-action"
            disabled={searchMatchCount === protectedMatchCount}
            onclick={replaceAll}>{$messages.editor.all}</button>
          {#if protectedMatchCount}
            <small role="status"
              >{protectedMatchCount === 1
                ? $ui("{0} linked match skipped", protectedMatchCount)
                : $ui("{0} linked matches skipped", protectedMatchCount)}</small>
          {/if}
        </div>
      {/if}
    </div>
  {/if}

  <div
    class="editor-content"
    class:is-empty={editorState?.isEmpty}
    data-placeholder={placeholder}
    role="presentation"
    bind:this={editorElement}
    onmousedown={focusEditorSurface}
    onfocusout={handleEntityReferenceFocusOut}>
  </div>
  <EntityMentionMenu
    bind:this={entityMentionMenu}
    open={entityReferenceMenuOpen}
    query={entityReferenceQuery}
    top={entityReferenceMenuPosition.top}
    left={entityReferenceMenuPosition.left}
    search={effectiveSearchEntities ?? (async () => ({ items: [], total: 0, offset: 0, limit: 8, hasMore: false }))}
    excludeIds={entityId ? [entityId] : []}
    keepLabel={entityReferenceKeepLabel}
    onSelect={(entity) => insertEntityReference(entity, entity.name)}
    onBrowse={openEntityReferenceDialog}
    onWebUrl={openWebUrlFromMention} />
  {#if entityReferenceEdit && !entityReferenceDialogOpen}
    <div
      class="entity-reference-popover"
      role="group"
      aria-label={$ui("Entity reference actions")}
      bind:this={entityReferencePopoverEl}
      style={`top: ${entityReferenceEdit.top}px; left: ${entityReferenceEdit.left}px;`}
      onmouseenter={cancelEntityReferenceHide}
      onmouseleave={scheduleEntityReferenceHide}
      onfocusout={handleEntityReferenceFocusOut}>
      {#if effectiveHost?.openEntity}
        <button
          type="button"
          class="entity-reference-open"
          onmousedown={(event) => event.preventDefault()}
          onclick={openEntityReferenceFromPopover}>{$ui("Open")}</button>
        <button
          type="button"
          class="entity-reference-open"
          onmousedown={(event) => event.preventDefault()}
          onclick={openEntityReferenceInNewTab}>{$ui("Open in new tab")}</button>
      {/if}
      <button
        type="button"
        class="entity-reference-edit"
        onmousedown={(event) => event.preventDefault()}
        onclick={openEntityReferenceEditor}>{$ui("Edit reference")}</button>
    </div>
  {/if}
  {#if linkPopover && !linkDialogOpen}
    <div
      use:portal
      class="link-popover"
      bind:this={linkPopoverEl}
      style={`top: ${linkPopover.top}px; left: ${linkPopover.left}px;`}
      role="dialog"
      aria-label={$ui("Link actions")}>
      <div class="link-popover-url" title={linkPopover.href}>{linkPopover.href}</div>
      <div class="link-popover-actions">
        <button
          type="button"
          class="link-popover-btn"
          onmousedown={(event) => event.preventDefault()}
          onclick={openLinkExternal}>{$ui("Open")}</button>
        <button
          type="button"
          class="link-popover-btn primary"
          onmousedown={(event) => event.preventDefault()}
          onclick={editLinkFromPopover}>{$ui("Edit")}</button>
        <button
          type="button"
          class="link-popover-btn danger"
          onmousedown={(event) => event.preventDefault()}
          onclick={unlinkFromPopover}>{$ui("Unlink")}</button>
      </div>
      <button
        type="button"
        class="link-popover-close"
        aria-label={$ui("Close link popover")}
        onmousedown={(event) => event.preventDefault()}
        onclick={hideLinkPopover}><XIcon size={12} strokeWidth={1.8} /></button>
    </div>
  {/if}
  {#if imagePopover}
    <div
      use:portal
      class="image-popover image-popover--compact"
      bind:this={imagePopoverEl}
      style={`top: ${imagePopover.top}px; left: ${imagePopover.left}px;`}
      role="dialog"
      aria-label={$ui("Image actions")}
      aria-modal="false">
      <div class="image-popover-header">
        <strong>{$ui("Image")}</strong>
        <button
          type="button"
          class="image-popover-close"
          aria-label={$ui("Close")}
          onmousedown={(event) => event.preventDefault()}
          onclick={hideImagePopover}><XIcon size={12} strokeWidth={1.8} /></button>
      </div>
      {#if imageDraftAlt}
        <div class="image-popover-alt" title={imageDraftAlt}>{imageDraftAlt}</div>
      {/if}
      <div class="image-compact-actions">
        {#if effectiveAssets}
          <button
            type="button"
            class="image-compact-btn primary"
            onmousedown={(event) => event.preventDefault()}
            onclick={replaceImage}>{$ui("Edit…")}</button>
        {/if}
        <button
          type="button"
          class="image-compact-btn danger"
          onmousedown={(event) => event.preventDefault()}
          onclick={removeImage}>{$ui("Remove")}</button>
      </div>
      <div class="image-align-row compact">
        <button
          type="button"
          title={$messages.editor.alignLeft}
          aria-label={$messages.editor.alignLeft}
          aria-pressed={isAligned("left")}
          class:active={isAligned("left")}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => alignImage("left")}><TextAlignStart size={14} strokeWidth={1.8} /></button>
        <button
          type="button"
          title={$messages.editor.alignCenter}
          aria-label={$messages.editor.alignCenter}
          aria-pressed={isAligned("center")}
          class:active={isAligned("center")}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => alignImage("center")}><TextAlignCenter size={14} strokeWidth={1.8} /></button>
        <button
          type="button"
          title={$messages.editor.alignRight}
          aria-label={$messages.editor.alignRight}
          aria-pressed={isAligned("right")}
          class:active={isAligned("right")}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => alignImage("right")}><TextAlignEnd size={14} strokeWidth={1.8} /></button>
      </div>
    </div>
  {/if}

  <div class="editor-statusbar">
    <span>{$messages.editor.words(wordCountValue)}</span>
    <span class="status-separator">·</span>
    <span>{$messages.editor.characters(characterCountValue)}</span>
    <span class="status-spacer"></span>
    <span class="editor-mode">{$ui("Markdown")}</span>
  </div>
  <EntityReferenceDialog
    open={entityReferenceDialogOpen}
    search={effectiveSearchEntities ?? (async () => ({ items: [], total: 0, offset: 0, limit: 20, hasMore: false }))}
    {entities}
    initialQuery={entityReferenceDialogMode === "insert" ? entityReferenceQuery : ""}
    initialSelectedId={entityReferenceDialogMode === "edit" ? (entityReferenceEdit?.entityId ?? "") : ""}
    initialLabel={entityReferenceDialogMode === "edit"
      ? (entityReferenceEdit?.label ?? "")
      : entityReferenceKeepLabel
        ? entityReferenceQuery
        : ""}
    initialIsCustom={entityReferenceDialogMode === "edit"
      ? (entityReferenceEdit?.isCustom ?? false)
      : entityReferenceKeepLabel}
    onInsert={saveEntityReference}
    onCancel={cancelEntityReference} />
  <LinkDialog
    open={linkDialogOpen}
    initialText={linkDialogInitialText}
    initialUrl={linkDialogInitialUrl}
    hasSelection={linkDialogHasSelection}
    onConfirm={confirmLink}
    onCancel={cancelLink}
    onRemove={linkDialogInitialUrl ? removeLink : null} />
  {#if effectiveAssets}
    <InsertAssetDialog
      assets={effectiveAssets}
      open={insertAssetOpen}
      {entityId}
      {entities}
      {defaultNamespace}
      mode={imageReplaceMode ? "replace" : "insert"}
      initialAlt={imageReplaceMode && imagePopover ? imageDraftAlt : ""}
      initialTitle={imageReplaceMode && imagePopover ? imageDraftTitle : ""}
      initialWidth={imageReplaceMode && imagePopover ? imageDraftWidth : ""}
      initialHeight={imageReplaceMode && imagePopover ? imageDraftHeight : ""}
      initialSrc={imageReplaceMode && imagePopover ? imagePopover.src : ""}
      initialAlign={insertAssetInitialAlign}
      onInsert={handleInsertAsset}
      onCancel={cancelInsertAsset} />
  {/if}
  <TableInsertDialog open={tableInsertOpen} onConfirm={confirmInsertTable} onCancel={cancelInsertTable} />
</div>

<style>
.editor-shell {
  position: relative;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  grid-template-rows: auto auto minmax(390px, 1fr) auto;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: var(--shadow-sm, 0 2px 8px rgba(38, 42, 33, 0.05));
}
.editor-toolbar {
  container: formatting / inline-size;
  grid-row: 1;
  position: relative;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: start;
  gap: 6px;
  min-height: 48px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--line);
  background: var(--surface-muted);
  overflow: visible;
}
.more-tools {
  grid-column: 1 / -1;
  max-height: 24vh;
  overflow: auto;
}
.editor-toolbar-tools,
.more-tools {
  display: flex;
  align-items: center;
  align-content: flex-start;
  gap: 5px;
  min-width: 0;
  flex-wrap: wrap;
}
.editor-toolbar-actions {
  position: relative;
  z-index: 3;
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 1px;
  min-height: 36px;
  padding: 1px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
}
.toolbar-group {
  display: inline-flex;
  align-items: center;
  gap: 1px;
  min-height: 36px;
  padding: 1px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  flex: 0 0 auto;
}
.editor-toolbar button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 32px;
  height: 32px;
  padding: 0 8px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-soft);
  font: 500 13px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.editor-toolbar button:hover,
.editor-toolbar button:focus-visible,
.editor-toolbar button.active {
  border-color: var(--action-bg);
  background: var(--action-bg);
  color: var(--action-ink);
}
.editor-toolbar button:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 1px;
}
.editor-toolbar button:disabled {
  color: var(--ink-faint);
  cursor: not-allowed;
  opacity: 0.65;
}
.editor-toolbar button:disabled:hover {
  border-color: transparent;
  background: transparent;
}
.entity-reference-popover {
  position: fixed;
  z-index: 75;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.entity-reference-open,
.entity-reference-edit {
  min-height: 28px;
  padding: 0 8px;
  border: 1px solid var(--theme-warning-border, #d3c0a9);
  border-radius: 6px;
  background: var(--surface);
  color: var(--accent-dark);
  box-shadow: 0 6px 16px rgba(38, 42, 33, 0.14);
  font: 700 11px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.entity-reference-open:hover,
.entity-reference-open:focus-visible,
.entity-reference-edit:hover,
.entity-reference-edit:focus-visible {
  border-color: var(--accent);
  background: var(--accent-bg);
  outline: 0;
}
.link-popover {
  position: fixed;
  z-index: 76;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  max-width: min(380px, calc(100vw - 16px));
  min-height: 36px;
  padding: 6px 8px 6px 12px;
  border: 1px solid var(--theme-warning-border, #d3c0a9);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 10px 24px rgba(48, 45, 38, 0.18);
}
.link-popover-url {
  flex: 1 1 auto;
  min-width: 0;
  max-width: 200px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--accent-dark);
  font: 500 12px/1 var(--font-body, system-ui, sans-serif);
  text-decoration: underline;
  text-underline-offset: 2px;
}
.link-popover-actions {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex: 0 0 auto;
}
.link-popover-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 26px;
  padding: 0 8px;
  border: 1px solid var(--theme-warning-border, #d3c0a9);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink-soft);
  font: 600 11px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.link-popover-btn:hover,
.link-popover-btn:focus-visible {
  border-color: var(--accent);
  background: var(--surface-muted);
  color: var(--ink);
  outline: 0;
}
.link-popover-btn.primary {
  border-color: var(--accent-dark);
  background: var(--accent-dark);
  color: #fff;
}
.link-popover-btn.primary:hover {
  filter: brightness(1.06);
}
.link-popover-btn.danger {
  border-color: transparent;
  color: var(--danger);
}
.link-popover-btn.danger:hover {
  border-color: var(--theme-danger-border, #e8c0b8);
  background: var(--theme-danger-bg, #fdf0ed);
  color: var(--theme-danger-text, #8a3a2f);
}
.link-popover-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  flex: 0 0 auto;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--ink-faint);
  cursor: pointer;
}
.link-popover-close:hover,
.link-popover-close:focus-visible {
  background: var(--surface-muted);
  color: var(--ink);
  outline: 0;
}
.image-popover {
  position: fixed;
  z-index: 76;
  display: grid;
  gap: 10px;
  max-width: min(380px, calc(100vw - 16px));
  min-width: 320px;
  padding: 12px;
  border: 1px solid var(--theme-warning-border, #d3c0a9);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 12px 28px rgba(48, 45, 38, 0.18);
}
.image-popover--compact {
  min-width: 220px;
  max-width: 260px;
  gap: 8px;
  padding: 10px;
}
.image-popover-alt {
  font: 500 11px/1.4 var(--font-body, system-ui, sans-serif);
  color: var(--ink-soft);
  background: var(--canvas);
  border: 1px solid var(--line);
  border-radius: 6px;
  padding: 6px 8px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.image-compact-actions {
  display: flex;
  gap: 6px;
}
.image-compact-btn {
  flex: 1;
  min-height: 28px;
  padding: 0 10px;
  border-radius: 6px;
  font: 700 11px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-soft);
}
.image-compact-btn.primary {
  border-color: var(--accent-dark);
  background: var(--accent-dark);
  color: #fff;
}
.image-compact-btn.danger {
  border-color: transparent;
  color: var(--danger);
}
.image-compact-btn:hover,
.image-compact-btn:focus-visible {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--accent-bg);
  outline: 0;
}
.image-compact-btn.primary:hover {
  filter: brightness(1.06);
}
.image-compact-btn.danger:hover {
  border-color: var(--theme-danger-border, #e8c0b8);
  background: var(--theme-danger-bg, #fdf0ed);
}
.image-align-row.compact {
  justify-content: center;
}
.image-popover-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font: 700 12px/1 var(--font-body, system-ui, sans-serif);
  color: var(--ink);
}
.image-popover-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--ink-faint);
  cursor: pointer;
}
.image-popover-close:hover,
.image-popover-close:focus-visible {
  background: var(--surface-muted);
  color: var(--ink);
  outline: 0;
}
.image-align-row {
  display: inline-flex;
  gap: 4px;
}
.image-align-row button {
  min-width: 28px;
  height: 28px;
  padding: 0 6px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink-soft);
  cursor: pointer;
}
.image-align-row button:hover,
.image-align-row button:focus-visible {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--accent-bg);
  outline: 0;
}
.image-align-row button.active {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.editor-toolbar button.ai-toolbar-button {
  color: var(--accent-dark);
  font-size: 17px;
}
.editor-toolbar button.ai-toolbar-button:not(:disabled) {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--theme-warning-bg, #f8efe3);
}
.editor-toolbar button.ai-toolbar-button:not(:disabled):hover {
  background: var(--accent-bg);
}
.ai-toolbar-menu {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 20;
  display: grid;
  min-width: 174px;
  padding: 5px;
  border: 1px solid var(--theme-warning-border, #d8cdbd);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: 0 10px 24px rgba(48, 45, 38, 0.16);
}
.ai-toolbar-menu button {
  justify-content: flex-start;
  width: 100%;
  min-width: 0;
  height: 30px;
  padding: 0 9px;
  border: 0;
  border-radius: 5px;
  color: var(--ink-soft);
  font-size: 11px;
  text-align: left;
}
.ai-toolbar-menu button:hover,
.ai-toolbar-menu button:focus-visible {
  border-color: transparent;
  background: var(--surface-muted);
  color: var(--ink);
  outline: 0;
}
.ai-toolbar-menu button:disabled {
  color: var(--ink-faint);
  cursor: not-allowed;
  opacity: 0.55;
}
.toolbar-group.toolbar-history {
  gap: 2px;
}
.editor-toolbar button.history-button {
  width: 32px;
  min-width: 32px;
  padding: 0;
  font-family: "Apple Symbols", "Segoe UI Symbol", sans-serif;
  font-size: 17px;
  font-weight: 400;
  line-height: 1;
}
.fullscreen-toggle {
  flex: 0 0 32px;
  font-size: 16px !important;
}
.color-control {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 32px;
  height: 32px;
  padding: 0 8px;
  border: 1px solid transparent;
  border-radius: 6px;
  color: var(--ink-soft);
  cursor: pointer;
}
.color-control:hover,
.color-control:focus-within,
.color-control.active {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.color-control input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  padding: 0;
  border: 0;
  opacity: 0;
  cursor: pointer;
}
.color-control input:disabled {
  cursor: not-allowed;
}
.color-swatch {
  position: absolute;
  right: 7px;
  bottom: 6px;
  left: 7px;
  height: 3px;
  border-radius: 1px;
  pointer-events: none;
}
.style-select {
  height: 32px;
  min-width: 92px;
  padding: 0 6px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-soft);
  font: 500 11px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.style-select:hover,
.style-select:focus-visible {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--surface);
  outline: 0;
}
.editor-content {
  grid-row: 3;
  position: relative;
  min-width: 0;
  padding: 24px 26px 36px;
  color: var(--ink);
  background: var(--canvas);
  font: 400 16px/1.7 var(--font-body, ui-sans-serif, system-ui, sans-serif);
  outline: 0;
  cursor: text;
}
.editor-shell:focus-within {
  border-color: var(--theme-warning-border, #d3c0a9);
}
.editor-content :global(.ProseMirror) {
  min-height: 100%;
  outline: 0;
}
.editor-content :global(.ProseMirror:focus),
.editor-content :global(.ProseMirror:focus-visible) {
  outline: 0;
  box-shadow: none;
}
.editor-content :global(a[data-entity-id]) {
  border-bottom: 1px solid currentColor;
  color: var(--link-ink);
  cursor: pointer;
  text-decoration: none;
}
.editor-content :global(a[data-entity-id]:hover),
.editor-content :global(a[data-entity-id]:focus-visible) {
  border-bottom-color: currentColor;
  border-radius: 2px;
  background: var(--accent-bg);
  outline: 0;
}
.editor-content.is-empty::before {
  position: absolute;
  top: 24px;
  right: 26px;
  left: 26px;
  content: attr(data-placeholder);
  color: var(--ink-faint);
  pointer-events: none;
}
.editor-content:focus-within::before {
  content: none;
}
.editor-content :global(p) {
  margin: 0 0 1em;
}
.editor-content :global(h1),
.editor-content :global(h2),
.editor-content :global(h3) {
  color: var(--ink);
  font-family: var(--font-display, Georgia, serif);
  line-height: 1.25;
}
.editor-content :global(h1) {
  margin: 0.2em 0 0.55em;
  font-size: 2.05em;
}
.editor-content :global(h2) {
  margin: 1.1em 0 0.45em;
  font-size: 1.55em;
}
.editor-content :global(h3) {
  margin: 1em 0 0.4em;
  font-size: 1.25em;
}
.editor-content :global(ul),
.editor-content :global(ol) {
  margin: 0 0 1em;
  padding-left: 1.5em;
}
.editor-content :global(li) {
  padding-left: 0.25em;
}
.editor-content :global(blockquote) {
  margin: 1.2em 0;
  padding: 7px 16px;
  border-left: 3px solid var(--accent);
  background: var(--theme-warning-bg, #fcf8f1);
  color: var(--ink-soft);
  font-style: italic;
}
.editor-content :global(pre) {
  overflow-x: auto;
  margin: 1.2em 0;
  padding: 13px 15px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface-muted);
  color: var(--ink);
  font:
    13px/1.6 ui-monospace,
    SFMono-Regular,
    Menlo,
    Consolas,
    monospace;
}
.editor-content :global(code) {
  padding: 0.1em 0.3em;
  border-radius: 4px;
  background: var(--theme-warning-bg, #ede9e0);
  color: var(--theme-warning-text, #765a39);
  font:
    0.86em ui-monospace,
    SFMono-Regular,
    Menlo,
    Consolas,
    monospace;
}
.editor-content :global(pre code) {
  padding: 0;
  background: transparent;
  color: inherit;
  font-size: inherit;
}
.editor-content :global(hr) {
  margin: 2em 0;
  border: 0;
  border-top: 1px solid var(--line);
}
.editor-content :global(a) {
  color: var(--link-ink);
  overflow-wrap: anywhere;
  text-decoration: underline;
  text-underline-offset: 2px;
}
.editor-content :global(.search-match) {
  background: var(--theme-warning-bg, #ffe8a3);
  padding: 0 1px;
  border-radius: 2px;
  border-bottom: 1px solid var(--theme-warning-border, #e6c87a);
}
.editor-content :global(.search-match-active) {
  background: #ffb84d;
  padding: 0 1px;
  border-radius: 2px;
  border-bottom: 1px solid var(--theme-warning-border, #d98a1f);
  box-shadow: 0 0 0 1px #ffb84d;
}
.editor-content :global(mark) {
  background: var(--theme-warning-bg, #ffe8a3);
  padding: 0 2px;
  border-radius: 2px;
}
.editor-content :global(span.spoiler) {
  background: #2b2b2b;
  color: transparent;
  border-radius: 3px;
  padding: 0 4px;
  cursor: pointer;
  user-select: none;
  transition:
    color 0.15s ease,
    background 0.15s ease;
}
.editor-content :global(span.spoiler.revealed) {
  background: #3a3a3a;
  color: var(--canvas);
}
.editor-content :global(span.spoiler:focus-visible) {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.editor-content :global(img) {
  max-width: 100%;
  height: auto;
  display: block;
  margin: 0.8em 0;
  border-radius: 6px;
  border: 1px solid var(--line);
}
.editor-content :global(img.daena-content-image) {
  max-width: 100%;
}
.editor-content :global(table) {
  width: 100%;
  margin: 1.2em 0;
  border-collapse: collapse;
  font-size: 0.95em;
}
.editor-content :global(th),
.editor-content :global(td) {
  min-width: 80px;
  padding: 8px 10px;
  border: 1px solid var(--line);
  text-align: left;
  vertical-align: top;
  font-weight: inherit;
}
.editor-content :global(ul[data-type="taskList"]) {
  list-style: none;
  padding-left: 0;
}
.editor-content :global(li[data-type="taskItem"]) {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}
.editor-content :global(li[data-type="taskItem"] > label) {
  flex: 0 0 auto;
  margin-top: 0.35em;
}
.editor-content :global(li[data-type="taskItem"] > div) {
  flex: 1;
}
.editor-shell.embedded {
  border: 0;
  border-radius: 0;
  box-shadow: none;
}
.embedded .editor-toolbar {
  padding-inline: 2px;
  background: var(--surface);
}
.embedded .toolbar-group,
.embedded .editor-toolbar-actions {
  padding: 0;
  border: 0;
  background: transparent;
}
.embedded .editor-toolbar button:not(.ai-toolbar-menu button) {
  min-width: var(--control-min-height);
  min-height: var(--control-min-height);
  height: auto;
  padding: 4px;
}
.embedded .editor-content {
  padding-inline: 12px;
  background: var(--surface);
  border-radius: var(--control-radius);
  outline: 1px solid var(--line);
  outline-offset: -1px;
  overflow-wrap: anywhere;
}
.embedded .editor-content:focus-within,
.embedded .editor-content:has(:global(.ProseMirror-focused)) {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: -2px;
}
.embedded .editor-content.is-empty::before {
  inset-inline: 12px;
  color: var(--secondary-ink);
}
.embedded .editor-statusbar {
  flex-wrap: wrap;
  background: var(--surface);
}
.editor-statusbar {
  grid-row: 4;
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 34px;
  padding: 7px 13px;
  border-top: 1px solid var(--line);
  background: var(--surface-muted);
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-variant-numeric: tabular-nums;
}
.status-spacer {
  flex: 1;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}
.search-bar {
  grid-row: 2;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 4px;
  padding: 8px 12px;
  background: var(--surface-muted);
  border-bottom: 1px solid var(--line);
}
.search-row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 28px;
  width: 100%;
}
.search-input-group {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: 1 1 0;
  min-width: 0;
  height: 28px;
  padding: 0 2px 0 6px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--canvas);
  overflow: hidden;
}
.search-input-group:focus-within {
  border-color: var(--theme-warning-border, #d3c0a9);
  box-shadow: 0 0 0 2px rgba(211, 192, 169, 0.18);
}
.search-input-group input {
  flex: 1 1 auto;
  min-width: 0;
  height: 22px;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: 12px/1 var(--font-body, system-ui, sans-serif);
  outline: 0;
}
.search-input-group :global(svg) {
  flex: 0 0 auto;
  color: var(--ink-faint);
  opacity: 0.7;
}
.search-inline-options {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex: 0 0 auto;
  margin-left: 6px;
  padding-left: 6px;
  border-left: 1px solid var(--line);
  height: 22px;
}
.search-inline-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 26px;
  height: 22px;
  padding: 0 4px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-soft);
  font: 600 11px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.search-inline-btn:hover,
.search-inline-btn:focus-visible {
  background: var(--accent-dark);
  color: var(--on-accent);
  outline: 0;
}
.search-inline-btn.active {
  background: var(--accent-dark);
  border-color: var(--theme-warning-border, #d3c0a9);
  color: var(--on-accent);
}
.search-whole-word.active {
  text-decoration: underline;
  text-underline-offset: 2px;
  text-decoration-thickness: 1.4px;
}
.search-close,
.search-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 24px;
  height: 24px;
  padding: 0 4px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-soft);
  font: 500 10px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.search-icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 28px;
  height: 28px;
  padding: 0 5px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-soft);
  font: 500 11px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.search-nav {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 24px;
  height: 24px;
  padding: 0 4px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-soft);
  font: 500 10px/1 var(--font-body, system-ui, sans-serif);
  cursor: pointer;
}
.search-icon-btn.active {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.search-icon-btn:hover,
.search-nav:hover,
.search-close:hover,
.search-action:hover,
.search-icon-btn:focus-visible,
.search-nav:focus-visible,
.search-close:focus-visible,
.search-action:focus-visible {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--accent-dark);
  color: var(--on-accent);
  outline: 0;
}
.search-nav:disabled,
.search-action:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.search-nav-group {
  display: inline-flex;
  align-items: center;
  gap: 1px;
  flex: 0 0 auto;
}
.search-nav-group .search-nav {
  min-width: 24px;
  width: 24px;
  height: 24px;
  padding: 0;
  font-size: 14px;
  line-height: 1;
}
.search-count {
  min-width: 42px;
  text-align: center;
  color: var(--ink-soft);
  font: 11px/1 var(--font-body, system-ui, sans-serif);
  white-space: nowrap;
}
.search-close {
  flex: 0 0 auto;
}
.search-action {
  min-width: 56px;
  height: 22px;
  font-size: 11px;
}
@media (max-width: 760px) {
  .editor-toolbar {
    gap: 5px;
    padding: 5px;
  }
  .editor-toolbar-tools {
    gap: 4px;
  }
  .editor-mode {
    display: none;
  }
}
@media (max-width: 560px) {
  .editor-shell {
    grid-template-rows: auto auto minmax(300px, 1fr) auto;
  }
  .editor-toolbar button {
    min-width: 30px;
    height: 30px;
    padding-inline: 7px;
  }
  .toolbar-group,
  .editor-toolbar-actions {
    min-height: 34px;
  }
  .fullscreen-toggle {
    flex-basis: 30px;
  }
  .editor-content {
    min-height: 300px;
    padding: 20px 16px 30px;
    font-size: 15px;
  }
  .editor-content.is-empty::before {
    top: 20px;
    right: 16px;
    left: 16px;
  }
  .style-select {
    min-width: 88px;
  }
}
@container formatting (max-width: 375px) {
  .editor-toolbar button:not(.ai-toolbar-menu button) {
    min-width: 25px;
    flex-basis: auto;
    padding-inline: 4px;
  }
  .editor-toolbar-tools {
    gap: 2px;
  }
}
</style>
