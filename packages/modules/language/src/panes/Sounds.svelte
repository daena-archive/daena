<script lang="ts">
import { languageInput } from "../language-input";
import { pluginText, translatePluginText as formatText } from "../i18n.ts";
import { untrack } from "svelte";
import type { EntitySummary, ModuleContext, ModuleRecord } from "../../../../module-api/src/index";
import IpaInput from "../IpaInput.svelte";
import { confirm } from "../confirm.svelte";
import { countPhonemeReferences, normalizeOrthography, type OrthographyValue } from "../orthography";
import {
  BACKNESS_SUGGESTIONS,
  consonantChart,
  emptyPhoneme,
  emptyPhonologyNotes,
  HEIGHT_SUGGESTIONS,
  MANNER_SUGGESTIONS,
  normalizePhoneme,
  normalizePhonologyNotes,
  PHONEME_KINDS,
  PLACE_SUGGESTIONS,
  ROUNDING_SUGGESTIONS,
  serializePhoneme,
  serializePhonologyNotes,
  VOICING_SUGGESTIONS,
  vowelChart,
  type PhonemeValue,
  type PhonologyNotes,
} from "../phonology";

let {
  context,
  selectedLanguage,
  active,
  registerLeaveGuard,
  setMutationActive,
}: {
  context: ModuleContext;
  selectedLanguage: EntitySummary | null;
  active: boolean;
  registerLeaveGuard: (guard: (() => Promise<boolean> | boolean) | null) => void;
  setMutationActive: (active: boolean) => void;
} = $props();

let cancelled = $state(false);
let phonemes: ModuleRecord<PhonemeValue>[] = $state([]);
let phonemeEditing = $state<ModuleRecord<PhonemeValue> | null>(null);
let phonemeEditorOpen = $state(false);
let phonemeDraft: PhonemeValue = $state(emptyPhoneme());
let phonemeSaving = $state(false);
let phonologyRecord = $state<ModuleRecord<PhonologyNotes> | null>(null);
let phonologyDraft: PhonologyNotes = $state(emptyPhonologyNotes());
let phonologySaving = $state(false);
let phonologyNotesOpen = $state(false);
let chartsOpen = $state(false);
let paneLoading = $state(false);
let error = $state("");
let request = $state(0);
let beginnerMode = $state(true);

let symbolInput: HTMLInputElement | undefined = $state();
let attemptedSave = $state(false);
const missingSymbol = $derived(attemptedSave && !phonemeDraft.symbol.trim());

let lastLoadedLanguage: string | null = null;

$effect(() => {
  const languageId = selectedLanguage?.id ?? null;
  void languageId;
  if (!active) return;
  if (languageId === lastLoadedLanguage) {
    untrack(() => void loadSounds());
    return;
  }
  lastLoadedLanguage = languageId;
  phonemeEditing = null;
  phonemeEditorOpen = false;
  phonemeDraft = emptyPhoneme();
  phonologyNotesOpen = false;
  chartsOpen = false;
  untrack(() => void loadSounds());
});

$effect(() => {
  return () => {
    cancelled = true;
  };
});

function soundsHasDraft() {
  if (phonemeEditorOpen) {
    const baseline = phonemeEditing ? normalizePhoneme(phonemeEditing.value) : emptyPhoneme();
    if (JSON.stringify(serializePhoneme(normalizePhoneme(phonemeDraft))) !== JSON.stringify(serializePhoneme(baseline)))
      return true;
  }
  const baseline = phonologyRecord?.value ?? emptyPhonologyNotes();
  return (
    JSON.stringify(serializePhonologyNotes(normalizePhonologyNotes(phonologyDraft))) !==
    JSON.stringify(serializePhonologyNotes(normalizePhonologyNotes(baseline)))
  );
}

