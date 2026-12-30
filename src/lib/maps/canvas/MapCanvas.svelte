<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { onMount, tick, untrack, type Snippet } from "svelte";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { SvelteMap } from "svelte/reactivity";
import {
  Download,
  PanelLeft,
  ChevronLeft,
  ChevronRight,
  Link2,
  PanelsTopLeft,
  Plus,
  Redo2,
  Undo2,
  Frame as FrameIcon,
} from "@lucide/svelte";
import { confirmDialog, dialogState } from "$lib/dialogs.svelte";
import WorkspaceTopbar from "$lib/layout/WorkspaceTopbar.svelte";
import { project, type Entity } from "$lib/project/client";
import NativeVectorMapEditor from "../native-vector/NativeVectorMapEditor.svelte";
import { NativeVectorSession, type FrameTarget } from "../native-vector/session";
import { parseVectorCollection } from "../native-vector/source";
import { CommandStack, type MapDocument } from "../editor";
import { backgroundsFromDescriptor, coordinateSpaceFromDescriptor } from "../editor/coordinate-space";
import ExistingMapPicker from "./ExistingMapPicker.svelte";
import CanvasExport from "./CanvasExport.svelte";
import type { SheetFrame } from "./presentation";
import CanvasImport from "./CanvasImport.svelte";
import {
  frameCopy,
  frameSize,
  imageBytes,
  referencedImages,
  type CanvasImage,
  type ImportFile,
  type ImportPlan,
} from "./imports";
import {
  position,
  blankMap,
  mapInput,
  preview,
  type CanvasMap,
  type CanvasSave,
  type Layout,
  type Frame,
  type Rect,
} from "./model";
import FrameProperties from "./FrameProperties.svelte";
import MapPreview from "./MapPreview.svelte";
import BoardViewport from "./BoardViewport.svelte";

let {
  focused = true,
  canvas,
  session,
  onback,
  onsaved,
  onfullscreen,
  onopen,
  onchanged,
  onrepair,
}: {
  focused?: boolean;
  canvas: Entity | null;
  session: NativeVectorSession;
  onback: () => void;
  onsaved: (canvas: Entity, maps: Entity[]) => Promise<void>;
  onfullscreen?: (enabled: boolean) => void;
  onrepair?: (linkId: string, mapId: string) => void;
  onchanged?: (id: string) => void;
  onopen?: (id: string) => void;
} = $props();

class FrameMap {
  readonly frameId: string;
  constructor(frameId: string) {
    this.frameId = frameId;
  }
  archiveRevision = $state<string>();
  get archived() {
    return !!this.archiveRevision;
  }
  generation = 0;
  describe(source?: CanvasMap) {
    this.name = source?.name ?? $ui("Missing map");
    this.archiveRevision = source?.archiveRevision ?? undefined;
    this.unavailable = !source || this.archived;
  }
  session = new NativeVectorSession();
  copiedIds?: string[];
  editor = $state<ReturnType<typeof NativeVectorMapEditor>>();
  staged: CanvasImage[] = [];
  urls = new SvelteMap<string, string>();
  release = () => {
    for (const url of this.urls.values()) URL.revokeObjectURL(url);
    this.urls.clear();
    this.staged = [];
  };
  stage = (image: CanvasImage) => {
    this.urls.set(image.id, URL.createObjectURL(new Blob([imageBytes(image)], { type: image.mimeType })));
    this.staged.push(image);
  };
  committed = () => {
    this.staged = [];
  };

  draft = $state.raw<CommandStack>();
  visited = $state(false);
  unavailable = $state(false);
  name = $state($ui("Loading…"));
  image = $state.raw<ReturnType<typeof preview>>();
  update = (doc: MapDocument) => {
    this.image = preview(doc, this.urls);
  };
}

const initial = untrack(() => canvas);
const id = initial?.id ?? crypto.randomUUID();
const maps = new SvelteMap<string, FrameMap>();
let name = $state(initial?.name ?? "Untitled canvas");
let revision = $state<string | null>(null);
let frames = $state.raw<Frame[]>([]);
let before = $state.raw<Frame[][]>([]);
let after = $state.raw<Frame[][]>([]);
let baseline = $state("[]");
let selection = $state.raw<string[]>([]);
const selected = $derived(selection[0] ?? "");
let editing = $state("");
let focusMode = $state(false);
let boardPanels = $state<boolean>();
let workspaceWidth = $state(0);
const showPanels = $derived(boardPanels ?? workspaceWidth > 850);
let drawing = $state(false);
let loading = $state(!!initial);
let saving = $state(false);
let failure = $state("");
let viewport = $state<BoardViewport>();
let retry: { json: string; request: string } | undefined;
let disposed = false;
let workspace: HTMLElement;
let presenting = $state(false);
let exportRevision = $state(0);
let choosing = $state(false);
let focusTarget = $state.raw<FrameTarget>();
let switching = $state(false);
let revealOnReturn = false;
let opening = $state<"choosing" | "reading" | null>(null);
let importing = $state.raw<{ file: ImportFile; target: string; point?: { x: number; y: number } }>();
let hover = $state("");
const items = $derived(frames.map((f) => ({ ...f, map: maps.get(f.mapId)! })));
const copyTargets = $derived([
  ...items.flatMap((item, index) => {
    if (item.mapId === editing || item.map.unavailable) return [];
    const repeated = items.some((other) => other !== item && other.map.name === item.map.name);
    return [
      {
        id: item.mapId,
        name: repeated ? $ui("{0} · Frame {1}", item.map.name, index + 1) : item.map.name,
        linked: !item.map.draft,
      },
    ];
  }),
  ...(frames.length < 100 ? [{ id: "", name: $ui("New independent frame"), linked: false }] : []),
]);
const destination = $derived(importing?.target ? maps.get(importing.target) : undefined);
// Every new preview must read the current stack, even for consecutive
// imports into the same editor after undo or redo.
const targetDocument = $derived(importing ? (maps.get(importing.target)?.editor?.importTarget() ?? null) : null);
const blocked = $derived(presenting || choosing || switching || !!opening || !!importing);
const noImages = new Map<string, string>();
const added = $derived(frames.filter((f) => maps.get(f.mapId)?.draft));
const dirty = $derived(!loading && (JSON.stringify(frames) !== baseline || (!revision && name !== "Untitled canvas")));
const saveLabel = $derived(
  added.length ? $ui("Save canvas and new maps") : revision ? $ui("Save layout") : $ui("Save canvas"),
);

