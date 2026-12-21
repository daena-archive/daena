<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { dimension, position, type Frame, type Rect } from "./model";

let {
  item,
  update,
}: {
  item: Frame & { map: { name: string; draft?: unknown; archived: boolean; unavailable: boolean } };
  update?: (rect: Partial<Rect>) => void;
} = $props();

const fields = [
  ["x", "X", "Frame X"],
  ["y", "Y", "Frame Y"],
  ["width", "W", "Frame width"],
  ["height", "H", "Frame height"],
] as const;

function apply(key: keyof Rect, input: HTMLInputElement) {
  const clamp = key === "x" || key === "y" ? position : dimension;
  const value = Number.isFinite(input.valueAsNumber) ? clamp(input.valueAsNumber) : item[key];
  input.value = String(value);
  if (value !== item[key]) update?.({ [key]: value });
}
</script>

<section>
  <h3>{$ui("Frame")}</h3>
  <strong>{item.map.name}</strong>
  <p>
    {item.map.archived
      ? $ui("Archived")
      : item.map.unavailable
        ? $ui("Unavailable")
        : item.map.draft
          ? $ui("New map · Saves with canvas")
          : $ui("Linked map · Edits update the original")}
  </p>
  <h3>{$ui("Position and size")}</h3>
  <div class="coords">
    {#each fields as [key, label, description] (key)}
      <label
        >{label}
        {#if update}
          <input
            aria-label={$ui(description)}
            type="number"
            step="1"
            value={item[key]}
            onchange={(event) => apply(key, event.currentTarget)} />
        {:else}
          <span>{item[key]}</span>
        {/if}
      </label>
    {/each}
  </div>
  <p>
    {update
      ? $ui("Changes affect the frame on the board. Map coordinates stay fixed.")
      : $ui("Return to the board to move or resize this frame.")}
  </p>
</section>

<style>
section {
  padding: 16px 14px;
  font-size: 12px;
  color: var(--theme-neutral-text, #263932);
}
h3 {
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  margin: 0 0 12px;
}
strong {
  font-size: 14px;
  overflow-wrap: anywhere;
}
p {
  line-height: 1.45;
  opacity: 0.78;
  margin: 6px 0 18px;
}
.coords {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 7px;
  margin-bottom: 10px;
}
label {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  font-weight: 600;
  color: var(--theme-neutral-text-soft, #536460);
}
span,
input {
  min-width: 0;
  font: inherit;
  font-size: 12px;
  font-weight: 400;
  font-variant-numeric: tabular-nums;
  color: var(--theme-neutral-text, #263932);
}
input {
  width: 100%;
  padding: 6px 5px;
  border: 1px solid var(--theme-neutral-border, #d9dedc);
  background: var(--surface);
  border-radius: 6px;
}
</style>
