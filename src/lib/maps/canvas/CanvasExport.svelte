<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { onMount, untrack } from "svelte";
import { Download, ZoomIn, ZoomOut } from "@lucide/svelte";
import { project } from "$lib/project/client";
import { MAX_FRAMES, pageSize, paintSheet, type SheetFrame, type SheetOptions } from "./presentation";

let {
  frames,
  selection,
  name,
  revision,
  close,
}: {
  frames: SheetFrame[];
  selection: string[];
  name: string;
  revision: number;
  close: () => void;
} = $props();

let dialog: HTMLDialogElement;
let page: HTMLCanvasElement;
let options = $state<SheetOptions>({
  title: untrack(() => (name === "Untitled canvas" ? "" : name)),
  portrait: false,
  stacked: false,
  titles: true,
  legends: true,
  scales: true,
  north: true,
  labels: true,
  backgrounds: true,
});
const switches = [
  ["titles", "Frame titles"],
  ["legends", "Legends"],
  ["scales", "Scale bars"],
  ["north", "North arrows"],
  ["labels", "Map labels"],
  ["backgrounds", "Backgrounds"],
] as const;
const initial = untrack(() => frames.filter((f) => !f.unavailable && selection.includes(f.id)).map((f) => f.id));
let chosen = $state<string[]>(
  initial.length
    ? initial
    : untrack(() =>
        frames
          .filter((f) => !f.unavailable)
          .slice(0, 1)
          .map((f) => f.id),
      ),
);
let titles = $state<Record<string, string>>({});
let format = $state<"png" | "pdf">("png");
let zoom = $state(false);
let saving = $state(false);
let ready = $state(false);
let error = $state("");
let status = $state("");
let retry = $state(0);
const size = $derived(pageSize(options.portrait));
const selected = $derived(
  frames.filter((f) => chosen.includes(f.id)).map((f) => ({ ...f, name: titles[f.id]?.trim() || f.name })),
);
const invalid = $derived(!selected.length || selected.length > MAX_FRAMES || selected.some((f) => f.unavailable));

onMount(() => {
  dialog.showModal();
  const buffer = page;
  const modal = dialog;
  return () => {
    buffer.width = 0;
    modal.close();
  };
});

// Save only a completed preview for the current options and source revision.
// Abort before reusing the same page buffer, including during asset reads.
$effect(() => {
  void revision;
  void retry;
  const framesToDraw = selected;
  const settings = { ...options };
  ready = false;
  error = "";
  status = "";
  if (invalid) return;
  const controller = new AbortController();
  const { signal } = controller;
  const timer = setTimeout(async () => {
    try {
      await paintSheet(page, framesToDraw, settings, signal);
      if (!signal.aborted) ready = true;
    } catch (cause) {
      if (!signal.aborted) error = cause instanceof Error ? cause.message : String(cause);
    }
  }, 140);
  return () => {
    clearTimeout(timer);
    controller.abort();
  };
});

async function save() {
  if (!ready || saving || invalid) return;
  saving = true;
  error = "";
  status = "";
  try {
    const ctx = page.getContext("2d");
    if (!ctx) throw Error($ui("Preview unavailable."));
    const saved = await project.exportMapCanvas(ctx.getImageData(0, 0, page.width, page.height), format);
    status = saved ? $ui("{0} saved.", format.toUpperCase()) : $ui("Export cancelled.");
  } catch (cause) {
    error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    saving = false;
  }
}
</script>