const current = $derived(items.find((f) => f.id === selected));

async function readDocument(mapId: string): Promise<MapDocument> {
  const fields = await project.listFields(mapId);
  const descriptor = fields.find((f) => f.namespace === "maps" && f.key === "map")?.value as MapDocument["descriptor"];
  const layers = fields.find((f) => f.namespace === "maps" && f.key === "layers")?.value as {
    layers: MapDocument["layers"];
  };
  const collection = parseVectorCollection(await project.readAssetBytes(String(descriptor.sourceAssetId)));
  return { descriptor, collection, layers: layers.layers };
}

const sheetFrames = $derived<SheetFrame[]>(
  items.map(({ id, mapId, map }) => ({
    id,
    name: map.name,
    unavailable: map.unavailable,
    load: async () => {
      const current = map.editor?.importTarget();
      if (current) return current;
      if (map.session.current?.isDirty()) throw Error($ui("Finish editing {0} before exporting.", map.name));
      return map.draft?.document ?? readDocument(mapId);
    },
    image: async (id: string) => {
      const staged = map.staged.find((image) => image.id === id);
      if (staged) return new Blob([imageBytes(staged)], { type: staged.mimeType });
      const asset = (await project.listAssets(mapId)).find((asset) => asset.id === id);
      if (!asset) throw Error($ui("Missing image in {0}.", map.name));
      return new Blob([new Uint8Array(await project.readAssetBytes(id))], { type: asset.mime_type });
    },
  })),
);

async function loadPreview(mapId: string, summary?: CanvasMap) {
  const map = maps.get(mapId)!;
  const generation = ++map.generation;
  const stale = () => disposed || maps.get(mapId) !== map || generation !== map.generation;
  try {
    const source = summary ?? (await project.canvasMaps()).find((m) => m.id === mapId);
    if (stale()) return;
    map.describe(source);
    if (map.unavailable) {
      if (editing === mapId && !frameBusy(mapId)) {
        editing = "";
        focusTarget = undefined;
        onfullscreen?.(false);
      }
      if (!frameBusy(mapId)) map.visited = false;
      map.image = undefined;
      return;
    }
    const document = await readDocument(mapId);
    if (stale()) return;
    const { descriptor } = document;
    const backgrounds = backgroundsFromDescriptor(descriptor);
    if (backgrounds.length) {
      const assets = await project.listAssets(mapId);
      for (const bg of backgrounds) {
        const asset = assets.find((a) => a.id === bg.assetId);
        if (!asset || map.urls.has(bg.assetId)) continue;
        const bytes = await project.readAssetBytes(asset.id);
        if (stale()) return;
        map.urls.set(asset.id, URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: asset.mime_type })));
      }
    }
    if (stale()) return;
    map.update(map.editor?.importTarget() ?? document);
  } catch {
    if (!stale() && !map.visited) map.name = $ui("Preview unavailable");
  }
}

async function openCanvas() {
  try {
    const field = (await project.listFields(id)).find((f) => f.namespace === "maps" && f.key === "canvasLayout");
    const layout = field?.value as Layout | undefined;
    if (!field?.revision || layout?.schemaVersion !== 1 || !Array.isArray(layout.frames))
      throw new Error($ui("This canvas has no supported layout."));
    const saved = new Map((await project.canvasMaps()).map((m) => [m.id, m]));
    if (disposed) return;
    revision = field.revision;
    frames = layout.frames;
    baseline = JSON.stringify(frames);
    for (const f of frames) {
      const map = new FrameMap(f.id);
      map.describe(saved.get(f.mapId));
      maps.set(f.mapId, map);
    }
    loading = false;
    await tick();
    viewport?.fitAll();
    // Bound peak memory while reading source assets, even on a large board.
    for (const f of frames) {
      if (disposed) return;
      const source = saved.get(f.mapId);
      if (source && !source.archiveRevision && maps.has(f.mapId)) await loadPreview(f.mapId, source);
    }
  } catch (cause) {
    failure = String(cause);
  }
}

