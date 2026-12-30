<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { profileKindCopy, profileComponentCopy, presetCopy } from "../i18n/profile-copy.ts";
import { ui } from "$lib/i18n/ui";
import { tick, untrack } from "svelte";
import { X } from "@lucide/svelte";
import { confirmDialog, saveDiscardDialog } from "$lib/dialogs.svelte";
import { buildModuleContext } from "$lib/modules/context";
import { trapModalTab } from "$lib/shell/modalFocus";
import { formatCalendarDate, GREGORIAN_CALENDAR_ID, parseCalendarDate, type CalendarDate } from "$lib/date";
import * as calendarCache from "$lib/chronology/calendarCache";
import DateEditor from "$lib/date/DateEditor.svelte";
import AsyncEntityPicker from "$lib/entity-lifecycle/AsyncEntityPicker.svelte";
import type { AsyncEntitySearchFn } from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import type { ModuleManifest } from "../../../packages/module-api/src/index";
import loreManifest from "../../../packages/modules/lore/manifest.json";
import timelineManifest from "../../../packages/modules/timeline/manifest.json";
import { loadProfileDefaults, saveProfileDefault, type ProfileDefaults } from "./profileDefaults.ts";
import ProfileSetup from "./ProfileSetup.svelte";
import ProfileCard from "./ProfileCard.svelte";
import ProfileChangeForm from "./ProfileChangeForm.svelte";
import ProfileValueEditor from "./ProfileValueEditor.svelte";
import ProfileDefinitionEditor from "./ProfileDefinitionEditor.svelte";
import ProfileAncestry from "./ProfileAncestry.svelte";
import ProfilePresetManager, { type ProfileEntityTypeOption } from "./ProfilePresetManager.svelte";
import { allocationRemaining, profileValidationErrors, type ProfileDocument } from "./profile.ts";
import { definitionErrors } from "./profileDefinitions.ts";
import {
  ensureBundledProfilePresets,
  loadProfilePresets,
  hasDndAncestryField,
  matchingDndAncestry,
  profilePresetLabel,
  type LoadedProfilePreset,
} from "./profilePresets.ts";
import {
  beginProfileEdit,
  editDirty,
  editPatches,
  profileAt,
  profileSequence,
  transitions,
  unlinkedChangeAt,
  valuePatches,
  type ProfileEdit,
  type StoredProfileChange,
} from "./profileHistory.ts";
import {
  assertProfileCurrent,
  commitProfileEdit,
  createProfile,
  deleteProfile,
  loadProfileTimeline,
  PROFILE_CHANGED_EVENT,
  PROFILE_TIMELINE_EVENT,
  removeProfileEntry,
  resolveEventDates,
  saveProfile,
  unlinkEventProfileChange,
  updateProfileChange,
  type StoredProfile,
} from "./profileStore";

let {
  projectId,
  entityId,
  entityName,
  entityType = null,
  entityTypeOptions = [],
  open = $bindable(false),
  search,
}: {
  projectId: string;
  entityId: string;
  entityName: string;
  entityType?: string | null;
  entityTypeOptions?: ProfileEntityTypeOption[];
  open?: boolean;
  search?: AsyncEntitySearchFn;
} = $props();
const context = $derived(buildModuleContext(loreManifest as unknown as ModuleManifest, projectId));
const timeline = $derived(buildModuleContext(timelineManifest as unknown as ModuleManifest, projectId));
let stored = $state.raw<StoredProfile | null>(null);
let changes = $state.raw<StoredProfileChange[]>([]);
let dates = $state.raw(new Map<string, unknown>());
let names = $state.raw(new Map<string, string>());
let presets = $state.raw<LoadedProfilePreset[]>([]);
let preferences = $state.raw<ProfileDefaults | null>(null);
let setup = $state<ProfileSetup>();
let opener = $state<HTMLButtonElement>();
let manager = $state<"save" | "manage" | null>(null);
let dialog = $state<HTMLElement>();
let body = $state<HTMLElement>();
let error = $state("");
let busy = $state(false),
  loading = $state(true),
  external = $state(false);
