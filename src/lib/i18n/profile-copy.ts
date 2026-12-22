import { fromStore } from "svelte/store";
import { displayLanguage, type DisplayLanguage } from "./index.ts";
import ja from "./profile-ja.json" with { type: "json" };
import {
  BUNDLED_PROFILE_PRESET_SEEDS,
  canonicalPresetOrigin,
  earlierBundledSeeds,
  type BundledProfilePresetSeed,
} from "../lore/profilePresetSeed.ts";

const catalogs: Record<DisplayLanguage, Readonly<Record<string, string>>> = { en: {}, ja };
const language = fromStore(displayLanguage);
const seeds = new Map(BUNDLED_PROFILE_PRESET_SEEDS.map((seed) => [seed.id, seed]));

function candidateSeeds(origin: string | undefined): BundledProfilePresetSeed[] {
  if (!origin) return [];
  const canonical = canonicalPresetOrigin(origin);
  const current = seeds.get(canonical);
  return [...(current ? [current] : []), ...earlierBundledSeeds(canonical)];
}

function translate(value: string) {
  const catalog = catalogs[language.current];
  return Object.hasOwn(catalog, value) ? catalog[value] : value;
}

export function profileKindCopy(kind: string) {
  return translate(kind);
}

export function presetCopy(origin: string | undefined, field: "name" | "genre" | "description", value: string) {
  return candidateSeeds(origin).some((seed) => seed[field] === value) ? translate(value) : value;
}

export function profileComponentCopy(origin: string | undefined, id: string, value: string) {
  const matched = candidateSeeds(origin).some((seed) => {
    const component = seed.components.find((candidate) => candidate.id === id);
    return Boolean(component && (component.name === value || component.scale?.includes(value)));
  });
  return matched ? translate(value) : value;
}
