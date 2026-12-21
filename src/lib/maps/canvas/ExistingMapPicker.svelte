<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { onMount } from "svelte";
import { Link2, Plus } from "@lucide/svelte";
import { project } from "$lib/project/client";
import type { CanvasMap, Frame } from "./model";

let { frames, place, cancel }: { frames: Frame[]; place: (map: CanvasMap) => void; cancel: () => void } = $props();
let dialog: HTMLDialogElement;
let search: HTMLInputElement;
let query = $state("");
let maps = $state.raw<CanvasMap[]>();
let failure = $state("");
const matches = $derived(maps?.filter((m) => m.name.toLowerCase().includes(query.trim().toLowerCase())));
onMount(() => {
  dialog.showModal();
  search.focus();
  void project
    .canvasMaps()
    .then((rows) => (maps = rows.filter((m) => !m.archiveRevision)))
    .catch((cause) => (failure = String(cause)));
  return () => dialog.close();
});
</script>

<dialog bind:this={dialog} aria-label={$ui("Add existing map")} oncancel={cancel}>
  <h2><Link2 size={18} />{$ui("Add existing map")}</h2>
  <p>
    {$ui("Each frame links to the original map. Saving edits updates that map everywhere. Removing the frame keeps the map.")}
  </p>
  <input
    type="search"
    bind:this={search}
    aria-label={$ui("Search saved maps")}
    placeholder={$ui("Search saved maps")}
    bind:value={query} />
  <div class="results">
    {#if failure}<p role="alert">{$nativeErrorText(failure)}</p>
    {:else if !matches}<p role="status">{$ui("Loading maps…")}</p>
    {:else}
      {#each matches as map (map.id)}
        {@const placed = frames.some((f) => f.mapId === map.id)}
        <button disabled={placed} aria-label={$ui("Place {0}", map.name)} onclick={() => place(map)}>
          <span
            >{map.name}<small
              >{$ui("{0} · {1}", map.coordinateSpace.kind === "image"
                ? $ui("Image")
                : map.coordinateSpace.kind === "geographic"
                  ? $ui("Geographic")
                  : $ui("Local"), map.canvases.length ? map.canvases.join(", ") : $ui("Standalone"))}</small
            ></span>
          {#if placed}<small>{$ui("On canvas")}</small>{:else}<Plus size={16} />{/if}
        </button>
      {:else}
        <p role="status">
          {maps?.length
            ? $ui("No maps match your search.")
            : $ui("No saved authored maps yet. Draw a map or import a file to get started.")}
        </p>
      {/each}
    {/if}
  </div>
  <button class="cancel" onclick={cancel}>{$ui("Cancel")}</button>
</dialog>

<style>
dialog {
  width: min(460px, 90vw);
  max-height: 90vh;
  border: 1px solid var(--theme-neutral-border, #ccd4d0);
  background: var(--surface);
  color: var(--theme-neutral-text, #263932);
  border-radius: 16px;
  box-shadow: 0 14px 52px #14292335;
  font-size: 13px;
  padding: 22px;
}
dialog::backdrop {
  background: #0f211d55;
}
h2,
button {
  display: flex;
  align-items: center;
  gap: 10px;
}
h2 {
  font-size: 17px;
  margin: 0;
}
p {
  line-height: 1.5;
}
input,
button {
  border: 1px solid var(--theme-neutral-border, #ccd4d0);
  border-radius: 8px;
  color: inherit;
  font: inherit;
  padding: 9px 12px;
  background: transparent;
}
input,
.results button {
  width: 100%;
}
.results {
  max-height: 40vh;
  overflow: auto;
  margin: 12px 0;
}
.results button {
  border: 0;
  justify-content: space-between;
  text-align: left;
  font-weight: 600;
}
span {
  min-width: 0;
  overflow-wrap: anywhere;
}
small {
  display: block;
  font-weight: 400;
  font-size: 12px;
  opacity: 0.8;
  margin-top: 2px;
}
button:enabled {
  cursor: pointer;
}
button:disabled {
  opacity: 0.6;
}
button:hover:enabled,
button:focus-visible {
  background: color-mix(in srgb, currentColor 8%, transparent);
}
.cancel {
  margin-left: auto;
}
</style>
