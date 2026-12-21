<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { displayLanguage } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import { onMount, tick } from "svelte";
import { Dices, Mountain, ArrowRight, Copy, Globe2, Orbit, CircleAlert } from "@lucide/svelte";
import WorkspaceTopbar from "$lib/layout/WorkspaceTopbar.svelte";
import { project, type Entity, type AcceptedPhysicalMap, type PhysicalJobStatus } from "$lib/project/client";
import { surfaceWater, paintPhysicalSurface } from "./raster";
import { initialDisplay, paintOptions, type Display, type Products } from "./mapper-preview";
import { earthLikePlanetary } from "./planetary";
import { planetErrors, planetFields, type PlanetDraft } from "./mapper-planet";
import MapperPlanet from "./MapperPlanet.svelte";
import { changedSettings, presetLabel, reviewDetails, type WorldInput, type WorldPreview } from "./mapper";
import PhysicalWorldView from "./PhysicalWorldView.svelte";
import type { NativeVectorSession } from "../native-vector/session";
import NativeVectorMapEditor from "../native-vector/NativeVectorMapEditor.svelte";

let {
  session,
  focused = true,
  registerDraft,
  mapId,
  oncreated,
  oncancel,
  onstate,
}: {
  session: NativeVectorSession;
  focused?: boolean;
  registerDraft?: (read: () => { preview: string | null; creating: boolean }) => () => void;
  mapId?: string;
  oncreated?: (map: Entity) => void;
  oncancel?: () => void;
  onstate?: (status: string, detail: unknown) => void;
} = $props();

function nextPhysicalSeed(previous?: number) {
  const values = new Uint32Array(1);
  crypto.getRandomValues(values);
  const seed = values[0] ?? 0;
  return seed === previous ? (seed + 1) >>> 0 : seed;
}

function worldPresetHint(preset: string) {
  switch (preset) {
    case "earthlike":
      return $ui("Temperate oceans and continents, close to Earth.");
    case "frozen":
      return $ui("A cold world with wide ice sheets and tundra.");
    case "hothouse":
      return $ui("A hot, humid world with warm poles.");
    case "desert":
      return $ui("Dry continents with little rainfall.");
    case "archipelago":
      return $ui("Scattered islands and shallow seas.");
    case "water-world":
      return $ui("Mostly ocean with small island groups.");
    case "pangea":
      return $ui("One broad supercontinent.");
    case "shattered":
      return $ui("Many fragments separated by narrow seaways.");
    default:
      return $ui("Start with a land target. Terrain and sea level determine the final coverage.");
  }
}

const WORLD_PRESETS = [
  "earthlike",
  "frozen",
  "hothouse",
  "desert",
  "archipelago",
  "water-world",
  "pangea",
  "shattered",
  "custom",
] as const;

let name = $state("Physical World");
let seed = $state(nextPhysicalSeed());
let worldPreset = $state<string>("earthlike");
let resolution = $state<"512" | "1024">("512");
let landFractionPercent = $state(30);
let planet = $state<PlanetDraft>({ values: earthLikePlanetary() });
const planetary = $derived(planet.values);
const panels = [
  { title: "World", icon: Globe2 },
  { title: "Planet", icon: Orbit },
] as const;
let panel = $state<(typeof panels)[number]["title"]>("World");
let planetPanel = $state<MapperPlanet>();
let worldPanel = $state<HTMLElement>();
let seedInput = $state<HTMLInputElement>();
let copied = $state<{ seed: number; message: string } | null>(null);
const uid = $props.id();
let status = $state<PhysicalJobStatus | null>(null);
let products = $state.raw<Products | null>(null);
let display = $state.raw<Display>(initialDisplay);
let expanded = $state(false);
let point = $state.raw<[number, number] | null>(null);
let rendererError = $state("");
let raster = $state<HTMLCanvasElement | null>(null);
let notice = $state("");
let candidate = $state.raw<WorldPreview | null>(null);
let running = $state.raw<AbortController | null>(null);
let reviewing = $state(false);
let creating = $state(false);
let unresolved = $state<string | null>(null);
let expired = $state(false);
let rendered = $state<HTMLCanvasElement | null>(null);
let disposed = false;
let reviewButton = $state<HTMLButtonElement>();
let nameField = $state<HTMLInputElement>();
const busy = $derived(!!running || creating);
const draft = $derived<WorldInput>({
  seed,
  settings: {
    resolution: resolution === "1024" ? 1024 : 512,
    radiusMetres: planetary.radiusMetres,
    targetLandFractionPpm: worldPreset === "custom" ? Math.round(landFractionPercent * 10_000) : 0,
    preset: worldPreset,
    planetary: { ...planetary },
  },
});
const changes = $derived(candidate ? changedSettings(candidate.input, draft) : []);
const seedError = $derived(
  !Number.isInteger(seed) || seed < 0 || seed > 4294967295 ? "Enter a whole seed from 0 to 4294967295." : "",
);
const landError = $derived(
  worldPreset === "custom" &&
    (!Number.isFinite(landFractionPercent) ||
      landFractionPercent < 5 ||
      landFractionPercent > 95 ||
      Math.abs(landFractionPercent * 10000 - Math.round(landFractionPercent * 10000)) > 1e-7)
    ? "Enter 5 to 95% with up to four decimal places."
    : "",
);
const worldError = $derived(landError ? "Land fraction" : seedError ? "Seed" : "");
const planetError = $derived.by(() => {
  if (planet.replacement) return "Confirm planet preset";
  const errors = planetErrors(planet);
  for (const field of planetFields) {
    if (field.group !== "day" && errors.year) return "Year length";
    if (errors[field.key]) return field.label;
  }
  return "";
});
const invalid = $derived(worldError || planetError);
const canReview = $derived(
  candidate && !expired && !rendererError && raster && rendered === raster && !busy && !invalid && !changes.length,
);
let helpOpen = $state(false);
let helpSeen = $state(false);
function publish(nextStatus: string, detail: unknown = null) {
  onstate?.(nextStatus, detail);
}

