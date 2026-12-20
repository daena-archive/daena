<script lang="ts">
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
  return id ? (names.get(id) ?? "Event " + id) : "Manual";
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
    >Reason<input
      type="text"
      placeholder="Optional"
      value={edit.reason}
      oninput={(e) => onchange({ ...edit, reason: e.currentTarget.value })} /></label>
{/if}
<div class="review" aria-live="polite">
  <strong>{formatCalendarDate(edit.date)} · {edit.date.calendar} · {source(edit.eventId)}</strong>
  {#if remove || (!preview.patches.length && edit.target)}
    <p>This removes the entry{edit.eventId ? " and its event link" : ""}.</p>
  {:else if !preview.patches.length}
    <p>Change a value to record an entry.</p>
  {:else}
    {#each changes as d}<p>{d.name} · {d.from} → {d.to}{d.derived ? " (calculated)" : ""}</p>{/each}
    {#if !changes.length}<p>Existing assignment retained.</p>{/if}
  {/if}
  {#if edit.target && !remove}
    {#each transitions(edit.original, edit.draft) as d}
      <p>Revision · {d.name} · {d.from} → {d.to}</p>
    {/each}
  {/if}
  {#if preview.sameDay.length > 1 || remove || (!preview.patches.length && edit.target)}
    <strong>Same-day order</strong>
    {#each preview.sameDay as row, i}
      <p>
        {i + 1}. {source(row.change.value.eventId)} · {row.change.value.patches
          .map((p) => {
            const field = row.after.components.find((c) => c.id === p.componentId);
            return field ? field.name + " " + (formatProfileValue(field) || "Unset") : p.componentId;
          })
          .join(", ")}
      </p>
    {/each}
    <p>
      End of date · {preview.final.components
        .filter(
          (c) =>
            preview.sameDay.some((row) => row.change.value.patches.some((p) => p.componentId === c.id)) ||
            edit.target?.value.patches.some((p) => p.componentId === c.id),
        )
        .map((c) => c.name + " " + (formatProfileValue(c) || "Unset"))
        .join(", ")}
    </p>
  {/if}
  {#if preview.later.length}
    <details>
      <summary>Later entries with a different starting value ({preview.later.length})</summary>
      {#each preview.later as row}
        <p>
          {formatCalendarDate(row.date)} · {source(row.change.value.eventId)} · {row.diff
            .map((d) => d.name + " " + d.from + " → " + d.to)
            .join(", ")}
        </p>
      {/each}
    </details>
  {/if}
  <p>Latest · {preview.latest.map((d) => d.name + " " + d.from + " → " + d.to).join(", ") || "unchanged"}</p>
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