function change(next: Frame[]) {
  if (JSON.stringify(next) === JSON.stringify(frames)) return;
  before = [...before.slice(-49), frames];
  frames = next;
  after = [];
}
function history(redo: boolean) {
  const from = redo ? after : before;
  if (!from.length || saving || editing) return;
  const next = from[from.length - 1];
  const hidden = changedMaps().find((item) => !next.some((f) => f.id === item.id));
  if (hidden) {
    failure = $ui("Save your edits to {0} before removing its frame.", hidden.map.name);
    return;
  }
  if (redo) {
    before = [...before, frames];
    after = from.slice(0, -1);
  } else {
    after = [...after, frames];
    before = from.slice(0, -1);
  }
  frames = next;
  selection = selection.filter((id) => frames.some((f) => f.id === id));
}

async function beginImport(target = "", path?: string, point?: { x: number; y: number }) {
  if (loading || saving || blocked || dialogState.open) return;
  if (!target && frames.length >= 100) {
    failure = $ui("Choose an existing map. The board has 100 frames.");
    return;
  }
  const map = maps.get(target);
  if (target && (!map || map.unavailable || map.session.current?.pendingTask?.() || map.session.current?.saving?.())) {
    failure = $ui("Finish the current edit or select an available frame before importing.");
    return;
  }
  opening = "choosing";
  failure = "";
  try {
    const source = path ?? (await project.pickCanvasFile());
    if (typeof source !== "string" || disposed) return;
    opening = "reading";
    const file = await project.previewCanvasFile(source);
    if (disposed) return;
    if (map) map.visited = true;
    importing = { file, target, point };
  } catch (cause) {
    failure = String(cause);
  } finally {
    opening = null;
  }
}

function beginCopy(ids: string[]) {
  if (!editing || saving || blocked) return;
  const source = maps.get(editing);
  const doc = source?.editor?.importTarget();
  if (!doc || !source || source.session.current?.pendingTask?.()) {
    failure = $ui("Finish the current edit before copying.");
    return;
  }
  const target = copyTargets[0];
  if (!target) {
    failure = $ui("Choose a canvas with room for another frame or restore a destination map.");
    return;
  }
  try {
    failure = "";
    const file = frameCopy(source.name, doc, ids);
    chooseDestination(file, target.id);
  } catch (cause) {
    failure = String(cause);
  }
}

function chooseDestination(file: ImportFile, target: string) {
  if (!copyTargets.some((item) => item.id === target)) return;
  const map = maps.get(target);
  if (map) map.visited = true;
  importing = { file, target };
}

async function acceptImport(plan: ImportPlan) {
  const request = importing;
  if (!request || disposed) return;
  const copy = request.file.kind === "geojson" && request.file.copy ? request.file : null;
  if (copy) {
    if (!copyTargets.some((item) => item.id === request.target)) throw Error($ui("This destination is unavailable."));
    const source = maps.get(editing);
    if (!source?.editor?.importTarget() || source.session.current?.pendingTask?.())
      throw Error($ui("Finish editing before copying."));
  }
  if (request.target) {
    const map = maps.get(request.target);
    const frame = frames.find((f) => f.mapId === request.target);
    if (!map?.editor || !frame) throw Error($ui("The selected map is no longer available."));
    await map.editor.applyImport(plan);
    if (disposed) return;
    if (plan.image) map.stage(plan.image);
    map.update(map.editor.importTarget()!);
    if (copy) await maps.get(editing)?.editor?.leaveFrame();
    if (disposed) return;
    map.copiedIds = plan.copiedIds;
    edit(frame);
  } else {
    const size = frameSize(coordinateSpaceFromDescriptor(plan.base.descriptor));
    const point = request.point ?? nextPosition();
    if (copy && !(await maps.get(editing)?.editor?.leaveFrame())) throw Error($ui("Finish editing before copying."));
    if (disposed) return;
    add({ ...point, ...size }, plan);
    if (copy) edit(frames[frames.length - 1]);
    if (!request.point) {
      await tick();
      viewport?.fitAll();
    }
  }
  if (copy) {
    focusTarget = undefined;
    revealOnReturn = true;
    await tick();
  }
  importing = undefined;
}

function nativeDrop() {
  let stop: (() => void) | undefined;
  try {
    void getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        hover = "";
        if (disposed || blocked || loading || saving || payload.type === "leave") return;
        const x = payload.position.x / window.devicePixelRatio,
          y = payload.position.y / window.devicePixelRatio;
        const hit = document.elementFromPoint(x, y);
        if (!hit || !workspace.contains(hit)) return;
        const board = hit.closest('[data-canvas-board], [aria-label="Canvas frames"]');
        const frameId = hit.closest<HTMLElement>("[data-id]")?.dataset.id;
        const frame = frames.find((f) => f.id === frameId);
        if (!editing && !board) return;
        // Never redirect a drop on a neighboring preview into the active map.
        if (editing && !focusMode && !hit.closest(".live-frame")) {
          if (payload.type === "drop")
            failure = $ui("Drop on the map being edited, or return to the board to import elsewhere.");
          return;
        }
        const target = editing || frame?.mapId || "";
        hover = target ? $ui("Add to {0}", maps.get(target)?.name ?? "") : $ui("Create new frame");
        if (payload.type !== "drop") return;
        hover = "";
        if (payload.paths.length !== 1) {
          failure = $ui("Drop one image or GeoJSON file at a time.");
          return;
        }
        void beginImport(target, payload.paths[0], target ? undefined : viewport?.dropPosition(x, y));
      })
      .then((off) => {
        if (disposed) off();
        else stop = off;
      })
      .catch(() => {});
  } catch {
    /* The standalone renderer has no desktop webview. */
  }
  return () => stop?.();
}

