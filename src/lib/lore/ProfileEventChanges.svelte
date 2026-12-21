<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { untrack } from "svelte";
import { saveDiscardDialog, confirmDialog } from "$lib/dialogs.svelte";
import type { ModuleManifest, UUID } from "../../../packages/module-api/src/index";
import type { AsyncEntitySearchFn } from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import { parseCalendarDate } from "$lib/date";
import { project } from "$lib/project/client";
import { buildModuleContext } from "$lib/modules/context";
import AsyncEntityPicker from "$lib/entity-lifecycle/AsyncEntityPicker.svelte";
import loreManifestJson from "../../../packages/modules/lore/manifest.json";
import timelineManifestJson from "../../../packages/modules/timeline/manifest.json";
import { profileValidationErrors } from "./profile.ts";
import {
  beginProfileEdit,
  changesForEvent,
  editDirty,
  editPatches,
  PROFILE_CHANGE_RELATIONSHIP,
  type ProfileEdit,
} from "./profileHistory";
import {
  assertProfileCurrent,
  commitProfileEdit,
  loadProfile,
  loadProfileChanges,
  removeProfileEntry,
  resolveEventDates,
  type StoredProfile,
} from "./profileStore";
import ProfileChangeForm from "./ProfileChangeForm.svelte";

type Row = {
  entityId: string;
  name: string;
  profile: StoredProfile | null;
  edit: ProfileEdit | null;
  names: Map<string, string>;
  removing: boolean;
};
let {
  projectId,
  eventId,
  eventDate,
  search,
  ownerTypes,
}: { projectId: string; eventId: string; eventDate: unknown; search: AsyncEntitySearchFn; ownerTypes: string[] } =
  $props();
const lore = $derived(buildModuleContext(loreManifestJson as unknown as ModuleManifest, projectId));
const timeline = $derived(buildModuleContext(timelineManifestJson as unknown as ModuleManifest, projectId));
const dated = $derived(parseCalendarDate(eventDate));
let rows = $state.raw<Row[]>([]);
let loading = $state(true),
  error = $state(""),
  saving = $state(false);
let generation = 0;
let loadedEvent = "";
const dateKey = $derived(JSON.stringify(eventDate));

$effect(() => {
  const id = eventId;
  dateKey;
  const request = ++generation;
  const pending = loadedEvent === id ? untrack(() => rows.filter((r) => r.edit && editDirty(r.edit))) : [];
  loadedEvent = id;
  loading = true;
  error = "";
  void timeline.relationships
    .list(id as UUID)
    .then(async (links) => {
      const ids = new Set(
        links.filter((r) => r.type === PROFILE_CHANGE_RELATIONSHIP && r.sourceId === id).map((r) => r.targetId),
      );
      const fresh = await Promise.all([...ids].map((owner) => loadRow(owner, false)));
      if (request !== generation) return;
      rows = [
        ...pending,
        ...fresh.filter((r): r is Row => !!r && !pending.some((draft) => draft.entityId === r.entityId)),
      ];
      if (pending.length)
        error =
          "The event date changed. Your unsaved values are still shown at the original date. Discard and reopen to use the new date.";
    })
    .catch((e) => {
      if (request === generation) error = String(e);
    })
    .finally(() => {
      if (request === generation) loading = false;
    });
  return () => {
    generation++;
  };
});

async function loadRow(entityId: string, adding: boolean): Promise<Row | null> {
  const entity = await project.getEntity(entityId);
  if (!entity || entity.deleted) return null;
  const profile = await loadProfile(lore, entityId);
  const changes = profile ? await loadProfileChanges(lore, entityId, profile.value) : [];
  if (!adding && !changesForEvent(changes, eventId).length) return null;
  const names = new Map<string, string>();
  const dates = await resolveEventDates(
    changes.map((c) => c.value.eventId ?? ""),
    names,
  );
  dates.set(eventId, eventDate);
  names.set(eventId, "This event");
  const edit =
    profile && !profile.invalid && dated ? beginProfileEdit(profile.value, changes, dates, dated, eventId) : null;
  return { entityId, name: entity.name, profile, edit, names, removing: false };
}

