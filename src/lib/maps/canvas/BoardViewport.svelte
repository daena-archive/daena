<script lang="ts">
import type { Snippet } from "svelte";
import MapPreview from "./MapPreview.svelte";
import { Maximize, Minus, Plus, Pencil, Trash2, PanelsTopLeft } from "@lucide/svelte";
import { clamp, dimension, position, fit, editCamera, type Frame, type Camera, type Rect, type preview } from "./model";
type Item = Frame & {
  map: {
    name: string;
    draft?: unknown;
    image?: ReturnType<typeof preview>;
    unavailable: boolean;
    archived: boolean;
    session: { current: { isDirty: () => boolean } | null };
  };
};
let {
  items,
  live,
  mapNavigation,
  focusMode = false,
  selected = $bindable(),
  drawing,
  add,
  edit,
  remove,
  restore,
  change,
  importHere,
}: {
  items: Item[];
  live?: Snippet;
  mapNavigation?: Snippet;
  focusMode?: boolean;
  selected: string;
  drawing: boolean;
  add: (rect: Rect) => void;
  edit: (frame: Frame) => void;
  remove: (frame: Frame) => void;
  restore: (frame: Frame) => void;
  importHere: (id: string) => void;
  change: (frames: Frame[]) => void;
} = $props();

let board: HTMLDivElement;
let width = $state(0);
let height = $state(0);
let drag = $state.raw<{
  id: number;
  x: number;
  y: number;
  start: Camera;
  frame?: Frame;
  mode: "pan" | "move" | "resize" | "draw";
}>();
let ghost = $state.raw<Rect>();
const current = $derived(items.find((f) => f.id === selected));
// Svelte resets a manually panned camera when the active frame or the
// available stage size changes. Board edits keep their original camera.
let camera = $derived<Camera>(live && current ? editCamera(current, items, width, height) : { x: 0, y: 0, scale: 1 });
const grid = $derived(24 * 2 ** (Math.log2(camera.scale) % 1));
export function dropPosition(clientX: number, clientY: number) {
  const box = board.getBoundingClientRect();
  return {
    x: position((clientX - box.left - camera.x) / camera.scale),
    y: position((clientY - box.top - camera.y) / camera.scale),
  };
}
export function focusFrame(frame: Frame) {
  cancel();
  camera = fit([frame], board.clientWidth, board.clientHeight);
}
export function fitAll() {
  camera = fit(items, board.clientWidth, board.clientHeight);
}

function zoom(factor: number, x = board.clientWidth / 2, y = board.clientHeight / 2) {
  if (drag) return;
  const base = live && current ? editCamera(current, items, width, height).scale : undefined;
  const scale = clamp(camera.scale * factor, base ? base * 0.55 : 0.000001, base ? base * 1.2 : 8);
  const ratio = scale / camera.scale;
  camera = { x: x - (x - camera.x) * ratio, y: y - (y - camera.y) * ratio, scale };
}
function wheel(event: WheelEvent) {
  event.preventDefault();
  const box = board.getBoundingClientRect();
  zoom(Math.exp(-clamp(event.deltaY, -200, 200) * 0.003), event.clientX - box.left, event.clientY - box.top);
}
function start(event: PointerEvent) {
  if (drag || (event.button !== 0 && event.button !== 1)) return;
  const target = event.target as HTMLElement;
  const frame = items.find((f) => f.id === target.closest<HTMLElement>("[data-id]")?.dataset.id);
  const mode =
    live || event.button === 1
      ? "pan"
      : drawing
        ? "draw"
        : !frame
          ? "pan"
          : target.closest("[data-resize]")
            ? "resize"
            : "move";
  if (!live) selected = mode === "draw" ? "" : (frame?.id ?? "");
  drag = { id: event.pointerId, mode, frame, x: event.clientX, y: event.clientY, start: { ...camera } };
  // Capture on the button to preserve double-click and keyboard activation.
  (target.closest("button") ?? board).setPointerCapture(event.pointerId);
}

