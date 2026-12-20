<script lang="ts">
import { onMount, tick, untrack } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { PanelsTopLeft, Plus, Redo2, Undo2, Frame as FrameIcon } from "@lucide/svelte";
import { confirmDialog, dialogState } from "$lib/dialogs.svelte";
import WorkspaceTopbar from "$lib/layout/WorkspaceTopbar.svelte";
import { project, type Entity } from "$lib/project/client";
import NativeVectorMapEditor from "../native-vector/NativeVectorMapEditor.svelte";
import { NativeVectorSession } from "../native-vector/session";
import { parseVectorCollection } from "../native-vector/source";
import type { CommandStack, MapDocument } from "../editor";
import { position, blankMap, mapInput, preview, type CanvasSave, type Layout, type Frame, type Rect } from "./model";
import BoardViewport from "./BoardViewport.svelte";

let {
  focused = true,
  canvas,
  session,
  onback,
  onsaved,
  onfullscreen,
  onopen,
}: {
  focused?: boolean;
  canvas: Entity | null;
  session: NativeVectorSession;
  onback: () => void;
  onsaved: (canvas: Entity, maps: Entity[]) => Promise<void>;
  onfullscreen?: (enabled: boolean) => void;
  onopen?: (id: string) => void;
} = $props();

class FrameMap {
  session = new NativeVectorSession();
  draft = $state.raw<CommandStack>();
  visited = $state(false);
  unavailable = $state(false);
  name = $state("Loading…");
  image = $state.raw<ReturnType<typeof preview>>();
  update = (doc: MapDocument) => {
    this.image = preview(doc);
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
let selected = $state("");
let editing = $state("");
let drawing = $state(false);
let loading = $state(!!initial);
let saving = $state(false);
let failure = $state("");
let viewport = $state<BoardViewport>();
let retry: { json: string; request: string } | undefined;
let disposed = false;
const added = $derived(frames.filter((f) => maps.get(f.mapId)?.draft));
const dirty = $derived(!loading && (JSON.stringify(frames) !== baseline || (!revision && name !== "Untitled canvas")));
const saveLabel = $derived(added.length ? "Save canvas and new maps" : revision ? "Save layout" : "Save canvas");
const items = $derived(frames.map((f) => ({ ...f, map: maps.get(f.mapId)! })));

async function loadPreview(mapId: string) {
  const map = maps.get(mapId)!;
  try {
    const entity = await project.getEntity(mapId);
    if (!entity || entity.deleted) {
      map.name = entity?.name ?? "Missing map";
      map.unavailable = true;
      return;
    }
    map.name = entity.name;
    const fields = await project.listFields(mapId);
    const descriptor = fields.find((f) => f.namespace === "maps" && f.key === "map")
      ?.value as MapDocument["descriptor"];
    const layers = fields.find((f) => f.namespace === "maps" && f.key === "layers")?.value as {
      layers: MapDocument["layers"];
    };
    const collection = parseVectorCollection(await project.readAssetBytes(String(descriptor.sourceAssetId)));
    if (!map.visited) map.update({ descriptor, collection, layers: layers.layers });
  } catch {
    if (!map.visited) map.name = "Preview unavailable";
  }
}

async function openCanvas() {
  try {
    const field = (await project.listFields(id)).find((f) => f.namespace === "maps" && f.key === "canvasLayout");
    const layout = field?.value as Layout | undefined;
    if (!field?.revision || layout?.schemaVersion !== 1 || !Array.isArray(layout.frames))
      throw new Error("This canvas has no supported layout.");
    revision = field.revision;
    frames = layout.frames;
    baseline = JSON.stringify(frames);
    for (const f of frames) maps.set(f.mapId, new FrameMap());
    loading = false;
    await tick();
    viewport?.fitAll();
    // Bound peak memory while reading source assets, even on a large board.
    for (const f of frames) {
      if (disposed) return;
      if (maps.has(f.mapId)) await loadPreview(f.mapId);
    }
  } catch (cause) {
    failure = String(cause);
  }
}

function change(next: Frame[]) {
  before = [...before.slice(-49), frames];
  frames = next;
  after = [];
}
function history(redo: boolean) {
  const from = redo ? after : before;
  if (!from.length || saving || editing) return;
  if (redo) {
    before = [...before, frames];
    after = from.slice(0, -1);
  } else {
    after = [...after, frames];
    before = from.slice(0, -1);
  }
  frames = from[from.length - 1];
  if (!frames.some((f) => f.id === selected)) selected = "";
}

function add(rect?: Rect) {
  if (frames.length >= 100 || saving) return;
  const box = rect ?? {
    x: frames.length ? position(Math.max(...frames.map((f) => f.x + f.width)) + 64) : 0,
    y: frames.at(-1)?.y ?? 0,
    width: 640,
    height: 420,
  };
  const frame = { ...box, id: crypto.randomUUID(), mapId: crypto.randomUUID() };
  const map = new FrameMap();
  map.name = `Map ${maps.size + 1}`;
  map.draft = blankMap(box);
  map.update(map.draft.document);
  maps.set(frame.mapId, map);
  change([...frames, frame]);
  selected = frame.id;
  drawing = false;
  if (!rect) {
    void tick().then(() => {
      if (disposed) return;
      viewport?.fitAll();
      edit(frame);
    });
  }
}

function edit(f: Frame) {
  const map = maps.get(f.mapId)!;
  if (map.unavailable || saving) return;
  failure = "";
  selected = f.id;
  editing = f.mapId;
  map.visited = true;
  drawing = false;
}
async function remove(f: Frame) {
  const map = maps.get(f.mapId)!;
  if (
    map.draft?.isDirty() &&
    !(await confirmDialog({
      title: "Remove " + map.name + "?",
      message: "This draft will be discarded when you save the layout. You can undo the removal before saving.",
      confirmLabel: "Remove draft",
      danger: true,
    }))
  )
    return;
  if (!map.draft && map.session.current?.isDirty()) {
    failure = "Save your edits to " + map.name + " before removing its frame.";
    return;
  }
  selected = "";
  change(frames.filter((item) => item.id !== f.id));
}

function changedMaps() {
  return items.filter((f) => !f.map.draft && f.map.session.current?.isDirty());
}
function changes() {
  return [
    dirty ? "Canvas layout" : "",
    added.length ? "New maps · " + added.map((f) => maps.get(f.mapId)!.name).join(", ") : "",
    ...changedMaps().map((f) => "Edits to " + f.map.name),
    pending() ? "Finish or cancel the " + pending() + " before saving." : "",
  ]
    .filter(Boolean)
    .join("\n");
}
function pending() {
  return maps.get(editing)?.session.current?.pendingTask?.() ?? null;
}

async function saveLayout(review = false) {
  if (saving || loading || pending() || (revision && !dirty)) return false;
  const newMaps = added.map((f) => {
    const map = maps.get(f.mapId)!;
    return mapInput(f.mapId, map.name.trim(), map.draft!);
  });
  if (!name.trim() || newMaps.some((map) => !map.name)) {
    failure = "Name your canvas and each new map before saving.";
    return false;
  }
  if (
    review &&
    !(await confirmDialog({
      title: "Save canvas and new maps?",
      message: newMaps.map((m) => m.name).join("\n"),
      confirmLabel: "Save",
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
      map.name = m.name;
    }
    if (editing && newMaps.some((m) => m.id === editing)) {
      editing = "";
      onfullscreen?.(false);
    }
    for (const key of maps.keys()) if (!frames.some((f) => f.mapId === key)) maps.delete(key);
    const [entity, ...created] = await Promise.all(
      [id, ...newMaps.map((m) => m.id)].map((key) => project.getEntity(key)),
    );
    if (!entity) throw new Error("The saved canvas is unavailable.");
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
    if (!(await saveLayout())) throw new Error(failure || "Canvas was not saved.");
    completed.push(name);
  }
  saving = true;
  try {
    for (const { map } of changedMaps()) {
      await map.session.current?.save();
      if (map.session.current?.isDirty()) {
        const saved = completed.length ? "Saved " + completed.join(", ") + ". " : "";
        throw new Error(saved + "Could not save " + map.name + ". Remaining changes · " + changes());
      }
      completed.push(map.name);
    }
  } finally {
    saving = false;
  }
}

onMount(() => {
  const unregister = session.registerNativeVectorSession({
    save: saveAll,
    changes,
    saving: () => saving || !!maps.get(editing)?.session.current?.saving?.(),
    isDirty: () => dirty || saving || !!changedMaps().length,
    pendingTask: pending,
    teardown: () => maps.forEach((map) => map.session.current?.teardown()),
  });
  if (initial) void openCanvas();
  return () => {
    disposed = true;
    unregister();
  };
});

function onKey(event: KeyboardEvent) {
  if (!focused || editing || saving || loading || dialogState.open || event.defaultPrevented) return;
  if (event.target instanceof HTMLElement && event.target.closest("input,textarea,select,[contenteditable=true]"))
    return;
  if (event.metaKey || event.ctrlKey) {
    if (event.key.toLowerCase() === "z") history(event.shiftKey);
    else if (event.key.toLowerCase() === "s") void saveLayout();
    else return;
  } else if (event.key === "Escape") {
    viewport?.cancel();
    drawing = false;
    selected = "";
  } else return;
  event.preventDefault();
}
</script>

<svelte:window onkeydown={onKey} />
<section class="canvas-workspace" aria-label="Map canvas" aria-busy={saving}>
  {#if failure}<div role="alert">{failure} <button onclick={() => (failure = "")}>Dismiss</button></div>{/if}
  <div class="layout" hidden={!!editing} inert={saving || !!editing}>
    <WorkspaceTopbar
      title={revision ? name : "Map canvas"}
      subtitle={loading ? "Opening…" : dirty ? "Unsaved layout" : revision ? "Saved layout" : "New canvas"}
      icon={PanelsTopLeft}
      onBack={onback}
      actionsLabel="Canvas actions">
      <button title="Undo layout" aria-label="Undo layout" disabled={!before.length} onclick={() => history(false)}
        ><Undo2 size={16} /></button>
      <button title="Redo layout" aria-label="Redo layout" disabled={!after.length} onclick={() => history(true)}
        ><Redo2 size={16} /></button>
      <button aria-pressed={drawing} disabled={loading || frames.length >= 100} onclick={() => (drawing = !drawing)}
        ><FrameIcon size={15} />Draw frame</button>
      <button disabled={loading || frames.length >= 100} onclick={() => add()}><Plus size={16} />Draw a map</button>
      <button class="primary" disabled={loading || (!!revision && !dirty)} onclick={() => void saveLayout()}
        >{saving ? "Saving…" : saveLabel}</button>
    </WorkspaceTopbar>
    {#if !loading}
      <div class="summary">
        {#if !revision}<input aria-label="Canvas name" maxlength="200" bind:value={name} />{/if}
        {#if frames.length}
          <select aria-label="Select frame" bind:value={selected} onchange={() => (drawing = false)}>
            <option value="">Select frame</option>
            {#each items as item (item.id)}
              <option value={item.id}
                >{item.map.name}{item.map.draft || item.map.session.current?.isDirty() ? " •" : ""}</option>
            {/each}
          </select>
        {/if}
        <span>{frames.length} / 100 frames</span>
        {#if added.length}<span class="new">New maps · {added.map((f) => maps.get(f.mapId)!.name).join(", ")}</span
          >{/if}
      </div>
      <BoardViewport bind:this={viewport} {items} bind:selected {drawing} {add} {edit} {remove} {change} />
    {/if}
  </div>
  {#each maps as [mapId, map] (mapId)}
    {#if map.visited}
      <div class="focused-frame" hidden={editing !== mapId} inert={saving || editing !== mapId}>
        <NativeVectorMapEditor
          focused={focused && editing === mapId && !saving}
          session={map.session}
          {mapId}
          mapName={map.name}
          suspended={editing !== mapId}
          frame={{ canvasName: name, draft: map.draft, preview: map.update, save: () => saveLayout(true) }}
          {onopen}
          onstate={(status, detail) => {
            if (status === "back") editing = "";
            if (status === "fullscreen") onfullscreen?.(!!(detail as { enabled: boolean }).enabled);
          }} />
      </div>
    {/if}
  {/each}
</section>

<style>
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
button.primary {
  background: var(--theme-neutral-text, #273a37);
  color: var(--surface);
}
button:disabled {
  opacity: 0.45;
  cursor: default;
}
.layout :global(.workspace-topbar-actions) {
  flex-wrap: wrap;
}
@container (max-width: 740px) {
  .layout :global(.workspace-topbar) {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
}
</style>
