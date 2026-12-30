<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { presetCopy } from "../i18n/profile-copy.ts";
import { ui } from "$lib/i18n/ui";
import ProfileDefaultPicker from "./ProfileDefaultPicker.svelte";
import type { DefaultControls } from "./profileDefaults.ts";
import type { ModuleManifest } from "../../../packages/module-api/src/index";
import { X } from "@lucide/svelte";
import { buildModuleContext } from "$lib/modules/context";
import { trapModalTab } from "$lib/shell/modalFocus";
import loreManifestJson from "../../../packages/modules/lore/manifest.json";
import ProfileDefinitionEditor from "./ProfileDefinitionEditor.svelte";
import { definitionErrors, presetDifference } from "./profileDefinitions.ts";
import { emptyProfile, parseProfile, type ProfileDocument } from "./profile.ts";
import { BUNDLED_PROFILE_PRESET_SEEDS } from "./profilePresetSeed.ts";
import { draftLeaveDialog } from "$lib/dialogs.svelte";
import {
  bundledPresetDocument,
  applyPresetFields,
  blankProfilePreset,
  createProfilePreset,
  deleteProfilePreset,
  duplicatedProfilePreset,
  groupManagerProfilePresets,
  loadAllProfilePresets,
  presetFromProfile,
  PROFILE_PRESET_ICON_KEYS,
  profilePresetIconKey,
  qualifiedProfileEntityType,
  resetBundledProfilePreset,
  setProfilePresetHidden,
  updateProfilePreset,
  type LoadedProfilePreset,
  type ProfilePresetDocument,
  type ProfilePresetIconKey,
} from "./profilePresets.ts";

export type ProfileEntityTypeOption = { id: string; label: string };

let {
  preferences,
  ondefault,
  projectId,
  mode = "manage",
  entityType = null,
  entityTypeOptions = [],
  profile = null,
  originId = undefined,
  onClose,
  onChanged,
  onUse,
}: DefaultControls & {
  projectId: string;
  mode?: "manage" | "save";
  entityType?: string | null;
  entityTypeOptions?: ProfileEntityTypeOption[];
  profile?: ProfileDocument | null;
  originId?: string;
  onClose: () => void;
  onChanged: (presets: LoadedProfilePreset[]) => void;
  onUse?: (list: LoadedProfilePreset[], id: string) => Promise<boolean>;
} = $props();

const context = $derived(buildModuleContext(loreManifestJson as unknown as ModuleManifest, projectId));
let presets = $state<LoadedProfilePreset[]>([]);
let loading = $state(true);
let busy = $state(false);
let error = $state("");
let editing = $state<LoadedProfilePreset | null>(null);
let creating = $state(false);
const saving = $derived(mode === "save");
let name = $state("");
let description = $state("");
let genre = $state("");
let icon = $state<ProfilePresetIconKey>("custom");
let selectedTypes = $state<string[]>([]);
let definition = $state.raw<ProfileDocument>(emptyProfile());
let initial = $state("");
let filter = $state("");
let savedId = $state("");
const problems = $derived(definitionErrors(definition));
const valid = $derived(!!name.trim() && !problems.length);
let nameInput = $state<HTMLInputElement>();
function snapshot() {
  return JSON.stringify([name, description, genre, icon, selectedTypes, definition]);
}

let dialogEl = $state<HTMLElement | null>(null);

let pending = $state<{ title: string; message: string; confirmLabel: string; run: () => Promise<void> } | null>(null);

const genres = $derived(
  [...new Set(presets.map((preset) => preset.document.genre).filter((value): value is string => Boolean(value)))].sort(
    (left, right) => left.localeCompare(right),
  ),
);
const typeOptions = $derived.by(() => {
  const options = [...entityTypeOptions];
  const current = qualifiedProfileEntityType(entityType);
  if (current && !options.some((option) => option.id === current)) options.push({ id: current, label: current });
  for (const id of selectedTypes) {
    if (!options.some((option) => option.id === id)) options.push({ id, label: id });
  }
  return options;
});
const formOpen = $derived(saving || creating || editing !== null);
const managerGroups = $derived(
  groupManagerProfilePresets(
    presets.filter((p) =>
      [p.document.name, p.document.genre, p.document.description, entityBadge(p)]
        .join(" ")
        .toLowerCase()
        .includes(filter.toLowerCase()),
    ),
  ),
);
const iconLabels: Record<ProfilePresetIconKey, string> = {
  custom: "Custom",
  dnd: "D&D",
  fantasy: "Fantasy",
  scifi: "Sci-Fi",
};