function nextPosition() {
  return {
    x: frames.length ? position(Math.max(...frames.map((f) => f.x + f.width)) + 64) : 0,
    y: frames.at(-1)?.y ?? 0,
  };
}

async function place(source: CanvasMap) {
  choosing = false;
  if (frames.length >= 100 || saving || source.archiveRevision || frames.some((f) => f.mapId === source.id)) return;
  // Removing and replacing before saving keeps the original frame identity.
  const map = maps.get(source.id) ?? new FrameMap(crypto.randomUUID());
  map.name = source.name;
  maps.set(source.id, map);
  const frame = { id: map.frameId, mapId: source.id, ...nextPosition(), ...frameSize(source.coordinateSpace) };
  change([...frames, frame]);
  selection = [frame.id];
  drawing = false;
  failure = "";
  void loadPreview(source.id, source);
  await tick();
  if (!disposed) viewport?.fitAll();
}

async function restore(frame: Frame) {
  const expectedRevision = maps.get(frame.mapId)?.archiveRevision;
  if (saving || blocked || !expectedRevision) return;
  saving = true;
  failure = "";
  try {
    await project.restoreEntity(frame.mapId, { expectedRevision });
    if (disposed) return;
    await loadPreview(frame.mapId);
    onchanged?.(frame.mapId);
  } catch (cause) {
    failure = String(cause);
  } finally {
    saving = false;
  }
}

function add(rect?: Rect, plan?: ImportPlan) {
  if (frames.length >= 100 || saving) return;
  const box = rect ?? {
    ...nextPosition(),
    width: 640,
    height: 420,
  };
  const frame = { ...box, id: crypto.randomUUID(), mapId: crypto.randomUUID() };
  const map = new FrameMap(frame.id);
  map.name = plan?.name ?? `Map ${maps.size + 1}`;
  map.draft = plan ? new CommandStack(plan.base) : blankMap(box);
  if (plan) {
    map.copiedIds = plan.copiedIds;
    map.draft.apply(plan.command);
    if (plan.image) map.stage(plan.image);
  }
  map.update(map.draft.document);
  maps.set(frame.mapId, map);
  change([...frames, frame]);
  selection = [frame.id];
  drawing = false;
  if (!rect) {
    void tick().then(() => {
      if (disposed) return;
      viewport?.fitAll();
      edit(frame);
    });
  }
}

async function navigate(frameId: string, target?: FrameTarget) {
  const frame = frames.find((f) => f.id === frameId);
  if (!frame || blocked || saving || loading || dialogState.open) return;
  const map = maps.get(frame.mapId)!;
  drawing = false;
  if (!editing && !target) {
    selection = [frame.id];
    viewport?.focusFrame(frame);
    return;
  }
  if (map.unavailable) return;
  switching = true;
  try {
    if (editing && !(await maps.get(editing)?.editor?.leaveFrame())) return;
    if (disposed) return;
    focusTarget = undefined;
    revealOnReturn = true;
    const visited = map.visited;
    edit(frame);
    await tick();
    if (target?.linkId && visited) await map.session.current?.refreshPins?.();
    if (!disposed && editing === frame.mapId) focusTarget = target;
  } finally {
    switching = false;
  }
}

function step(direction: number) {
  const eligible = items.filter((f) => !editing || !f.map.unavailable);
  if (!eligible.length || (editing && eligible.length === 1)) return;
  const index = eligible.findIndex((f) => f.id === selected);
  const next =
    index < 0 ? (direction > 0 ? 0 : eligible.length - 1) : (index + direction + eligible.length) % eligible.length;
  void navigate(eligible[next].id);
}

function edit(f: Frame) {
  const map = maps.get(f.mapId)!;
  if (map.unavailable || saving) return;
  failure = "";
  if (!editing) focusMode = false;
  selection = [f.id];
  editing = f.mapId;
  map.visited = true;
  drawing = false;
}
async function remove(f: Frame) {
  const map = maps.get(f.mapId)!;
  if (
    map.draft?.isDirty() &&
    !(await confirmDialog({
      title: $ui("Remove {0}?", map.name),
      message: $ui("This draft will be discarded when you save the layout. You can undo the removal before saving."),
      confirmLabel: $ui("Remove draft"),
      danger: true,
    }))
  )
    return;
  if (!map.draft && map.session.current?.isDirty()) {
    failure = $ui("Save your edits to {0} before removing its frame.", map.name);
    return;
  }
  selection = [];
  change(frames.filter((item) => item.id !== f.id));
}

function changedMaps() {
  return items.filter((f) => !f.map.draft && f.map.session.current?.isDirty());
}
function changes() {
  return [
    dirty ? $ui("Canvas layout") : "",
    added.length ? $ui("New maps · {0}", added.map((f) => maps.get(f.mapId)!.name).join(", ")) : "",
    ...changedMaps().map((f) => $ui("Edits to {0}", f.map.name)),
    pending() ? $ui("Finish or cancel the {0} before saving.", $ui(pending()!)) : "",
  ]
    .filter(Boolean)
    .join("\n");
}
function pending() {
  if (presenting) return "canvas export";
  if (choosing) return "map selection";
  if (switching) return "frame switch";
  if (importing?.file.kind === "geojson" && importing.file.copy) return "frame copy";
  if (blocked) return "file import";
  return maps.get(editing)?.session.current?.pendingTask?.() ?? null;
}