let view = $state<"Latest" | "Starting values" | "As of">("Latest");
let tab = $state<"Overview" | "Values" | "History">("Overview");
let date = $state<CalendarDate | null>(null);
let priorView: { date: CalendarDate | null; calendar: string } | null = null;
let calendar = $state(GREGORIAN_CALENDAR_ID);
let invalid = $state(false);
let mode = $state<"read" | "choose" | "starting" | "change" | "remove" | "customize">("read");
let edit = $state.raw<ProfileEdit | null>(null);
let draft = $state.raw<ProfileDocument | null>(null);
let generation = 0,
  request = 0;
const snapshot = $derived(stored?.value);
const sequence = $derived(snapshot ? profileSequence(snapshot, changes, dates) : []);
const skipped = $derived(changes.filter((c) => !sequence.some((row) => row.change.id === c.id)));
let initialField = $state<string>();
function customize(field?: string) {
  if (!snapshot || busy) return;
  initialField = field;
  draft = snapshot;
  mode = "customize";
  if (body) body.scrollTop = 0;
}
const cutoff = $derived(view === "Latest" ? undefined : view === "Starting values" ? null : date);
const current = $derived(
  !snapshot || (view === "As of" && (!date || invalid)) ? null : profileAt(snapshot, sequence, cutoff),
);
const dirty = $derived(
  edit ? editDirty(edit) : draft && snapshot ? JSON.stringify(draft) !== JSON.stringify(snapshot) : false,
);
const count = $derived(edit ? valuePatches(edit.original, edit.draft).length : 0);
const problems = $derived(
  edit && mode === "change"
    ? profileValidationErrors(edit.draft)
    : draft
      ? mode === "customize"
        ? definitionErrors(draft, snapshot, changes)
        : profileValidationErrors(draft)
      : [],
);
const editing = $derived(edit !== null || draft !== null);
const locked = $derived(changes.length > 0);
const saveLabel = $derived(
  mode === "customize"
    ? $ui("Save this Profile")
    : mode === "starting"
      ? $ui("Save starting values")
      : mode === "remove" || (edit?.target && count && !editPatches(edit).length)
        ? $ui("Confirm removal")
        : edit?.target && !count
          ? $ui("Save reason")
          : count === 1
            ? $ui("Save {0} change", count)
            : $ui("Save {0} changes", count),
);

function label(d: CalendarDate) {
  return formatCalendarDate(d) + " · " + d.calendar;
}
function message(e: unknown) {
  return e instanceof Error ? e.message : String(e);
}
function reset() {
  priorView = null;
  edit = null;
  draft = null;
  mode = "read";
  error = "";
  invalid = false;
  if (body) body.scrollTop = 0;
}
function showDate(next: CalendarDate | null) {
  date = next;
  invalid = false;
  if (next) calendar = next.calendar;
}
function startAt(next: CalendarDate | null) {
  view = "As of";
  showDate(next);
}

async function refresh(initial = false) {
  const owner = entityId,
    ctx = context,
    ticket = ++request;
  try {
    if (initial) await ensureBundledProfilePresets(ctx);
    const [{ profile, changes: rows, names: titles, dates: live }, library] = await Promise.all([
      loadProfileTimeline(ctx, owner),
      loadProfilePresets(ctx),
    ]);
    if (ticket !== request) return;
    if (editing) {
      external = true;
      return;
    }
    stored = profile;
    presets = library;
    changes = rows;
    dates = live;
    names = titles;
    external = false;
    error = profile?.error ?? "";
  } catch (e) {
    if (ticket === request) error = message(e);
  } finally {
    if (ticket === request) loading = false;
  }
}
$effect(() => {
  const id = entityId;
  projectId;
  untrack(() => {
    if (generation) open = false;
    generation++;
    stored = null;
    changes = [];
    presets = [];
    manager = null;
    busy = false;
    loading = true;
    external = false;
    reset();
    view = "Latest";
    tab = "Overview";
    date = null;
    calendar = GREGORIAN_CALENDAR_ID;
    void refresh(true);
  });
  const updated = (e: Event) => {
    const detail = (e as CustomEvent).detail;
    if (busy || loading) return;
    if (
      e.type === PROFILE_CHANGED_EVENT
        ? detail.entityId !== id
        : !dates.has(detail.eventId) && !changes.some((c) => c.value.eventId === detail.eventId)
    )
      return;
    if (editing) external = true;
    else void refresh();
  };
  window.addEventListener(PROFILE_CHANGED_EVENT, updated);
  window.addEventListener(PROFILE_TIMELINE_EVENT, updated);
  return () => {
    request++;
    window.removeEventListener(PROFILE_CHANGED_EVENT, updated);
    window.removeEventListener(PROFILE_TIMELINE_EVENT, updated);
  };
});
// Read preferences for each new dialog. Never reinitialize an open setup.
$effect(() => {
  const ctx = context;
  if (!open) {
    preferences = null;
    return;
  }
  let cancelled = false;
  const initial = untrack(() => loading);
  void Promise.all([
    loadProfileDefaults(ctx).catch((e) => ({ defaults: {}, error: message(e) })),
    initial
      ? null
      : loadProfilePresets(ctx).catch((e) => {
          if (!cancelled) error = message(e);
          return null;
        }),
  ]).then(([settings, library]) => {
    if (cancelled) return;
    if (library) presets = library;
    preferences = settings;
  });
  return () => {
    cancelled = true;
  };
});