function move(event: PointerEvent) {
  if (!drag || drag.id !== event.pointerId) return;
  const { frame, mode, start } = drag;
  const dx = event.clientX - drag.x,
    dy = event.clientY - drag.y;
  const x = dx / start.scale,
    y = dy / start.scale;
  if (mode === "pan") camera = { ...start, x: start.x + dx, y: start.y + dy };
  else if (mode === "draw") {
    const box = board.getBoundingClientRect();
    ghost = {
      x: position((Math.min(event.clientX, drag.x) - box.left - start.x) / start.scale),
      y: position((Math.min(event.clientY, drag.y) - box.top - start.y) / start.scale),
      width: dimension(Math.abs(x)),
      height: dimension(Math.abs(y)),
    };
  } else if (frame) {
    ghost =
      mode === "move"
        ? { x: position(frame.x + x), y: position(frame.y + y), width: frame.width, height: frame.height }
        : { x: frame.x, y: frame.y, width: dimension(frame.width + x), height: dimension(frame.height + y) };
  }
}
function update(frame: Frame, rect: Rect) {
  change(
    items.map(({ map, ...f }) =>
      f.id === frame.id ? { ...f, x: rect.x, y: rect.y, width: rect.width, height: rect.height } : f,
    ),
  );
}
function end(event: PointerEvent) {
  if (!drag || drag.id !== event.pointerId) return;
  move(event);
  if (ghost && (Math.abs(event.clientX - drag.x) > 2 || Math.abs(event.clientY - drag.y) > 2)) {
    if (drag.mode === "draw") add(ghost);
    else if (drag.frame) update(drag.frame, ghost);
  }
  cancel();
}
export function cancel() {
  drag = undefined;
  ghost = undefined;
}
function placed(box: Rect) {
  return `left:${camera.x + box.x * camera.scale}px;top:${camera.y + box.y * camera.scale}px;width:${box.width * camera.scale}px;height:${box.height * camera.scale}px`;
}
function nudge(event: KeyboardEvent, frame: Frame, resize = false) {
  if (event.key === "Enter") {
    event.preventDefault();
    edit(frame);
    return;
  }
  if (live) return;
  selected = frame.id;
  const step = event.shiftKey ? 10 : 1;
  const x = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
  const y = event.key === "ArrowUp" ? -step : event.key === "ArrowDown" ? step : 0;
  if (!x && !y) return;
  event.preventDefault();
  update(
    frame,
    resize
      ? { ...frame, width: dimension(frame.width + x), height: dimension(frame.height + y) }
      : { ...frame, x: position(frame.x + x), y: position(frame.y + y) },
  );
}
</script>

