import { flushSync, mount, unmount } from "svelte";
import { insideReactiveUpdate } from "$lib/editor/reactive-context.svelte.ts";
import type { AsyncEntitySearchFn } from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import { setDefaultEditorHost } from "$lib/editor/host";
import { editorHtml, markdownFromEditorHtml } from "$lib/editor/html-convert";
import EntitySearchParent from "./EntitySearchParent.svelte";
import LegacyParent from "./LegacyParent.svelte";
import RunesParent from "./RunesParent.svelte";

export type EntityChange = (entityId: string, value: string) => void;

export interface ParentHandle {
  setShown(next: boolean): void;
  setEntity(next: string): void;
  flushEditor(): void;
}

export function mountRunesParent(target: HTMLElement, onChange: EntityChange): ParentHandle {
  return mount(RunesParent, { target, props: { onChange } }) as ParentHandle;
}

export function mountLegacyParent(target: HTMLElement, onChange: EntityChange): ParentHandle {
  return mount(LegacyParent, { target, props: { onChange } }) as ParentHandle;
}

export function mountEntitySearchParent(
  target: HTMLElement,
  props: {
    entityId?: string | null;
    entities?: unknown[];
    explicitSearch?: AsyncEntitySearchFn | null;
    initialValue?: string;
  } = {},
) {
  return mount(EntitySearchParent, { target, props });
}

export { default as WritingWorkspace } from "../../packages/modules/writing/src/WritingWorkspace.svelte";
export { editorHtml, flushSync, insideReactiveUpdate, markdownFromEditorHtml, mount, setDefaultEditorHost, unmount };

export { default as LanguageOverview } from "../../packages/modules/language/src/panes/Overview.svelte";

export { default as DateEditor } from "../../src/lib/date/DateEditor.svelte";
export { default as EntityIdentityDialog } from "../../src/lib/entity-lifecycle/EntityIdentityDialog.svelte";
export { default as LanguageConfirm } from "../../packages/modules/language/src/ConfirmModal.svelte";
export { confirm as confirmLanguage } from "../../packages/modules/language/src/confirm.svelte";
export { default as GrammarTest } from "./GrammarTest.svelte";
export { default as FindPlacePanel } from "../../src/lib/maps/physical/FindPlacePanel.svelte";
export { default as MapLocationLinkPanel } from "../../src/lib/maps/native-vector/MapLocationLinkPanel.svelte";
export { default as Sounds } from "../../packages/modules/language/src/panes/Sounds.svelte";
export { default as FamilyMemberDialog } from "../../src/lib/houses/FamilyMemberDialog.svelte";
export { default as Lexicon } from "../../packages/modules/language/src/panes/Lexicon.svelte";
export { default as FamilyMembershipDialog } from "../../src/lib/houses/FamilyMembershipDialog.svelte";
export { default as TreeCanvas } from "../../src/lib/houses/TreeCanvas.svelte";
export { default as ProfileEditor } from "../../src/lib/lore/ProfileEditor.svelte";
export { default as RelationshipMetadataDialog } from "../../src/lib/RelationshipMetadataDialog.svelte";
export { default as ModuleSchemaPanel } from "../../src/lib/ModuleSchemaPanel.svelte";
export { foldProfile } from "../../src/lib/lore/profileHistory";
export { evaluateProfile } from "../../src/lib/lore/profile";

export { default as ProfileEventChanges } from "$lib/lore/ProfileEventChanges.svelte";
export { default as CalendarEditor } from "../../packages/modules/timeline/src/CalendarEditor.svelte";
export { default as EntityFieldsDialog } from "$lib/shell/EntityFieldsDialog.svelte";
export { default as RelationshipPicker } from "$lib/RelationshipPicker.svelte";
export { default as WikiView } from "$lib/lore/WikiView.svelte";
export { default as loreManifest } from "../../packages/modules/lore/manifest.json";
export { dialogState, resolveDialog } from "$lib/dialogs.svelte";
export { deleteProfile } from "$lib/lore/profileStore";
export { default as WikiParent } from "./WikiParent.svelte";
