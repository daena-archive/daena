<script lang="ts">
import { displayLanguage } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import { RotateCcw } from "@lucide/svelte";
import { EPOCH_MAX, EPOCH_MIN, EPOCH_STEP, clampEpoch, parseEpochYears } from "./epoch-utils";

let {
  value,
  disabled = false,
  oncommit,
}: {
  value: number;
  disabled?: boolean;
  oncommit: (year: number) => void;
} = $props();

let preview = $state<number | null>(null);
let pointer: number | null = null;
let dragOrigin = 0;
let invalid = $state(false);
const year = $derived(preview ?? value);
const label = $derived(
  year === 0
    ? $ui("Reference epoch")
    : year < 0
      ? $ui(
          Math.abs(year) === 1 ? "{0} year before epoch" : "{0} years before epoch",
          Math.abs(year).toLocaleString($displayLanguage),
        )
      : $ui(
          Math.abs(year) === 1 ? "{0} year after epoch" : "{0} years after epoch",
          Math.abs(year).toLocaleString($displayLanguage),
        ),
);

function commit(next: number) {
  preview = null;
  invalid = false;
  if (!disabled && next !== value) oncommit(next);
}

function endDrag(event: PointerEvent) {
  if (event.pointerId !== pointer) return;
  pointer = null;
  if (event.type === "pointerup" && preview !== null && dragOrigin === value) commit(preview);
  else preview = null;
}

function enterYear(field: HTMLInputElement) {
  const next = parseEpochYears(field.value);
  if (next === null) {
    invalid = true;
    field.value = String(value);
    return;
  }
  field.value = String(next);
  commit(next);
}
</script>

<svelte:window
  onpointerup={endDrag}
  onpointercancel={endDrag}
  onblur={() => {
    pointer = null;
    preview = null;
  }} />

<div class="epoch" role="group" aria-label={$ui("World epoch")}>
  <div class="readout">
    <strong>{label}</strong>
    <input
      type="text"
      class="year"
      autocomplete="off"
      spellcheck="false"
      aria-label={$ui("Years from epoch")}
      title={$ui("Signed years from the reference epoch")}
      value={year}
      {disabled}
      onchange={(event) => enterYear(event.currentTarget)}
      onkeydown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          enterYear(event.currentTarget);
        } else if (event.key === "Escape") {
          event.preventDefault();
          event.currentTarget.value = String(value);
          invalid = false;
        }
      }} />
    <button
      type="button"
      aria-label={$ui("Reset to reference epoch")}
      title={$ui("Reset to reference epoch")}
      disabled={disabled || (!year && !invalid)}
      onclick={() => commit(0)}><RotateCcw size={14} /></button>
  </div>
  <div class="scale">
    <input
      type="range"
      min={EPOCH_MIN}
      max={EPOCH_MAX}
      step="1"
      aria-label={$ui("Epoch offset")}
      title={$ui("Arrow keys move 10 years. Hold Shift for 1,000 years.")}
      aria-valuetext={label}
      value={year}
      {disabled}
      onpointerdown={(event) => {
        if (event.button !== 0 || disabled) return;
        pointer = event.pointerId;
        dragOrigin = value;
        preview = value;
      }}
      oninput={(event) => {
        const field = event.currentTarget;
        const next = clampEpoch(field.valueAsNumber, EPOCH_STEP);
        if (pointer === null) commit(next);
        else if (preview !== null && value === dragOrigin) preview = next;
        else field.value = String(value);
      }}
      onkeydown={(event) => {
        if (event.key === "Escape" && preview !== null) {
          event.preventDefault();
          preview = null;
          event.currentTarget.value = String(value);
        }
        if (!["ArrowLeft", "ArrowDown", "ArrowRight", "ArrowUp"].includes(event.key)) return;
        event.preventDefault();
        const direction = event.key === "ArrowLeft" || event.key === "ArrowDown" ? -1 : 1;
        commit(clampEpoch(year + direction * (event.shiftKey ? 1000 : EPOCH_STEP)));
      }} />
    <div class="ticks" aria-hidden="true"><span>−100k</span><span>0</span><span>+100k</span></div>
  </div>
  {#if invalid}<small role="alert">{$ui("Enter a whole year from −100,000 to +100,000.")}</small>{/if}
</div>

<style>
.epoch {
  padding: 8px 10px 6px;
  border: 1px solid #405047;
  border-radius: 9px;
  background: #101d18f5;
  color: #edf2ec;
  font: 12px/1.35 system-ui;
  font-variant-numeric: tabular-nums;
}
.readout {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 5.5em auto;
  gap: 6px;
  align-items: center;
}
strong {
  font-size: 11px;
  font-weight: 600;
  overflow-wrap: anywhere;
}
button,
.year {
  font: inherit;
  color: inherit;
  background: #1c3028;
  border: 1px solid #496154;
  border-radius: 6px;
  height: 27px;
  box-sizing: border-box;
}
button {
  display: grid;
  place-items: center;
  cursor: pointer;
  width: 27px;
  padding: 0;
}
button:enabled:hover {
  background: #355447;
}
:disabled {
  opacity: 0.55;
  cursor: default;
}
.year {
  width: 100%;
  padding: 3px 5px;
  text-align: right;
}
.scale {
  position: relative;
  margin-top: 3px;
}
.scale::before {
  content: "";
  position: absolute;
  left: 50%;
  width: 1px;
  top: 3px;
  height: 18px;
  background: #c4cfc6;
  pointer-events: none;
}
input[type="range"] {
  position: relative;
  display: block;
  margin: 0;
  width: 100%;
  height: 24px;
  accent-color: #e2bc84;
  cursor: ew-resize;
}
.ticks {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  color: #bdcec4;
  font-size: 10px;
}
.ticks span:last-child {
  text-align: right;
}
small {
  display: block;
  color: #ffc18a;
  margin-top: 5px;
}
</style>