<div
  class="surface"
  class:editing={!!live}
  class:focus-mode={focusMode}
  bind:clientWidth={width}
  bind:clientHeight={height}>
  <div
    class="board"
    class:drawing
    class:panning={drag?.mode === "pan"}
    role="application"
    aria-label={live ? "Surrounding frames" : "Canvas frames"}
    hidden={focusMode}
    bind:this={board}
    onpointerdown={start}
    onpointermove={move}
    onpointerup={end}
    onpointercancel={cancel}
    onwheel={wheel}
    style:background-size={grid + "px " + grid + "px"}
    style:background-position={camera.x + "px " + camera.y + "px"}>
    {#each live ? items.filter((item) => item.id !== selected && !focusMode) : items as item (item.id)}
      {@const active = selected === item.id}
      {@const image = item.map.image}
      <div class="frame" class:active data-id={item.id} style={placed(active && ghost ? ghost : item)}>
        <button
          type="button"
          class="paper"
          aria-label={(live ? "Switch to " : "Select ") + item.map.name}
          title={live ? "Double-click or press Enter to edit " + item.map.name : undefined}
          disabled={!!live && item.map.unavailable}
          aria-pressed={active}
          onclick={() => {
            if (!drawing && !live) selected = item.id;
          }}
          ondblclick={() => {
            if (!drawing && !item.map.unavailable) edit(item);
          }}
          onkeydown={(event) => nudge(event, item)}>
          <span class="caption"
            >{item.map.name}{item.map.archived ? " · Archived" : !item.map.draft ? " · Linked" : ""}{item.map.draft ||
            item.map.session.current?.isDirty()
              ? " •"
              : ""}</span>
          {#if image && (image.paths.length || image.images.length)}
            <svg viewBox={image.viewBox} aria-hidden="true" width="100%" height="100%">
              <MapPreview {image} />
            </svg>
          {:else if active}
            <span class="hint">{item.map.unavailable ? "Map unavailable" : "Double-click to edit"}</span>
          {/if}
        </button>
        {#if active && !drawing}
          <button
            data-resize
            aria-label="Resize frame"
            title="Drag or use arrow keys to resize"
            onkeydown={(event) => nudge(event, item, true)}></button>
        {/if}
      </div>
    {/each}
    {#if drawing && ghost}
      <div class="frame ghost" style={placed(ghost)}>{ghost.width} × {ghost.height}</div>
    {/if}
  </div>
  {#if live}
    <div class="live-frame" data-id={current?.id} style={focusMode || !current ? undefined : placed(current)}>
      {#if !focusMode && current}
        <span class="live-caption">{current.map.name} · Editing</span>
      {/if}
      {@render live()}
    </div>
    {#if !focusMode && current}
      <div class="controls live-controls">
        <button
          onclick={() => {
            cancel();
            camera = editCamera(current, items, width, height);
          }}
          title="Return to the active frame"><Maximize size={14} />Center frame</button>
        {@render mapNavigation?.()}
        <span>Drag outside the frame to pan</span>
      </div>
    {/if}
  {:else}
    {#if !items.length && !drawing}
      <div class="empty">
        <PanelsTopLeft size={38} strokeWidth={1.4} />
        <strong>Start your first map</strong>
        <span>Draw a map, add an existing map or drop an image or GeoJSON file here.</span>
      </div>
    {/if}
    <div class="controls">
      {#if current && !drawing}
        {#if current.map.draft}<input maxlength="200" aria-label="New map name" bind:value={current.map.name} />
        {:else}<strong>{current.map.name}</strong>{/if}
        <span>{ghost?.width ?? current.width} × {ghost?.height ?? current.height}</span>
        <button title="Zoom to frame" aria-label="Zoom to frame" onclick={() => focusFrame(current)}
          ><Maximize size={14} /></button>
        {#if current.map.archived}
          <button class="edit" onclick={() => restore(current)}>Restore map</button>
        {:else}
          <button class="edit" disabled={current.map.unavailable} onclick={() => edit(current)}
            ><Pencil size={14} />Edit map</button>
          <button disabled={current.map.unavailable} onclick={() => importHere(current.mapId)}>Import here</button>
        {/if}
        <button
          title={current.map.draft ? "Remove draft from canvas" : "Remove frame and keep saved map"}
          aria-label="Remove frame"
          onclick={() => remove(current)}><Trash2 size={15} /></button>
        {#if current.map.image?.limited}<span>Preview limited to 500 shapes</span>{/if}
      {:else}
        <span>{drawing ? "Drag to draw a frame · Esc to cancel" : "Drag to pan · Scroll to zoom"}</span>
      {/if}
      <div class="zoom">
        <button aria-label="Zoom out" onclick={() => zoom(0.8)}><Minus size={15} /></button>
        <span>{Math.round(camera.scale * 100)}%</span>
        <button aria-label="Zoom in" onclick={() => zoom(1.25)}><Plus size={15} /></button>
        <button onclick={fitAll}><Maximize size={14} />Fit all</button>
      </div>
    </div>
  {/if}
</div>

<style>
.surface {
  container-type: inline-size;
  position: relative;
  min-height: 0;
  flex: 1;
  overflow: hidden;
  --ink: var(--theme-neutral-text, #293937);
  --border: var(--theme-neutral-border, #ccd4d0);
  --frame-accent: var(--accent, #42786c);
  color: var(--ink);
}
.editing .frame {
  opacity: 0.74;
}
.editing .frame:is(:hover, :focus-within) {
  opacity: 1;
}
.editing .paper {
  cursor: grab;
}
.editing .board.panning .paper {
  cursor: grabbing;
}
.live-frame {
  position: absolute;
  z-index: 1;
  background: var(--surface);
  outline: 2px solid var(--frame-accent);
  box-shadow: 0 6px 20px #12281f1c;
}
.live-caption {
  position: absolute;
  bottom: calc(100% + 2px);
  left: -2px;
  background: var(--frame-accent);
  color: var(--surface);
  padding: 4px 9px;
  border-radius: 5px 5px 0 0;
  max-width: 100%;
  text-overflow: ellipsis;
  white-space: nowrap;
  overflow: hidden;
  font-size: 12px;
  font-weight: 600;
  pointer-events: none;
}
.focus-mode .live-frame {
  inset: 0;
  outline: none;
}
.surface .live-controls {
  bottom: 9px;
  padding: 3px 7px;
  gap: 12px;
}
.live-controls span {
  opacity: 0.75;
  padding-right: 6px;
}
@container (max-width: 610px) {
  .live-controls span {
    display: none;
  }
}
.board {
  position: absolute;
  inset: 0;
  touch-action: none;
  user-select: none;
  cursor: grab;
  background-color: color-mix(in srgb, var(--ink) 4%, var(--surface));
  background-image: radial-gradient(circle, color-mix(in srgb, var(--ink) 20%, transparent) 1px, transparent 1.2px);
}
.panning {
  cursor: grabbing;
}
.frame {
  position: absolute;
  box-shadow: 0 3px 14px #14262312;
  outline: 1px solid var(--border);
  background: var(--surface);
}
.frame.active,
.frame:hover {
  outline: 2px solid var(--frame-accent);
}
.frame.active {
  z-index: 1;
}
.paper {
  display: grid;
  place-items: center;
  position: relative;
  border: none;
  background: none;
  color: inherit;
  font: inherit;
  cursor: move;
  width: 100%;
  height: 100%;
  padding: 0;
  min-width: 0;
  min-height: 0;
}
.paper svg {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.caption {
  position: absolute;
  bottom: 100%;
  left: 0;
  font-size: 12px;
  font-weight: 600;
  padding-bottom: 7px;
  white-space: nowrap;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
}
.active .caption {
  color: var(--frame-accent);
}
.hint {
  overflow: hidden;
  white-space: nowrap;
  width: 100%;
  font-size: 12px;
  opacity: 0.65;
}
[data-resize] {
  position: absolute;
  bottom: -6px;
  right: -6px;
  width: 14px;
  height: 14px;
  border: 2px solid var(--frame-accent);
  border-radius: 3px;
  background: var(--surface);
  cursor: nwse-resize;
  padding: 0;
}
.drawing {
  cursor: crosshair;
}
.drawing .frame {
  pointer-events: none;
}
.ghost {
  opacity: 0.75;
  border: 2px dashed var(--frame-accent);
  display: grid;
  place-items: center;
}
.empty {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  pointer-events: none;
  font-size: 14px;
  text-align: center;
}
.empty strong {
  font-size: 21px;
}
.controls,
.zoom,
.controls button {
  display: flex;
  gap: 8px;
  align-items: center;
}
.controls {
  position: absolute;
  bottom: 16px;
  left: 50%;
  transform: translateX(-50%);
  max-width: calc(100% - 28px);
  width: max-content;
  flex-wrap: wrap;
  justify-content: center;
  padding: 7px 10px;
  border: 1px solid var(--border);
  background: var(--surface);
  border-radius: 11px;
  box-shadow: 0 4px 20px #15271f16;
  font-size: 12px;
  z-index: 2;
}
.controls strong {
  max-width: 150px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.controls button,
.controls input {
  border: 1px solid transparent;
  background: transparent;
  padding: 6px 7px;
  border-radius: 6px;
  font: inherit;
  color: inherit;
}
.controls button {
  cursor: pointer;
  white-space: nowrap;
}
.controls button:hover {
  background: color-mix(in srgb, var(--ink) 9%, transparent);
}
.controls input {
  border-color: var(--border);
  width: 120px;
}
.controls button.edit {
  color: var(--surface);
  background: var(--ink);
}
.zoom {
  border-left: 1px solid var(--border);
  padding-left: 6px;
  font-variant-numeric: tabular-nums;
  gap: 3px;
}
</style>