async function addEntity(id: string) {
  const request = generation;
  try {
    const row = await loadRow(id, true);
    if (request === generation && row && !rows.some((r) => r.entityId === id)) rows = [...rows, row];
  } catch (e) {
    error = String(e);
  }
}
function replace(row: Row, next: Row | null) {
  rows = rows.flatMap((r) => (r.entityId === row.entityId ? (next ? [next] : []) : [r]));
}

async function saveRow(row: Row) {
  if (!row.profile || !row.edit || !dated || saving) return false;
  const edit = row.edit;
  const problem = profileValidationErrors(edit.draft)[0];
  if (problem && !row.removing) {
    error = problem;
    return false;
  }
  const deleting = row.removing || !editPatches(edit).length;
  if (deleting && !edit.target) {
    error = "Change a value to record an entry.";
    return false;
  }
  if (
    deleting &&
    !(await confirmDialog({
      title: "Remove event change?",
      message: "Remove this participant’s change and event link?",
      confirmLabel: "Remove",
      danger: true,
    }))
  )
    return false;
  error = "";
  saving = true;
  try {
    if (deleting && edit.target) {
      await assertProfileCurrent(lore, row.entityId, row.profile, edit.changes, edit);
      await removeProfileEntry(lore, timeline, row.entityId, edit.target, edit.changes);
    } else await commitProfileEdit(lore, timeline, row.entityId, row.profile, edit);
    replace(row, await loadRow(row.entityId, false));
    return true;
  } catch (e) {
    error = e instanceof Error ? e.message : String(e);
    return false;
  } finally {
    saving = false;
  }
}

export async function canLeave() {
  if (saving) return false;
  const pending = rows.filter((r) => r.edit && editDirty(r.edit));
  if (!pending.length) return true;
  const choice = await saveDiscardDialog(
    "Save Profile changes?",
    "Unsaved changes for " + pending.map((r) => r.name).join(", ") + ".",
  );
  if (choice !== "save") return choice === "discard";
  for (const row of pending) if (!(await saveRow(row.removing ? { ...row, removing: false } : row))) return false;
  return true;
}
</script>

{#if loading}<p>{$ui("Loading Profile changes…")}</p>
{:else}
  {#if error}<p role="alert">{$nativeErrorText(error)}</p>{/if}
  {#if !dated}<p>{$ui("Set Starts on this event to date Profile changes.")}</p>{/if}
  <AsyncEntityPicker
    {search}
    entityTypes={ownerTypes}
    excludeIds={rows.map((r) => r.entityId)}
    disabled={saving || !dated}
    placeholder={$ui("Add an entity…")}
    ariaLabel={$ui("Add entity Profile changes")}
    resultsSectionLabel={$ui("Entities")}
    onSelect={(entity) => void addEntity(entity.id)} />
  {#if !rows.length}<p>{$ui("No Profile changes on this event.")}</p>{/if}
  <ul inert={saving}>
    {#each rows as row (row.entityId)}
      <li>
        <div class="head">
          <strong>{row.name}</strong>
          <button
            type="button"
            onclick={() => replace(row, row.edit?.target ? { ...row, removing: !row.removing } : null)}
            >{row.removing ? $ui("Cancel removal") : $ui("Remove")}</button>
        </div>
        {#if !row.profile}<p>{$ui("This entity has no Profile.")}</p>
        {:else if row.profile.invalid}<p>{row.profile.error}</p>
        {:else if row.edit}
          <ProfileChangeForm
            edit={row.edit}
            names={row.names}
            remove={row.removing}
            onchange={(edit) => replace(row, { ...row, edit })} />
          <button
            class="primary-button"
            type="button"
            disabled={saving || (!row.removing && !editDirty(row.edit))}
            onclick={() => saveRow(row)}>{row.removing ? $ui("Confirm removal") : $ui("Save changes")}</button>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
ul,
li {
  display: grid;
  gap: 12px;
  padding: 0;
  min-width: 0;
  grid-template-columns: minmax(0, 1fr);
}
li {
  border-top: 1px solid var(--line);
  padding-block: 12px;
}
p,
.head {
  font-size: 13px;
  color: var(--ink-soft);
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
button {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  padding: 7px 12px;
  border-radius: 7px;
  cursor: pointer;
}
.primary-button {
  background: var(--accent-dark);
  color: var(--on-accent);
}
button:disabled {
  opacity: 0.5;
}
[role="alert"] {
  color: var(--danger);
}
</style>