async function showErrorField() {
  expanded = false;
  panel = worldError ? "World" : "Planet";
  await tick();
  if (worldError) worldPanel?.querySelector<HTMLInputElement>('input[aria-invalid="true"]')?.focus();
  else planetPanel?.focusError();
}

async function copySeed() {
  const value = seed;
  try {
    await navigator.clipboard.writeText(String(value));
    copied = { seed: value, message: $ui("Seed copied") };
  } catch {
    seedInput?.focus();
    seedInput?.select();
    copied = { seed: value, message: $ui("Seed selected. Use Copy to copy it manually.") };
  }
}

function changeDisplay(next: Display) {
  if (!products || busy) return false;
  try {
    const surface = paintPhysicalSurface(products.hydrology, paintOptions(products, next));
    if (!surface.getContext("2d")) throw new Error($ui("The preview could not be drawn."));
    display = next;
    rendered = null;
    raster = surface;
    rendererError = "";
    return true;
  } catch (cause) {
    rendererError = cause instanceof Error ? cause.message : String(cause);
    return false;
  }
}

function toggleHelp() {
  helpOpen = !helpOpen;
  if (helpOpen) helpSeen = true;
}

function closeHelp() {
  helpOpen = false;
}

$effect(() => {
  if (!focused || (!helpOpen && !reviewing)) return;
  const onKey = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (helpOpen) closeHelp();
    else void backToPreview();
  };
  window.addEventListener("keydown", onKey);
  return () => window.removeEventListener("keydown", onKey);
});

function restore() {
  if (!candidate || busy || reviewing) return;
  const { input } = candidate;
  seed = input.seed;
  resolution = input.settings.resolution === 1024 ? "1024" : "512";
  worldPreset = input.settings.preset;
  if (worldPreset === "custom") landFractionPercent = input.settings.targetLandFractionPpm / 10000;
  planet = { values: { ...input.settings.planetary } };
  notice = "";
}

function discard(jobId: string) {
  // Expiry and project changes also remove jobs.
  void project.cancelPhysicalMap(jobId, true).catch(() => {});
}

function cancelGeneration() {
  running?.abort();
  running = null;
  status = null;
}

function showError(cause: unknown) {
  notice = cause instanceof Error ? cause.message : String(cause);
  publish("error", { detail: notice });
}

