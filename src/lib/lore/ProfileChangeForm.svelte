<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { formatCalendarDate } from "$lib/date";
import { formatProfileValue, type ProfileDocument } from "./profile.ts";
import { previewChange, transitions, type ProfileEdit } from "./profileHistory.ts";
import ProfileValueEditor from "./ProfileValueEditor.svelte";
import ProfileAncestry from "./ProfileAncestry.svelte";
import { hasDndAncestryField, matchingDndAncestry } from "./profilePresets.ts";
let {
  edit,
  onchange,
  names = new Map(),
  remove = false,
}: {
  edit: ProfileEdit;
  onchange: (next: ProfileEdit) => void;
  names?: ReadonlyMap<string, string>;
  remove?: boolean;
} = $props();
const preview = $derived(previewChange(edit, remove));
const changes = $derived(transitions(edit.before, edit.draft));
const dnd = $derived(hasDndAncestryField(edit.draft));
function update(draft: ProfileDocument) {
  onchange({ ...edit, draft });
}
function source(id?: string) {
  return id ? (names.get(id) ?? $ui("Event {0}", id)) : $ui("Manual");
}
</script>

{#if !remove}
  {#if dnd}<ProfileAncestry profile={edit.draft} onchange={update} />{/if}
  <ProfileValueEditor
    profile={edit.draft}
    defaults={edit.original}
    onchange={update}
    omitField={dnd && matchingDndAncestry(edit.draft) ? "tag-species" : undefined} />
  <label
    >{$ui("Reason")}<input
      type="text"
      placeholder={$ui("Optional")}
      value={edit.reason}
      oninput={(e) => onchange({ ...edit, reason: e.currentTarget.value })} /></label>
{/if}
<div class="review" aria-live="polite">
  <strong>{formatCalendarDate(edit.date)} · {edit.date.calendar} · {source(edit.eventId)}</strong>
  {#if remove || (!preview.patches.length && edit.target)}
    <p>{edit.eventId ? $ui("This removes the entry and its event link.") : $ui("This removes the entry.")}</p>
  {:else if !preview.patches.length}
    <p>{$ui("Change a value to record an entry.")}</p>
  {:else}
    {#each changes as d}<p>{d.name} · {d.from} → {d.to}{d.derived ? $ui(" (calculated)") : ""}</p>{/each}
    {#if !changes.length}<p>{$ui("Existing assignment retained.")}</p>{/if}
  {/if}
  {#if edit.target && !remove}
    {#each transitions(edit.original, edit.draft) as d}
      <p>{$ui("Revision · {0} · {1} → {2}", d.name, d.from, d.to)}</p>
    {/each}
  {/if}
  {#if preview.sameDay.length > 1 || remove || (!preview.patches.length && edit.target)}
    <strong>{$ui("Same-day order")}</strong>
    {#each preview.sameDay as row, i}
      <p>
        {i + 1}. {source(row.change.value.eventId)} · {row.change.value.patches
          .map((p) => {
            const field = row.after.components.find((c) => c.id === p.componentId);
            return field ? field.name + " " + (formatProfileValue(field) || $ui("Unset")) : p.componentId;
          })
          .join(", ")}
      </p>
    {/each}
    <p>
      {$ui(
        "End of date · {0}",
        preview.final.components
          .filter(
            (c) =>
              preview.sameDay.some((row) => row.change.value.patches.some((p) => p.componentId === c.id)) ||
              edit.target?.value.patches.some((p) => p.componentId === c.id),
          )
          .map((c) => c.name + " " + (formatProfileValue(c) || $ui("Unset")))
          .join(", "),
      )}
    </p>
  {/if}
  {#if preview.later.length}
    <details>
      <summary>{$ui("Later entries with a different starting value ({0})", preview.later.length)}</summary>
      {#each preview.later as row}
        <p>
          {formatCalendarDate(row.date)} · {source(row.change.value.eventId)} · {row.diff
            .map((d) => d.name + " " + d.from + " → " + d.to)
            .join(", ")}
        </p>
      {/each}
    </details>
  {/if}
  <p>
    {$ui(
      "Latest · {0}",
      preview.latest.map((d) => d.name + " " + d.from + " → " + d.to).join(", ") || $ui("unchanged"),
    )}
  </p>
</div>

<style>
label {
  display: grid;
  gap: 6px;
  font-size: 12px;
  color: var(--ink-soft);
}
input {
  min-width: 0;
  border: 1px solid var(--line-strong);
  background: var(--surface);
  color: var(--ink);
  border-radius: 8px;
  padding: 8px;
}
.review {
  display: grid;
  gap: 6px;
  padding: 12px;
  border-radius: 10px;
  background: var(--surface-muted);
  font-size: 12px;
  color: var(--ink);
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
}
p {
  margin: 0;
}
</style>