$effect(() => {
  const moduleContext = context;
  let cancelled = false;
  loading = true;
  void loadAllProfilePresets(moduleContext)
    .then((next) => {
      if (cancelled) return;
      presets = next;
      if (saving && profile) {
        const origin = next.find((p) => p.id === originId)?.document;
        const draft = presetFromProfile(
          profile,
          { name: "New preset", entityTypes: entityType ? [entityType] : [] },
          origin,
        );
        openDraft({ ...draft, name: "" });
      }
    })
    .catch((cause) => {
      if (!cancelled) error = cause instanceof Error ? cause.message : String(cause);
    })
    .finally(() => {
      if (!cancelled) loading = false;
    });
  return () => {
    cancelled = true;
  };
});

$effect(() => {
  dialogEl?.focus();
});
function fields() {
  return { name, description, entityTypes: selectedTypes, genre, icon };
}
function entityBadge(preset: LoadedProfilePreset): string {
  const types = preset.document.entityTypes ?? [];
  if (!types.length) return "Universal";
  return types.map((id) => entityTypeOptions.find((option) => option.id === id)?.label ?? id).join(", ");
}

function openDraft(doc: ProfilePresetDocument, preset: LoadedProfilePreset | null = null) {
  editing = preset;
  creating = !preset;
  name = doc.name;
  description = doc.description ?? "";
  genre = doc.genre ?? "";
  icon = profilePresetIconKey(doc.icon);
  selectedTypes = [...(doc.entityTypes ?? [])];
  definition = { schemaVersion: 1, components: doc.components, allocation: doc.allocation };
  initial = snapshot();
  error = "";
}
function openCreate() {
  openDraft({
    schemaVersion: 1,
    name: "",
    components: [],
    entityTypes: entityType ? [qualifiedProfileEntityType(entityType)] : [],
  });
}
function closeForm() {
  if (saving) {
    onClose();
    return;
  }
  creating = false;
  editing = null;
  error = "";
}
async function leave() {
  if (busy) return;
  if (pending) {
    pending = null;
    return;
  }
  if (!formOpen || loading) {
    onClose();
    return;
  }
  if (snapshot() !== initial) {
    const choice = await draftLeaveDialog({
      title: $ui("Unsaved changes · {0}", formTitle()),
      message: $ui("Discarding removes your unsaved preset edits."),
      discardLabel: $ui("Discard draft"),
      saveLabel: valid ? $ui("Save preset") : undefined,
    });
    if (choice === "save") {
      await saveForm();
      return;
    }
    if (choice !== "discard") return;
  }
  closeForm();
}

function toggleType(id: string) {
  selectedTypes = selectedTypes.includes(id) ? selectedTypes.filter((item) => item !== id) : [...selectedTypes, id];
}

