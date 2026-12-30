<script lang="ts">
import { ui } from "$lib/i18n/ui";
import type { Snippet } from "svelte";
import MapPreview from "./MapPreview.svelte";
import {
  Maximize,
  Minus,
  Plus,
  Pencil,
  Trash2,
  PanelsTopLeft,
  Magnet,
  AlignStartVertical,
  AlignCenterVertical,
  AlignEndVertical,
  AlignStartHorizontal,
  AlignCenterHorizontal,
  AlignEndHorizontal,
  AlignHorizontalSpaceBetween,
  AlignVerticalSpaceBetween,
} from "@lucide/svelte";
import { clamp, dimension, position, fit, editCamera, type Frame, type Camera, type Rect, type preview } from "./model";
import { arrange, groupBounds, snapFrame, translateGroup, type Guides } from "./arrangement";
const actions = [
  ["x", "start", "Align left", AlignStartVertical],
  ["x", "center", "Align centers horizontally", AlignCenterVertical],
  ["x", "end", "Align right", AlignEndVertical],
  ["y", "start", "Align top", AlignStartHorizontal],
  ["y", "center", "Align centers vertically", AlignCenterHorizontal],
  ["y", "end", "Align bottom", AlignEndHorizontal],
  ["x", "distribute", "Distribute horizontally", AlignHorizontalSpaceBetween],
  ["y", "distribute", "Distribute vertically", AlignVerticalSpaceBetween],
] as const;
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
  selection = $bindable(),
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
  selection: string[];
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
const selected = $derived(selection[0] ?? "");
const layout = $derived(items.map(({ map, ...frame }) => frame));
const group = $derived(layout.filter((f) => selection.includes(f.id)));
let snapping = $state(true);
let guides = $state.raw<Guides>({});
let delta = $state.raw<{ x: number; y: number }>();
let dragged = false;
let warning = $state("");
export function toggleSelection(id: string) {
  cancel();
  selection = selection.includes(id) ? selection.filter((key) => key !== id) : [id, ...selection];
}
function shiftGroup(x: number, y: number) {
  change(layout.map((f) => (selection.includes(f.id) ? { ...f, x: f.x + x, y: f.y + y } : f)));
}
function placedFrame(item: Frame) {
  if (delta && selection.includes(item.id)) return placed({ ...item, x: item.x + delta.x, y: item.y + delta.y });
  return placed(ghost && drag?.mode === "resize" && item.id === selected ? ghost : item);
}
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
  dragged = false;
  warning = "";
  if (!live && event.button === 0) {
    if (mode === "move" && event.shiftKey) return;
    if (mode === "draw" || !frame) selection = [];
    else if (!selection.includes(frame.id)) selection = [frame.id];
  }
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
  if (mode === "pan") {
    camera = { ...start, x: start.x + dx, y: start.y + dy };
    return;
  }
  const targets = snapping && !event.altKey ? layout.filter((f) => !selection.includes(f.id)) : [];
  if (mode === "move" && group.length) {
    const initial = groupBounds(group);
    const result = snapFrame(
      { ...initial, x: position(initial.x + x), y: position(initial.y + y) },
      targets,
      start.scale,
      mode,
    );
    const { x: left, y: top } = result.rect;
    delta = translateGroup(group, left - initial.x, top - initial.y);
    guides = result.guides;
  } else if (mode === "draw") {
    const box = board.getBoundingClientRect();
    const result = snapFrame(
      {
        x: position((Math.min(event.clientX, drag.x) - box.left - start.x) / start.scale),
        y: position((Math.min(event.clientY, drag.y) - box.top - start.y) / start.scale),
        width: dimension(Math.abs(x)),
        height: dimension(Math.abs(y)),
      },
      targets,
      start.scale,
      mode,
      { x: x < 0, y: y < 0 },
    );
    ghost = result.rect;
    guides = result.guides;
  } else if (frame && mode === "resize") {
    const result = snapFrame(
      { x: frame.x, y: frame.y, width: dimension(frame.width + x), height: dimension(frame.height + y) },
      targets,
      start.scale,
      mode,
    );
    ghost = result.rect;
    guides = result.guides;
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
  dragged = Math.abs(event.clientX - drag.x) > 2 || Math.abs(event.clientY - drag.y) > 2;
  if (dragged) {
    if (delta) shiftGroup(delta.x, delta.y);
    else if (ghost && drag.mode === "draw") add(ghost);
    else if (ghost && drag.frame) update(drag.frame, ghost);
  }
  cancel();
}
export function cancel() {
  drag = undefined;
  ghost = undefined;
  delta = undefined;
  guides = {};
  warning = "";
}
function placed(box: Rect) {
  return `left:${camera.x + box.x * camera.scale}px;top:${camera.y + box.y * camera.scale}px;width:${box.width * camera.scale}px;height:${box.height * camera.scale}px`;
}
function nudge(event: KeyboardEvent, frame: Frame, resize = false) {
  if (!live && event.shiftKey && event.key === "Enter") {
    event.preventDefault();
    toggleSelection(frame.id);
    return;
  }
  if (event.key === "Enter") {
    event.preventDefault();
    edit(frame);
    return;
  }
  if (live) return;
  const step = event.shiftKey ? 10 : 1;
  const x = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
  const y = event.key === "ArrowUp" ? -step : event.key === "ArrowDown" ? step : 0;
  if (!x && !y) return;
  event.preventDefault();
  if (!selection.includes(frame.id)) selection = [frame.id];
  if (resize) update(frame, { ...frame, width: dimension(frame.width + x), height: dimension(frame.height + y) });
  else {
    const offset = translateGroup(group, x, y);
    shiftGroup(offset.x, offset.y);
  }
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
    data-canvas-board
    role="application"
    aria-label={live ? $ui("Surrounding frames") : $ui("Canvas frames")}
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
      {@const active = selection.includes(item.id)}
      {@const image = item.map.image}
      <div class="frame" class:active data-id={item.id} style={placedFrame(item)}>
        <button
          type="button"
          class="paper"
          aria-label={live ? $ui("Switch to {0}", item.map.name) : $ui("Select {0}", item.map.name)}
          title={live ? $ui("Double-click or press Enter to edit {0}", item.map.name) : undefined}
          disabled={!!live && item.map.unavailable}
          aria-pressed={active}
          onclick={(event) => {
            if (drawing || live || (dragged && event.detail)) return;
            if (event.shiftKey) toggleSelection(item.id);
            else selection = [item.id];
          }}
          ondblclick={() => {
            if (!drawing && !item.map.unavailable) edit(item);
          }}
          onkeydown={(event) => nudge(event, item)}>
          <span class="caption"
            >{item.map.name}{item.map.archived ? $ui(" · Archived") : !item.map.draft ? $ui(" · Linked") : ""}{item.map
              .draft || item.map.session.current?.isDirty()
              ? " •"
              : ""}</span>
          {#if image && (image.paths.length || image.images.length)}
            <svg viewBox={image.viewBox} aria-hidden="true" width="100%" height="100%">
              <MapPreview {image} />
            </svg>
          {:else if active}
            <span class="hint">{item.map.unavailable ? $ui("Map unavailable") : $ui("Double-click to edit")}</span>
          {/if}
        </button>
        {#if active && !drawing && group.length === 1}
          <button
            data-resize
            aria-label={$ui("Resize frame")}
            title={$ui("Drag or use arrow keys to resize")}
            onkeydown={(event) => nudge(event, item, true)}></button>
        {/if}
      </div>
    {/each}
    {#if guides.x !== undefined}<div class="guide vertical" style:left={camera.x + guides.x * camera.scale + "px"}>
      </div>{/if}
    {#if guides.y !== undefined}<div class="guide horizontal" style:top={camera.y + guides.y * camera.scale + "px"}>
      </div>{/if}
    {#if drawing && ghost}
      <div class="frame ghost" style={placed(ghost)}>{ghost.width} × {ghost.height}</div>
    {/if}
  </div>
  {#if live}
    <div class="live-frame" data-id={current?.id} style={focusMode || !current ? undefined : placed(current)}>
      {#if !focusMode && current}
        <span class="live-caption">{$ui("{0} · Editing", current.map.name)}</span>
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
          title={$ui("Return to the active frame")}><Maximize size={14} />{$ui("Center frame")}</button>
        {@render mapNavigation?.()}
        <span>{$ui("Drag outside the frame to pan")}</span>
      </div>
    {/if}
  {:else}
    {#if !items.length && !drawing}
      <div class="empty">
        <PanelsTopLeft size={38} strokeWidth={1.4} />
        <strong>{$ui("Start your first map")}</strong>
        <span>{$ui("Draw a map, add an existing map or drop an image or GeoJSON file here.")}</span>
      </div>
    {/if}
    <div class="controls">
      {#if group.length > 1 && !drawing}
        <strong>{$ui("{0} frames", group.length)}</strong>
        <div class="arrange" role="group" aria-label={$ui("Arrange frames")}>
          {#each actions as [axis, action, label, Icon]}
            <button
              title={$ui(label)}
              aria-label={$ui(label)}
              disabled={action === "distribute" && group.length < 3}
              onclick={() => {
                const next = arrange(layout, selection, axis, action);
                warning = next
                  ? ""
                  : action === "distribute"
                    ? $ui("Move the end frames farther apart to make room.")
                    : $ui("Alignment would exceed the board limit.");
                if (next) change(next);
              }}><Icon size={16} /></button>
          {/each}
        </div>
        {#if warning}<span role="status">{warning}</span>{/if}
      {:else if current && !drawing}
        {#if current.map.draft}<input maxlength="200" aria-label={$ui("New map name")} bind:value={current.map.name} />
        {:else}<strong>{current.map.name}</strong>{/if}
        <span>{ghost?.width ?? current.width} × {ghost?.height ?? current.height}</span>
        <button title={$ui("Zoom to frame")} aria-label={$ui("Zoom to frame")} onclick={() => focusFrame(current)}
          ><Maximize size={14} /></button>
        {#if current.map.archived}
          <button class="edit" onclick={() => restore(current)}>{$ui("Restore map")}</button>
        {:else}
          <button class="edit" disabled={current.map.unavailable} onclick={() => edit(current)}
            ><Pencil size={14} />{$ui("Edit map")}</button>
          <button disabled={current.map.unavailable} onclick={() => importHere(current.mapId)}
            >{$ui("Import here")}</button>
        {/if}
        <button
          title={current.map.draft ? $ui("Remove draft from canvas") : $ui("Remove frame and keep saved map")}
          aria-label={$ui("Remove frame")}
          onclick={() => remove(current)}><Trash2 size={15} /></button>
        {#if current.map.image?.limited}<span>{$ui("Preview limited to 500 shapes")}</span>{/if}
      {:else}
        <span
          >{drawing
            ? $ui("Drag to draw a frame · Esc to cancel")
            : items.length > 1
              ? $ui("Shift-click to select several frames")
              : $ui("Drag to pan · Scroll to zoom")}</span>
      {/if}
      {#if items.length}
        <button
          class="magnet"
          aria-label={$ui("Snap frames")}
          title={$ui("Snap frames to edges and centers (hold Alt to bypass)")}
          aria-pressed={snapping}
          onclick={() => (snapping = !snapping)}><Magnet size={15} />{$ui("Snap")}</button>
      {/if}
      <div class="zoom">
        <button aria-label={$ui("Zoom out")} onclick={() => zoom(0.8)}><Minus size={15} /></button>
        <span>{Math.round(camera.scale * 100)}%</span>
        <button aria-label={$ui("Zoom in")} onclick={() => zoom(1.25)}><Plus size={15} /></button>
        <button onclick={fitAll}><Maximize size={14} />{$ui("Fit all")}</button>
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
.guide {
  position: absolute;
  z-index: 2;
  pointer-events: none;
  background: #c23c85;
}
.guide.vertical {
  top: 0;
  bottom: 0;
  width: 1px;
}
.guide.horizontal {
  left: 0;
  right: 0;
  height: 1px;
}
.arrange {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
}
.arrange button:nth-child(4),
.arrange button:nth-child(7) {
  border-left: 1px solid var(--border);
  border-radius: 0;
}
.controls button:disabled {
  opacity: 0.4;
  cursor: default;
}
.controls .magnet[aria-pressed="true"] {
  background: var(--theme-success-bg, #e1efe9);
  color: var(--theme-success-text, #254f44);
}
.zoom {
  border-left: 1px solid var(--border);
  padding-left: 6px;
  font-variant-numeric: tabular-nums;
  gap: 3px;
}
</style>