async function changeDefault(type: string, id: string, library: LoadedProfilePreset[]) {
  if (!preferences) return;
  const ctx = context;
  const current = preferences;
  try {
    const saved = await saveProfileDefault(ctx, current, type, id, library);
    if (current === preferences) preferences = saved;
  } catch (e) {
    const latest = await loadProfileDefaults(ctx).catch((cause) => ({ defaults: {}, error: message(cause) }));
    if (current === preferences) preferences = latest;
    throw new Error("Couldn’t save the default. " + message(e) + " Review the current choice and retry.");
  }
}
$effect(() => {
  if (open && !manager) dialog?.focus();
  if (!open && opener) {
    opener.focus();
    opener = undefined;
  }
});

async function create(sheet: ProfileDocument) {
  if (busy || stored) return;
  const token = generation;
  busy = true;
  request++;
  error = "";
  try {
    const created = await createProfile(context, entityId, sheet);
    if (token !== generation) return;
    stored = created;
    changes = [];
    tab = "Overview";
    view = "Latest";
    await tick();
    dialog?.focus();
  } catch (e) {
    if (token === generation) error = message(e);
  } finally {
    if (token === generation) busy = false;
  }
}

function begin(next: CalendarDate, eventId?: string, targetId?: string, remove = false) {
  if (!snapshot || busy) return;
  try {
    edit = beginProfileEdit(snapshot, changes, dates, next, eventId, targetId);
    mode = remove ? "remove" : "change";
    error = "";
    if (body) body.scrollTop = 0;
  } catch (e) {
    error = message(e);
  }
}
async function chooseEvent(id: string) {
  const token = generation;
  busy = true;
  try {
    const titles = new Map(names);
    const resolved = await resolveEventDates([id], titles);
    if (token !== generation) return;
    const d = parseCalendarDate(resolved.get(id));
    if (!d) throw Error("Choose an event with a start date.");
    dates = new Map([...dates, ...resolved]);
    names = titles;
    busy = false;
    begin(d, id);
  } catch (e) {
    if (token === generation) error = message(e);
  } finally {
    if (token === generation) busy = false;
  }
}

async function save() {
  if (busy || !stored || problems.length) return false;
  if (edit && !edit.target && !count) {
    error = "Change a value before saving.";
    return false;
  }
  const token = generation;
  busy = true;
  error = "";
  try {
    if (edit) {
      const removing = mode === "remove" || !editPatches(edit).length;
      if (removing) {
        if (!edit.target) throw Error("Change at least one value.");
        if (
          !(await confirmDialog({
            title: "Remove this entry?",
            message: "The saved change and its event link will be removed. Other participants stay intact.",
            confirmLabel: "Remove",
            danger: true,
          }))
        )
          return false;
        await assertProfileCurrent(context, entityId, stored, changes, edit);
        await removeProfileEntry(context, timeline, entityId, edit.target, changes);
      } else await commitProfileEdit(context, timeline, entityId, stored, edit);
      if (token !== generation) return false;
      startAt(edit.date);
      tab = "History";
    } else if (draft) {
      if (mode === "starting" && locked) throw Error("Starting values are locked after history begins.");
      await assertProfileCurrent(context, entityId, stored, changes);
      await saveProfile(context, entityId, stored, draft);
      if (token !== generation) return false;
      tab = "Overview";
    } else return false;
    reset();
    await refresh();
    return true;
  } catch (e) {
    if (token === generation) {
      error = message(e);
      external = true;
    }
    return false;
  } finally {
    if (token === generation) busy = false;
  }
}

