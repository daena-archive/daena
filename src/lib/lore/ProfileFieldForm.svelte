<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { newComponent, type ProfileComponent, type ProfileComponentKind } from "./profile.ts";

let {
  fields,
  onadd,
  oncancel,
}: {
  fields: ProfileComponent[];
  onadd: (field: ProfileComponent) => void;
  oncancel: () => void;
} = $props();
let name = $state("");
let kind = $state<ProfileComponentKind>("attribute");
let scale = $state("");
let unit = $state("");
let min = $state<number>();
let max = $state<number>();
const numeric = $derived(kind === "attribute" || kind === "skill");
const ranks = $derived(
  scale
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean),
);
const problem = $derived.by(() => {
  if (fields.some((f) => f.name.toLowerCase() === name.trim().toLowerCase()))
    return $ui("This field name is already in use.");
  if (numeric && min != null && max != null && min > max) return $ui("Minimum cannot exceed maximum.");
  if (kind === "proficiency" && (ranks.length < 2 || new Set(ranks).size !== ranks.length))
    return $ui("Enter at least two distinct ranks in order.");
  return "";
});

function add() {
  if (problem || !name.trim()) return;
  const field = newComponent(kind, name);
  if (numeric) {
    if (min != null) field.min = min;
    if (max != null) field.max = max;
  }
  if (kind === "proficiency") {
    field.value = { type: "rank", value: null };
    field.scale = ranks;
  }
  if (field.value.type === "resource") field.value.unit = unit.trim() || null;
  onadd(field);
}
</script>

<form
  onsubmit={(event) => {
    event.preventDefault();
    add();
  }}>
  <label>{$ui("Field name")}<input required bind:value={name} maxlength="80" placeholder={$ui("Courage")} /></label>
  <label
    >{$ui("Kind")}<select value={kind} onchange={(event) => (kind = event.currentTarget.value as ProfileComponentKind)}>
      <option value="attribute">{$ui("Attribute")}</option><option value="skill">{$ui("Skill")}</option>
      <option value="proficiency">{$ui("Proficiency (rank)")}</option>
      <option value="trait">{$ui("Trait (text)")}</option>
      <option value="condition">{$ui("Condition (yes/no)")}</option>
      <option value="resource">{$ui("Resource")}</option>
      <option value="tag">{$ui("Tag")}</option>
    </select></label>
  {#if numeric}
    <label>{$ui("Minimum")}<input type="number" step="any" placeholder={$ui("Optional")} bind:value={min} /></label>
    <label>{$ui("Maximum")}<input type="number" step="any" placeholder={$ui("Optional")} bind:value={max} /></label>
  {:else if kind === "proficiency"}
    <label class="wide"
      >{$ui("Ranks, lowest first")}<input bind:value={scale} placeholder={$ui("Novice, Adept, Expert")} /></label>
  {:else if kind === "resource"}
    <label class="wide">{$ui("Unit")}<input bind:value={unit} placeholder={$ui("Optional")} /></label>
  {/if}
  {#if problem}<span class="wide" role="alert">{problem}</span>{/if}
  <div class="wide">
    <button type="button" onclick={oncancel}>{$ui("Cancel field")}</button>
    <button type="submit" disabled={!!problem || !name.trim()}>{$ui("Add to Profile")}</button>
  </div>
</form>

<style>
form {
  flex-shrink: 0;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 155px), 1fr));
  gap: 10px;
  padding: 12px;
  background: var(--surface-muted);
  border-radius: 10px;
  font-size: 12px;
  color: var(--ink);
}
.wide {
  grid-column: 1/-1;
}
label {
  display: grid;
  gap: 4px;
  min-width: 0;
}
input,
select,
button {
  --control-min-height: 32px;
  min-width: 0;
  min-height: var(--control-min-height);
  padding: 0 8px;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  border-radius: 6px;
  font: inherit;
}
div {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  justify-content: flex-end;
}
button {
  font-weight: 600;
  cursor: pointer;
}
button[type="submit"] {
  background: var(--accent-dark);
  color: var(--on-accent);
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
span {
  color: var(--danger);
}
</style>