async function tryLeaveSounds(confirmLeave: (message: string) => Promise<boolean> | boolean) {
  if (!soundsHasDraft()) return true;
  if (phonemeSaving || phonologySaving) return false;
  const allowed = await confirmLeave($pluginText("You have unsaved sound or phonology changes. Discard them?"));
  if (allowed) {
    closePhonemeEditor();
    phonologyNotesOpen = false;
    phonologyDraft = normalizePhonologyNotes(phonologyRecord?.value ?? {});
  }
  return allowed;
}

$effect(() => {
  registerLeaveGuard(() => tryLeaveSounds((message) => confirm("Unsaved changes", message)));
});

const phonemeValues = $derived(phonemes.map((record) => record.value));
const consonants = $derived(consonantChart(phonemeValues));
const vowels = $derived(vowelChart(phonemeValues));
const otherSounds = $derived(
  phonemes.filter((record) => record.value.kind === "tone" || record.value.kind === "other"),
);

async function loadSounds(inventoryOnly = false) {
  if (!selectedLanguage) {
    phonemes = [];
    phonologyRecord = null;
    phonologyDraft = emptyPhonologyNotes();
    phonologyNotesOpen = false;
    paneLoading = false;
    return;
  }
  const token = ++request;
  paneLoading = true;
  try {
    const [inventory, notes] = await Promise.all([
      context.records.list<PhonemeValue>("phonemes", selectedLanguage.id, { limit: 100, sort: "symbol" }),
      inventoryOnly ? null : context.records.list<PhonologyNotes>("phonology", selectedLanguage.id, { limit: 1 }),
    ]);
    if (!cancelled && token === request) {
      paneLoading = false;
      phonemes = inventory.map((record) => ({ ...record, value: normalizePhoneme(record.value) }));
      if (notes) {
        phonologyRecord = notes[0] ? { ...notes[0], value: normalizePhonologyNotes(notes[0].value) } : null;
        phonologyDraft = phonologyRecord ? { ...phonologyRecord.value } : emptyPhonologyNotes();
      }
      if (phonemeEditing) {
        const current = phonemes.find((record) => record.id === phonemeEditing?.id);
        if (current) phonemeEditing = current;
      }
    }
  } catch (cause) {
    if (!cancelled && token === request) {
      paneLoading = false;
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }
}

function chartItems(chart: ReturnType<typeof consonantChart>, row: string, column: string) {
  return chart.cells.find((entry) => entry.row === row && entry.column === column)?.items ?? [];
}

function openFromChart(item: PhonemeValue) {
  const record = phonemes.find((entry) => entry.value.symbol === item.symbol && entry.value.kind === item.kind);
  if (record) openPhonemeEditor(record);
}

function addPhoneme() {
  phonemeEditing = null;
  attemptedSave = false;
  phonemeEditorOpen = true;
  phonemeDraft = emptyPhoneme();
}

function openPhonemeEditor(record: ModuleRecord<PhonemeValue>) {
  phonemeEditing = record;
  attemptedSave = false;
  phonemeEditorOpen = true;
  phonemeDraft = normalizePhoneme(record.value);
}

function closePhonemeEditor() {
  phonemeEditing = null;
  phonemeEditorOpen = false;
  phonemeDraft = emptyPhoneme();
  error = "";
}

async function savePhoneme(): Promise<"ok" | "symbol" | "error" | "none"> {
  if (!selectedLanguage) return "none";
  const ownerLanguageId = selectedLanguage.id;
  phonemeDraft = normalizePhoneme(phonemeDraft);
  attemptedSave = true;
  error = "";
  if (missingSymbol) return "symbol";
  phonemeSaving = true;
  setMutationActive(true);
  try {
    const payload = serializePhoneme(phonemeDraft);
    if (phonemeEditing) {
      const updated = await context.records.update("phonemes", phonemeEditing.id, ownerLanguageId, payload, {
        expectedRevision: phonemeEditing.revision,
        requestId: crypto.randomUUID(),
      });
      phonemeEditing = { ...updated, value: normalizePhoneme(updated.value) };
    } else {
      const created = await context.records.create("phonemes", ownerLanguageId, payload, {
        requestId: crypto.randomUUID(),
      });
      phonemeEditing = { ...created, value: normalizePhoneme(created.value) };
    }
    phonemeSaving = false;
    setMutationActive(false);
    if (ownerLanguageId === selectedLanguage?.id) await loadSounds(true);
    closePhonemeEditor();
    return "ok";
  } catch (cause) {
    phonemeSaving = false;
    setMutationActive(false);
    error = cause instanceof Error ? cause.message : String(cause);
    return "error";
  }
}

async function deletePhoneme() {
  if (!selectedLanguage || !phonemeEditing) return;
  const ownerLanguageId = selectedLanguage.id;
  const editing = phonemeEditing;
  error = "";
  try {
    const systems = await context.records.list<OrthographyValue>("orthographies", ownerLanguageId, { limit: 100 });
    if (ownerLanguageId !== selectedLanguage?.id || editing.id !== phonemeEditing?.id) return;
    const references = systems.reduce(
      (count, system) => count + countPhonemeReferences(normalizeOrthography(system.value), editing.id),
      0,
    );
    if (references > 0) {
      error = `This Sound is used by ${references} Writing ${references === 1 ? "mapping" : "mappings"}. Remove those references before deleting it.`;
      return;
    }
    if (!(await confirm($pluginText("Delete sound"), formatText("Delete “{name}”?", { name: editing.value.symbol }))))
      return;
    setMutationActive(true);
    await context.records.delete("phonemes", editing.id, ownerLanguageId, {
      expectedRevision: editing.revision,
      requestId: crypto.randomUUID(),
    });
    phonemeEditing = null;
    phonemeEditorOpen = false;
    phonemeDraft = emptyPhoneme();
    setMutationActive(false);
    if (ownerLanguageId === selectedLanguage?.id) await loadSounds(true);
  } catch (cause) {
    setMutationActive(false);
    error = cause instanceof Error ? cause.message : String(cause);
  }
}

async function savePhonology() {
  if (!selectedLanguage) return;
  const ownerLanguageId = selectedLanguage.id;
  error = "";
  phonologyDraft = normalizePhonologyNotes(phonologyDraft);
  phonologySaving = true;
  setMutationActive(true);
  try {
    const payload = serializePhonologyNotes(phonologyDraft);
    if (phonologyRecord) {
      const updated = await context.records.update("phonology", phonologyRecord.id, ownerLanguageId, payload, {
        expectedRevision: phonologyRecord.revision,
        requestId: crypto.randomUUID(),
      });
      phonologyRecord = { ...updated, value: normalizePhonologyNotes(updated.value) };
    } else {
      const created = await context.records.create("phonology", ownerLanguageId, payload, {
        requestId: crypto.randomUUID(),
      });
      phonologyRecord = { ...created, value: normalizePhonologyNotes(created.value) };
    }
    phonologyDraft = { ...phonologyRecord.value };
    phonologySaving = false;
    setMutationActive(false);
  } catch (cause) {
    phonologySaving = false;
    setMutationActive(false);
    error = cause instanceof Error ? cause.message : String(cause);
  }
}

function handleSubmit(event: SubmitEvent) {
  event.preventDefault();
  void savePhoneme().then((outcome) => {
    if (outcome === "symbol") symbolInput?.focus();
  });
}

function handleNotesSubmit(event: SubmitEvent) {
  event.preventDefault();
  void savePhonology();
}
</script>

<div class="language-toolbar">
  <div class="language-toolbar-title">
    <h2>{$pluginText("Sounds")}</h2>
  </div>
  <div class="language-toolbar-actions">
    {#if !phonemeEditorOpen}
      <button
        type="button"
        class="language-mode-toggle"
        aria-pressed={beginnerMode}
        onclick={() => (beginnerMode = !beginnerMode)}>{$pluginText("Beginner mode")}</button>
      {#if phonemes.length && !paneLoading}
        <button type="button" class="language-button secondary" onclick={() => (chartsOpen = true)}
          >{$pluginText("View charts")}</button>
        <button
          type="button"
          class="language-button"
          data-guide="language-add-sound"
          disabled={!selectedLanguage}
          onclick={addPhoneme}>{$pluginText("Add sound")}</button>
      {/if}
    {/if}
  </div>
</div>
{#if !selectedLanguage}
  <div class="language-empty-card">
    <p class="language-empty" role="status">{$pluginText("Select a language to document its sounds.")}</p>
  </div>
{:else if paneLoading}
  <p class="language-empty language-loading" role="status">{$pluginText("Loading sound inventory…")}</p>
{:else if phonemeEditorOpen}
  <form class="language-editor" onsubmit={handleSubmit}>
    <datalist id="language-place">
      {#each PLACE_SUGGESTIONS as suggestion}
        <option value={suggestion}>{suggestion}</option>
      {/each}
    </datalist>
    <datalist id="language-manner">
      {#each MANNER_SUGGESTIONS as suggestion}
        <option value={suggestion}>{suggestion}</option>
      {/each}
    </datalist>
    <datalist id="language-voice">
      {#each VOICING_SUGGESTIONS as suggestion}
        <option value={suggestion}>{suggestion}</option>
      {/each}
    </datalist>
    <datalist id="language-height">
      {#each HEIGHT_SUGGESTIONS as suggestion}
        <option value={suggestion}>{suggestion}</option>
      {/each}
    </datalist>
    <datalist id="language-backness">
      {#each BACKNESS_SUGGESTIONS as suggestion}
        <option value={suggestion}>{suggestion}</option>
      {/each}
    </datalist>
    <datalist id="language-rounding">
      {#each ROUNDING_SUGGESTIONS as suggestion}
        <option value={suggestion}>{suggestion}</option>
      {/each}
    </datalist>
    <div class="language-form-section">
      <h3>{$pluginText("Basic information")}</h3>
      <div class="language-section-grid">
        <label class="language-field">
          <span id="sound-symbol-label">{$pluginText("Symbol")}</span>
          <input
            name="symbol"
            aria-labelledby="sound-symbol-label"
            bind:this={symbolInput}
            {...languageInput}
            bind:value={phonemeDraft.symbol}
            aria-invalid={missingSymbol}
            aria-describedby={missingSymbol ? "sound-symbol-error" : undefined}
            placeholder={$pluginText("e.g. p, t, k")} />
          {#if missingSymbol}
            <small id="sound-symbol-error" class="language-status error" role="alert">
              {$pluginText("Symbol is required. IPA is optional.")}
            </small>
          {/if}
        </label>
        <IpaInput
          name="ipa"
          label={$pluginText("IPA (optional)")}
          bind:value={phonemeDraft.ipa}
          placeholder={$pluginText("International Phonetic Alphabet")} />
        <label class="language-field">
          <span>{$pluginText("Kind")}</span>
          <select name="kind" aria-label={$pluginText("Sound kind")} bind:value={phonemeDraft.kind}>
            {#each PHONEME_KINDS as kind (kind)}
              <option value={kind}>{$pluginText(kind)}</option>
            {/each}
          </select>
        </label>
      </div>
    </div>

    {#if !beginnerMode}
      <div class="language-form-section">
        <h3>{$pluginText("Consonant features (optional)")}</h3>
        <div class="language-section-grid">
          <label class="language-field">
            <span>{$pluginText("Place")}</span>
            <input
              name="place"
              {...languageInput}
              list="language-place"
              bind:value={phonemeDraft.place}
              placeholder={$pluginText("e.g. bilabial, alveolar")} />
          </label>
          <label class="language-field">
            <span>{$pluginText("Manner")}</span>
            <input
              name="manner"
              {...languageInput}
              list="language-manner"
              bind:value={phonemeDraft.manner}
              placeholder={$pluginText("e.g. plosive, fricative")} />
          </label>
          <label class="language-field">
            <span>{$pluginText("Voicing")}</span>
            <input
              name="voicing"
              {...languageInput}
              list="language-voice"
              bind:value={phonemeDraft.voicing}
              placeholder={$pluginText("e.g. voiced, voiceless")} />
          </label>
        </div>
      </div>

      <div class="language-form-section">
        <h3>{$pluginText("Vowel features (optional)")}</h3>
        <div class="language-section-grid">
          <label class="language-field">
            <span>{$pluginText("Height")}</span>
            <input
              name="height"
              {...languageInput}
              list="language-height"
              bind:value={phonemeDraft.height}
              placeholder={$pluginText("e.g. high, mid, low")} />
          </label>
          <label class="language-field">
            <span>{$pluginText("Backness")}</span>
            <input
              name="backness"
              {...languageInput}
              list="language-backness"
              bind:value={phonemeDraft.backness}
              placeholder={$pluginText("e.g. front, central, back")} />
          </label>
          <label class="language-field">
            <span>{$pluginText("Rounding")}</span>
            <input
              name="rounding"
              {...languageInput}
              list="language-rounding"
              bind:value={phonemeDraft.rounding}
              placeholder={$pluginText("e.g. rounded, unrounded")} />
          </label>
        </div>
      </div>
    {/if}

    <div class="language-form-section">
      <h3>{$pluginText("Additional details (optional)")}</h3>
      <label class="language-field">
        <span>{$pluginText("Example word")}</span>
        <input
          name="example"
          {...languageInput}
          bind:value={phonemeDraft.example}
          placeholder={$pluginText("A word using this sound")} />
      </label>
      <label class="language-field">
        <span>{$pluginText("Notes")}</span>
        <textarea
          name="notes"
          bind:value={phonemeDraft.notes}
          placeholder={$pluginText("Any additional notes about this sound")}></textarea>
      </label>
    </div>
    {#if error}
      <p class="language-status error" role="alert">{error}</p>
    {/if}
    <div class="language-actions">
      <span>
        {#if phonemeEditing}
          <button
            type="button"
            class="language-button secondary language-danger"
            onclick={deletePhoneme}
            disabled={phonemeSaving}>{$pluginText("Delete")}</button>
        {/if}
      </span>
      <span>
        <button type="button" class="language-button secondary" onclick={closePhonemeEditor} disabled={phonemeSaving}
          >{$pluginText("Cancel")}</button>
        <button type="submit" class="language-button" disabled={phonemeSaving}
          >{phonemeSaving ? $pluginText("Saving…") : $pluginText("Save sound")}</button>
      </span>
    </div>
  </form>
{:else}
  <details
    class="language-sounds-notes"
    open={phonologyNotesOpen}
    ontoggle={(event) => (phonologyNotesOpen = event.currentTarget.open)}>
    <summary>
      <span class="language-sounds-notes-title">
        <strong>{$pluginText("Phonology notes")}</strong>
        <span>{$pluginText("Sound-pattern notes")}</span>
      </span>
      <span class="language-sounds-notes-meta">{phonologyRecord ? $pluginText("Saved") : $pluginText("Optional")}</span>
    </summary>
    <div class="language-sounds-notes-body">
      <p>{$pluginText("Capture the sound patterns that sit behind the inventory and charts.")}</p>
      <form class="language-editor language-pane-form language-sounds-notes-content" onsubmit={handleNotesSubmit}>
        <label class="language-field">
          <span>{$pluginText("Syllable structure (optional)")}</span>
          <textarea name="syllableStructure" rows={2} bind:value={phonologyDraft.syllableStructure}></textarea>
        </label>
        <label class="language-field">
          <span>{$pluginText("Stress (optional)")}</span>
          <textarea name="stress" rows={2} bind:value={phonologyDraft.stress}></textarea>
        </label>
        <label class="language-field">
          <span>{$pluginText("Tone (optional)")}</span>
          <textarea name="tone" rows={2} bind:value={phonologyDraft.tone}></textarea>
        </label>
        <label class="language-field">
          <span>{$pluginText("Phonotactics (optional)")}</span>
          <textarea name="phonotactics" rows={2} bind:value={phonologyDraft.phonotactics}></textarea>
        </label>
        <label class="language-field">
          <span>{$pluginText("Notes (optional)")}</span>
          <textarea name="notes" rows={2} bind:value={phonologyDraft.notes}></textarea>
        </label>
        <button type="submit" class="language-button" disabled={phonologySaving}
          >{phonologySaving ? $pluginText("Saving…") : $pluginText("Save sound notes")}</button>
      </form>
    </div>
  </details>
  {#if otherSounds.length > 0}
    <p class="language-empty" role="status">
      {$pluginText("Other sounds:")}
      {otherSounds.map((record) => record.value.symbol).join(", ")}
    </p>
  {/if}
  {#if error}
    <p class="language-status error" role="alert">{error}</p>
  {:else if phonemes.length === 0}
    <div class="language-empty-card">
      <p class="language-empty" role="status">
        {$pluginText(
          "No sounds yet. Add consonants and vowels; charts stay empty until place, manner, height, or backness is filled in.",
        )}
      </p>
      <div class="language-inline">
        <button type="button" class="language-button" data-guide="language-add-sound" onclick={addPhoneme}
          >{$pluginText("Add first sound")}</button>
      </div>
    </div>
  {:else}
    <section class="language-pane-section">
      <h3>{$pluginText("Sound inventory")}</h3>
      <p>
        {$pluginText(phonemes.length === 1 ? "{count} sound" : "{count} sounds", { count: phonemes.length })}
        {$pluginText("· select one to edit its features.")}
      </p>
      <ul class="lexeme-list">
        {#each phonemes as record (record.id)}
          <li>
            <button
              type="button"
              class="language-item"
              aria-label={$pluginText("Edit sound {0}", { 0: String(record.value.symbol) })}
              onclick={() => openPhonemeEditor(record)}>
              <strong>{record.value.symbol}</strong>
              <small>{$pluginText(record.value.kind)}</small>
              <span
                >{record.value.ipa ||
                  [record.value.place, record.value.manner, record.value.height, record.value.backness]
                    .filter(Boolean)
                    .join(" · ") ||
                  $pluginText("No features yet")}</span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/if}

{#if chartsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="language-modal-backdrop" role="presentation" onclick={() => (chartsOpen = false)}>
    <div
      class="language-charts-modal"
      role="dialog"
      aria-modal="true"
      aria-label={$pluginText("Sound charts")}
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}>
      <div class="language-charts-modal-header">
        <h3>{$pluginText("Sound charts")}</h3>
        <button type="button" class="language-button secondary" onclick={() => (chartsOpen = false)}
          >{$pluginText("Close")}</button>
      </div>
      <section class="language-group language-sounds-chart">
        <div class="language-sounds-chart-heading">
          <h3>{$pluginText("Consonants")}</h3>
        </div>
        {#if consonants.columns.length === 0}
          <p class="language-empty" role="status">{$pluginText("Add place and manner to position consonants here.")}</p>
        {:else}
          <div class="language-chart-wrap">
            <table class="language-chart">
              <thead>
                <tr>
                  <th></th>
                  {#each consonants.columns as column (column)}
                    <th scope="col">{column}</th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each consonants.rows as rowLabel (rowLabel)}
                  <tr>
                    <th scope="row">{rowLabel}</th>
                    {#each consonants.columns as column (column)}
                      {@const items = chartItems(consonants, rowLabel, column)}
                      <td class:is-empty={items.length === 0}>
                        {#if items.length === 0}
                          ·
                        {:else}
                          {#each items as item}
                            <button
                              type="button"
                              class="language-button secondary"
                              title={item.ipa ? `${item.symbol} (${item.ipa})` : item.symbol}
                              onclick={() => openFromChart(item)}>{item.symbol}</button>
                          {/each}
                        {/if}
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#if consonants.unplaced.length}
          <p class="language-empty">
            {$pluginText("Unplaced:")}
            {consonants.unplaced.map((item) => item.symbol).join(", ")}
          </p>
        {/if}
      </section>
      <section class="language-group language-sounds-chart">
        <div class="language-sounds-chart-heading">
          <h3>{$pluginText("Vowels")}</h3>
        </div>
        {#if vowels.columns.length === 0}
          <p class="language-empty" role="status">{$pluginText("Add height and backness to position vowels here.")}</p>
        {:else}
          <div class="language-chart-wrap">
            <table class="language-chart">
              <thead>
                <tr>
                  <th></th>
                  {#each vowels.columns as column (column)}
                    <th scope="col">{column}</th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each vowels.rows as rowLabel (rowLabel)}
                  <tr>
                    <th scope="row">{rowLabel}</th>
                    {#each vowels.columns as column (column)}
                      {@const items = chartItems(vowels, rowLabel, column)}
                      <td class:is-empty={items.length === 0}>
                        {#if items.length === 0}
                          ·
                        {:else}
                          {#each items as item}
                            <button
                              type="button"
                              class="language-button secondary"
                              title={item.ipa ? `${item.symbol} (${item.ipa})` : item.symbol}
                              onclick={() => openFromChart(item)}>{item.symbol}</button>
                          {/each}
                        {/if}
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#if vowels.unplaced.length}
          <p class="language-empty">
            {$pluginText("Unplaced:")}
            {vowels.unplaced.map((item) => item.symbol).join(", ")}
          </p>
        {/if}
      </section>
    </div>
  </div>
{/if}

<style>
.language-pane-section {
  display: grid;
  gap: 10px;
  margin-top: 16px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface-muted);
}
.language-pane-section > p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
}
.language-pane-section .lexeme-list {
  margin-top: 2px;
}
.language-sounds-notes {
  display: block;
  margin-top: 8px;
  padding: 0;
  border: 0;
  border-top: 1px solid var(--line);
  border-radius: 0;
  background: transparent;
  overflow: visible;
}
.language-sounds-notes summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 0;
  color: var(--ink);
  cursor: pointer;
  list-style: none;
}
.language-sounds-notes summary::-webkit-details-marker {
  display: none;
}
.language-sounds-notes summary::after {
  content: "⌄";
  color: var(--ink-faint);
  font-size: 15px;
  line-height: 1;
  transition: transform 0.16s ease;
}
.language-sounds-notes[open] summary {
  border-bottom: 1px solid var(--line);
}
.language-sounds-notes[open] summary::after {
  transform: rotate(180deg);
}
.language-sounds-notes-title {
  display: flex;
  align-items: baseline;
  gap: 9px;
  min-width: 0;
}
.language-sounds-notes-title strong {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 500;
}
.language-sounds-notes-title span,
.language-sounds-notes-meta {
  color: var(--ink-faint);
  font-size: 11px;
}
.language-sounds-notes-meta {
  white-space: nowrap;
}
.language-sounds-notes-body {
  display: grid;
  gap: 10px;
  padding: 12px 0 14px;
}
.language-sounds-notes-body > p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
}
.language-sounds-notes-body .language-sounds-notes-content {
  display: grid;
  gap: 10px;
  margin-top: 0;
  padding: 0;
}
.language-group.language-sounds-chart {
  margin-top: 4px;
  padding: 14px 0 0;
  border: 0;
  border-top: 1px solid var(--line);
  border-radius: 0;
  background: transparent;
}
.language-sounds-chart-heading {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}
.language-sounds-chart-heading h3 {
  font-family: var(--font-sans);
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: var(--ink-soft);
}
.language-sounds-chart .language-empty {
  margin: 0;
  color: var(--ink-faint);
  font-size: 12px;
}
.language-chart-wrap {
  overflow-x: auto;
  margin: 8px 0 4px;
}
.language-chart {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
}
.language-chart th,
.language-chart td {
  border: 1px solid var(--line);
  padding: 8px;
  text-align: center;
  min-width: 52px;
}
.language-chart th {
  background: var(--surface-muted);
  font-weight: 600;
  color: var(--ink-soft);
}
.language-chart button {
  border: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  cursor: pointer;
}
.language-chart .is-empty {
  color: var(--ink-faint);
}
.lexeme-list {
  display: grid;
  gap: 8px;
  margin: 4px 0 0;
  padding: 0;
  list-style: none;
}
.language-item {
  display: grid;
  grid-template-columns: minmax(0, 1.2fr) auto minmax(0, 1.4fr);
  gap: 8px 12px;
  align-items: baseline;
  width: 100%;
  padding: 10px 12px;
  border: 1px solid var(--theme-warning-border, #ebe7de);
  border-radius: 10px;
  background: var(--surface);
  color: inherit;
  text-align: left;
  cursor: pointer;
  box-shadow: 0 1px 2px rgba(38, 42, 33, 0.03);
}
.language-item:hover {
  border-color: var(--theme-warning-border, #e5d8c6);
  background: var(--surface-muted);
}
.language-item strong {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.language-item small {
  color: var(--ink-faint);
}
.language-item span {
  min-width: 0;
  color: var(--ink-soft);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.language-button {
  padding: 8px 12px;
  border: 1px solid var(--accent-dark);
  border-radius: 8px;
  background: var(--accent-dark);
  color: #fff;
  cursor: pointer;
}
.language-button:hover {
  filter: brightness(1.06);
}
.language-button.secondary {
  background: transparent;
  color: var(--accent-dark);
}
.language-button.secondary:hover {
  background: var(--surface-muted);
}
.language-button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
  filter: none;
}
.language-button:focus-visible,
.language-item:focus-visible {
  outline: 3px solid rgba(180, 119, 63, 0.24);
  outline-offset: 2px;
}
.language-empty,
.language-status {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.6;
}
.language-status.error {
  color: var(--danger);
}
.language-loading {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--ink-soft);
}
.language-loading::before {
  content: "";
  width: 11px;
  height: 11px;
  flex: 0 0 11px;
  border: 2px solid var(--line);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: language-spin 0.75s linear infinite;
}
@keyframes language-spin {
  to {
    transform: rotate(360deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .language-loading::before {
    animation: none;
  }
}
.language-empty-card {
  display: grid;
  gap: 12px;
  justify-items: start;
  margin: 18px 0;
  padding: 20px;
  border: 1px dashed var(--line);
  border-radius: 12px;
  background: var(--surface-muted);
}
.language-editor {
  display: grid;
  gap: 16px;
  margin-top: 16px;
  min-width: 0;
}
.language-danger {
  border-color: var(--danger) !important;
  color: var(--danger) !important;
  background: transparent;
}
.language-inline {
  display: flex;
  align-items: end;
  gap: 8px;
  min-width: 0;
}
.language-inline > .language-button {
  flex: 0 0 auto;
}
@media (max-width: 760px) {
  .language-item span {
    white-space: normal;
  }
  .language-inline {
    flex-direction: column;
    align-items: stretch;
  }
}
.language-modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 20;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgba(37, 37, 31, 0.28);
}
.language-charts-modal {
  width: min(820px, 100%);
  max-height: calc(100vh - 40px);
  display: grid;
  gap: 16px;
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: 0 22px 70px rgba(37, 37, 31, 0.2);
  overflow: auto;
}
.language-charts-modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.language-charts-modal-header h3 {
  margin: 0;
  font-size: 18px;
}
.language-charts-modal .language-sounds-chart {
  margin-top: 0;
}
</style>