async function leave() {
  if (busy) return false;
  if (dirty) {
    const choice = await saveDiscardDialog("Save Profile changes?", "You have unsaved edits for " + entityName + ".");
    if (choice === "save") return save();
    if (choice !== "discard") return false;
  }
  if (priorView) {
    calendar = priorView.calendar;
    showDate(priorView.date);
  }
  reset();
  if (external) await refresh();
  return true;
}
async function close() {
  if (busy || manager) return;
  if (setup && !(await setup.mayDiscard())) return;
  if (!(await leave())) return;
  open = false;
}
function onkey(e: KeyboardEvent) {
  if (e.key === "Escape" && !e.isComposing && !e.defaultPrevented) {
    e.stopPropagation();
    e.preventDefault();
    void close();
    return;
  }
  trapModalTab(e, dialog ?? null);
}

async function unlink(row: (typeof sequence)[number]) {
  const { change, date: when } = row;
  const event = change.value.eventId;
  if (!stored || !event || busy) return;
  if (unlinkedChangeAt(changes, when)) {
    error = "A manual entry already exists here. Resolve it before unlinking.";
    return;
  }
  if (
    !(await confirmDialog({
      title: $ui("Keep as a manual change?"),
      message: $ui(
        "Keep the same values and order on {0}. Later values stay unchanged. Moving the event will no longer move this entry.",
        label(when),
      ),
      confirmLabel: $ui("Unlink"),
    }))
  )
    return;
  busy = true;
  try {
    await assertProfileCurrent(
      context,
      entityId,
      stored,
      changes,
      beginProfileEdit(stored.value, changes, dates, when, event, change.id),
    );
    const { eventId, ...rest } = change.value;
    await updateProfileChange(context, entityId, change, { ...rest, date: when });
    if (!changes.some((c) => c.id !== change.id && c.value.eventId === event))
      await unlinkEventProfileChange(timeline, entityId, eventId!);
    await refresh();
  } catch (e) {
    error = message(e);
  } finally {
    busy = false;
  }
}
async function removeProfile() {
  if (
    !stored ||
    busy ||
    !(await confirmDialog({
      title: $ui("Remove Profile?"),
      message: $ui("Remove {0}’s Profile, history and event links? Events and other participants remain.", entityName),
      confirmLabel: $ui("Remove Profile"),
      danger: true,
    }))
  )
    return;
  busy = true;
  try {
    await deleteProfile(context, entityId, stored, timeline);
    await refresh();
    open = false;
  } catch (e) {
    error = message(e);
  } finally {
    busy = false;
  }
}
</script>