async function saveForm() {
  if (busy || loading) return;
  if (!valid) {
    if (!name.trim()) nameInput?.focus();
    else error = problems[0];
    return;
  }
  busy = true;
  try {
    const doc = editing ? applyPresetFields(editing.document, fields()) : blankProfilePreset(fields());
    const validated = parseProfile(definition);
    doc.components = validated.components;
    if (validated.allocation) doc.allocation = validated.allocation;
    else delete doc.allocation;
    if (new TextEncoder().encode(JSON.stringify(doc)).length > 65536) throw Error("The preset exceeds 64 KiB.");
    const saved = editing ? await updateProfilePreset(context, editing, doc) : await createProfilePreset(context, doc);
    presets = [saved, ...presets.filter((p) => p.id !== saved.id)];
    savedId = saved.id;
    filter = "";
    onChanged(presets);
    closeForm();
  } catch (cause) {
    error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}

async function usePreset(id: string) {
  if (
    onUse &&
    (await onUse(
      presets.filter((p) => !p.document.hidden),
      id,
    ))
  )
    onClose();
}
async function toggleHidden(preset: LoadedProfilePreset) {
  busy = true;
  error = "";
  try {
    await setProfilePresetHidden(context, preset, preset.document.hidden !== true);
    presets = await loadAllProfilePresets(context);
    onChanged(presets);
  } catch (cause) {
    error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}

function askConfirm(title: string, message: string, confirmLabel: string, run: () => Promise<void>) {
  pending = { title, message, confirmLabel, run };
}

async function runPending() {
  const action = pending;
  pending = null;
  if (!action) return;
  busy = true;
  error = "";
  try {
    await action.run();
    presets = await loadAllProfilePresets(context);
    onChanged(presets);
  } catch (cause) {
    error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}

function resetPreset(preset: LoadedProfilePreset) {
  const seed = BUNDLED_PROFILE_PRESET_SEEDS.find((s) => s.id === preset.id);
  if (!seed) return;
  askConfirm(
    $ui("Reset preset?"),
    $ui(
      "Restore {0} to the shipped definition? {1} Existing Profiles are not changed.",
      preset.document.name,
      presetDifference(preset.document, bundledPresetDocument(seed)),
    ),
    $ui("Reset"),
    () => resetBundledProfilePreset(context, preset).then(() => undefined),
  );
}

function removePreset(preset: LoadedProfilePreset) {
  askConfirm(
    $ui("Delete preset?"),
    $ui("Delete {0}? Existing Profiles keep their values and are not changed.", preset.document.name),
    $ui("Delete preset"),
    () => deleteProfilePreset(context, preset),
  );
}

function formTitle() {
  if (saving) return $ui("Save as Preset");
  if (editing) return $ui("Edit project preset");
  if (creating) return $ui("New preset");
  return $ui("Presets");
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (pending) {
      pending = null;
      return;
    }
    void leave();
    return;
  }
  trapModalTab(event, dialogEl);
}
</script>

<div class="overlay" role="presentation">
  <button type="button" class="backdrop" tabindex="-1" aria-label={$ui("Close presets")} onclick={leave}></button>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="preset-manager-title"
    tabindex="-1"
    bind:this={dialogEl}
    onkeydown={onKeydown}>
    <header>
      <div>
        <span class="kicker">{$ui("PRESETS")}</span>
        <h2 id="preset-manager-title">{formTitle()}</h2>
      </div>
      <button type="button" class="close" aria-label={$ui("Close presets")} onclick={leave}
        ><X size={16} strokeWidth={1.8} /></button>
    </header>
    {#if error}<p class="banner" role="alert">{$nativeErrorText(error)}</p>{/if}
    {#if loading}
      <p class="body">{$ui("Loading presets…")}</p>
    {:else if formOpen}
      <div class="body" inert={busy}>
        <p>{$ui("Project preset · Changes apply to future Profiles only.")}</p>
        {#if saving}<p>
            {$ui(
              "Review defaults before saving. Copied defaults are kept even if the original preset changed. Older Profiles use the current preset or fall back to field minimums and unset values. History and personal scores are excluded.",
            )}
          </p>{/if}
        <div class="metadata">
          <label>
            {$ui("Name")}
            {$ui("(required)")}
            <input bind:this={nameInput} aria-label={$ui("Preset name")} bind:value={name} required maxlength="80" />
          </label>
          <label>
            {$ui("Description")}
            <input bind:value={description} maxlength="200" />
          </label>
          <label>
            {$ui("Genre")}
            <input bind:value={genre} list="preset-genres" placeholder={$ui("Optional")} />
          </label>
          <label>
            {$ui("Icon")}
            <select bind:value={icon}>
              {#each PROFILE_PRESET_ICON_KEYS as key (key)}
                <option value={key}>{iconLabels[key]}</option>
              {/each}
            </select>
          </label>
          <datalist id="preset-genres">
            {#each genres as item (item)}<option value={item}></option>{/each}
          </datalist>
        </div>
        <details>
          <summary>{$ui("Suggested types · {0}", selectedTypes.length || $ui("Universal"))}</summary>
          <fieldset>
            <legend>{$ui("Entity types")}</legend>
            <p>{$ui("Leave empty for a universal preset. Suggestions use these qualified types.")}</p>
            {#each typeOptions as option (option.id)}
              <label class="check">
                <input
                  type="checkbox"
                  checked={selectedTypes.includes(option.id)}
                  onchange={() => toggleType(option.id)} />
                {option.label}
              </label>
            {/each}
          </fieldset>
        </details>
        <ProfileDefinitionEditor document={definition} onchange={(next) => (definition = next)} />
      </div>
      <footer>
        <button class="quiet-button" type="button" disabled={busy} onclick={leave}>{$ui("Cancel")}</button>
        {#if editing}
          <button
            class="quiet-button"
            type="button"
            disabled={busy}
            onclick={() => {
              editing = null;
              creating = true;
              name += " copy";
            }}>{$ui("Save as copy")}</button>
        {/if}
        <button class="primary-button" type="button" disabled={busy || !valid} onclick={() => saveForm()}
          >{busy ? $ui("Saving…") : $ui("Save preset")}</button>
      </footer>
    {:else}
      <div class="body" inert={!!pending || busy}>
        <ProfileDefaultPicker {preferences} {ondefault} {presets} {entityType} {entityTypeOptions} manage />
        <input
          type="search"
          aria-label={$ui("Search project presets")}
          placeholder={$ui("Search project presets")}
          bind:value={filter} />
        {#if savedId && onUse && presets.some((p) => p.id === savedId && !p.document.hidden)}
          <button class="primary-button" type="button" onclick={() => usePreset(savedId)}
            >{$ui("Use this preset")}</button>
        {/if}
        {#each managerGroups as group (group.genre ?? "")}
          <section class="genre" aria-label={group.genre ? $ui("{0} presets", group.genre) : $ui("Presets")}>
            {#if group.genre}<h3>{group.genre}</h3>{/if}
            <ul>
              {#each group.presets as preset (preset.id)}
                <li>
                  <div>
                    <strong>{presetCopy(preset.id, "name", preset.document.name)}</strong>
                    <span>
                      {preset.document.builtin ? $ui("Bundled") : $ui("Yours")}
                      {#if preset.document.hidden}{$ui("· Hidden")}{/if}
                      <span class="badge">{entityBadge(preset)}</span>
                    </span>
                  </div>
                  <div class="actions">
                    {#if onUse && !preset.document.hidden}<button
                        type="button"
                        class="quiet-button"
                        onclick={() => usePreset(preset.id)}>{$ui("Use")}</button
                      >{/if}
                    <details class="preset-actions">
                      <summary aria-label={$ui("Actions for {0}", preset.document.name)}>{$ui("More")}</summary>
                      <div class="actions">
                        <button
                          type="button"
                          class="quiet-button"
                          disabled={busy}
                          onclick={() => openDraft(preset.document, preset)}>{$ui("Edit")}</button>
                        <button
                          type="button"
                          class="quiet-button"
                          disabled={busy}
                          onclick={() => openDraft(duplicatedProfilePreset(preset.document))}
                          >{$ui("Duplicate")}</button>
                        <button
                          type="button"
                          class="quiet-button"
                          disabled={busy}
                          onclick={() => void toggleHidden(preset)}>
                          {preset.document.hidden ? $ui("Show") : $ui("Hide")}
                        </button>
                        {#if preset.document.builtin}
                          <button type="button" class="quiet-button" disabled={busy} onclick={() => resetPreset(preset)}
                            >{$ui("Reset")}</button>
                        {:else}
                          <button
                            type="button"
                            class="danger-button"
                            disabled={busy}
                            onclick={() => removePreset(preset)}>{$ui("Delete")}</button>
                        {/if}
                      </div>
                    </details>
                  </div>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>
      <footer inert={!!pending || busy}>
        <button class="quiet-button" type="button" onclick={leave}>{$ui("Done")}</button>
        <button class="primary-button" type="button" disabled={busy} onclick={openCreate}>{$ui("New preset")}</button>
      </footer>
    {/if}
    {#if pending}
      <div class="confirm" role="alertdialog" aria-labelledby="preset-confirm-title">
        <h3 id="preset-confirm-title">{pending.title}</h3>
        <p>{pending.message}</p>
        <div class="actions">
          <button class="quiet-button" type="button" disabled={busy} onclick={() => (pending = null)}
            >{$ui("Cancel")}</button>
          <button class="danger-button" type="button" disabled={busy} onclick={() => void runPending()}
            >{pending.confirmLabel}</button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
.overlay {
  position: fixed;
  inset: 0;
  z-index: 360;
  display: grid;
  place-items: center;
  grid-template-columns: minmax(0, 1fr);
  padding: 20px;
}
.backdrop {
  position: absolute;
  inset: 0;
  border: 0;
  background: rgba(14, 23, 20, 0.45);
}
.dialog {
  position: relative;
  z-index: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  width: min(880px, 100%);
  max-height: min(84vh, 760px);
  overflow: hidden;
  border: 1px solid var(--line-strong);
  border-radius: 16px;
  background: var(--surface);
  outline: none;
}
header,
footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 20px;
}
footer {
  border-top: 1px solid var(--line);
}
.kicker {
  color: var(--accent);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.14em;
}
h2 {
  margin: 4px 0 0;
  color: var(--ink);
  font: 500 22px/1.2 var(--font-display);
}
.close {
  width: 32px;
  height: 32px;
  border: 0;
  border-radius: 8px;
  background: var(--surface-muted);
  color: var(--ink-soft);
}
.body {
  display: grid;
  gap: 12px;
  min-height: 0;
  overflow: auto;
  padding: 0 20px 16px;
}
label,
fieldset {
  display: grid;
  gap: 6px;
  color: var(--ink-soft);
  font-size: 12px;
}
input,
select {
  --control-min-height: 34px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  padding: 8px 10px;
}
h3 {
  margin: 12px 0 0;
  color: var(--ink-soft);
  font: 600 13px/1.2 var(--font-ui, inherit);
}
.badge {
  display: inline-block;
  margin-left: 6px;
  border: 1px solid var(--line);
  border-radius: 999px;
  padding: 1px 6px;
}
.metadata {
  display: grid;
  gap: 8px;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 160px), 1fr));
}
.body {
  grid-template-columns: minmax(0, 1fr);
  overflow-wrap: anywhere;
}
.body p,
summary {
  font-size: 12px;
  color: var(--ink-soft);
  margin: 0;
}
summary {
  cursor: pointer;
}
input,
select,
fieldset,
label {
  min-width: 0;
}
footer,
li {
  flex-wrap: wrap;
}
.confirm {
  overflow: auto;
  max-height: 50vh;
}
fieldset {
  border: 1px solid var(--line);
  border-radius: 10px;
  padding: 10px;
}
fieldset p,
li span {
  margin: 0;
  color: var(--ink-muted);
  font-size: 12px;
}
.check {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--ink);
}
ul {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.preset-actions summary {
  cursor: pointer;
  padding: 8px;
  color: var(--link-ink);
  font: var(--type-control);
  text-align: end;
}
li:has(.preset-actions[open]) {
  flex-wrap: wrap;
}
li {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 0;
  border-bottom: 1px solid var(--line);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 6px;
}
.quiet-button,
.primary-button,
.danger-button {
  min-height: 34px;
  padding: 0 14px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  font: 600 12px/1 var(--font-ui, inherit);
  cursor: pointer;
}
.quiet-button {
  background: var(--surface);
  color: var(--ink-soft);
}
.quiet-button:hover {
  background: var(--surface-muted);
  color: var(--ink);
}
.primary-button {
  border-color: transparent;
  background: var(--accent-dark);
  color: var(--on-accent);
}
.danger-button {
  border-color: var(--danger-line);
  background: transparent;
  color: var(--danger);
}
.quiet-button:focus-visible,
.primary-button:focus-visible,
.danger-button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.quiet-button:disabled,
.primary-button:disabled,
.danger-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.banner {
  margin: 0 20px 8px;
  color: var(--danger, #9a3412);
}
.confirm {
  display: grid;
  gap: 8px;
  margin: 0 20px 16px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface-muted);
}
.confirm h3,
.confirm p {
  margin: 0;
}
.confirm p {
  color: var(--ink-soft);
  font-size: 13px;
}
</style>