async function saveLayout(review = false) {
  if (saving || loading || pending() || (revision && !dirty)) return false;
  const newMaps = added.map((f) => {
    const map = maps.get(f.mapId)!;
    return mapInput(f.mapId, map.name.trim(), map.draft!, referencedImages(map.draft!.document, map.staged));
  });
  if (!name.trim() || newMaps.some((map) => !map.name)) {
    failure = $ui("Name your canvas and each new map before saving.");
    return false;
  }
  if (
    review &&
    !(await confirmDialog({
      title: $ui("Save canvas and new maps?"),
      message: newMaps.map((m) => m.name).join("\n"),
      confirmLabel: saveLabel,
    }))
  )
    return false;
  if (disposed || saving) return false;
  saving = true;
  failure = "";
  try {
    const input: CanvasSave = {
      canvasId: id,
      name: name.trim(),
      expectedRevision: revision,
      layout: { schemaVersion: 1, frames },
      newMaps,
    };
    const json = JSON.stringify(input);
    if (retry?.json !== json) retry = { json, request: crypto.randomUUID() };
    const saved = await project.saveMapCanvas(input, retry.request);
    revision = saved.revision;
    baseline = JSON.stringify(frames);
    before = [];
    after = [];
    retry = undefined;
    name = input.name;
    for (const m of newMaps) {
      const map = maps.get(m.id)!;
      map.update(map.draft!.document);
      map.visited = false;
      map.draft = undefined;
      map.committed();
      map.name = m.name;
    }
    if (editing && newMaps.some((m) => m.id === editing)) {
      editing = "";
      onfullscreen?.(false);
    }
    for (const key of maps.keys())
      if (!frames.some((f) => f.mapId === key)) {
        maps.get(key)?.release();
        maps.delete(key);
      }
    const [entity, ...created] = await Promise.all(
      [id, ...newMaps.map((m) => m.id)].map((key) => project.getEntity(key)),
    );
    if (!entity) throw new Error($ui("The saved canvas is unavailable."));
    if (!disposed)
      await onsaved(
        entity,
        created.filter((e): e is Entity => !!e),
      );
    return true;
  } catch (cause) {
    failure = String(cause);
    return false;
  } finally {
    saving = false;
  }
}

async function saveAll() {
  if (pending() || saving) return;
  const completed: string[] = [];
  if (dirty) {
    if (!(await saveLayout())) throw new Error(failure || $ui("Canvas was not saved."));
    completed.push(name);
  }
  saving = true;
  try {
    for (const { map } of changedMaps()) {
      await map.session.current?.save();
      if (map.session.current?.isDirty()) {
        throw new Error(
          completed.length
            ? $ui("Saved {0}. Could not save {1}. Remaining changes · {2}", completed.join(", "), map.name, changes())
            : $ui("Could not save {0}. Remaining changes · {1}", map.name, changes()),
        );
      }
      completed.push(map.name);
    }
  } finally {
    saving = false;
  }
}

function frameBusy(mapId: string) {
  const api = maps.get(mapId)?.session.current;
  return !!(
    api?.isDirty() ||
    api?.saving?.() ||
    api?.pendingTask?.() ||
    importing?.target === mapId ||
    (editing === mapId && importing?.file.kind === "geojson" && importing.file.copy)
  );
}

onMount(() => {
  const off = nativeDrop();
  const unregister = session.registerNativeVectorSession({
    hasFrame: (mapId) => !loading && frames.some((f) => f.mapId === mapId && !maps.get(mapId)?.unavailable),
    focusFrame: async (target) => {
      const frame = frames.find((f) => f.mapId === target.mapEntityId);
      if (frame) await navigate(frame.id, target);
    },
    frameBusy,
    refreshFrame: (mapId) => {
      const map = maps.get(mapId);
      if (!map || map.draft || frameBusy(mapId)) return;
      exportRevision++;
      if (editing !== mapId) map.visited = false;
      void loadPreview(mapId);
    },
    save: saveAll,
    changes,
    saving: () => saving || !!maps.get(editing)?.session.current?.saving?.(),
    isDirty: () => dirty || saving || !!changedMaps().length,
    closeState: () => [
      name,
      frames,
      importing,
      ...items.flatMap(({ map }) => {
        const editor = map.session.current;
        return [map.draft?.document, editor, editor?.pendingTask?.(), ...(editor?.closeState?.() ?? [])];
      }),
    ],
    pendingTask: pending,
    teardown: () => maps.forEach((map) => map.session.current?.teardown()),
  });
  if (initial) void openCanvas();
  return () => {
    disposed = true;
    off();
    maps.forEach((map) => map.release());
    unregister();
  };
});

function onKey(event: KeyboardEvent) {
  if (blocked || !focused || saving || loading || dialogState.open || event.defaultPrevented) return;
  if (event.target instanceof HTMLElement && event.target.closest("input,textarea,select,[contenteditable=true]"))
    return;
  if (
    event.altKey &&
    !event.metaKey &&
    !event.ctrlKey &&
    (event.code === "BracketLeft" || event.code === "BracketRight")
  ) {
    event.preventDefault();
    step(event.code === "BracketRight" ? 1 : -1);
    return;
  }
  if (editing) return;
  if (event.metaKey || event.ctrlKey) {
    if (event.key.toLowerCase() === "z") history(event.shiftKey);
    else if (event.key.toLowerCase() === "s") void saveLayout();
    else return;
  } else if (event.key === "Escape") {
    viewport?.cancel();
    drawing = false;
    selection = [];
  } else return;
  event.preventDefault();
}
</script>