{#if loading}<p>{$ui("Loading Profile…")}</p>
{:else}
  {#if stored}<p>
      {$ui(
        "{0} · {1} fields",
        profilePresetLabel(stored.value.presetOrigin, presets) || $ui("Profile"),
        stored.value.components.length,
      )}
    </p>
  {:else}
    <p>{$ui("A Profile tracks traits and how they change over time.")}</p>
  {/if}
  {#if error && !open}<p role="alert">{$nativeErrorText(error)}</p>{/if}
  <button
    class="primary-button inspector"
    type="button"
    onclick={(event) => {
      opener = event.currentTarget;
      open = true;
    }}>{stored ? $ui("Edit Profile") : $ui("Add Profile")}</button>
{/if}

{#snippet dateControl(title: string)}
  <DateEditor
    label={title}
    value={date}
    calendars={calendarCache.snapshot().entities}
    calendar={calendarCache.getDefinition(calendar)}
    selectedCalendarId={calendar}
    onInvalidChange={(bad) => (invalid = bad)}
    onChange={(next) => showDate(parseCalendarDate(next))}
    onClear={() => showDate(null)}
    onSelectCalendar={(id) => {
      calendar = id;
      if (date) showDate({ ...date, calendar: id });
    }} />
{/snippet}

{#if open}
  <div class="overlay" role="presentation" inert={!!manager}>
    <button class="backdrop" type="button" tabindex="-1" aria-label={$ui("Close Profile")} onclick={close}></button>
    <div
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="profile-editor-title"
      tabindex="-1"
      bind:this={dialog}
      onkeydown={onkey}>
      <header>
        <div>
          <small>{$ui("PROFILE")}</small>
          <h2 id="profile-editor-title">{entityName}</h2>
        </div>
        <button type="button" aria-label={$ui("Close Profile")} disabled={busy} onclick={close}><X size={16} /></button>
      </header>
      {#if error}<p class="banner" role="alert">{$nativeErrorText(error)}</p>{/if}
      {#if loading || !preferences}<p>{$ui("Loading Profile…")}</p>
      {:else if !stored}
        <ProfileSetup
          bind:this={setup}
          {preferences}
          ondefault={changeDefault}
          {presets}
          {entityName}
          {entityType}
          {entityTypeOptions}
          {busy}
          oncreate={create}
          oncancel={close}
          onmanage={() => (manager = "manage")}
          onedit={() => (error = "")} />
      {:else}
        <div class="body" bind:this={body} inert={busy}>
          {#if external}<p role="alert">
              {$ui("Saved data changed. Your draft is preserved. Return to the Profile to reload saved values.")}
            </p>{/if}
          {#if stored.invalid}<p>{$ui("This Profile cannot be edited.")}</p>
          {:else if mode === "choose"}
            <h3>{$ui("Record change")}</h3>
            {@render dateControl($ui("Change date"))}
            <div class="line">
              <button type="button" disabled={!date || invalid} onclick={() => date && begin(date)}
                >{date && unlinkedChangeAt(changes, date) ? $ui("Edit manual entry") : $ui("Set values")}</button>
            </div>
            {#if search}<h3>{$ui("Or choose a dated Timeline event")}</h3>
              <AsyncEntityPicker
                {search}
                entityTypes={["daena.timeline:event", "daena.timeline:encounter"]}
                placeholder={$ui("Find event…")}
                ariaLabel={$ui("Find Timeline event")}
                resultsSectionLabel={$ui("Events")}
                dropdown={false}
                onSelect={(e) => chooseEvent(e.id)} />
            {/if}
          {:else if edit}
            <h3>
              {mode === "remove" ? $ui("Review removal") : edit.target ? $ui("Edit entry") : $ui("Record change")} · {label(
                edit.date,
              )}
            </h3>
            <ProfileChangeForm {edit} {names} remove={mode === "remove"} onchange={(next) => (edit = next)} />
          {:else if draft && mode === "customize"}
            <h3>{$ui("Customize this Profile · {0}", entityName)}</h3>
            <p>{$ui("Changes apply only to this Profile. Starting values and existing history are preserved.")}</p>
            <ProfileDefinitionEditor
              document={draft}
              original={stored.value}
              {initialField}
              {changes}
              onchange={(next) => (draft = next)} />
          {:else if draft}
            <h3>{$ui("Edit starting values")}</h3>
            {#if draft.allocation}
              {@const remaining = allocationRemaining(draft)}
              <p>
                {$ui(
                  remaining === 1
                    ? "{0} point remaining · suggested budget"
                    : "{0} points remaining · suggested budget",
                  remaining,
                )}
              </p>
            {/if}
            {#if hasDndAncestryField(draft)}<ProfileAncestry profile={draft} onchange={(next) => (draft = next)} />{/if}
            <ProfileValueEditor
              profile={draft}
              defaults={stored.value}
              onchange={(next) => (draft = next)}
              omitField={hasDndAncestryField(draft) && matchingDndAncestry(draft) ? "tag-species" : undefined} />
          {:else}
            <div class="line">
              {#each ["Starting values", "As of", "Latest"] as choice}
                <button
                  type="button"
                  aria-pressed={view === choice}
                  onclick={() => {
                    view = choice as typeof view;
                    invalid = false;
                    error = "";
                  }}
                  >{choice === "Starting values"
                    ? $ui("Starting values")
                    : choice === "As of"
                      ? $ui("As of")
                      : $ui("Latest")}</button>
              {/each}
              <span class="spacer"></span>
              {#if !locked && view !== "As of"}<button
                  type="button"
                  onclick={() => {
                    mode = "starting";
                    draft = stored!.value;
                  }}>{$ui("Edit starting values")}</button
                >{/if}
              <button
                type="button"
                class="primary-button"
                onclick={() => {
                  priorView = { date, calendar };
                  if (view !== "As of" || invalid) showDate(null);
                  mode = "choose";
                  error = "";
                }}>{$ui("Record change")}</button>
            </div>
            {#if view === "As of"}{@render dateControl("As of")}{/if}
            <div class="line tabs" role="tablist" aria-label={$ui("Profile sections")}>
              {#each ["Overview", "Values", "History"] as section}
                <button
                  type="button"
                  aria-selected={tab === section}
                  role="tab"
                  onclick={() => (tab = section as typeof tab)}>{$ui(section)}</button>
              {/each}
            </div>
            {#if tab === "History"}
              <p>{$ui("All dates · Entries on the same date apply from top to bottom.")}</p>
              {#each sequence as row (row.change.id)}
                {@const eventId = row.change.value.eventId}
                <article>
                  <div class="line">
                    <button
                      type="button"
                      onclick={() => {
                        startAt(row.date);
                        tab = "Overview";
                      }}>{label(row.date)}</button>
                    {#if eventId}<button type="button" onclick={() => begin(row.date, eventId, row.change.id)}
                        >{names.get(eventId) ?? $ui("Timeline event")}</button
                      >{:else}<strong>{$ui("Manual")}</strong>{/if}
                    <span class="spacer"></span>
                    <button type="button" onclick={() => begin(row.date, eventId, row.change.id)}
                      >{$ui("Edit entry")}</button>
                    {#if eventId}<button type="button" onclick={() => unlink(row)}>{$ui("Unlink")}</button>{/if}
                    <button type="button" onclick={() => begin(row.date, eventId, row.change.id, true)}
                      >{$ui("Remove entry")}</button>
                  </div>
                  {#each transitions(row.before, row.after) as d}<p>
                      {d.name} · {d.from} → {d.to}{d.derived ? $ui(" (calculated)") : ""}
                    </p>{:else}<p>
                      {$ui("Existing value retained")} · {row.change.value.patches
                        .map((p) => row.after.components.find((c) => c.id === p.componentId)?.name ?? p.componentId)
                        .join(", ")}
                    </p>{/each}
                  {#if row.change.value.reason}<p>{row.change.value.reason}</p>{/if}
                </article>
              {:else}<p>{$ui("No dated changes yet.")}</p>{/each}
              {#each skipped as row}<p role="alert">
                  {row.error ?? $ui("Missing or undated event")} · {row.value.reason || row.value.eventId || row.id} · {$ui(
                    "Excluded",
                  )}
                </p>{/each}
            {:else if !current}<p>{$ui("Choose a valid date to view these values.")}</p>
            {:else if tab === "Overview"}
              <ProfileCard
                profile={current}
                baseline={stored.value}
                {sequence}
                {names}
                {cutoff}
                detailed
                oncustomize={customize}
                onentry={(row) => begin(row.date, row.change.value.eventId, row.change.id)}
                {presets}
                asOfLabel={view === "As of" && date ? label(date) : view} />
            {:else}
              <ProfileValueEditor profile={current} readonly onchange={() => {}} />
            {/if}
          {/if}
        </div>
        {#if problems.length}<p class="banner" role="alert">{problems[0]}</p>{/if}
        <footer class="dialog-footer">
          {#if mode === "read"}
            <button type="button" class="danger" disabled={busy} onclick={removeProfile}
              >{$ui("Remove Profile")}</button>
            <span class="spacer"></span>
            {#if !stored.invalid}
              <button type="button" disabled={busy} onclick={() => customize()}>{$ui("Customize this Profile")}</button>
              <button type="button" disabled={busy} onclick={() => (manager = "save")}>{$ui("Save as Preset")}</button>
            {/if}
            <button type="button" disabled={busy} onclick={() => (manager = "manage")}>{$ui("Manage presets")}</button>
            <button class="primary-button" type="button" disabled={busy} onclick={close}>{$ui("Done")}</button>
          {:else}
            <button type="button" disabled={busy} onclick={leave}>{$ui("Back to Profile")}</button>
            {#if editing}
              <span class="spacer"></span>
              <button
                type="button"
                class="primary-button"
                disabled={busy ||
                  !!problems.length ||
                  (mode !== "remove" && !dirty) ||
                  !!(edit && !edit.target && !count)}
                onclick={save}>{busy ? $ui("Saving…") : saveLabel}</button>
            {/if}
          {/if}
        </footer>
      {/if}
    </div>
  </div>
{/if}

{#if manager && preferences}
  <ProfilePresetManager
    {preferences}
    ondefault={changeDefault}
    {projectId}
    mode={manager}
    {entityType}
    {entityTypeOptions}
    profile={stored?.value ?? null}
    originId={stored?.value.presetOrigin}
    onClose={() => (manager = null)}
    onUse={setup
      ? async (list, id) => {
          if (!(await setup?.usePreset(list, id))) return false;
          manager = null;
          return true;
        }
      : undefined}
    onChanged={(list) => {
      presets = list.filter((p) => !p.document.hidden);
      setup?.refresh(presets);
    }} />
{/if}

<style>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 300;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  place-items: center;
  padding: 20px;
}
.backdrop {
  position: absolute;
  inset: 0;
  border: 0;
  padding: 0;
  background: rgba(14, 23, 20, 0.62);
  cursor: default;
}
.dialog {
  position: relative;
  display: flex;
  flex-direction: column;
  width: min(900px, 100%);
  max-height: min(90vh, 880px);
  min-width: 0;
  overflow: hidden;
  border: 1px solid var(--line-strong);
  border-radius: 16px;
  background: var(--surface);
  color: var(--ink);
  box-shadow: var(--shadow-lg);
  outline: none;
}
header,
footer,
.line {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}
header,
footer {
  padding: 14px 20px;
  justify-content: space-between;
}
footer {
  border-top: 1px solid var(--line);
}
.spacer {
  flex: 1;
}
small {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.14em;
  color: var(--accent);
}
h2 {
  font: 500 25px/1.2 var(--font-display);
  margin: 3px 0 0;
  overflow-wrap: anywhere;
}
h3 {
  font-size: 15px;
  margin: 0;
}
.body {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  align-content: start;
  gap: 14px;
  min-height: 0;
  overflow: auto;
  padding: 4px 20px 18px;
  overflow-wrap: anywhere;
}
p {
  margin: 4px 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.5;
}
button {
  display: inline-flex;
  justify-content: center;
  align-items: center;
  padding: 7px 11px;
  min-height: 32px;
  background: var(--surface);
  color: var(--ink);
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
button:hover,
button[aria-pressed="true"],
button[aria-selected="true"] {
  background: var(--surface-muted);
  border-color: var(--accent);
}
.primary-button {
  color: var(--on-accent);
  background: var(--accent-dark);
}
.primary-button:hover {
  background: var(--accent);
}
.inspector {
  width: 100%;
}
.banner {
  padding: 8px 20px;
}
.danger,
[role="alert"] {
  color: var(--danger);
}
article {
  padding: 12px;
  background: var(--canvas);
  border-radius: 10px;
}
.tabs {
  border-bottom: 1px solid var(--line);
  padding-bottom: 8px;
}
.tabs button {
  border-color: transparent;
}
.tabs button[aria-selected="true"] {
  background: var(--surface-muted);
  color: var(--ink);
}
@media (max-width: 600px) {
  .overlay {
    padding: 8px;
  }
  header,
  footer,
  .body {
    padding-inline: 12px;
  }
}
</style>