<dialog
  bind:this={dialog}
  aria-label={$ui("Export canvas")}
  oncancel={(e) => {
    e.preventDefault();
    if (!saving) close();
  }}>
  <header>
    <h2>{$ui("Export canvas")}</h2>
    <div class="row">
      <span>{$ui("A4 · 300 dpi · {0} × {1} px", size.width, size.height)}</span>
      <button
        disabled={!ready}
        aria-label={zoom ? $ui("Fit page") : $ui("Actual pixels")}
        onclick={() => (zoom = !zoom)}
        >{#if zoom}<ZoomOut size={16} /> {$ui("Fit page")}{:else}<ZoomIn size={16} /> 100%{/if}</button>
    </div>
  </header>
  <div class="body">
    <div class="stage" class:zoom>
      <canvas bind:this={page} hidden={!ready} aria-label={$ui("Map sheet preview")}></canvas>
      {#if invalid}
        <p>{$ui("Choose one to four available frames.")}</p>
      {:else if !ready && error}
        <button onclick={() => retry++}>{$ui("Retry preview")}</button>
      {:else if !ready}
        <p role="status">{$ui("Preparing preview…")}</p>
      {/if}
    </div>
    <fieldset disabled={saving}>
      <label class="field"
        >{$ui("Sheet title")}<input
          placeholder={$ui("Optional title")}
          maxlength="120"
          bind:value={options.title} /></label>
      <div class="fields">
        <label class="field"
          >{$ui("Orientation")}<select
            value={options.portrait ? "portrait" : "landscape"}
            onchange={(event) => (options.portrait = event.currentTarget.value === "portrait")}
            ><option value="landscape">{$ui("Landscape")}</option><option value="portrait">{$ui("Portrait")}</option
            ></select
          ></label>
        {#if selected.length === 2}
          <label class="field"
            >{$ui("Layout")}<select
              value={options.stacked ? "stacked" : "side"}
              onchange={(event) => (options.stacked = event.currentTarget.value === "stacked")}
              ><option value="side">{$ui("Side by side")}</option><option value="stacked">{$ui("Stacked")}</option
              ></select
            ></label>
        {/if}
      </div>
      <section>
        <div class="row">
          <strong>{$ui("Frames · {0} / {1}", selected.length, MAX_FRAMES)}</strong><button
            class="clear"
            onclick={() => (chosen = [])}>{$ui("Clear")}</button>
        </div>
        <div class="frames">
          {#each frames as frame, i (frame.id)}
            {@const checked = chosen.includes(frame.id)}
            <div class="frame">
              <label>
                <input
                  type="checkbox"
                  value={frame.id}
                  bind:group={chosen}
                  disabled={!checked && (frame.unavailable || chosen.length >= MAX_FRAMES)} />
                <span>{i + 1}. {frame.name}{frame.unavailable ? $ui(" · Unavailable") : ""}</span>
              </label>
              {#if checked && options.titles}
                <input
                  aria-label={$ui("Title for {0}", frame.name)}
                  maxlength="100"
                  placeholder={frame.name}
                  bind:value={titles[frame.id]} />
              {/if}
            </div>
          {/each}
        </div>
      </section>
      <section>
        <strong>{$ui("Map details")}</strong>
        <div class="details">
          {#each switches as [key, label]}
            <label><input type="checkbox" bind:checked={options[key]} />{$ui(label)}</label>
          {/each}
        </div>
        <p>{$ui("Each map fits its own extent and scale. North arrows appear on geographic maps only.")}</p>
      </section>
      <section>
        <label class="field"
          >{$ui("File format")}<select
            value={format}
            onchange={(event) => {
              format = event.currentTarget.value === "pdf" ? "pdf" : "png";
              status = "";
              if (ready) error = "";
            }}>
            <option value="png">{$ui("PNG image")}</option><option value="pdf"
              >{$ui("PDF · single raster page")}</option>
          </select></label>
        <p>{$ui("Includes unsaved map edits. Export settings apply only to this sheet.")}</p>
      </section>
    </fieldset>
  </div>
  <footer>
    {#if error}<span role="alert">{$nativeErrorText(error)}</span>{:else}<span role="status">{status}</span>{/if}
    <button disabled={saving} onclick={close}>{$ui("Close")}</button>
    <button class="primary-button" disabled={!ready || invalid || saving} onclick={save}
      ><Download size={15} />{saving ? $ui("Saving…") : $ui("Export {0}", format.toUpperCase())}</button>
  </footer>
</dialog>

<style>
dialog {
  width: min(1230px, 95vw);
  height: min(880px, 92vh);
  padding: 0;
  color: var(--theme-neutral-text, #263932);
  background: var(--surface);
  border: 1px solid var(--theme-neutral-border, #cdd7d2);
  border-radius: 14px;
  box-shadow: 0 14px 52px #14292335;
  font: 13px system-ui;
  --edge: var(--theme-neutral-border, #cdd7d2);
}
dialog[open] {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
}
dialog::backdrop {
  background: #0f211d65;
}
header,
footer,
.row,
label,
button,
.fields {
  display: flex;
  align-items: center;
  gap: 8px;
}
header,
.row {
  justify-content: space-between;
}
header,
footer {
  padding: 14px 20px;
  flex-wrap: wrap;
}
header {
  border-bottom: 1px solid var(--edge);
}
h2 {
  font-size: 17px;
  margin: 0;
}
.body {
  display: grid;
  min-height: 0;
  grid-template-columns: minmax(0, 1fr) 315px;
}
.stage {
  position: relative;
  display: grid;
  grid-template: 100% / 100%;
  place-items: center;
  overflow: auto;
  background: #dde3e0;
  color: #263932;
  padding: 26px;
}
canvas {
  max-width: 100%;
  max-height: 100%;
  box-shadow: 0 3px 15px #0b29232b;
}
.zoom {
  place-items: start;
  padding: 0;
}
.zoom canvas {
  max-width: none;
  max-height: none;
}
fieldset {
  margin: 0;
  min-width: 0;
  overflow: auto;
  border: none;
  padding: 18px;
}
section {
  margin-top: 16px;
  padding-top: 14px;
  border-top: 1px solid var(--edge);
}
.field {
  flex: 1;
  align-items: stretch;
  flex-direction: column;
  gap: 6px;
  font-weight: 600;
  min-width: 0;
}
.fields {
  margin-top: 12px;
}
button,
select,
input:not([type="checkbox"]) {
  --control-min-height: 34px;
  font: inherit;
  font-weight: 400;
  color: inherit;
  background: var(--surface);
  border: 1px solid var(--edge);
  border-radius: 7px;
  padding: 8px 10px;
  min-width: 0;
}
input[type="checkbox"] {
  accent-color: var(--action-bg);
  margin: 0;
  flex-shrink: 0;
}
label,
button,
select {
  cursor: pointer;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
.clear {
  padding: 3px 7px;
}
.frames {
  max-height: 23vh;
  overflow: auto;
  margin-top: 5px;
}
.frame {
  padding: 6px 0;
  overflow-wrap: anywhere;
}
.frame input:not([type="checkbox"]) {
  box-sizing: border-box;
  width: calc(100% - 21px);
  margin: 6px 0 0 21px;
}
.details {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px 4px;
  margin-top: 12px;
}
p,
header span {
  opacity: 0.78;
  line-height: 1.5;
}
p {
  margin: 10px 0 0;
}
footer {
  border-top: 1px solid var(--edge);
  justify-content: flex-end;
}
footer span {
  flex: 1;
  overflow-wrap: anywhere;
  max-height: 12vh;
  overflow: auto;
}
[role="alert"] {
  color: var(--danger, #b64336);
}
@media (max-width: 760px) {
  .body {
    grid-template-columns: 1fr;
    grid-template-rows: 40% minmax(0, 1fr);
  }
  .stage {
    padding: 12px;
  }
  fieldset {
    padding: 12px;
  }
}
button.primary-button {
  max-width: none;
  border-color: transparent;
  background: var(--action-bg);
  color: var(--action-ink);
}
</style>