async function generate() {
  if (busy || reviewing || invalid) return;
  const run = new AbortController();
  running = run;
  notice = "";
  status = null;
  const reroll = candidate && !changes.length && !expired;
  const input = { ...draft, seed: reroll ? nextPhysicalSeed(seed) : seed };
  let jobId: string | undefined;
  try {
    let current = await project.generatePhysicalMap(input);
    jobId = current.jobId;
    if (run.signal.aborted) return discard(jobId);
    status = current;
    const id = jobId;
    run.signal.addEventListener("abort", () => discard(id), { once: true });
    while (current.state === "running" || current.state === "cancelling") {
      await new Promise((resolve) => setTimeout(resolve, 100));
      run.signal.throwIfAborted();
      current = await project.physicalMapStatus(jobId);
      run.signal.throwIfAborted();
      status = current;
    }
    if (current.state !== "completed" || !current.physicalIdentity)
      throw new Error(current.error ?? "World generation did not complete.");
    // Stage all products together. A failed or cancelled read leaves the displayed world intact.
    const water = await project.physicalMapHydrology(jobId);
    run.signal.throwIfAborted();
    const weather = await project.physicalMapClimate(jobId);
    run.signal.throwIfAborted();
    const risks = await project.physicalMapHazards(jobId);
    run.signal.throwIfAborted();
    const cells = water.width * water.height;
    if (
      water.width !== weather.width ||
      water.height !== weather.height ||
      !cells ||
      water.islandId.length !== cells ||
      weather.biomeClass.length !== cells ||
      risks.earthquakeHazardPpm.length !== cells ||
      risks.volcanicHazardPpm.length !== cells
    ) {
      throw new Error("Preview grids do not match. Generate a new preview.");
    }
    const next = {
      hydrology: water,
      climate: weather,
      hazards: risks,
      water: surfaceWater(water, weather.biomeClass),
    };
    const surface = paintPhysicalSurface(water, paintOptions(next, display));
    if (!surface.getContext("2d")) throw new Error("The terrain preview could not be drawn.");
    const loadedAt = Date.now();
    const remaining = await project.physicalMapPreviewLoaded(jobId);
    run.signal.throwIfAborted();
    const expiresAt = loadedAt + remaining;
    if (expiresAt <= Date.now()) throw new Error("This preview expired. Generate it again.");
    const previous = candidate;
    rendererError = "";
    products = next;
    rendered = null;
    raster = surface;
    seed = input.seed;
    expired = false;
    candidate = {
      jobId,
      input,
      identity: current.physicalIdentity,
      expiresAt,
      actualLandFractionPpm: current.actualLandFractionPpm,
    };
    copied = null;
    if (previous) discard(previous.jobId);
  } catch (cause) {
    if (run.signal.aborted) return;
    if (jobId && jobId !== candidate?.jobId) discard(jobId);
    showError(cause);
  } finally {
    if (running === run) {
      running = null;
      status = null;
    }
  }
}

function previewRendered(canvas: HTMLCanvasElement) {
  if (disposed || !candidate || canvas !== raster) return;
  rendered = canvas;
  publish("preview-ready", { jobId: candidate.jobId });
}