<svelte:window onkeydown={onKey} />
{#snippet navigation(disabled: boolean)}
  {#if frames.length && (!editing || frames.length > 1)}
    <div class="navigator" role="group" aria-label={$ui("Frame navigation")}>
      <button
        disabled={disabled || frames.length === 1}
        aria-label={$ui("Previous frame")}
        title={$ui("Previous frame (Alt+[)")}
        onclick={() => step(-1)}><ChevronLeft size={15} /></button>
      <select
        aria-label={$ui("Select frame")}
        {disabled}
        value={selected}
        onchange={(event) => void navigate(event.currentTarget.value)}>
        <option value="" disabled>{$ui("Select frame")}</option>
        {#each items as item (item.id)}
          <option value={item.id} disabled={!!editing && item.map.unavailable}>
            {item.map.name}{item.map.archived
              ? $ui(" · Archived")
              : item.map.draft || item.map.editor?.isDirty()
                ? " •"
                : ""}
          </option>
        {/each}
      </select>
      <button
        disabled={disabled || frames.length === 1}
        aria-label={$ui("Next frame")}
        title={$ui("Next frame (Alt+])")}
        onclick={() => step(1)}><ChevronRight size={15} /></button>
    </div>
  {/if}
{/snippet}
{#snippet frameList()}
  <nav class="frame-list" aria-label={$ui("Frames")}>
    <div class="list-title">{$ui("Frames")} <span>{items.length}</span></div>
    <div class="frame-rows">
      {#each items as item (item.id)}
        <button
          type="button"
          class="frame-row"
          aria-label={$ui("Go to {0}", item.map.name)}
          aria-current={selected === item.id ? "true" : undefined}
          aria-pressed={selection.includes(item.id)}
          title={editing ? item.map.name : $ui("Shift-click to select multiple frames")}
          disabled={!!editing && item.map.unavailable}
          onkeydown={(event) => {
            if (!editing && event.shiftKey && event.key === "Enter") {
              event.preventDefault();
              viewport?.toggleSelection(item.id);
            } else if (!editing && event.key === "Enter" && !item.map.unavailable) {
              event.preventDefault();
              edit(item);
            }
          }}
          onclick={(event) => {
            if (!editing && event.shiftKey) viewport?.toggleSelection(item.id);
            else if (item.mapId !== editing) void navigate(item.id);
          }}
          ondblclick={() => {
            if (!editing && !item.map.unavailable) edit(item);
          }}>
          <span class="swatch">
            {#if item.map.image}
              <svg aria-hidden="true" viewBox={item.map.image.viewBox}><MapPreview image={item.map.image} /></svg>
            {/if}
          </span>
          <span class="row-name"
            >{item.map.name}<small
              >{item.map.archived
                ? $ui("Archived")
                : item.map.unavailable
                  ? $ui("Unavailable")
                  : item.map.draft
                    ? $ui("New map")
                    : item.map.editor?.isDirty()
                      ? $ui("Linked · Unsaved")
                      : $ui("Linked map")}</small
            ></span>
        </button>
      {/each}
    </div>
  </nav>
{/snippet}

{#snippet editStage(content: Snippet, mapNavigation: Snippet, suspended: boolean)}
  <BoardViewport
    items={suspended ? [] : items}
    selection={[selected]}
    live={content}
    {mapNavigation}
    {focusMode}
    drawing={false}
    edit={(frame) => void navigate(frame.id)}
    {add}
    {remove}
    {restore}
    {change}
    importHere={(id) => void beginImport(id)} />
{/snippet}

{#snippet frameDetails()}
  {#if current}<FrameProperties item={current} />{/if}
{/snippet}

<section
  bind:this={workspace}
  bind:clientWidth={workspaceWidth}
  class="canvas-workspace"
  aria-label={$ui("Map canvas")}
  aria-busy={saving}>
  {#if presenting}
    <CanvasExport
      frames={sheetFrames}
      {selection}
      {name}
      revision={exportRevision}
      close={() => (presenting = false)} />
  {/if}
  {#if choosing}
    <ExistingMapPicker
      {frames}
      {place}
      cancel={() => (choosing = false)}
      draw={() => {
        choosing = false;
        add();
      }}
      importFile={async () => {
        choosing = false;
        await tick();
        await beginImport();
      }} />
  {/if}
  {#if hover}<div class="drop-hint">{hover}</div>{/if}
  {#if opening === "reading"}<div role="status">{$ui("Reading map file…")}</div>{/if}
  {#if importing}
    {#if destination && !targetDocument}
      <div role="status">
        {$ui("Waiting for {0} to load.", destination.name)}
        {#if importing.file.kind === "geojson" && importing.file.copy}
          <select
            aria-label={$ui("Copy destination")}
            value={importing.target}
            onchange={(event) => importing && chooseDestination(importing.file, event.currentTarget.value)}>
            {#each copyTargets as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
          </select>
        {/if}
        <button onclick={() => (importing = undefined)}>{$ui("Cancel")}</button>
      </div>
    {:else}
      {#key importing.target}
        <CanvasImport
          file={importing.file}
          {copyTargets}
          targetId={importing.target}
          chooseTarget={(target) => importing && chooseDestination(importing.file, target)}
          target={targetDocument}
          destination={destination?.name ?? $ui("New frame")}
          urls={destination?.urls ?? noImages}
          accept={acceptImport}
          cancel={() => (importing = undefined)} />
      {/key}
    {/if}
  {/if}
  {#if failure}<div role="alert">
      {$nativeErrorText(failure)} <button onclick={() => (failure = "")}>{$ui("Dismiss")}</button>
    </div>{/if}
  <div class="layout" hidden={!!editing} inert={blocked || saving || !!editing}>
    <WorkspaceTopbar
      title={revision ? name : $ui("Map canvas")}
      subtitle={loading
        ? $ui("Opening…")
        : dirty
          ? $ui("Unsaved layout")
          : revision
            ? $ui("Saved layout")
            : $ui("New canvas")}
      icon={PanelsTopLeft}
      onBack={onback}
      actionsLabel={$ui("Canvas actions")}>
      <button
        title={$ui("Undo layout")}
        aria-label={$ui("Undo layout")}
        disabled={!before.length}
        onclick={() => history(false)}><Undo2 size={16} /></button>
      <button
        title={$ui("Redo layout")}
        aria-label={$ui("Redo layout")}
        disabled={!after.length}
        onclick={() => history(true)}><Redo2 size={16} /></button>
      <button aria-pressed={drawing} disabled={loading || frames.length >= 100} onclick={() => (drawing = !drawing)}
        ><FrameIcon size={15} />{$ui("Draw frame")}</button>
      <button disabled={loading || frames.length >= 100} onclick={() => add()}
        ><Plus size={16} />{$ui("Draw a map")}</button>
      <button disabled={loading || frames.length >= 100} onclick={() => void beginImport()}
        >{$ui("Import file")}</button>
      <button disabled={loading || frames.length >= 100} onclick={() => (choosing = true)}
        ><Link2 size={15} />{$ui("Add existing map")}</button>
      <button disabled={loading || !items.some((item) => !item.map.unavailable)} onclick={() => (presenting = true)}
        ><Download size={15} />{$ui("Export")}</button>
      <button class="primary-button" disabled={loading || (!!revision && !dirty)} onclick={() => void saveLayout()}
        >{saving ? $ui("Saving…") : saveLabel}</button>
    </WorkspaceTopbar>
    {#if !loading}
      <div class="summary">
        {#if !revision}<input aria-label={$ui("Canvas name")} maxlength="200" bind:value={name} />{/if}
        {#if frames.length}
          <button
            type="button"
            title={$ui("Frames and properties")}
            aria-label={$ui("Frames and properties")}
            aria-pressed={showPanels}
            onclick={() => (boardPanels = !showPanels)}><PanelLeft size={15} />{$ui("Panels")}</button>
        {/if}
        {@render navigation(false)}
        <span>{$ui("{0} / 100 frames", frames.length)}</span>
        {#if added.length}<span class="new"
            >{$ui("New maps · {0}", added.map((f) => maps.get(f.mapId)!.name).join(", "))}</span
          >{/if}
      </div>
      <div class="board-workspace">
        {#if showPanels && items.length}<aside class="outline">{@render frameList()}</aside>{/if}
        <BoardViewport
          bind:this={viewport}
          importHere={(id) => void beginImport(id)}
          {items}
          bind:selection
          {drawing}
          {add}
          {edit}
          {restore}
          {remove}
          {change} />
        {#if showPanels && items.length && workspaceWidth > 1040}
          <aside class="properties" aria-label={$ui("Frame properties")}>
            {#if selection.length > 1}
              <h3>{$ui("{0} frames selected", selection.length)}</h3>
              <p>
                {$ui(
                  "Drag or use arrow keys to move the group. Align edges or centers with the board controls. To distribute, leave room between the end frames.",
                )}
              </p>
              <p>{$ui("Shift-click to change the selection. Escape clears it.")}</p>
            {:else if current}
              <FrameProperties
                item={current}
                update={(rect) => change(frames.map((f) => (f.id === selected ? { ...f, ...rect } : f)))} />
            {:else}
              <h3>{$ui("Properties")}</h3>
              <p>{$ui("Select a frame to see its position and size.")}</p>
            {/if}
          </aside>
        {/if}
      </div>
    {/if}
  </div>
  {#each maps as [mapId, map] (mapId)}
    {#if map.visited}
      <div class="focused-frame" hidden={editing !== mapId} inert={blocked || saving || editing !== mapId}>
        <NativeVectorMapEditor
          bind:this={map.editor}
          focused={focused && editing === mapId && !saving && !blocked}
          session={map.session}
          {mapId}
          focusLinkId={focusTarget?.mapEntityId === mapId ? focusTarget.linkId : undefined}
          focusFeatureId={focusTarget?.mapEntityId === mapId ? focusTarget.featureId : undefined}
          mapName={map.name}
          suspended={editing !== mapId}
          frame={{
            canvasName: name,
            navigation,
            frameList,
            frameDetails,
            editStage,
            focusMode,
            toggleFocus: () => (focusMode = !focusMode),
            draft: map.draft,
            preview: map.update,
            save: () => saveLayout(true),
            importFile: () => void beginImport(mapId),
            copyToFrame: beginCopy,
            takeCopiedIds: () => {
              const ids = map.copiedIds;
              map.copiedIds = undefined;
              return ids;
            },
            positionImage: (file) => {
              if (!blocked && !saving) importing = { file, target: mapId };
            },
            images: () => map.staged,
            committed: map.committed,
          }}
          {onopen}
          onrepair={(linkId) => onrepair?.(linkId, mapId)}
          onstate={(status, detail) => {
            if (status === "back") {
              focusTarget = undefined;
              editing = "";
              if (revealOnReturn) {
                revealOnReturn = false;
                void tick().then(() => {
                  const frame = frames.find((f) => f.mapId === mapId);
                  if (frame && !disposed && !editing) viewport?.focusFrame(frame);
                });
              }
            }
            if (status === "saved" && !map.draft) onchanged?.(mapId);
            if (status === "fullscreen") onfullscreen?.(!!(detail as { enabled: boolean }).enabled);
          }} />
      </div>
    {/if}
  {/each}
</section>

<style>
.board-workspace {
  display: flex;
  flex: 1;
  min-height: 0;
  min-width: 0;
}
.outline,
.properties {
  flex: 0 0 clamp(178px, 18cqw, 235px);
  min-width: 0;
  overflow: auto;
  border-right: 1px solid var(--theme-neutral-border, #d9dedc);
}
.properties {
  border: 0;
  border-left: 1px solid var(--theme-neutral-border, #d9dedc);
  font-size: 12px;
}
.properties h3,
.properties p {
  margin: 16px;
}
.frame-list {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  min-height: 0;
  max-height: min(28%, 235px);
  border-bottom: 1px solid var(--theme-neutral-border, #d9dedc);
  font-size: 12px;
}
.outline .frame-list {
  max-height: 100%;
  border: 0;
}
.list-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 15px 9px;
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.08em;
}
.list-title span {
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}
.frame-rows {
  overflow: auto;
  padding: 0 7px 8px;
}
button.frame-row {
  display: flex;
  gap: 10px;
  text-align: left;
  border: 0;
  width: 100%;
  max-width: none;
  padding: 7px;
}
button.frame-row[aria-pressed="true"] {
  background: var(--theme-success-bg, #e1efe9);
  color: var(--theme-success-text, #254f44);
}
.row-name,
.row-name small {
  display: block;
  white-space: nowrap;
  text-overflow: ellipsis;
  overflow: hidden;
}
.row-name small {
  font-weight: 400;
  font-size: 11px;
  opacity: 0.75;
  margin-top: 2px;
}
.swatch {
  width: 38px;
  height: 28px;
  flex-shrink: 0;
  border: 1px solid var(--theme-neutral-border, #d9dedc);
  border-radius: 4px;
  overflow: hidden;
  background: var(--surface);
}
.swatch svg {
  width: 100%;
  height: 100%;
}
@container (max-width: 650px) {
  .outline {
    position: absolute;
    z-index: 4;
    max-height: 50%;
    background: var(--surface);
    box-shadow: 0 6px 16px #1a322326;
    width: 180px;
  }
}
.drop-hint {
  position: absolute;
  inset: 8px;
  display: grid;
  place-items: center;
  pointer-events: none;
  background: #356c5f22;
  border: 2px dashed var(--accent, #367369);
  z-index: 50;
  font-size: 20px;
  font-weight: 600;
}
[role="status"] {
  padding: 10px 18px;
}

.canvas-workspace,
.layout:not([hidden]),
.focused-frame:not([hidden]) {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
  container-type: inline-size;
  color: var(--theme-neutral-text);
  background: var(--surface);
}
.summary,
[role="alert"] {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 8px 16px;
  font-size: 12px;
  border-bottom: 1px solid var(--theme-neutral-border);
  flex-wrap: wrap;
}
.new {
  max-height: 52px;
  overflow: auto;
  overflow-wrap: anywhere;
}
[role="alert"] {
  color: var(--danger, #b6413f);
  overflow-wrap: anywhere;
}
select,
input,
button {
  --control-min-height: 30px;
  max-width: 180px;
  font: inherit;
  color: inherit;
  background: var(--surface);
  border: 1px solid var(--theme-neutral-border, #ccd4d0);
  border-radius: 7px;
  padding: 6px 9px;
}
button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 550;
  cursor: pointer;
  white-space: nowrap;
}
button:hover,
button[aria-pressed="true"] {
  background: color-mix(in srgb, var(--theme-neutral-text) 10%, var(--surface));
}
button:disabled {
  opacity: 0.45;
  cursor: default;
}
.layout :global(.workspace-topbar-actions) {
  flex-wrap: wrap;
}
.navigator {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 12px;
}
.navigator select {
  width: clamp(92px, 16cqw, 175px);
  text-overflow: ellipsis;
}
.navigator button {
  padding: 6px;
}
@container (max-width: 895px) {
  .focused-frame :global(.workspace-topbar) {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 12px;
  }
  .focused-frame :global(.workspace-topbar-brand) {
    width: 100%;
  }
  .focused-frame :global(.workspace-topbar-actions) {
    max-width: 100%;
  }
}
@container (max-width: 1070px) {
  .layout :global(.workspace-topbar) {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
}
button.primary-button {
  max-width: none;
  border-color: transparent;
  background: var(--action-bg);
  color: var(--action-ink);
}
</style>