// A lost IPC response can leave a promise pending indefinitely. Timing out
// only starts receipt recovery. It never resubmits the creation request.
async function waitForCreationReply<T>(reply: Promise<T>): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      reply,
      new Promise<never>((_, reject) => {
        timer = setTimeout(() => reject(new Error("No creation reply was received.")), 30_000);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

function expire() {
  if (creating || unresolved || !candidate) return;
  expired = true;
  reviewing = false;
  discard(candidate.jobId);
}

$effect(() => {
  if (!candidate || expired || creating || unresolved) return;
  const timer = setTimeout(expire, Math.max(0, candidate.expiresAt - Date.now()));
  return () => clearTimeout(timer);
});

async function review() {
  if (!canReview || reviewing || !candidate) return;
  if (candidate.expiresAt <= Date.now()) return expire();
  closeHelp();
  reviewing = true;
  await tick();
  nameField?.focus();
  nameField?.select();
}

async function backToPreview() {
  if (creating || unresolved) return;
  reviewing = false;
  await tick();
  reviewButton?.focus();
}

function openAccepted(accepted: AcceptedPhysicalMap) {
  if (disposed) return;
  if (accepted.physicalIdentity !== candidate?.identity) throw new Error("The saved map does not match this preview.");
  unresolved = null;
  candidate = null;
  session.previewLocation = point ? { mapId: accepted.entity.id, point } : null;
  oncreated?.(accepted.entity);
}

async function checkReceipt(reason: unknown) {
  if (!unresolved) return;
  try {
    const saved = await waitForCreationReply(project.physicalMapReceipt(unresolved));
    if (saved) return openAccepted(saved);
    unresolved = null;
    showError(reason);
  } catch {
    notice = "Could not confirm whether the map was created. Check the result before trying again.";
  } finally {
    creating = false;
  }
}

async function accept() {
  if (!reviewing || !candidate || busy) return;
  if (unresolved) {
    creating = true;
    return checkReceipt("No map was created. You can try again.");
  }
  if (!canReview || !name.trim()) return;
  if (candidate.expiresAt <= Date.now()) return expire();
  creating = true;
  notice = "";
  unresolved = crypto.randomUUID();
  try {
    const saved = await waitForCreationReply(
      project.acceptPhysicalMap(candidate.jobId, name.trim(), { requestId: unresolved }),
    );
    openAccepted(saved);
  } catch (cause) {
    await checkReceipt(cause);
  }
}

onMount(() => {
  if (mapId) return;
  const unregister = registerDraft?.(() => ({
    preview: candidate?.jobId ?? null,
    creating: creating || !!unresolved,
  }));
  return () => {
    disposed = true;
    unregister?.();
    running?.abort();
    if (candidate && !creating) discard(candidate.jobId);
  };
});
</script>

{#if mapId}
  <NativeVectorMapEditor {session} {mapId} {oncancel} {onstate} />
{:else}
  <section class="native-vector-editor physical-map-editor" aria-label={$ui("Generate physical map")}>
    <WorkspaceTopbar
      title={$ui("New physical world")}
      subtitle={reviewing ? $ui("Review map") : $ui("Unsaved preview")}
      icon={Mountain}
      backLabel={reviewing ? $ui("Back to preview") : $ui("Back to Maps")}
      onBack={() => (reviewing ? void backToPreview() : oncancel?.())}>
      <button
        type="button"
        class="review-button"
        bind:this={reviewButton}
        disabled={!canReview || reviewing}
        onclick={review}>{$ui("Review map…")} <ArrowRight size={15} aria-hidden="true" /></button>
    </WorkspaceTopbar>
    <div class="physical-layout" class:expanded={expanded && !reviewing}>
      {#if reviewing && candidate}
        <aside class="physical-sidebar reviewing" aria-label={$ui("Review map")}>
          <section class="physical-section">
            <h2>{$ui("Review map")}</h2>
            <label class="physical-field"
              >{$ui("Map name")}<input
                bind:this={nameField}
                bind:value={name}
                disabled={creating || !!unresolved}
                maxlength="120"
                required /></label>
            <p class="physical-hint">
              {$ui("This world’s physical base will be fixed. You can edit places, borders and other layers later.")}
            </p>
          </section>
          <dl class="review-details">
            {#each Object.entries(reviewDetails(candidate.input)) as [label, value]}
              <dt>{$ui(label)}</dt>
              <dd>{value}</dd>
            {/each}
          </dl>
        </aside>
      {/if}
      <aside class="setup" hidden={reviewing || expanded} aria-label={$ui("World setup")}>
        <div class="switcher" role="group" aria-label={$ui("World settings")}>
          {#each panels as item}
            {@const Icon = item.icon}
            {@const issue = item.title === "World" ? worldError : planetError}
            <button type="button" aria-pressed={panel === item.title} onclick={() => (panel = item.title)}>
              {#if issue}<CircleAlert size={15} aria-label={$ui("Needs attention")} />{:else}<Icon
                  size={15}
                  aria-hidden="true" />{/if}
              {$ui(item.title)}
            </button>
          {/each}
        </div>
        <section class="setup-panel world" hidden={panel !== "World"} bind:this={worldPanel} aria-label={$ui("World")}>
          <div class="world-field">
            <label class="physical-field"
              >{$ui("World preset")}<select bind:value={worldPreset} disabled={busy}>
                {#each WORLD_PRESETS as preset}
                  <option value={preset}>{$ui(presetLabel(preset))}</option>
                {/each}
              </select></label>
            <p class="physical-hint">{worldPresetHint(worldPreset)}</p>
          </div>
          {#if worldPreset === "custom"}
            <label class="physical-field"
              >{$ui("Land fraction target (%)")}
              <input
                type="number"
                bind:value={landFractionPercent}
                disabled={busy}
                min="5"
                max="95"
                step="0.0001"
                required
                aria-invalid={!!landError}
                aria-describedby={uid + "land"} />
              <span id={uid + "land"} class:field-error={!!landError} class="physical-hint"
                >{landError ? $ui(landError) : $ui("Choose a target from 5% to 95%.")}</span>
            </label>
          {/if}
          <label class="physical-field"
            >{$ui("Resolution")}<select bind:value={resolution} disabled={busy}>
              <option value="512">{$ui("Standard · 512")}</option>
              <option value="1024">{$ui("Detailed · 1024")}</option>
            </select></label>
          <div class="world-field">
            <div class="seed-row">
              <label class="physical-field"
                >{$ui("Seed")}<input
                  type="number"
                  bind:this={seedInput}
                  bind:value={seed}
                  disabled={busy}
                  min="0"
                  max="4294967295"
                  required
                  aria-invalid={!!seedError}
                  aria-describedby={uid + "seed"}
                  oninput={() => (copied = null)} /></label>
              <button
                class="quiet-button"
                type="button"
                aria-label={$ui("Copy seed")}
                title={$ui("Copy seed")}
                disabled={busy || !!seedError}
                onclick={copySeed}><Copy size={16} /></button>
            </div>
            <p class="physical-hint" id={uid + "seed"} class:field-error={!!seedError} aria-live="polite">
              {seedError ||
                (copied && copied.seed === seed
                  ? copied.message
                  : "Use the same seed and settings to reproduce a world.")}
            </p>
          </div>
        </section>
        <section class="setup-panel" hidden={panel !== "Planet"} aria-label={$ui("Planet")}>
          <MapperPlanet
            bind:this={planetPanel}
            bind:draft={planet}
            original={candidate?.input.settings.planetary}
            {busy} />
        </section>
      </aside>
      {#if !reviewing}
        <div class="physical-map-actions">
          {#if running}
            <button class="quiet-button" type="button" onclick={cancelGeneration}>{$ui("Cancel generation")}</button>
          {:else}
            {#if invalid}<button class="issue" type="button" onclick={showErrorField}
                ><CircleAlert size={15} />{!worldError && planet.replacement
                  ? planetError
                  : $ui("Check {0}", invalid.toLowerCase())}
                <ArrowRight size={14} /></button
              >{/if}
            {#if candidate && (changes.length || invalid)}
              <button type="button" class="quiet-button" onclick={restore}>{$ui("Restore settings")}</button>
            {/if}
            <button class="primary-button" type="button" onclick={generate} disabled={!!invalid || busy}>
              {#if !candidate}{$ui("Generate preview")}{:else if changes.length || invalid}{$ui("Update preview")}{:else if expired}{$ui("Regenerate preview")}{:else}<Dices size={17} aria-hidden="true" /> {$ui("Reroll")}{/if}
            </button>
            <span class="physical-hint"
              >{candidate && !changes.length && !expired && !invalid
                ? $ui("New seed, same settings")
                : $ui("Nothing is saved until you create a map")}</span>
          {/if}
        </div>
      {/if}
      <div class="physical-main">
        <div class="physical-statusbar" role="status">
          {#if candidate}
            <span class="physical-status-progress"
              >{$ui("Seed {0} · {1} · {2}", candidate.input.seed, $ui(presetLabel(candidate.input.settings.preset)), candidate.input.settings
                .resolution)}</span>
            {#if candidate.actualLandFractionPpm != null}
              <span class="coverage"
                >{$ui("Land {0}%", Number(
                  (candidate.actualLandFractionPpm / 10000).toFixed(2),
                ))}{#if candidate.input.settings.preset === "custom"}
                  {$ui(" · Target {0}%", candidate.input.settings.targetLandFractionPpm / 10000)}{/if}</span>
            {/if}
            {#if expired}<strong>{$ui("Preview expired. Regenerate to review.")}</strong>{/if}
            {#if changes.length}<strong>{$ui("Previous preview · Changed {0}", changes.join(", "))}</strong>
            {:else if invalid}<strong>{$ui("Previous preview · {0}", $ui(invalid))}</strong>{/if}
          {:else if !running}
            <span class="physical-status-progress">{$ui("Choose your settings and generate a preview.")}</span>
          {/if}
          {#if running}
            <div class="physical-map-stage">
              <strong>{$ui(status?.state === "completed" ? "Preparing preview" : (status?.stage ?? "Starting"))}…</strong>
              {#if status && status.state !== "completed" && status.total > 0}<span
                  >{status.completed} / {status.total}</span
                >{/if}
            </div>
          {/if}
          {#if notice}<p class="map-reconcile-notice" role="alert">{notice}</p>{/if}
          {#if rendererError}
            <p class="map-reconcile-notice" role="alert">{rendererError}</p>
            {#if products}<button
                type="button"
                class="quiet-button"
                disabled={busy}
                onclick={() => changeDisplay(display)}>{$ui("Redraw preview")}</button
              >{/if}
          {/if}
          <div class="physical-map-help-anchor">
            {#if helpOpen}
              <button type="button" class="physical-map-help-backdrop" aria-label={$ui("Close help")} onclick={closeHelp}
              ></button>
            {/if}
            <button
              type="button"
              class="physical-map-help"
              class:unread={!helpSeen}
              aria-expanded={helpOpen}
              aria-controls="physical-map-help-panel"
              aria-label={$ui("About this world")}
              onclick={toggleHelp}>?</button>
            {#if helpOpen}
              <div
                id="physical-map-help-panel"
                class="physical-map-help-panel"
                role="dialog"
                aria-labelledby="physical-map-help-title"
                aria-modal="false">
                <strong id="physical-map-help-title">{$ui("About this world")}</strong>
                <p>
                  {$ui("This view is the generated world at the chosen resolution. Creating a map saves these coasts, elevation, climate, ice, rivers, and hazards as the map’s physical shape. Pan and zoom to explore before creating a map.")}
                </p>
                <p class="physical-map-help-note">
                  {$ui("You can’t edit the base world directly; copy any region into an editable layer to change it. Planet settings drive temperature and seasons; results are generated world physics, not precise scientific prediction.")}
                </p>
                <button type="button" class="physical-map-help-dismiss" onclick={closeHelp}>{$ui("Got it")}</button>
              </div>
            {/if}
          </div>
        </div>
        <PhysicalWorldView
          {raster}
          {products}
          {display}
          {busy}
          focused={focused && !helpOpen}
          {reviewing}
          seed={candidate?.input.seed}
          bind:expanded
          bind:point
          ondisplay={changeDisplay}
          onPreviewRendered={previewRendered}
          onerror={(error) => (rendererError = error)} />
        {#if reviewing}
          <div class="review-actions">
            <button type="button" class="quiet-button" onclick={backToPreview} disabled={creating || !!unresolved}
              >{$ui("Back to preview")}</button>
            <button
              type="button"
              class="primary-button"
              onclick={accept}
              disabled={busy || (!unresolved && (!canReview || !name.trim()))}>
              {creating ? $ui("Creating map…") : unresolved ? $ui("Check creation") : $ui("Create map")}
            </button>
          </div>
        {/if}
      </div>
    </div>
  </section>
{/if}

<style>
.physical-map-editor {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  background: #0d1b2a;
  color: #f7f0e5;
}

.setup {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background: #ffffff03;
  color-scheme: dark;
}
.switcher {
  display: flex;
  flex: none;
  box-shadow: inset 0 -1px #ffffff24;
}
.switcher button,
.issue {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 0.35rem;
  padding: 0.9rem 0.15rem;
  cursor: pointer;
  background: none;
  color: #c2ccd5;
  border: none;
  font: inherit;
  font-size: 0.8rem;
  font-weight: 550;
}
.switcher button {
  flex: 1;
}
.switcher button[aria-pressed="true"] {
  color: #f0ce91;
  box-shadow: inset 0 -2px #d5b372;
  background: #d5b3720a;
}
.switcher button:hover,
.issue:hover {
  background: #ffffff0a;
}
.switcher button:focus-visible,
.issue:focus-visible,
.setup :is(select, input):focus-visible {
  outline: 2px solid #e2c187;
  outline-offset: -2px;
}
.setup-panel {
  overflow: auto;
  padding: 1rem;
  min-height: 0;
}
.setup-panel.world {
  display: flex;
  flex-direction: column;
  gap: 1.1rem;
}
.world-field {
  display: grid;
  gap: 0.4rem;
}
.world .physical-field {
  font-size: 0.84rem;
  font-weight: 500;
  gap: 0.45rem;
}
.world .physical-field :is(input, select) {
  box-sizing: border-box;
  font-weight: 400;
  padding: 0.55rem;
}
.seed-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: 0.4rem;
}
.physical-map-editor .seed-row button {
  display: grid;
  place-items: center;
  padding: 0.55rem 0.65rem;
  min-height: 2.25rem;
}
.seed-row input {
  font-variant-numeric: tabular-nums;
}
.setup .field-error,
.issue,
.switcher :global(svg[aria-label]) {
  color: #ffb4a5;
}
.setup input[aria-invalid="true"] {
  border-color: #ffb4a5;
}
.issue {
  padding: 0.3rem;
}
.coverage {
  font-variant-numeric: tabular-nums;
}
.setup[hidden],
.setup-panel[hidden] {
  display: none;
}
.physical-sidebar.reviewing {
  grid-row: 1 / -1;
}
.physical-map-actions,
.review-actions {
  padding: 0.9rem 1rem;
  border-top: 1px solid rgb(255 255 255 / 12%);
  display: grid;
  gap: 0.5rem;
}
.physical-map-actions {
  text-align: center;
  grid-row: 2;
  grid-column: 1;
}
.review-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
}
.review-button,
.physical-map-actions .primary-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
}
.review-button {
  padding: 0.55rem 0.9rem;
  background: var(--theme-surface-bg, #fff);
  border: 1px solid var(--theme-neutral-border-strong, #b9c4ba);
  color: var(--theme-neutral-text, #252b26);
  border-radius: 0.45rem;
  font: inherit;
  font-weight: 600;
  font-size: 0.8rem;
  cursor: pointer;
}
.review-button:disabled {
  opacity: 0.55;
  cursor: default;
}
.review-button:enabled:hover {
  background: var(--theme-success-bg, #e4ece4);
}
.review-details {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 0.7rem 0.5rem;
  margin: 0;
  font-size: 0.78rem;
}
.review-details dt {
  color: #d9d0c3;
}
.review-details dd {
  margin: 0;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.physical-layout {
  display: grid;
  grid-template-columns: min(21rem, 43%) minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr) auto;
  min-height: 0;
  flex: 1;
}

.physical-sidebar {
  display: flex;
  flex-direction: column;
  gap: 0.85rem;
  min-height: 0;
  overflow-y: auto;
  padding: 0.9rem 1rem 1.1rem;
  background: rgb(255 255 255 / 2%);
}

.physical-section {
  display: grid;
  gap: 0.6rem;
  padding: 0.75rem 0.8rem;
  border: 1px solid rgb(255 255 255 / 12%);
  border-radius: 0.6rem;
  background: rgb(255 255 255 / 3%);
}

.physical-section h2 {
  margin: 0;
  color: #f7f0e5;
  font-size: 0.72rem;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.physical-field {
  display: grid;
  gap: 0.3rem;
  font-size: 0.78rem;
}

.physical-field input,
.physical-field select {
  border: 1px solid rgb(255 255 255 / 18%);
  border-radius: 0.35rem;
  background: rgb(255 255 255 / 7%);
  color: inherit;
  padding: 0.45rem 0.55rem;
  font: inherit;
  min-width: 0;
  width: 100%;
}

/* WebKit's native menu sizing otherwise ignores padding and minimum height. */
.setup .setup-panel :global(select) {
  appearance: none;
  min-height: 2.25rem;
  padding-right: 2rem;
  cursor: pointer;
  background-image:
    linear-gradient(45deg, transparent 50%, currentColor 50%),
    linear-gradient(135deg, currentColor 50%, transparent 50%);
  background-position:
    right 1rem center,
    right 0.7rem center;
  background-size: 0.3rem 0.3rem;
  background-repeat: no-repeat;
}

.physical-hint {
  margin: 0;
  color: #c4b8a8;
  font-size: 0.74rem;
  line-height: 1.5;
}

.physical-main {
  grid-row: 1 / -1;
  grid-column: 2;
  border-left: 1px solid rgb(255 255 255 / 12%);
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.physical-statusbar {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  flex-wrap: wrap;
  padding: 0.65rem 1rem;
  border-bottom: 1px solid rgb(255 255 255 / 10%);
  background: rgb(0 0 0 / 18%);
  font-size: 0.76rem;
}

.physical-status-progress {
  color: #d9d0c3;
}

.physical-map-editor .quiet-button,
.physical-map-editor .primary-button {
  cursor: pointer;
  font: inherit;
}

.physical-map-editor .quiet-button:focus-visible,
.physical-map-editor .primary-button:focus-visible {
  outline: 2px solid var(--theme-warning-border, #f3d39a);
  outline-offset: 2px;
}

.physical-map-editor .quiet-button {
  padding: 0.5rem 0.85rem;
  border: 1px solid rgb(255 255 255 / 18%);
  border-radius: 0.45rem;
  background: rgb(255 255 255 / 8%);
  color: #f7f0e5;
}

.physical-map-editor .quiet-button:hover {
  border-color: rgb(255 255 255 / 28%);
  background: rgb(255 255 255 / 12%);
}

.physical-map-editor .primary-button {
  padding: 0.5rem 0.95rem;
  border: 1px solid var(--theme-warning-border, #d4b57a);
  border-radius: 0.45rem;
  background: #c9a96e;
  color: var(--brass-ink, #2f2619);
  font-weight: 700;
}

.physical-map-editor .primary-button:hover {
  background: #d8ba82;
}

.physical-map-editor .quiet-button:disabled,
.physical-map-editor .primary-button:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.physical-map-editor .map-reconcile-notice {
  margin: 0;
  color: #ffb7a6;
  overflow-wrap: anywhere;
  overflow: auto;
  max-height: 4.5rem;
}

.physical-map-help-anchor {
  position: relative;
  z-index: 6;
  margin-left: auto;
  flex: none;
}

.physical-map-help-backdrop {
  position: fixed;
  inset: 0;
  z-index: 3;
  border: 0;
  padding: 0;
  background: transparent;
  cursor: default;
}

.physical-map-help {
  position: relative;
  z-index: 5;
  display: grid;
  place-items: center;
  width: 1.75rem;
  height: 1.75rem;
  padding: 0;
  border: 1px solid rgb(255 255 255 / 22%);
  border-radius: 999px;
  background: rgb(13 27 42 / 72%);
  backdrop-filter: blur(6px);
  color: #f7f0e5;
  font: 700 0.78rem/1 inherit;
  cursor: pointer;
  box-shadow: 0 4px 14px rgb(0 0 0 / 28%);
}

.physical-map-help:hover,
.physical-map-help:focus-visible {
  border-color: rgb(255 255 255 / 34%);
  background: rgb(21 37 54 / 88%);
  color: #fff;
}

.physical-map-help:focus-visible {
  outline: 2px solid var(--theme-warning-border, #f3d39a);
  outline-offset: 2px;
}

.physical-map-help.unread::after {
  content: "";
  position: absolute;
  top: -2px;
  right: -2px;
  width: 7px;
  height: 7px;
  border-radius: 999px;
  background: #e8913a;
  box-shadow: 0 0 4px #e8913a;
}

.physical-map-help-panel {
  position: absolute;
  top: calc(100% + 0.5rem);
  right: 0;
  z-index: 5;
  display: grid;
  gap: 0.55rem;
  width: min(18.5rem, calc(100vw - 2.5rem));
  padding: 0.75rem 0.85rem;
  border: 1px solid rgb(255 255 255 / 16%);
  border-radius: 0.5rem;
  background: #152536;
  color: #f7f0e5;
  box-shadow: 0 10px 28px rgb(0 0 0 / 38%);
}

.physical-map-help-panel::before {
  content: "";
  position: absolute;
  top: -5px;
  right: 0.65rem;
  width: 10px;
  height: 10px;
  border-top: 1px solid rgb(255 255 255 / 16%);
  border-left: 1px solid rgb(255 255 255 / 16%);
  background: #152536;
  transform: rotate(45deg);
}

.physical-map-help-panel strong {
  font-size: 0.82rem;
  font-weight: 600;
}

.physical-map-help-panel p {
  margin: 0;
  font-size: 0.78rem;
  line-height: 1.45;
  color: #d9d0c3;
}

.physical-map-help-note {
  color: #c4b8a8 !important;
  font-size: 0.74rem !important;
}

.physical-map-help-dismiss {
  justify-self: start;
  margin-top: 0.15rem;
  padding: 0.35rem 0.65rem;
  border: 1px solid rgb(255 255 255 / 18%);
  border-radius: 0.35rem;
  background: rgb(255 255 255 / 8%);
  color: #f7f0e5;
  font: inherit;
  font-size: 0.76rem;
  cursor: pointer;
}

.physical-map-help-dismiss:hover {
  border-color: rgb(255 255 255 / 28%);
  background: rgb(255 255 255 / 12%);
}

.physical-map-stage {
  display: flex;
  gap: 0.5rem;
  color: #edc58d;
}
.physical-layout.expanded {
  grid-template-columns: minmax(0, 1fr);
}
.expanded .physical-main {
  grid-column: 1;
  grid-row: 1;
}
.expanded .physical-map-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  padding: 0.35rem 1rem;
}
@media (max-width: 960px) {
  .physical-layout {
    grid-template-columns: min(18rem, 43%) minmax(0, 1fr);
  }
}
</style>
