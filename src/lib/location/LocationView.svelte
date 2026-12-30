<script lang="ts">
import { tick, untrack } from "svelte";
import { ui } from "$lib/i18n/ui";
import { displayLanguage, messages } from "$lib/i18n";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { manifestText, schemaLabels } from "$lib/i18n/manifest-copy";
import type { LocationStore } from "$lib/location/location-store.svelte";
import { PROJECTION_SANDBOXES } from "$lib/location/projection-sandboxes";
import {
  project,
  type Entity,
  type Relationship,
  type MapLocation,
  type ProjectModuleManifest,
  type ProjectInfo,
  type GitStatus,
  type PluginAdminEntry,
  type MissingProjectPlugin,
  type PluginCatalogEntry,
  type AiSettings,
  type ConnectionActions,
  type AiProviderStatus,
  type AiIndexStatus,
  type ModuleSchemaOverlay,
  type EntityTypeColor,
} from "$lib/project/client";
import type {
  EntityTypeDefinition,
  EntityTemplate,
  FieldDefinition,
  IconRef,
  ModuleContext,
  ModuleId,
  UUID,
  ModuleManifest,
} from "../../../packages/module-api/src/index";
import { buildModuleContext } from "$lib/modules/context";
import {
  collectOutlineIds,
  isManuscriptType,
  MANUSCRIPT_OUTLINE_CAP,
  outlineRoleLabel,
  paginateOutlineRoots,
  type OutlineNode,
} from "$lib/writing/outline";
import { shellHistoryBack, type ShellLocation, type ShellNavigationHistory } from "$lib/navigation/history";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";
import {
  collectionPageRange,
  type WorkspaceCollectionTab,
  type LanguagePane,
  type WorkspaceSection,
  type ProjectSection,
  type SettingsSection,
  type CollectionResult,
} from "$lib/modules/workspace";
import { workspaceDescription, workspaceSectionLabel } from "$lib/modules/workspace-presentation";
import {
  collectionPaneMax,
  collectionPaneMin,
  inspectorPaneMax,
  inspectorPaneMin,
} from "$lib/shell/workbench-persistence";
import * as calendarCache from "$lib/chronology/calendarCache";
import { draftLeaveDialog } from "$lib/dialogs.svelte";
import CalendarEditor from "../../../packages/modules/timeline/src/CalendarEditor.svelte";
import { type CalendarDefinition } from "../../../packages/modules/timeline/src/calendar";
import HostView from "$lib/plugins/HostView.svelte";
import SandboxView from "$lib/plugins/SandboxView.svelte";
import { type WebviewInstanceRef, type WebviewMountPlan } from "$lib/plugins/webview-pool";
import ExtensionsPanel from "$lib/plugins/ExtensionsPanel.svelte";
import type { ExtensionActions, ExtensionNotice, InstallProgress } from "$lib/plugins/extensions";
import MapCreationOptions from "$lib/maps/MapCreationOptions.svelte";
import MapCanvas from "$lib/maps/canvas/MapCanvas.svelte";
import NativeVectorMapEditor from "$lib/maps/native-vector/NativeVectorMapEditor.svelte";
import PhysicalMapEditor from "$lib/maps/physical/PhysicalMapEditor.svelte";
import WikiView from "$lib/lore/WikiView.svelte";
import ProjectHome, { type HomeCreation } from "$lib/shell/ProjectHome.svelte";
import ProjectCenter from "$lib/ProjectCenter.svelte";
import ProjectAiSettingsPanel from "$lib/ai/ProjectAiSettingsPanel.svelte";
import { instructionFor, type PromptTemplate } from "$lib/ai/promptTemplates";
import EntryActions from "$lib/editor/EntryActions.svelte";
import WorkspaceHeader from "$lib/shell/WorkspaceHeader.svelte";
import WorkspaceViewNav from "$lib/shell/WorkspaceViewNav.svelte";
import CollectionPane from "$lib/shell/CollectionPane.svelte";
import ContentPane from "$lib/shell/ContentPane.svelte";
import InspectorPane from "$lib/shell/InspectorPane.svelte";
import InspectorSection from "$lib/shell/InspectorSection.svelte";
import InspectorOverview from "$lib/shell/InspectorOverview.svelte";
import EntityFieldsDialog from "$lib/shell/EntityFieldsDialog.svelte";
import { type EntityFieldsTab, type EntityFieldsTabId } from "$lib/shell/entityFields";
import ProfileEditor from "$lib/lore/ProfileEditor.svelte";
import ProfileEventChanges from "$lib/lore/ProfileEventChanges.svelte";
import PaneResizeHandle from "$lib/shell/PaneResizeHandle.svelte";
import StatusSummary from "$lib/shell/StatusSummary.svelte";
import SpecializedSurface from "$lib/shell/SpecializedSurface.svelte";
import WorkbenchState from "$lib/shell/WorkbenchState.svelte";
import EntityGlyph from "$lib/entity-colors/EntityGlyph.svelte";
import SettingsView from "$lib/SettingsView.svelte";
import SchemaSettingsPanel from "$lib/SchemaSettingsPanel.svelte";
import { primarySchemaNamespace } from "$lib/schema-workbench";
import GitSettingsPanel from "$lib/GitSettingsPanel.svelte";
import RelationshipPicker from "$lib/RelationshipPicker.svelte";
import InspectorDateField from "$lib/date/InspectorDateField.svelte";
import housesManifestJson from "../../../packages/modules/houses/manifest.json";
import { type UpdateChannelPreference } from "$lib/appUpdate.ts";
import type { AppUpdates } from "$lib/app-updates.svelte";
import { formatHouseMemberSummary } from "$lib/houses/fetch.ts";
import { treeHistoryKey, sameTreeSession, HOUSE_TYPE } from "$lib/houses/model.ts";
import { reversedDateRange } from "$lib/date";
import TreeSurface from "$lib/houses/TreeSurface.svelte";
import EntityAvatar from "$lib/EntityAvatar.svelte";
import EntityArchiveAction from "$lib/entity-lifecycle/EntityArchiveAction.svelte";
import DocumentMode from "$lib/editor/DocumentMode.svelte";
import DetailsToggle from "$lib/entity-lifecycle/DetailsToggle.svelte";
import EntityEmptyState from "$lib/entity-lifecycle/EntityEmptyState.svelte";
import WritingStart from "$lib/writing/WritingStart.svelte";
import EntityRowActions from "$lib/entity-lifecycle/EntityRowActions.svelte";
import MutationStatus from "$lib/entity-lifecycle/MutationStatus.svelte";
import {
  namesakeContext,
  type AsyncEntityOption,
  type AsyncEntitySearchFn,
} from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import { ENTITY_ACTIONS } from "$lib/entity-lifecycle/vocabulary.ts";
import {
  BookOpen,
  ArrowRight,
  PanelLeft,
  LayoutGrid,
  Plus,
  X,
  Search,
  ListFilter,
  ChevronDown,
  ChevronRight,
  TreePine,
} from "@lucide/svelte";
import RichTextEditor from "$lib/editor/RichTextEditor.svelte";
import "$lib/editor/entry-heading.css";
import EmptyArticle from "$lib/editor/EmptyArticle.svelte";
import MarkdownArticle from "$lib/markdown/MarkdownArticle.svelte";
import { hasRemoteConsent } from "$lib/ai/remote";
import AiEvidenceInspector from "$lib/ai/AiEvidenceInspector.svelte";
import { validateAiProposal } from "$lib/ai/proposal";
import AiProposalPreview from "$lib/ai/AiProposalPreview.svelte";
import type { ProjectThemePack, ThemePackRef, ThemePreference } from "$lib/theme";
import { updatedDateLabel } from "$lib/date";
import { fieldInputValue, suggestionConfidenceLabel, suggestionConfidenceTone } from "$lib/fields/values";

import type { AiProviderSettings, SchemaOverlayPreviewResult } from "$lib/project/types";
import type { RelationshipFieldGroup } from "$lib/modules/contributed-fields";

// The store owns the live location. Project data and callbacks come from the shell so
// opening a different surface never creates another copy of the project or its services.
interface Props {
  loc: LocationStore;
  focused: boolean;
  closingWebview: boolean;
  webviewVisible: boolean;
  onFocusGroup: () => void;
  panelId: string;
  activeTabId: string;
  themePreference: ThemePreference;
  themePack: ThemePackRef | null;
  projectThemePack: ProjectThemePack;
  appUpdates: AppUpdates;
  ready: boolean;
  error: string;
  shellNavigationHistory: ShellNavigationHistory;
  shellNavigationBusy: boolean;
  entities: Entity[];
  modules: ProjectModuleManifest[];
  projectDiagnostics: string[];
  archivedCount: number;
  moduleSchemaOverlay: ModuleSchemaOverlay;
  moduleSchemaPackage: {
    schemas: Array<{ namespace: string; entityTypes: EntityTypeDefinition[]; fields: FieldDefinition[] }>;
    templates: EntityTemplate[];
  } | null;
  moduleSchemaBusy: boolean;
  moduleSchemaMessage: string;
  moduleSchemaMessageIsError?: boolean;
  moduleSchemaRevision: number;
  moduleSchemaContentRevision: string;
  moduleSchemaConflict: boolean;
  schemaPluginId: string | null;
  schemaPluginName: string;
  displayVersion: string;
  aiSettings: AiSettings;
  aiPromptTemplates: PromptTemplate[];
  aiStatus: AiProviderStatus | null;
  aiModels: string[];
  aiStructuredModels: string[];
  aiModelsBusy: boolean;
  aiModelsMessage: string;
  aiIndexStatus: AiIndexStatus | null;
  aiIndexBusy: boolean;
  aiIndexMessage: string;
  adminPlugins: PluginAdminEntry[] | null;
  missingPlugins: MissingProjectPlugin[];
  adminBusy: boolean;
  adminError: string;
  pluginActionId: string | null;
  installing: InstallProgress;
  extensionNotice: ExtensionNotice | null;
  catalogSavedAt: number | null;
  catalogSource: "none" | "saved" | "fresh";
  registryCatalog: PluginCatalogEntry[];
  registryBusy: boolean;
  registryError: string;
  projectInfo: ProjectInfo | null;
  aiProvider: AiProviderSettings;
  gitStatus: GitStatus | null;
  recentProjects: { root: string; name: string }[];
  languagePaneShown: boolean;
  writingWebviewShown: boolean;
  workspaceViewNavShown: boolean;
  shownWebviewInstance: string;
  navigation: {
    recordShellDeparture: (location: ShellLocation) => void;
    openTreePerson: (entityId: string) => Promise<void>;
    shellLocationAvailable: (target: ShellLocation) => boolean;
    navigateShellHistory: (direction: "back" | "forward") => Promise<void>;
    openInNewTab: (
      navigate: (store: LocationStore) => Promise<unknown>,
      options: { entityId: string; destination: "wiki"; group?: "same" | "other" },
      owner: LocationStore,
    ) => Promise<void>;
    openProjectCenterTab: (nextSection?: ProjectSection) => Promise<void>;
    openEntityWithIntent: (entity: Entity, intent: OpenIntent) => void;
    openNewManuscriptInSelected: () => void;
    openNewPerson: () => void;
    openNewHouse: () => void;
    openContextualCreate: () => void;
    toggleCreateForm: (event?: MouseEvent) => void;
    openFocusedCreate: (key: string) => void;
    openHouseTree: (entity: Entity) => Promise<void>;
  };
  webviews: {
    beginPooledWritingMount: (self: WebviewInstanceRef, mountKey: string) => WebviewMountPlan;
    prepareUnpooledMount: (self: WebviewInstanceRef) => WebviewMountPlan;
    focusWritingDetails: () => void;
    writingMounted: (outcome: "reused" | "created", self: WebviewInstanceRef) => void;
    languageMountState: (instanceId: string) => { pane: LanguagePane };
    beginPooledLanguageMount: (self: WebviewInstanceRef, mountKey: string) => WebviewMountPlan;
    languageMounted: (outcome: "reused" | "created", self: WebviewInstanceRef) => void;
  };
  inspector: {
    selectedCalendarId: (key: string) => string;
    definitionForDateField: (key: string) => CalendarDefinition | null;
    worldCalendars: () => Entity[];
    emptyInspectorDefinitions: () => FieldDefinition[];
    suggestionDisplayValue: (
      key: string,
      suggestion: { value: unknown; rationale: string; confidence: string },
    ) => string;
    searchEntitiesPaged: (field?: FieldDefinition) => AsyncEntitySearchFn;
    resolveSelectedEntities: (ids: string[]) => Promise<AsyncEntityOption[]>;
    unlinkMapLocation: (location: MapLocation) => Promise<void>;
    editMapLocation: (location: MapLocation) => Promise<void>;
    rebindMapLocation: (location: MapLocation) => Promise<void>;
    selectedRelationshipIds: (definition: FieldDefinition) => string[];
    eraRelationshipDefinition: () => FieldDefinition | null;
    chronologyDateDefinitions: () => FieldDefinition[];
    propertyDefinitions: () => FieldDefinition[];
    otherRelationshipDefinitions: () => FieldDefinition[];
    groupedInspectorRelationships: () => RelationshipFieldGroup<FieldDefinition>[];
    relationshipGroupLinkCount: (fields: FieldDefinition[]) => number;
    hasChronologySection: () => boolean;
    hasCalendarEditorSection: () => boolean;
    hasDetailsSection: () => boolean;
    entityFieldsTabs: () => EntityFieldsTab[];
    openFieldsDialog: (tab?: EntityFieldsTabId) => void;
    backlinkRelationships: () => Relationship[];
    relationshipSourceName: (relationship: Relationship) => string;
    definitionForRelationship: (relationship: Relationship) => FieldDefinition | null;
    fieldLabel: (definition: FieldDefinition) => string;
    relationshipOtherId: (definition: FieldDefinition, relationship: Relationship) => string;
    relationshipTargetName: (relationship: Relationship, definition?: FieldDefinition) => string;
    relationshipMetadataSummary: (relationship: Relationship, definition: FieldDefinition | null) => string;
    openRelationshipMetadata: (relationship: Relationship) => void;
    confirmRemoveRelationship: (definition: FieldDefinition, relationship: Relationship) => Promise<void>;
    createRelationshipTarget: (definition: FieldDefinition, name: string) => Promise<string | null>;
    relationshipRowTitle: (relationship: Relationship, definition: FieldDefinition) => string;
    loreProfileOwnerTypes: () => string[];
    loreProfileEntityTypeOptions: () => { id: string; label: string }[];
    canEditLoreProfile: (entityType: string | null | undefined) => boolean;
    isTimelineEventEntity: (
      entityType: string | null | undefined,
    ) => entityType is "daena.timeline:event" | "daena.timeline:encounter";
    syncCalendarCacheState: () => void;
  };
  schema: {
    schemaOverlayCandidates: () => {
      id: ModuleId;
      name: string;
      typeCount: number;
      fieldCount: number;
      templateCount: number;
      customization: "customized" | "default";
      validationStatus: "unknown" | "error" | "ok";
      validationMessage: string | undefined;
    }[];
    managedSchemaPlugins: () => { id: ModuleId; name: string; reason: string }[];
    schemaReferenceEntityTypes: (moduleId: string | null) => { id: string; name: string }[];
    setSchemaEditorDirty: (dirty: boolean) => void;
    schemaEntityCountForType: (typeId: string) => number | null;
    reassignSchemaEntities: (fromTypeId: string, toTypeId: string) => Promise<void>;
    selectSchemaPlugin: (moduleId: string | null) => void;
    previewModuleSchemaOverlay: (overlay: ModuleSchemaOverlay) => Promise<SchemaOverlayPreviewResult>;
    saveModuleSchemaOverlay: (overlay: ModuleSchemaOverlay, options?: { acknowledgeImpact?: boolean }) => Promise<void>;
    reloadCurrentSchema: () => Promise<void>;
    fetchCurrentSchema: () => Promise<{ overlay: ModuleSchemaOverlay; revision: string }>;
    adoptSchemaRevision: (revision: string) => void;
  };
  aiActions: ConnectionActions & {
    updateAiSetting: (key: keyof AiProviderSettings, value: string | string[] | number | boolean) => void;
    saveAiPromptTemplates: (templates: PromptTemplate[]) => Promise<void>;
    updateAiImageSetting: (
      key: "enabled" | "id" | "name" | "adapter" | "endpoint" | "model",
      value: string | boolean,
    ) => void;
    setProjectAiEnabled: (enabled: boolean) => Promise<void>;
    setRemoteConsent: (allowed: boolean) => Promise<void>;
    connectAiProvider: () => Promise<void>;
    refreshAiIndexStatus: () => Promise<void>;
    rebuildAiIndex: () => Promise<void>;
    cancelAiIndex: () => Promise<void>;
  };
  extensionActions: ExtensionActions;
  administration: {
    closeAdministrationTab: () => void;
    beforeVisibleSettingsNavigate: (next: SettingsSection | null) => Promise<boolean>;
    beforeVisibleProjectNavigate: (next: ProjectSection | null) => Promise<boolean>;
    removeRecentProject: (root: string) => void;
    themePackChoices: () => {
      pluginId: string;
      themeId: string;
      name: string;
      pluginName: string;
    }[];
    updateThemePreference: (preference: ThemePreference) => void;
    updateProjectThemePack: (next: ProjectThemePack) => Promise<void>;
    updateThemePack: (next: ThemePackRef | null) => void;
    updateUpdateChannelPreference: (preference: UpdateChannelPreference) => void;
    handleArchiveChanged: () => Promise<void>;
    openExternalImport: () => Promise<void>;
    seedExample: () => Promise<void>;
    exploreEldermere: () => Promise<void>;
    rebuildSearchIndex: () => Promise<void>;
    importPortableCheckpoint: () => Promise<void>;
    flushSnapshotDrafts: () => Promise<boolean>;
    createPortableBackup: () => Promise<string>;
    exportMarkdownProject: () => Promise<void>;
    createRecoveryBackup: () => Promise<string>;
    restoreRecoveryBackup: (path: string) => Promise<boolean>;
    restoreRecoveryCopy: (path: string) => Promise<string>;
    openRecoveredProject: (path: string) => Promise<void>;
  };
  entityActions: {
    openEntityEditDialog: (target?: Entity | null) => Promise<void>;
    archiveEntity: (
      target: Entity,
      options?: { skipConfirm?: boolean; returnFocus?: HTMLElement | null },
    ) => Promise<boolean>;
    archiveSelected: () => Promise<void>;
    reloadEntityEditFromServer: () => Promise<void>;
    upsertEntityInCache: (entity: Entity) => void;
    refreshAfterEntityMutation: (options?: { entityId?: string; removed?: boolean }) => Promise<void>;
    cacheCreatedMap: (map: Entity) => void;
  };
  workspace: {
    activeModuleId: () => string;
    activeManifest: () => ModuleManifest | null;
    definitions: () => FieldDefinition[];
    enabledServices: () => Set<string>;
    showToast: (message: string) => void;
    manifestForWorkspaceSection: (target: WorkspaceSection) => ModuleManifest | null;
    workspaceViewNavItems: () => { id: string; label: string }[];
    enabledWorkspaceSections: () => WorkspaceSection[];
    iconForEntityType: (entityType: string | null) => {
      icon: IconRef;
      pluginId: string | null;
      iconColor: EntityTypeColor;
    };
    workspaceEntityCount: (target: WorkspaceSection) => number;
    recentlyUpdatedEntities: () => Entity[];
    homeCreation: () => HomeCreation;
    openEntryLabel: (entityType: string | null) => string;
    contextFor: (currentSection?: WorkspaceSection) => ModuleContext;
    workbenchSupportsInspector: () => boolean;
    workspaceGridStyle: () => string | undefined;
    sectionEntityTypes: () => string[];
    collectionResult: () => CollectionResult;
    manuscriptStructureMode: () => boolean;
    collectionIsEmpty: () => boolean;
    sectionLabel: () => string;
    createLabel: () => string;
    contextualTemplateLabel: () => string | null;
    contextualNameOnly: () => boolean;
    canLinkPersonFromWriting: () => boolean;
    entityTypeLabel: (entityType: string | null) => string;
    isMac: () => boolean;
    activeCollectionTab: () => WorkspaceCollectionTab | undefined;
  };
}

let {
  loc,
  focused,
  closingWebview,
  webviewVisible,
  onFocusGroup,
  panelId,
  activeTabId,
  themePreference,
  themePack,
  projectThemePack,
  appUpdates,
  ready,
  error = $bindable(),
  shellNavigationHistory,
  shellNavigationBusy,
  entities,
  modules,
  projectDiagnostics,
  archivedCount,
  moduleSchemaOverlay,
  moduleSchemaPackage,
  moduleSchemaBusy,
  moduleSchemaMessage,
  moduleSchemaMessageIsError = false,
  moduleSchemaRevision,
  moduleSchemaContentRevision,
  moduleSchemaConflict,
  schemaPluginId,
  schemaPluginName,
  displayVersion,
  aiSettings,
  aiPromptTemplates,
  aiStatus,
  aiModels,
  aiStructuredModels,
  aiModelsBusy,
  aiModelsMessage,
  aiIndexStatus,
  aiIndexBusy,
  aiIndexMessage,
  adminPlugins,
  missingPlugins,
  adminBusy,
  adminError,
  pluginActionId,
  installing,
  extensionNotice,
  catalogSource,
  catalogSavedAt,
  registryCatalog,
  registryBusy,
  registryError,
  projectInfo,
  aiProvider,
  gitStatus = $bindable(),
  recentProjects,
  languagePaneShown,
  writingWebviewShown,
  workspaceViewNavShown,
  shownWebviewInstance,
  navigation,
  webviews,
  inspector,
  schema,
  aiActions,
  extensionActions,
  administration,
  entityActions,
  workspace,
}: Props = $props();

/** The icon each projection sandbox shows in its topbar. The table itself lives with the location store. */
let profileChanges = $state<ReturnType<typeof ProfileEventChanges>>();

function dismissMapConflict() {
  const mapId = loc.currentMapId();
  if (!mapId) return;
  loc.mapSaveStates[mapId] = { status: "clean", detail: null };
}

function mapConflictDetail(detail: unknown): { path?: string } {
  return typeof detail === "object" && detail !== null ? (detail as { path?: string }) : {};
}

let searching = $derived(Boolean(loc.collectionQuery.textSearch.trim()));
let noMatches = $derived(searching && loc.collectionConfirmed && !loc.collectionLoading && !loc.collectionPage.total);
const workspaceStart = $derived(
  loc.collectionConfirmed &&
    !loc.selected &&
    !loc.selectedLoading &&
    !loc.selectedLoadError &&
    !loc.mapSurfaceOpen &&
    !loc.documentConflict &&
    !searching &&
    !loc.collectionQuery.excludedTypes.length &&
    !loc.collectionError &&
    (workspace.manuscriptStructureMode() ? !loc.manuscriptOutline.length : !loc.collectionPage.total),
);
const startCopy = $derived.by(() => {
  if (loc.section === "lore")
    return {
      title: $ui("Start your lore library"),
      message: workspace.contextualNameOnly()
        ? $ui("A name is enough to start. Add details as you write.")
        : $ui("Create an entry for a character, place or idea in your world."),
    };
  if (loc.section === "houses")
    return {
      title: $ui("Create a house"),
      message: $ui("Name the house, then add members and choose a head."),
    };
  if (loc.section === "language")
    return {
      title: $ui("Start a language"),
      message: $ui("Give it a name, then add words and describe its sounds."),
    };
  if (loc.section === "timeline" && loc.timelineView === "calendars")
    return {
      title: $ui("Create a calendar"),
      message: $ui("Define how your world counts days, months and years."),
    };
  if (loc.section === "timeline" && loc.timelineView === "events")
    return {
      title: $ui("Add an event"),
      message: $ui("Name a moment in your story. You can set its date later."),
    };
  return {
    title: $messages.workspace.empty(collectionLabel()),
    message: $messages.workspace.startCollection(workspace.createLabel()),
  };
});
const mapCreationUnavailable = $derived.by(() => {
  if (projectDiagnostics.length) return $ui("Review the portable files before creating a map.");
  return loc.ctx.mapsNavigationItem() ? "" : $ui("The Maps plugin view is not available");
});
let mapMenuButton = $state<HTMLButtonElement | null>(null);

async function closeMapEditor() {
  const provider = loc.mapsEditorMode;
  if (!(await loc.leavePluginView())) return;
  await tick();
  if (!focused) return;
  const panel = document.getElementById(panelId);
  const source = panel?.querySelector<HTMLButtonElement>(`[data-map-create="${provider}"]`);
  (source ?? mapMenuButton)?.focus();
}

let searchFocused = $state(false);
let activeMatch = $derived(searchFocused ? loc.searchMatch : null);
let selectedTypeHidden = $derived(
  !!loc.selected?.entity_type && loc.collectionQuery.excludedTypes.includes(loc.selected.entity_type),
);
let outsideResults = $derived(
  searching &&
    !loc.collectionLoading &&
    !loc.collectionError &&
    loc.selected &&
    !loc.collectionPage.items.some((item) => item.id === loc.selected?.id),
);

function handleCollectionKey(event: KeyboardEvent) {
  if (event.isComposing || !searching) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    loc.setCollectionSearch("");
    return;
  }
  if (!activeMatch || shellNavigationBusy) return;
  if (event.key === "Enter") {
    event.preventDefault();
    if (!event.repeat) navigation.openEntityWithIntent(activeMatch, openIntent(event, workspace.isMac()));
  } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    const count = loc.collectionPage.items.length;
    loc.searchIndex = (loc.searchIndex + (event.key === "ArrowDown" ? 1 : -1) + count) % count;
    void tick().then(() =>
      loc.collectionListElement?.querySelector(".search-match")?.scrollIntoView({ block: "nearest" }),
    );
  }
}

function toggleTypeFilter(type: string) {
  const idx = loc.collectionQuery.excludedTypes.indexOf(type);
  if (idx >= 0) {
    loc.collectionQuery.excludedTypes = loc.collectionQuery.excludedTypes.filter((t) => t !== type);
  } else {
    loc.collectionQuery.excludedTypes = [...loc.collectionQuery.excludedTypes, type];
  }
}

function entityFromOutlineNode(node: OutlineNode): Entity {
  return (
    loc.manuscriptOutlineEntities.find((entity) => entity.id === node.id) ??
    entities.find((entity) => entity.id === node.id) ??
    loc.collectionPage.items.find((entity) => entity.id === node.id) ?? {
      id: node.id,
      name: node.name,
      entity_type: node.entityType,
      deleted: false,
      created_at: "",
      updated_at: "",
      revision: "",
    }
  );
}

function manuscriptOutlinePage() {
  return paginateOutlineRoots(loc.manuscriptOutline, loc.collectionQuery.page, loc.collectionQuery.pageSize);
}

function collectionHeadingCount() {
  if (workspace.manuscriptStructureMode()) return collectOutlineIds(loc.manuscriptOutline).size;
  return workspace.collectionResult().total;
}

let rowContext = $state.raw<Record<string, string>>({});
$effect(() => {
  let current = true;
  rowContext = {};
  if (loc.section === "lore")
    void namesakeContext(loc.collectionPage.items, project.listDocuments).then((context) => {
      if (current) rowContext = context;
    });
  return () => {
    current = false;
  };
});

function collectionRowSubtitle(entity: Entity) {
  if (loc.section === "lore") {
    return [workspace.entityTypeLabel(entity.entity_type), rowContext[entity.id]].filter(Boolean).join(" · ");
  }
  if (
    loc.section === "houses" &&
    ((entity.entity_type ?? "") === HOUSE_TYPE || (entity.entity_type ?? "").endsWith(":house"))
  ) {
    return formatHouseMemberSummary(loc.houseCollectionSummaries.get(entity.id), {
      pending: loc.houseSummariesPending && !loc.houseCollectionSummaries.has(entity.id),
    });
  }
  if (loc.section === "writing" && loc.writingView === "manuscripts" && loc.manuscriptPathLabels[entity.id]) {
    const path = loc.manuscriptPathLabels[entity.id];
    if (path && path !== entity.name) return path;
  }
  return workspace.entityTypeLabel(entity.entity_type);
}

function workspaceHeadingDescription() {
  if (loc.section === "lore") return $messages.workspace.loreDescription;
  if (loc.section === "maps") return $ui("Keep every map beside its notes, links, and provider source.");
  if (loc.section === "houses") return $ui("Manage Houses and explore kinship in the family tree.");
  if (loc.section === "language") return $ui("Words, sounds, writing, and grammar for every language of your world.");
  const tab = workspace.activeCollectionTab();
  if (loc.section === "timeline") {
    if (tab?.id === "calendars") return $ui("Optional ways to name years, months, weeks, and seasons.");
    if (tab?.id === "events" || !tab) return $ui("Events, eras, and the threads that connect them.");
    return $ui("{0} in the chronology of your world.", tab.label);
  }
  if (tab?.id === "manuscripts") return $ui("Draft stories, essays, and other long-form work.");
  if (tab?.id === "reference") return $ui("Build the pages, notes, and references behind the story.");
  return tab
    ? $ui("Draft and keep {0} beside the world they draw from.", tab.label.toLowerCase())
    : $ui("Manuscripts and reference pages beside the world they draw from.");
}

function collectionLabel() {
  if (loc.section === "lore") return $messages.workspace.entries;
  if (loc.section === "language") return $ui("languages");
  if (loc.section === "maps") return $ui("maps");
  if (loc.section === "houses") return $ui("houses");
  const tab = workspace.activeCollectionTab();
  if (!tab) return $ui("entries");
  if (tab.id === "reference") return $ui("reference pages");
  return tab.label.toLowerCase();
}

let layoutButton = $state<HTMLButtonElement>();
let listButton = $state<HTMLButtonElement>();
let detailsButton = $state<HTMLButtonElement | null>(null);
let openedFromLayout = false;

function dismissLayoutOutside(menu: HTMLElement) {
  function outside(event: Event) {
    if (!menu.contains(event.target as Node) && !layoutButton?.contains(event.target as Node))
      loc.layoutMenuOpen = false;
  }
  // In WebKit, keep the tabpanel from taking focus before a command's click.
  const keepFocus = (event: MouseEvent) => event.preventDefault();
  menu.addEventListener("mousedown", keepFocus);
  document.addEventListener("pointerdown", outside);
  document.addEventListener("focusin", outside);
  return () => {
    menu.removeEventListener("mousedown", keepFocus);
    document.removeEventListener("pointerdown", outside);
    document.removeEventListener("focusin", outside);
  };
}

function chooseLayout(mode: "focus" | "browse" | null) {
  loc.resetLayoutView();
  if (!loc.workbenchPaneVisibility.content) void loc.toggleWorkbenchPane("content");
  loc.layoutMode = mode;
  layoutButton?.focus();
}

async function dismissPanel() {
  const pane = loc.openPanel;
  const tab = activeTabId;
  loc.openPanel = null;
  // A compact panel covers its opener until the document is visible again.
  await tick();
  if (!focused || activeTabId !== tab || loc.openPanel) return;
  if (pane === "collection") listButton?.focus();
  else if (openedFromLayout || loc.layout.covered) layoutButton?.focus();
  else if (writingWebviewShown) webviews.focusWritingDetails();
  else detailsButton?.focus();
}

async function showPanel(pane: "collection" | "inspector") {
  loc.layoutMenuOpen = false;
  if (loc.openPanel === pane) return dismissPanel();
  openedFromLayout = pane === "inspector" && loc.layout.covered;
  if (pane === "collection") listButton?.focus();
  loc.togglePanel(pane);
  if (loc.openPanel !== pane) return;
  await tick();
  if (!focused || loc.openPanel !== pane) return;
  if (pane === "collection") loc.collectionPaneElement?.querySelector("input")?.focus();
  else loc.inspectorPaneElement?.focus();
}

function handlePaneKey(event: KeyboardEvent) {
  if (event.key !== "Escape" || event.defaultPrevented || event.isComposing || loc.fieldsDialogOpen) return;
  // Wait for the editor’s window handler to dismiss Find, More or full screen first.
  if (event.target instanceof Element && event.target.closest(".editor-shell")) {
    if (loc.openPanel === "inspector") {
      const tab = activeTabId;
      requestAnimationFrame(() => {
        if (!event.defaultPrevented && focused && tab === activeTabId && loc.openPanel === "inspector")
          void dismissPanel();
      });
    }
    return;
  }
  if (loc.mapProviderMenuOpen) {
    loc.mapProviderMenuOpen = null;
    mapMenuButton?.focus();
  } else if (loc.filterOpen) {
    loc.filterOpen = false;
    loc.collectionPaneElement?.querySelector<HTMLElement>(".filter-toggle")?.focus();
  } else if (loc.layoutMenuOpen) {
    loc.layoutMenuOpen = false;
    layoutButton?.focus();
  } else if (loc.openPanel) {
    void dismissPanel();
  } else if (loc.layoutMode && layoutButton?.isConnected) {
    chooseLayout(null);
  } else return;
  event.preventDefault();
  event.stopPropagation();
}

function observePanel(panel: HTMLElement) {
  const measure = () => loc.setPanelWidth(panel.getBoundingClientRect().width);
  untrack(measure);
  // Changing tracks resizes the panes we observe. Let the current delivery finish first.
  let frame = 0;
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(measure);
  });
  observer.observe(panel);

  // Handles and visibility toggles can resize the columns without resizing the panel.
  for (const pane of [loc.collectionPaneElement, loc.contentPaneElement, loc.inspectorPaneElement]) {
    if (pane) observer.observe(pane);
  }
  return () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
  };
}
</script>

<div
  class="location-view"
  data-focused={focused}
  inert={loc.archivingEntityId !== null}
  onkeydown={handlePaneKey}
  {@attach observePanel}
  onpointerdowncapture={onFocusGroup}
  onfocusin={onFocusGroup}
  role="tabpanel"
  tabindex="-1"
  data-tab-id={activeTabId}
  id={panelId}
  aria-labelledby={`shell-tab-${activeTabId}`}
  class:fill-surface={Boolean(loc.sandboxView) || languagePaneShown || loc.writingSurface || loc.mapSurfaceOpen}>
  {#snippet workspaceViewSwitcher()}
    <WorkspaceViewNav
      label={$messages.workspace.views}
      views={workspace.workspaceViewNavItems()}
      activeView={loc.currentWorkspaceLocationView()}
      onSelect={(view) => void loc.openWorkspaceView(view)} />
  {/snippet}
  {#if closingWebview}
    <div role="status">{$ui("Closing plugin view…")}</div>
  {:else if loc.showSettings && loc.settingsSurface === "application"}
    <SettingsView
      bind:section={loc.settingsSection}
      {aiSettings}
      actions={aiActions}
      version={displayVersion}
      {recentProjects}
      {themePreference}
      onThemeChange={administration.updateThemePreference}
      {themePack}
      themePacks={administration.themePackChoices()}
      projectOverride={!!projectInfo && projectThemePack.mode !== "follow"}
      onThemePackChange={administration.updateThemePack}
      {appUpdates}
      onUpdateChannelChange={administration.updateUpdateChannelPreference}
      onRemoveRecent={administration.removeRecentProject}
      onClose={administration.closeAdministrationTab}
      onBeforeNavigate={administration.beforeVisibleSettingsNavigate} />
  {:else if loc.showSettings && projectInfo}
    <ProjectCenter
      bind:section={loc.projectSection}
      summary={{
        name: projectInfo.name,
        root: projectInfo.root,
        indexStatus: projectInfo.index_status,
        sync: projectInfo.sync,
        aiEnabled: projectInfo.aiEnabled,
      }}
      diagnostics={projectDiagnostics}
      {gitStatus}
      {archivedCount}
      onClose={administration.closeAdministrationTab}
      onBeforeNavigate={administration.beforeVisibleProjectNavigate}
      onImportExternal={administration.openExternalImport}
      onExportMarkdown={administration.exportMarkdownProject}
      onPortableBackup={administration.createPortableBackup}
      onRecoveryBackup={administration.createRecoveryBackup}
      onRestoreRecoveryBackup={administration.restoreRecoveryBackup}
      onRestoreRecoveryCopy={administration.restoreRecoveryCopy}
      onOpenRecoveredProject={administration.openRecoveredProject}
      {adminPlugins}
      onImportCheckpoint={administration.importPortableCheckpoint}
      onRebuildIndex={administration.rebuildSearchIndex}
      onSeedExample={administration.seedExample}
      typeLabel={workspace.entityTypeLabel}
      onArchiveChanged={() => void administration.handleArchiveChanged()}
      onArchiveToast={workspace.showToast}
      themePacks={administration.themePackChoices()}
      {projectThemePack}
      projectThemeError={projectInfo.themePackError}
      onProjectThemePackChange={(next) => void administration.updateProjectThemePack(next)}>
      {#snippet extensions()}
        <ExtensionsPanel
          {adminPlugins}
          {missingPlugins}
          {adminBusy}
          {adminError}
          {pluginActionId}
          {installing}
          {extensionNotice}
          {registryCatalog}
          {registryBusy}
          {registryError}
          {catalogSource}
          {catalogSavedAt}
          actions={extensionActions} />
      {/snippet}
      {#snippet fields()}
        <SchemaSettingsPanel
          projectOpen={ready}
          candidates={schema.schemaOverlayCandidates()}
          managedPlugins={schema.managedSchemaPlugins()}
          selectedPluginId={schemaPluginId}
          selectedPluginName={schemaPluginName}
          packageManifest={moduleSchemaPackage}
          overlay={moduleSchemaOverlay}
          referenceEntityTypes={schema.schemaReferenceEntityTypes(schemaPluginId)}
          editorRemountKey={moduleSchemaRevision}
          contentRevision={moduleSchemaContentRevision}
          busy={moduleSchemaBusy}
          message={moduleSchemaMessage}
          messageIsError={moduleSchemaMessageIsError}
          conflict={moduleSchemaConflict}
          entityCountForType={schema.schemaEntityCountForType}
          onReassignEntities={schema.reassignSchemaEntities}
          onSelectPlugin={schema.selectSchemaPlugin}
          onPreview={schema.previewModuleSchemaOverlay}
          onSave={schema.saveModuleSchemaOverlay}
          onReloadCurrent={schema.reloadCurrentSchema}
          onFetchCurrent={schema.fetchCurrentSchema}
          onAdoptCurrentRevision={schema.adoptSchemaRevision}
          onDirtyChange={schema.setSchemaEditorDirty} />
      {/snippet}
      {#snippet ai()}
        <ProjectAiSettingsPanel
          projectName={projectInfo?.name ?? $messages.workspace.project}
          enabled={projectInfo?.aiEnabled ?? false}
          provider={aiProvider}
          imageProvider={aiSettings.imageProvider}
          {aiStatus}
          {aiModels}
          {aiStructuredModels}
          {aiModelsBusy}
          {aiModelsMessage}
          {aiSettings}
          actions={aiActions}
          remoteConsent={hasRemoteConsent(aiSettings.consents, projectInfo?.root, aiProvider)}
          {aiIndexStatus}
          {aiIndexBusy}
          {aiIndexMessage}
          templates={aiPromptTemplates}
          onToggleAi={aiActions.setProjectAiEnabled}
          onProviderChange={aiActions.updateAiSetting}
          onImageChange={aiActions.updateAiImageSetting}
          onConnect={() => void aiActions.connectAiProvider()}
          onRemoteConsent={(allowed) => void aiActions.setRemoteConsent(allowed)}
          onAiIndexRefresh={() => void aiActions.refreshAiIndexStatus()}
          onAiIndexRebuild={() => void aiActions.rebuildAiIndex()}
          onAiIndexCancel={() => void aiActions.cancelAiIndex()}
          onTemplatesChange={(templates) => void aiActions.saveAiPromptTemplates(templates)} />
      {/snippet}
      {#snippet snapshots()}
        <GitSettingsPanel
          projectOpen={ready}
          projectId={projectInfo?.root ?? ""}
          aiEnabled={projectInfo?.aiEnabled ?? false}
          aiInstruction={instructionFor(aiPromptTemplates, "git-message")}
          onError={(message) => (error = message)}
          onStatusChange={(status) => (gitStatus = status)}
          onReviewPortable={administration.importPortableCheckpoint}
          beforeWrite={administration.flushSnapshotDrafts} />
      {/snippet}
    </ProjectCenter>
  {:else if !ready}
    <section class="welcome">
      <div class="welcome-copy">
        <h1>{$ui("Daena Archive")}</h1>
        <p>{$messages.welcome.description}</p>
        <div class="example">
          <button type="button" aria-describedby="example-description" onclick={administration.exploreEldermere}>
            <BookOpen size={18} />
            {$messages.welcome.explore}
            <ArrowRight size={15} />
          </button>
          <p id="example-description">{$messages.welcome.copy}</p>
        </div>
      </div>
    </section>
  {:else if loc.projectHomeOpen}
    {@const enabled = workspace.enabledWorkspaceSections()}
    {#key projectInfo?.root}
      <ProjectHome
        bind:this={loc.homeEditor}
        root={projectInfo?.root ?? ""}
        projectName={projectInfo?.name ?? $messages.workspace.project}
        isMac={workspace.isMac()}
        creation={workspace.homeCreation()}
        search={inspector.searchEntitiesPaged()}
        entryById={(key) => {
          const entity = entities.find((candidate) => candidate.id === key && !candidate.deleted);
          if (!entity || !enabled.includes(loc.searchResultSection(entity))) return;
          return {
            entity,
            ...workspace.iconForEntityType(entity.entity_type),
            typeLabel: workspace.entityTypeLabel(entity.entity_type),
          };
        }}
        diagnostic={projectDiagnostics.length ? $nativeErrorText(projectDiagnostics[0]) : ""}
        missingExtensions={missingPlugins.length > 0}
        activeEntityCount={entities.filter((entity) => !entity.deleted).length}
        snapshotChangeCount={gitStatus?.canonical_changes.length ?? 0}
        workspaces={enabled.map((target) => ({
          section: target,
          title: workspaceSectionLabel(target, $messages.sections),
          description: workspaceDescription(target),
          count: workspace.workspaceEntityCount(target),
        }))}
        recents={workspace.recentlyUpdatedEntities().map((entity) => {
          const presentation = workspace.iconForEntityType(entity.entity_type);
          return {
            entity,
            icon: presentation.icon,
            pluginId: presentation.pluginId,
            iconColor: presentation.iconColor,
            typeLabel: workspace.entityTypeLabel(entity.entity_type),
            updatedLabel: updatedDateLabel(entity.updated_at, $displayLanguage),
            openLabel: workspace.openEntryLabel(entity.entity_type),
            available: enabled.includes(loc.searchResultSection(entity)),
          };
        })}
        onNewEntry={navigation.toggleCreateForm}
        onCreate={navigation.openFocusedCreate}
        onReview={() => void administration.importPortableCheckpoint()}
        onSnapshots={() => void navigation.openProjectCenterTab("snapshots")}
        onProjectCenter={() => void navigation.openProjectCenterTab()}
        onExtensions={() => void navigation.openProjectCenterTab("extensions")}
        onOpenWorkspace={(target) => void loc.switchSection(target)}
        onOpenEntity={navigation.openEntityWithIntent} />
    {/key}
  {:else if loc.hostView}
    <SpecializedSurface
      restoreKey={loc.specializedSurfaceKey() ?? "host"}
      restoreScrollTop={loc.currentSpecializedSurfaceScrollTop()}
      bind:element={loc.specializedSurfaceElement}
      onScroll={loc.rememberSpecializedSurfaceScroll}>
      <div class="host-view-shell">
        <button class="quiet-button host-view-back" onclick={() => void loc.closePluginView()}
          >{$ui("Back to workspace")}</button
        ><HostView plugin={loc.hostView.plugin} view={loc.hostView.view} />
      </div>
    </SpecializedSurface>
  {:else if loc.loreWikiOpen}
    <SpecializedSurface
      restoreKey={loc.specializedSurfaceKey() ?? "wiki"}
      restoreScrollTop={loc.currentSpecializedSurfaceScrollTop()}
      bind:element={loc.specializedSurfaceElement}
      onScroll={loc.rememberSpecializedSurfaceScroll}>
      <WikiView
        refreshEpoch={loc.collectionRefreshEpoch}
        workspaceTitle={workspace.sectionLabel()}
        projectEntries={entities}
        projectName={projectInfo?.name ?? $messages.workspace.project}
        iconForType={workspace.iconForEntityType}
        isMac={workspace.isMac()}
        manifest={workspace.manifestForWorkspaceSection("lore")!}
        enabledManifests={modules.filter((module) => module.enabled)}
        initialEntityId={loc.loreWikiEntityId}
        redirectEntry={loc.ctx.redirectEntry}
        projectId={projectInfo?.root ?? ""}
        aiEnabled={projectInfo?.aiEnabled ?? false}
        imageProvider={aiSettings.imageProvider}
        textProvider={aiProvider}
        promptTemplates={aiPromptTemplates}
        onHome={() => loc.showLoreWikiHome()}
        onClose={() => void loc.closeLoreWiki()}
        onSelectEntity={(id) => {
          const ent = entities.find((e) => e.id === id);
          if (ent) void loc.selectEntity(ent);
        }}
        onOpenEntityInNewTab={(id, intent) =>
          void navigation.openInNewTab(
            async (store) => {
              if (intent === "side") await store.switchSection("lore");
              await store.openLoreWiki(id);
            },
            { entityId: id, destination: "wiki", group: intent === "side" ? "other" : "same" },
            loc,
          )}
        nav={workspaceViewNavShown ? workspaceViewSwitcher : undefined} />
    </SpecializedSurface>
  {:else if loc.section === "houses" && loc.housesView === "tree"}
    {#snippet treeAvatar(entityId: string, name: string)}
      <EntityAvatar {entityId} {name} />
    {/snippet}
    <SpecializedSurface
      restoreKey={loc.specializedSurfaceKey() ?? "workspace:houses:tree"}
      restoreScrollTop={loc.currentSpecializedSurfaceScrollTop()}
      bind:element={loc.specializedSurfaceElement}
      onScroll={loc.rememberSpecializedSurfaceScroll}>
      <TreeSurface
        workspaceTitle={workspace.sectionLabel()}
        context={buildModuleContext(housesManifestJson as unknown as ModuleManifest, projectInfo?.root ?? "", {
          availableServices: workspace.enabledServices(),
        })}
        projectId={projectInfo?.root ?? ""}
        initialRootId={loc.treeRootId}
        initialHouseName={entities.find((entry) => entry.id === loc.treeRootId)?.name ?? ""}
        redirectEntry={loc.ctx.redirectEntry}
        initialSession={loc.treeSession}
        restoreNonce={loc.treeRestoreNonce}
        kinshipRefreshEpoch={loc.kinshipRefreshEpoch}
        avatar={treeAvatar}
        nav={workspaceViewNavShown ? workspaceViewSwitcher : undefined}
        onNewPerson={navigation.openNewPerson}
        onNewHouse={navigation.openNewHouse}
        onOpenHouseEntry={(houseId) => {
          void (async () => {
            const entity = await project.getEntity(houseId);
            if (!entity || loc.ctx.redirectEntry(houseId)) return;
            entityActions.upsertEntityInCache(entity);
            loc.section = "houses";
            loc.housesView = "houses";
            loc.treeRootId = null;
            loc.treeSession = null;
            await loc.selectEntity(entity);
          })();
        }}
        onArchiveHouse={async (houseId) => {
          const entity = entities.find((item) => item.id === houseId) ?? (await project.getEntity(houseId));
          if (entity) await entityActions.archiveEntity(entity, { skipConfirm: true });
        }}
        onRenameHouse={async (houseId, name) => {
          const entity = entities.find((item) => item.id === houseId) ?? (await project.getEntity(houseId));
          if (!entity) return;
          const updated = await project.updateEntity(houseId, name, null, {
            expectedRevision: entity.revision,
          });
          entityActions.upsertEntityInCache(updated);
          await entityActions.refreshAfterEntityMutation({ entityId: updated.id });
        }}
        onRootChange={(id) => {
          if (id === loc.treeRootId) return;
          navigation.recordShellDeparture(loc.currentShellLocation());
          loc.treeRootId = id;
          loc.treeSession = null;
        }}
        onSessionChange={(session) => {
          if (sameTreeSession(loc.treeSession, session)) return;
          const historyChanged = treeHistoryKey(loc.treeSession) !== treeHistoryKey(session);
          if (historyChanged && loc.treeRootId && loc.treeSession) {
            navigation.recordShellDeparture(loc.currentShellLocation());
          }
          loc.treeSession = session;
        }}
        onOpenEntity={(entityId) => void navigation.openTreePerson(entityId)}
        onMembershipChanged={() => loc.bumpCollectionRefresh()}
        onKinshipChanged={() => void loc.refreshSelectedKinship()}
        onEditPersonIdentity={(personId) => {
          void (async () => {
            const entity = entities.find((item) => item.id === personId) ?? (await project.getEntity(personId));
            if (!entity) return;
            entityActions.upsertEntityInCache(entity);
            await entityActions.openEntityEditDialog(entity);
          })();
        }}
        onArchivePerson={async (personId) => {
          const entity = entities.find((item) => item.id === personId) ?? (await project.getEntity(personId));
          if (entity) await entityActions.archiveEntity(entity, { skipConfirm: true });
        }}
        onBack={() => {
          const current = loc.currentShellLocation();
          const transition = shellHistoryBack(shellNavigationHistory, current);
          if (transition && navigation.shellLocationAvailable(transition.target)) {
            void navigation.navigateShellHistory("back");
            return;
          }
          loc.treeRootId = null;
          loc.treeSession = null;
          loc.treeRestoreNonce += 1;
        }} />
    </SpecializedSurface>
  {:else if loc.projectionSandboxKey()}
    {@const projection = PROJECTION_SANDBOXES[loc.projectionSandboxKey()!]}
    <SpecializedSurface
      restoreKey={loc.specializedSurfaceKey() ?? projection.surfaceKey}
      restoreScrollTop={loc.currentSpecializedSurfaceScrollTop()}
      bind:element={loc.specializedSurfaceElement}
      onScroll={loc.rememberSpecializedSurfaceScroll}>
      {@const graph = loc.projectionSandboxOpen("lore")}
      {@const loreTypes = new Set(
        workspace
          .manifestForWorkspaceSection("lore")
          ?.schemas.flatMap((schema) => schema.entityTypes.map((type) => type.id)),
      )}
      {@const hasEntries = entities.some(
        (entry) =>
          !entry.deleted &&
          (graph ? loreTypes.has(entry.entity_type ?? "") : entry.entity_type !== "daena.timeline:calendar"),
      )}
      {@const canCreateEvent = !graph && !projectDiagnostics.length && workspace.contextualTemplateLabel()}
      <section class="projection-sandbox-shell" aria-label={$ui(projection.title)}>
        <WorkspaceHeader
          title={workspace.sectionLabel()}
          description={$ui(projection.subtitle)}
          nav={workspaceViewNavShown ? workspaceViewSwitcher : undefined}>
          {#snippet actions()}
            {#if hasEntries && canCreateEvent}
              <button class="quiet-button" type="button" onclick={navigation.openContextualCreate}
                >{$ui("New event")}</button>
            {/if}
          {/snippet}
        </WorkspaceHeader>
        {#if !hasEntries}
          <EntityEmptyState
            workspace
            title={graph
              ? $ui("Add Lore entries to see their connections")
              : $ui("Add an event to start your timeline")}>
            {#snippet actions()}
              {#if canCreateEvent}
                <button class="primary-button" type="button" onclick={navigation.openContextualCreate}
                  >{$ui("New event")}</button>
              {:else}
                <button class="primary-button" type="button" onclick={() => void loc.closeProjectionView()}>
                  {graph ? $ui("Go to Library") : $ui("Go to Events")}
                </button>
              {/if}
            {/snippet}
          </EntityEmptyState>
        {:else}
          {#key `${projection.pluginId}:${projection.viewId}:${loc.projectionSandboxOpen("lore") ? loc.collectionRefreshEpoch : 0}`}
            {#key shownWebviewInstance}
              <SandboxView
                pluginId={projection.pluginId}
                instanceId={shownWebviewInstance}
                holdMount={shellNavigationBusy}
                visible={webviewVisible}
                title={$ui(projection.title)}
                prepareMount={webviews.prepareUnpooledMount} />
            {/key}
          {/key}
        {/if}
      </section>
    </SpecializedSurface>
  {:else if loc.sandboxView && loc.sandboxView.renderer !== "maps"}
    <SpecializedSurface
      restoreKey={loc.specializedSurfaceKey() ?? "sandbox"}
      restoreScrollTop={loc.currentSpecializedSurfaceScrollTop()}
      bind:element={loc.specializedSurfaceElement}
      onScroll={loc.rememberSpecializedSurfaceScroll}>
      {#key `${loc.sandboxView.plugin.id}:${loc.sandboxView.view?.id ?? "default"}`}
        {#key shownWebviewInstance}
          <SandboxView
            pluginId={loc.sandboxView.plugin.id}
            instanceId={shownWebviewInstance}
            holdMount={shellNavigationBusy}
            visible={webviewVisible}
            viewId={loc.sandboxView.view?.id}
            title={$manifestText(
              loc.sandboxView.plugin.id,
              "module",
              loc.sandboxView.plugin.id,
              loc.sandboxView.plugin.name,
            )}
            prepareMount={webviews.prepareUnpooledMount} />
        {/key}
      {/key}
    </SpecializedSurface>
  {:else if workspace.enabledWorkspaceSections().length === 0}
    {#if workspaceViewNavShown}
      <div class="workspace-view-fallback">{@render workspaceViewSwitcher()}</div>
    {/if}
    <section class="empty-workspace-state">
      <div class="disabled-icon">◌</div>
      <span class="overline">{$ui("WORKSPACE READY")}</span>
      <h1>{$ui("Choose a workspace to begin.")}</h1>
      <p>
        {$ui(
          "No workspace modules are enabled in this project. Enable one from Project → Extensions to start working.",
        )}
      </p>
      <button class="primary-button" onclick={() => void navigation.openProjectCenterTab("extensions")}
        >{$messages.workspace.openExtensions}</button>
    </section>
  {:else}
    {#if projectDiagnostics.length && !writingWebviewShown}<div class="project-diagnostics" role="alert">
        <span>{$nativeErrorText(projectDiagnostics[0])}</span><button
          class="quiet-button"
          onclick={() => void administration.importPortableCheckpoint()}>{$ui("Review portable files")}</button>
      </div>{/if}
    {#snippet workspaceHeaderActions()}
      {#if loc.section === "maps"}<div class="map-provider-create">
          <button
            class="primary-button"
            type="button"
            aria-haspopup="menu"
            bind:this={mapMenuButton}
            aria-expanded={loc.mapProviderMenuOpen === "header"}
            onclick={() => (loc.mapProviderMenuOpen = loc.mapProviderMenuOpen === "header" ? null : "header")}
            >{$ui("Create map")}</button>
          {#if loc.mapProviderMenuOpen === "header"}
            <div class="map-provider-menu">
              <MapCreationOptions
                menu
                unavailable={mapCreationUnavailable}
                onChoose={(provider) => void loc.createMap(provider)} />
            </div>
          {/if}
        </div>
      {:else}
        {#if !workspace.contextualTemplateLabel()}
          <button
            type="button"
            class="quiet-button"
            data-guide="workspace-new"
            onclick={() => void navigation.openProjectCenterTab("extensions")}
            >{$messages.workspace.openExtensions}</button>
        {:else if loc.section === "houses"}
          <button
            type="button"
            class="primary-button"
            onclick={(event) => {
              event.currentTarget.focus();
              navigation.openNewHouse();
            }}>
            <Plus size={16} strokeWidth={1.8} aria-hidden="true" />
            {ENTITY_ACTIONS.newHouse}
          </button>
        {:else}
          <button
            class="primary-button"
            type="button"
            data-guide="workspace-new"
            onclick={navigation.openContextualCreate}>
            <Plus size={16} strokeWidth={1.8} aria-hidden="true" />
            {$messages.workspace.newNamed(workspace.createLabel())}
          </button>
          {#if loc.section === "writing" && loc.writingView === "manuscripts" && loc.selected && isManuscriptType(loc.selected.entity_type)}
            <button type="button" class="quiet-button" onclick={navigation.openNewManuscriptInSelected}>
              {ENTITY_ACTIONS.newInManuscript}
            </button>
          {/if}
        {/if}
        {#if loc.section === "lore" || loc.section === "timeline"}
          <button type="button" class="quiet-button" onclick={navigation.toggleCreateForm}
            >{$ui("All templates")}</button>
        {/if}
      {/if}
    {/snippet}
    {#if !loc.mapSurfaceOpen}
      {#snippet workbenchPaneToggles()}
        {@const listLabel =
          loc.section === "writing" && loc.writingView === "manuscripts" ? $ui("Manuscripts") : $ui("Entries")}
        <div class="workbench-pane-toggles" role="group" aria-label={$messages.workspace.panes}>
          <button
            type="button"
            bind:this={listButton}
            aria-label={listLabel}
            aria-pressed={loc.layout.collection}
            disabled={loc.layout.collection && loc.layout.covered && !loc.openPanel}
            title={loc.layout.collection
              ? $ui("Hide {0}", listLabel.toLowerCase())
              : $ui("Show {0}", listLabel.toLowerCase())}
            onclick={() => void showPanel("collection")}>
            <PanelLeft size={15} strokeWidth={1.8} aria-hidden="true" /></button>
          <button
            type="button"
            aria-label={$ui("Layout")}
            title={$ui("Layout")}
            bind:this={layoutButton}
            aria-expanded={loc.layoutMenuOpen}
            onclick={() => {
              layoutButton?.focus();
              loc.layoutMenuOpen = !loc.layoutMenuOpen;
            }}><LayoutGrid size={15} strokeWidth={1.8} aria-hidden="true" /></button>
          {#if loc.layoutMenuOpen}
            <div class="layout-choices" data-shell-popover="workspace-layout" {@attach dismissLayoutOutside}>
              {#if loc.selected && loc.layout.covered && !loc.layout.inspector && workspace.workbenchSupportsInspector()}
                <button type="button" onclick={() => void showPanel("inspector")}>{$ui("Show details")}</button>
              {/if}
              {#if loc.layoutMode || loc.openPanel || !loc.workbenchPaneVisibility.content}
                <button type="button" onclick={() => chooseLayout(null)}>{$ui("Restore layout")}</button>
              {/if}
              {#if loc.layoutMode !== "focus" && loc.selected}
                <button type="button" onclick={() => chooseLayout("focus")}>{$ui("Focus document")}</button>
              {/if}
              {#if loc.layoutMode !== "browse"}
                <button type="button" onclick={() => chooseLayout("browse")}>{$ui("Browse list only")}</button>
              {/if}
            </div>
          {/if}
        </div>
      {/snippet}
      <WorkspaceHeader
        title={workspace.sectionLabel()}
        description={workspaceStart ? "" : workspaceHeadingDescription()}
        nav={workspaceViewNavShown ? workspaceViewSwitcher : undefined}
        layout={workspaceStart ? undefined : workbenchPaneToggles}
        actions={workspaceStart ? undefined : workspaceHeaderActions}
        onGuide={loc.section === "lore"
          ? () => (loc.loreGuideHint += 1)
          : loc.section === "timeline"
            ? () => (loc.timelineGuideHint += 1)
            : undefined}
        guideLabel={loc.section === "lore"
          ? $messages.workspace.guide
          : loc.section === "timeline"
            ? $ui("Show timeline guide")
            : $ui("Show guide")} />
    {/if}
    {#if workspaceStart && (loc.collectionLoading || loc.manuscriptOutlineLoading)}
      <div class="search-announcement" role="status">{$messages.workspace.loading(collectionLabel())}</div>
    {/if}
    {#if workspaceStart && loc.section === "writing" && (loc.writingView === "manuscripts" || loc.writingView === "reference")}
      <WritingStart
        reference={loc.writingView === "reference"}
        template={workspace.contextualTemplateLabel()}
        canLinkPerson={workspace.canLinkPersonFromWriting()}
        onCreate={navigation.openContextualCreate}
        onExtensions={() => void navigation.openProjectCenterTab("extensions")} />
    {:else if workspaceStart && loc.section === "maps"}
      <EntityEmptyState workspace choices title={$ui("Create a map")}>
        {#snippet actions()}
          <MapCreationOptions
            unavailable={mapCreationUnavailable}
            onChoose={(provider) => void loc.createMap(provider)} />
          {#if mapCreationUnavailable && !projectDiagnostics.length}
            <button
              class="quiet-button"
              type="button"
              onclick={() => void navigation.openProjectCenterTab("extensions")}
              >{$messages.workspace.openExtensions}</button>
          {/if}
        {/snippet}
      </EntityEmptyState>
    {:else if workspaceStart}
      <EntityEmptyState
        workspace
        title={startCopy.title}
        message={workspace.contextualTemplateLabel()
          ? startCopy.message
          : $ui("No template is available for this workspace. Check Project → Extensions.")}
        actions={workspaceHeaderActions} />
    {:else}
      <section
        class:map-surface-expanded={loc.mapSurfaceOpen}
        class:language-surface={languagePaneShown}
        class:writing-surface={loc.writingSurface}
        class:covered={loc.layout.covered && !loc.mapSurfaceOpen}
        class="workspace-grid"
        style={workspace.workspaceGridStyle()}>
        {#snippet collectionControls()}
          <div class="collection-search">
            <span><Search size={16} strokeWidth={1.8} aria-hidden="true" /></span><input
              aria-label={$messages.workspace.search(collectionLabel())}
              type="search"
              value={loc.collectionQuery.textSearch}
              oninput={(event) => loc.setCollectionSearch(event.currentTarget.value)}
              onfocus={() => (searchFocused = true)}
              onblur={() => (searchFocused = false)}
              onkeydown={handleCollectionKey}
              aria-describedby={searching ? `${panelId}-match` : undefined}
              placeholder={$messages.workspace.search(collectionLabel())} /><button
              class="filter-toggle"
              class:active={loc.filterOpen || loc.collectionQuery.excludedTypes.length > 0}
              aria-label={$messages.workspace.filters}
              aria-expanded={loc.filterOpen}
              onclick={() => (loc.filterOpen = !loc.filterOpen)}>
              <ListFilter size={17} strokeWidth={1.8} aria-hidden="true" />
            </button>
            {#if loc.filterOpen}<div
                class="filter-popover"
                role="dialog"
                aria-label={$messages.workspace.collectionFilters}>
                <fieldset class="filter-section">
                  <legend>{$messages.workspace.sortBy}</legend>
                  <div class="filter-row">
                    <label
                      ><input
                        class="choice-input"
                        type="radio"
                        name={`${panelId}-sortField`}
                        value="name"
                        checked={loc.collectionQuery.sortField === "name"}
                        onchange={() => (loc.collectionQuery.sortField = "name")} />
                      {$messages.workspace.name}</label
                    ><label
                      ><input
                        class="choice-input"
                        type="radio"
                        name={`${panelId}-sortField`}
                        value="created_at"
                        checked={loc.collectionQuery.sortField === "created_at"}
                        onchange={() => (loc.collectionQuery.sortField = "created_at")} />
                      {$messages.workspace.created}</label
                    ><label
                      ><input
                        class="choice-input"
                        type="radio"
                        name={`${panelId}-sortField`}
                        value="updated_at"
                        checked={loc.collectionQuery.sortField === "updated_at"}
                        onchange={() => (loc.collectionQuery.sortField = "updated_at")} />
                      {$messages.workspace.updated}</label
                    ><button
                      class="sort-dir-toggle"
                      aria-label={loc.collectionQuery.sortDir === "asc"
                        ? $messages.workspace.ascending
                        : $messages.workspace.descending}
                      onclick={() =>
                        (loc.collectionQuery.sortDir = loc.collectionQuery.sortDir === "asc" ? "desc" : "asc")}
                      >{loc.collectionQuery.sortDir === "asc" ? "↑" : "↓"}</button>
                  </div>
                </fieldset>
                <fieldset class="filter-section">
                  <legend>{$messages.workspace.perPage}</legend>
                  <div class="filter-row">
                    {#each [25, 50, 100] as size}<label
                        ><input
                          class="choice-input"
                          type="radio"
                          name={`${panelId}-pageSize`}
                          value={size}
                          checked={loc.collectionQuery.pageSize === size}
                          onchange={() => {
                            loc.collectionQuery.pageSize = size;
                            loc.collectionQuery.page = 0;
                          }} />
                        {size}</label
                      >{/each}
                  </div>
                </fieldset>
                <fieldset class="filter-section">
                  <legend>{$messages.workspace.entityTypes}</legend>
                  <div class="filter-type-list">
                    {#each workspace.sectionEntityTypes() as type}<label
                        ><input
                          class="choice-input"
                          type="checkbox"
                          checked={!loc.collectionQuery.excludedTypes.includes(type)}
                          onchange={() => toggleTypeFilter(type)} />
                        {workspace.entityTypeLabel(type)}</label
                      >{/each}
                  </div>
                </fieldset>
              </div>{/if}
          </div>
          <div id={`${panelId}-match`} class="search-announcement" role="status">
            {#if activeMatch}{$ui(
                "{0}, {1}. {2} of {3} on this page. Enter to open.",
                activeMatch.name,
                workspace.entityTypeLabel(activeMatch.entity_type),
                loc.searchIndex + 1,
                loc.collectionPage.items.length,
              )}
            {:else if noMatches}{$ui("No matches.")}{/if}
          </div>
        {/snippet}
        {#snippet collectionRow(entity: Entity, grouped: boolean)}
          {@const subtitle =
            grouped && loc.section !== "houses" ? rowContext[entity.id] : collectionRowSubtitle(entity)}
          <div
            class:flat-row={!grouped && loc.section === "lore"}
            class:group-member={grouped}
            class:selected={loc.selected?.id === entity.id}
            class:search-match={activeMatch?.id === entity.id}
            class="collection-item">
            <button
              type="button"
              class="collection-item-main"
              data-collection-id={entity.id}
              aria-current={loc.selected?.id === entity.id ? "page" : undefined}
              onclick={(event) => void navigation.openEntityWithIntent(entity, openIntent(event, workspace.isMac()))}
              onauxclick={(event) => {
                if (event.button === 1) void navigation.openEntityWithIntent(entity, "new-tab");
              }}
              onmousedown={(event) => {
                if (event.button === 1) event.preventDefault();
              }}>
              {#if !grouped}
                {@const rowIcon = workspace.iconForEntityType(entity.entity_type)}
                <EntityGlyph
                  icon={rowIcon.icon}
                  iconColor={rowIcon.iconColor}
                  pluginId={rowIcon.pluginId}
                  size={16}
                  box={24} />
              {/if}
              <span class="item-copy">
                <strong>{entity.name}</strong>
                {#if subtitle}<small>{subtitle}</small>{/if}
              </span>
              {#if loc.section === "timeline" && loc.selected?.id === entity.id}
                <ChevronRight size={16} strokeWidth={1.8} aria-hidden="true" />
              {/if}
            </button>
            <EntityRowActions
              {focused}
              entityName={[entity.name, rowContext[entity.id]].filter(Boolean).join(" · ")}
              openTree={loc.section === "houses" && entity.entity_type === HOUSE_TYPE}
              onOpen={() => void loc.selectEntity(entity)}
              onOpenInNewTab={() => navigation.openEntityWithIntent(entity, "new-tab")}
              onOpenToSide={() => navigation.openEntityWithIntent(entity, "side")}
              onEditIdentity={() => void entityActions.openEntityEditDialog(entity)}
              onArchive={() => entityActions.archiveEntity(entity)}
              onOpenTree={() => void navigation.openHouseTree(entity)}
              contextHost=".collection-item" />
          </div>
        {/snippet}
        {#snippet collectionItems()}
          {#if !noMatches && (selectedTypeHidden || outsideResults || (loc.collectionConfirmed && workspace.collectionIsEmpty() && loc.collectionQuery.excludedTypes.length))}
            <div class="filter-notice" role="status">
              {#if selectedTypeHidden}{$ui("The selected type is filtered out.")}
              {:else if outsideResults}{$ui("The open entry is outside these results.")}
              {:else}{$ui("No entries match these filters.")}{/if}
              <button type="button" onclick={() => loc.clearCollectionFilters()}>{$ui("Clear filters")}</button>
            </div>
          {/if}
          {#if loc.collectionError}
            <p class="collection-error" role="alert">
              {$nativeErrorText(loc.collectionError)}
              <button type="button" class="quiet-button" onclick={() => loc.bumpCollectionRefresh()}
                >{$ui("Retry")}</button>
            </p>
          {/if}
          {#if loc.collectionLoading && loc.collectionPage.items.length === 0 && !workspace.manuscriptStructureMode()}<div
              class="collection-loading"
              role="status">
              {$messages.workspace.loading(collectionLabel())}
            </div>{:else if workspace.manuscriptStructureMode() && loc.manuscriptOutlineLoading && loc.manuscriptOutline.length === 0}<div
              class="collection-loading"
              role="status">
              {$messages.workspace.loading(collectionLabel())}
            </div>{:else if noMatches}
            <EntityEmptyState
              title={$messages.workspace.noMatches(collectionLabel())}
              message={$ui("Try a different name or clear the search.")}>
              {#snippet actions()}
                <button
                  type="button"
                  class="quiet-button"
                  onclick={() => {
                    loc.setCollectionSearch("");
                    loc.collectionPaneElement?.querySelector("input")?.focus();
                  }}>{$ui("Clear search")}</button>
              {/snippet}
            </EntityEmptyState>
          {:else if !loc.collectionError && workspace.collectionIsEmpty() && !loc.collectionQuery.excludedTypes.length}
            {#if loc.section !== "maps"}
              <EntityEmptyState title={$messages.workspace.empty(collectionLabel())} />
            {/if}
          {:else if workspace.manuscriptStructureMode()}
            {#if loc.manuscriptOutlineTruncated}<p class="collection-loading" role="status">
                {$ui("Outline includes the first {0} manuscripts.", MANUSCRIPT_OUTLINE_CAP)}
              </p>{/if}
            {#snippet manuscriptCollectionRow(node: OutlineNode, depth: number, hasParent: boolean)}
              {@const entity = entityFromOutlineNode(node)}
              {@const rowIcon = workspace.iconForEntityType(entity.entity_type)}
              {@const expanded = loc.manuscriptExpanded.has(node.id)}
              <div
                class:selected={loc.selected?.id === entity.id}
                class="collection-item"
                style={`--outline-depth: ${depth}`}>
                {#if node.children.length > 0}<button
                    type="button"
                    class="outline-toggle"
                    aria-expanded={expanded}
                    aria-label={expanded ? $ui("Collapse {0}", entity.name) : $ui("Expand {0}", entity.name)}
                    onclick={() => loc.toggleManuscriptOutlineNode(node.id)}
                    >{#if expanded}<ChevronDown size={16} strokeWidth={1.8} aria-hidden="true" />{:else}<ChevronRight
                        size={16}
                        strokeWidth={1.8}
                        aria-hidden="true" />{/if}</button
                  >{:else}<span class="outline-toggle-spacer" aria-hidden="true"></span>{/if}
                <button
                  type="button"
                  class="collection-item-main"
                  data-collection-id={entity.id}
                  aria-current={loc.selected?.id === entity.id ? "true" : undefined}
                  onclick={(event) =>
                    void navigation.openEntityWithIntent(entity, openIntent(event, workspace.isMac()))}
                  onauxclick={(event) => {
                    if (event.button === 1) void navigation.openEntityWithIntent(entity, "new-tab");
                  }}
                  onmousedown={(event) => {
                    if (event.button === 1) event.preventDefault();
                  }}>
                  <EntityGlyph
                    icon={rowIcon.icon}
                    iconColor={rowIcon.iconColor}
                    pluginId={rowIcon.pluginId}
                    size={16}
                    box={24} />
                  <span class="item-copy">
                    <strong>{entity.name}</strong>
                    {#if hasParent || node.children.length}<small>{outlineRoleLabel(node, hasParent)}</small>{/if}
                  </span>
                </button>
                <EntityRowActions
                  {focused}
                  entityName={[entity.name, rowContext[entity.id]].filter(Boolean).join(" · ")}
                  onOpen={() => void loc.selectEntity(entity)}
                  onOpenInNewTab={() => navigation.openEntityWithIntent(entity, "new-tab")}
                  onOpenToSide={() => navigation.openEntityWithIntent(entity, "side")}
                  onEditIdentity={() => void entityActions.openEntityEditDialog(entity)}
                  onArchive={() => entityActions.archiveEntity(entity)}
                  contextHost=".collection-item" />
              </div>
            {/snippet}
            {#snippet manuscriptOutlineTree(nodes: OutlineNode[], depth: number, hasParent: boolean)}
              {#each nodes as node (node.id)}
                {@render manuscriptCollectionRow(node, depth, hasParent)}
                {#if node.children.length > 0 && loc.manuscriptExpanded.has(node.id)}
                  {@render manuscriptOutlineTree(node.children, depth + 1, true)}
                {/if}
              {/each}
            {/snippet}
            {@render manuscriptOutlineTree(manuscriptOutlinePage().items, 0, false)}
          {:else if loc.collectionQuery.viewMode === "grouped" && !searching}
            {@const groups = workspace.collectionResult().groups ?? []}
            {#each groups as group (group.type)}
              {@const expanded = loc.groupExpanded(group.type, group.count, groups.length === 1)}
              {@const containsSelection =
                loc.selected && (loc.selected.entity_type ?? "__uncategorized") === group.type}
              {@const groupIcon = workspace.iconForEntityType(group.type === "__uncategorized" ? null : group.type)}
              <div class="collection-group">
                <button
                  type="button"
                  class="collection-group-header"
                  aria-expanded={expanded}
                  onclick={() => loc.toggleGroup(group.type, expanded)}
                  ><span class="group-chevron"
                    >{#if expanded}<ChevronDown size={16} strokeWidth={1.8} aria-hidden="true" />{:else}<ChevronRight
                        size={16}
                        strokeWidth={1.8}
                        aria-hidden="true" />{/if}</span
                  ><EntityGlyph
                    icon={groupIcon.icon}
                    iconColor={groupIcon.iconColor}
                    pluginId={groupIcon.pluginId}
                    size={16}
                    box={24} /><strong>{group.label}</strong>
                  {#if containsSelection && !expanded}<span class="group-selection">{$ui("Selected")}</span>{/if}
                  <small>{group.count}</small></button>
                {#if expanded}
                  {#each group.entities as entity (entity.id)}
                    {@render collectionRow(entity, true)}
                  {/each}
                {/if}
              </div>
            {/each}
          {:else}
            {#each loc.collectionPage.items as entity (entity.id)}
              {@render collectionRow(entity, false)}
            {/each}
          {/if}
        {/snippet}
        {#snippet collectionFooter()}
          {@const outline = workspace.manuscriptStructureMode() ? manuscriptOutlinePage() : null}
          {@const page = outline ?? loc.collectionPage}
          {@const loading = outline ? loc.manuscriptOutlineLoading : loc.collectionLoading}
          {@const range = collectionPageRange(page, loc.collectionQuery.pageSize)}
          {#if range}
            <nav class="collection-pagination" aria-label={$messages.workspace.collectionPages}>
              <button
                type="button"
                disabled={loc.collectionQuery.page === 0 || loading}
                onclick={() => (loc.collectionQuery.page = Math.max(0, loc.collectionQuery.page - 1))}
                >{$messages.workspace.previous}</button>
              <span>{range}</span>
              <button
                type="button"
                disabled={!(outline?.hasMore ?? loc.collectionPage.has_more) || loading}
                onclick={() => (loc.collectionQuery.page += 1)}>{$messages.workspace.next}</button>
            </nav>
          {/if}
        {/snippet}
        <CollectionPane
          count={collectionHeadingCount()}
          label={collectionLabel()}
          singularLabel={loc.section === "lore" ? $ui("entry") : workspace.createLabel()}
          viewMode={loc.collectionQuery.viewMode}
          groupedAriaLabel={loc.section === "writing" && loc.writingView === "manuscripts"
            ? $messages.workspace.groupedByStructure
            : $messages.workspace.groupedByType}
          allowOverflow={workspace.collectionIsEmpty()}
          controls={collectionControls}
          children={collectionItems}
          footer={collectionFooter}
          hidden={loc.mapSurfaceOpen || !loc.layout.collection}
          bind:element={loc.collectionPaneElement}
          bind:listElement={loc.collectionListElement}
          onViewModeChange={(mode) => (loc.collectionQuery.viewMode = mode)}
          onScroll={loc.rememberCollectionScroll} />
        {#if !loc.mapSurfaceOpen && loc.layout.collection && loc.layout.resizable}<PaneResizeHandle
            label={$messages.workspace.resizeCollection}
            value={loc.activePaneDimensions().collectionWidth}
            min={collectionPaneMin}
            max={collectionPaneMax}
            onResize={(delta) => loc.resizeWorkbenchPane("collection", delta)}
            onReset={() => loc.resetWorkbenchPane("collection")} />{/if}

        {#if languagePaneShown}
          {#key loc.selected?.id ?? "language"}
            {#key shownWebviewInstance}
              <div class="language-mount" {@attach loc.trackLanguageMount}>
                <SandboxView
                  pluginId="daena.language"
                  instanceId={shownWebviewInstance}
                  holdMount={shellNavigationBusy}
                  visible={webviewVisible}
                  viewId="language-workspace"
                  title={$ui("Language")}
                  entityId={loc.selected?.id}
                  moduleState={webviews.languageMountState(shownWebviewInstance)}
                  pooled
                  prepareMount={webviews.beginPooledLanguageMount}
                  onmounted={webviews.languageMounted} />
              </div>
            {/key}
          {/key}
        {:else if writingWebviewShown}
          <div class="writing-content">
            <!-- The webview draws over the content column, so the shell's messages sit above its slot, in flow. -->
            {#if !loc.writingFullscreen && (error || projectDiagnostics.length > 0)}
              <div class="writing-notices">
                {#if projectDiagnostics.length > 0}<div class="project-diagnostics" role="alert">
                    <span>{$nativeErrorText(projectDiagnostics[0])}</span>
                    {#if loc.canRecoverWritingDraft}
                      <button class="quiet-button" onclick={loc.savePendingWritingCopy}
                        >{$ui("Save draft as recovery copy")}</button>
                    {/if}
                    <button class="quiet-button" onclick={() => void administration.importPortableCheckpoint()}
                      >{$ui("Review portable files")}</button>
                  </div>{/if}
                {#if error}<div class="writing-notice" role="alert" aria-live="assertive">
                    <span>{$nativeErrorText(error)}</span><button
                      aria-label={$ui("Dismiss")}
                      onclick={() => (error = "")}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
                  </div>{/if}
              </div>
            {/if}
            {#if loc.writingLoadStatus === "retry"}
              <div class="writing-notice" role="status">{$ui("Reconnecting to the Writing editor…")}</div>
            {/if}
            {#key shownWebviewInstance}
              <div class="writing-mount" {@attach loc.trackWritingMount}>
                <SandboxView
                  pluginId="daena.writing"
                  instanceId={shownWebviewInstance}
                  holdMount={shellNavigationBusy}
                  visible={webviewVisible}
                  viewId="writing-workspace"
                  title={$ui("Writing")}
                  pooled
                  prepareMount={webviews.beginPooledWritingMount}
                  onmounted={webviews.writingMounted} />
              </div>
            {/key}
          </div>
        {:else if (loc.mapSurfaceOpen || loc.workbenchPaneVisibility.content) && !loc.writingEntrySelected}
          <!-- A manuscript or reference page never gets the shell editor: it is the webview's, or nothing (see `writingEntrySelected`). -->
          {#snippet contentPaneBody()}
            {#if loc.section === "maps" && loc.sandboxView?.renderer === "maps" && loc.sandboxView.view}
              {@const mapId = loc.selected?.entity_type === "daena.maps:world-map" ? loc.selected.id : null}
              {@const mapState = mapId ? (loc.mapSaveStates[mapId] ?? null) : null}
              {@const mapDetail = mapConflictDetail(mapState?.detail)}
              <div class="map-editor-shell">
                {#if loc.mapReconcileNotice || loc.mapPickNotice}
                  <div class="map-editor-notices">
                    {#if loc.mapReconcileNotice}<span class="map-reconcile-notice">{loc.mapReconcileNotice}</span>{/if}
                    {#if loc.mapPickNotice}
                      <span role="status">{loc.mapPickNotice}</span>
                      <button type="button" class="quiet-button" onclick={() => loc.cancelMapPick()}
                        >{$ui("Cancel · Esc")}</button>
                    {/if}
                  </div>
                {/if}
                <!-- The native editor handles its own conflicts. Only a provider that
                   actually exported a recovery copy can offer to restore it. -->
                {#if mapState?.status === "conflict" && mapDetail.path}
                  <div class="map-conflict-banner" role="alert">
                    <div class="map-conflict-copy">
                      <strong>{$ui("This map changed on disk while you were editing")}</strong>
                      <p>{$ui("Your draft was not saved over it. A recovery copy was exported so nothing is lost.")}</p>
                      <code>{mapDetail.path}</code>
                    </div>
                    <div class="map-conflict-actions">
                      <button
                        class="primary-button"
                        type="button"
                        disabled={loc.mapRecoveryBusy}
                        onclick={loc.restoreMapDraft}
                        >{loc.mapRecoveryBusy ? $ui("Restoring…") : $ui("Restore draft")}</button
                      ><button class="quiet-button" type="button" onclick={loc.reloadMapOriginal}
                        >{$ui("Reload original")}</button
                      ><button class="quiet-button" type="button" onclick={dismissMapConflict}
                        >{$ui("Keep editing")}</button>
                    </div>
                  </div>
                {/if}
                <div class="map-surface">
                  {#if loc.mapsEditorMode === "canvas"}
                    {#key loc.mapsEditorKey}
                      <MapCanvas
                        {focused}
                        session={loc.vectorSession}
                        canvas={loc.selected?.entity_type === "daena.maps:canvas" ? loc.selected : null}
                        onback={closeMapEditor}
                        onfullscreen={(enabled) => (loc.editorFullscreen = enabled)}
                        onopen={(id) => void loc.openMapEntityFromLink(id)}
                        onchanged={(entityId) => void loc.ctx.refreshAfterEntityMutation({ entityId })}
                        onrepair={(linkId, mapId) => void loc.repairMapLink(linkId, mapId)}
                        onsaved={async (canvas, maps) => {
                          for (const item of [...maps, canvas]) entityActions.cacheCreatedMap(item);
                          loc.bumpCollectionRefresh();
                          loc.selected = canvas;
                          await loc.loadSelectedState(canvas);
                        }} />
                    {/key}
                  {:else if loc.mapsEditorMode === "physical"}
                    {#key `${loc.mapsEditorKey}:${loc.mapReloadCounter}`}
                      <PhysicalMapEditor
                        {focused}
                        session={loc.vectorSession}
                        registerDraft={(read) => {
                          loc.physicalDraft = read;
                          return () => {
                            if (loc.physicalDraft === read) loc.physicalDraft = null;
                          };
                        }}
                        mapId={loc.mapsEditorKey.startsWith("draft-") ? undefined : (mapId ?? undefined)}
                        onstate={(status, detail) => {
                          if (!mapId) return;
                          loc.mapSaveStates[mapId] = { status, detail };
                        }}
                        oncreated={async (map) => {
                          entityActions.cacheCreatedMap(map);
                          loc.selected = map;
                          loc.mapsEditorKey = map.id;
                          loc.mapsEditorMode = "vector";
                          await loc.loadSelectedState(map);
                        }}
                        oncancel={closeMapEditor} />
                    {/key}
                  {:else if loc.mapsEditorMode === "vector"}
                    {#key `${loc.mapsEditorKey}:${loc.mapReloadCounter}`}
                      <NativeVectorMapEditor
                        {focused}
                        session={loc.vectorSession}
                        mapName={loc.selected?.name}
                        mapId={loc.mapsEditorKey.startsWith("draft-") ? undefined : (mapId ?? undefined)}
                        picking={Boolean(loc.mapPickPending)}
                        start={loc.mapsEditorKey.startsWith("draft-") ? loc.mapsVectorStart : "geojson"}
                        focusLinkId={loc.mapFocusLinkId ?? undefined}
                        focusFeatureId={loc.mapFocusFeatureId ?? undefined}
                        oncancelpick={() => loc.cancelMapPick()}
                        onrepair={(id) => void loc.repairMapLink(id)}
                        onpick={(anchor) => void loc.applyMapPick(anchor)}
                        onopen={(entityId) => void loc.openMapEntityFromLink(entityId)}
                        onstate={(status, detail) => {
                          if (status === "fullscreen") {
                            loc.editorFullscreen =
                              typeof detail === "object" &&
                              detail !== null &&
                              "enabled" in detail &&
                              detail.enabled === true;
                            return;
                          }
                          if (status === "back") {
                            void loc.leavePluginView();
                            return;
                          }
                          if (!mapId) return;
                          loc.mapSaveStates[mapId] = { status, detail };
                        }}
                        oncreated={async (map) => {
                          entityActions.cacheCreatedMap(map);
                          loc.selected = map;
                          loc.mapsEditorKey = map.id;
                          loc.mapsEditorMode = "vector";
                          await loc.loadSelectedState(map);
                        }}
                        oncancel={() => {
                          void loc.leavePluginView();
                        }} />
                    {/key}
                  {/if}
                </div>
              </div>
            {:else}
              <div class="editor-header entry-heading">
                <div class="editor-title entry-title">
                  {#if loc.selected}<span class="panel-kicker"
                      >{workspace.entityTypeLabel(loc.selected.entity_type)}</span
                    >{/if}
                  <div class="editor-title-row">
                    <h2
                      ondblclick={() => {
                        if (loc.selected) void entityActions.openEntityEditDialog();
                      }}
                      title={loc.selected?.name}
                      style={loc.selected ? "cursor:text" : undefined}>
                      {loc.selected?.name ??
                        (loc.section === "maps" ? $ui("Choose a map") : $messages.workspace.chooseEntry)}
                    </h2>
                    {#if loc.selected}
                      {#if loc.section === "houses" && loc.selected.entity_type === HOUSE_TYPE}
                        {@const houseEntity = loc.selected}
                        <button
                          class="quiet-button editor-title-icon"
                          type="button"
                          aria-label={$ui("{0} for {1}", ENTITY_ACTIONS.openTree, houseEntity.name)}
                          title={ENTITY_ACTIONS.openTree}
                          onclick={() => void navigation.openHouseTree(houseEntity)}
                          ><TreePine size={15} strokeWidth={1.8} aria-hidden="true" /></button>
                      {/if}
                    {/if}
                  </div>
                  {#if loc.selected && loc.section === "maps"}
                    <button
                      class="primary-button open-map"
                      type="button"
                      onclick={() => void loc.openSelectedMapEditor()}>
                      {loc.selected.entity_type === "daena.maps:canvas" ? $ui("Open canvas") : $ui("Open map editor")}
                    </button>
                  {/if}
                </div>
                <div class="editor-header-controls">
                  {#if loc.selected}
                    <div class="document-actions">
                      <DocumentMode
                        mode={loc.documentMode}
                        disabled={loc.selectedLoading || Boolean(loc.selectedLoadError)}
                        onChange={(mode) => void loc.setDocumentMode(mode)} />
                      <div class="entry-tools">
                        {#if workspace.workbenchSupportsInspector() && !loc.editorFullscreen}
                          <DetailsToggle
                            bind:element={detailsButton}
                            open={loc.layout.inspector}
                            onToggle={() => void showPanel("inspector")} />
                        {/if}
                        <EntryActions name={loc.selected.name} onEdit={() => void entityActions.openEntityEditDialog()}>
                          <EntityArchiveAction
                            entityName={loc.selected.name}
                            busy={loc.entityMutation.busy}
                            disabled={loc.selectedLoading || projectDiagnostics.length > 0}
                            dangerClass="archive-command"
                            onArchive={() => entityActions.archiveSelected()} />
                        </EntryActions>
                      </div>
                    </div>{/if}
                  <StatusSummary
                    visible={Boolean(loc.selected)}
                    loading={loc.selectedLoading}
                    loadError={loc.selectedLoadError}
                    saving={loc.isSaving}
                    validationError={loc.saveValidation}
                    saveError={loc.saveError}
                    dirty={loc.hasUnsavedChanges}
                    savedAt={loc.savedAt}
                    onRetryLoad={() => void loc.reloadSelectedFromDisk()}
                    onRetrySave={() => void loc.flushAutoSave()} />
                </div>
              </div>
              {#if loc.selected}
                {#if loc.selectedLoading}
                  <WorkbenchState
                    kind="loading"
                    title={$ui("Loading entry")}
                    message={$ui("Reading the document, details, relationships, and assets.")} />
                {:else if loc.selectedLoadError}
                  {#snippet retrySelectedLoad()}<button
                      class="quiet-button"
                      type="button"
                      onclick={() => void loc.reloadSelectedFromDisk()}>{$messages.inspector.retry}</button
                    >{/snippet}
                  <WorkbenchState
                    kind="error"
                    title={$ui("Entry unavailable")}
                    message={$nativeErrorText(loc.selectedLoadError)}
                    actions={retrySelectedLoad} />
                {:else}
                  {@const activeConflict = loc.documentConflict}
                  {#if activeConflict}
                    {#snippet conflictResolutionActions()}<div class="conflict-workbench-actions">
                        {#if !activeConflict.diagnostics.length}<details class="conflict-compare">
                            <summary>{$ui("Compare with the saved document and details")}</summary>
                            <pre>{loc.conflictDiskBody}</pre>
                            {#each loc.conflictPreview?.fields ?? [] as field (field.key)}
                              <strong>{field.label}</strong>
                              <pre>{field.value}</pre>
                            {/each}
                          </details>{/if}
                        <div class="conflict-actions">
                          <button class="quiet-button" type="button" onclick={loc.reloadConflict}
                            >{$ui("Reload disk")}</button
                          ><button
                            class="quiet-button"
                            type="button"
                            onclick={loc.overwriteConflict}
                            disabled={activeConflict.diagnostics.length > 0}>{$ui("Overwrite as new revision")}</button
                          ><button class="quiet-button" type="button" onclick={loc.saveConflictRecoveryCopy}
                            >{$ui("Save recovery copy")}</button>
                        </div>
                      </div>{/snippet}
                    <WorkbenchState
                      kind="conflict"
                      compact
                      title={activeConflict.diagnostics.length
                        ? $ui("Canonical source needs attention")
                        : $ui("This entry changed elsewhere")}
                      message={activeConflict.diagnostics.length
                        ? $nativeErrorText(activeConflict.diagnostics[0])
                        : loc.conflictChanged
                          ? $ui(
                              "The saved entry changed again. Review the updated document and details before overwriting.",
                            )
                          : $ui(
                              "Your unsaved document and details are preserved. Choose how to reconcile them before saving.",
                            )}
                      actions={conflictResolutionActions} />
                  {/if}
                  {#if loc.aiRewriteOpen}
                    <div class="ai-rewrite-modal-backdrop">
                      <div
                        class="ai-rewrite-panel"
                        role="dialog"
                        aria-modal="true"
                        aria-labelledby={`${panelId}-ai-rewrite-title`}
                        tabindex="-1"
                        onkeydown={(event) => {
                          if (event.key === "Escape" && !event.defaultPrevented) loc.dismissAiRewrite();
                        }}>
                        <div class="ai-rewrite-heading">
                          <div>
                            <span class="panel-kicker">{aiProvider.name || $ui("AI provider")}</span><strong
                              id={`${panelId}-ai-rewrite-title`}
                              >{loc.aiCancelPending
                                ? $ui("Cancelling request…")
                                : loc.aiBusy
                                  ? loc.aiMode === "generate"
                                    ? $ui("Generating text…")
                                    : $ui("Rewriting selection…")
                                  : loc.aiReviewing
                                    ? loc.aiMode === "generate"
                                      ? $ui("Review generated text")
                                      : $ui("Review rewrite")
                                    : loc.aiMode === "generate"
                                      ? $ui("Generate text")
                                      : $ui("Rewrite selection")}</strong>
                          </div>
                        </div>
                        {#if !loc.aiBusy}<label class="ai-instruction"
                            >{$ui("Instruction")}<textarea
                              rows="2"
                              bind:value={loc.aiInstruction}
                              disabled={loc.aiBusy}
                              placeholder={$ui(
                                "Tell {0} {1}",
                                aiProvider.name || $ui("the AI provider"),
                                loc.aiMode === "generate"
                                  ? $ui("what to write at the cursor")
                                  : $ui("how to rewrite the selection"),
                              )}></textarea
                            ></label
                          >{/if}
                        <AiProposalPreview
                          original={loc.aiSourceSelectionPlain}
                          reviewing={loc.aiReviewing}
                          bind:proposal={loc.aiPreviewOutput}
                          streamText={loc.aiStreamText}
                          progressMessage={loc.aiProgressMessage}
                          busy={loc.aiBusy}
                          cancelling={loc.aiCancelPending}
                          onCancel={() => void loc.cancelAiRewrite()}
                          onDiscard={loc.closeAiRewrite}
                          onAccept={() => void loc.acceptAiRewrite()} />
                        {#if !loc.aiBusy && loc.aiReviewing}
                          {#if loc.aiPartial}<p role="status">
                              {$ui("Partial draft · The request reached its time limit.")}
                            </p>{/if}
                          {#if loc.aiEvidence}<AiEvidenceInspector
                              evidence={loc.aiEvidence}
                              reader={loc.ctx.project} />{/if}
                        {/if}
                        {#if loc.aiReviewError}<p role="alert">{$ui(loc.aiReviewError)}</p>{/if}
                        {#if !loc.aiBusy && loc.aiUsage}<p class="muted-note">
                            {$ui(
                              "Provider usage: {0} input + {1} output tokens.",
                              loc.aiUsage.inputTokens,
                              loc.aiUsage.outputTokens,
                            )}
                          </p>{/if}
                        {#if !loc.aiBusy && loc.aiReviewing}<div class="ai-rewrite-actions">
                            <button
                              class="primary-button"
                              type="button"
                              disabled={loc.aiTextAccepting || !!validateAiProposal(loc.aiPreviewOutput)}
                              onclick={() => void loc.acceptAiRewrite()}>{$ui("Accept proposal")}</button>
                            <button
                              class="quiet-button ai-retry-button"
                              type="button"
                              disabled={loc.aiTextAccepting}
                              onclick={() => void loc.startAiRewrite()}>{$messages.inspector.retry}</button>
                            <button class="quiet-button ai-discard-button" type="button" onclick={loc.closeAiRewrite}
                              >{$ui("Discard")}</button>
                          </div>
                        {:else if !loc.aiBusy}<div class="ai-rewrite-actions">
                            <button
                              class="primary-button"
                              type="button"
                              disabled={(loc.aiMode === "rewrite" && !loc.aiSourceSelection.trim()) ||
                                !loc.aiInstruction.trim()}
                              onclick={() => void loc.startAiRewrite()}
                              >{loc.aiMode === "generate" ? $ui("Generate text") : $ui("Generate rewrite")}</button>
                            <button class="quiet-button" type="button" onclick={loc.closeAiRewrite}
                              >{$ui("Cancel")}</button>
                          </div>{/if}
                      </div>
                    </div>
                  {/if}
                  {#if loc.documentMode === "read" && !activeConflict && !loc.documentBody.trim()}
                    <EmptyArticle
                      editable={!loc.archivingEntityId &&
                        !projectDiagnostics.length &&
                        !loc.aiBusy &&
                        !loc.aiRewriteOpen}
                      onEdit={async () => {
                        await loc.setDocumentMode("edit");
                        await tick();
                        loc.editorRef?.focusEditor();
                      }} />
                  {:else if loc.documentMode === "read"}
                    <MarkdownArticle
                      markdown={loc.documentBody}
                      entities={loc.referenceEntities}
                      onOpenEntity={(id, intent) => {
                        const target = entities.find((entity) => entity.id === id && !entity.deleted);
                        if (target) void navigation.openEntityWithIntent(target, intent ?? "current");
                        else if (loc.archivedReferences.some((entry) => entry.id === id))
                          void navigation.openProjectCenterTab("archive");
                      }} />
                  {:else}
                    {#key loc.selected?.id}
                      <RichTextEditor
                        embedded
                        bind:this={loc.editorRef}
                        value={loc.documentBody}
                        {entities}
                        referenceLabels={loc.archivedReferences}
                        searchEntities={inspector.searchEntitiesPaged()}
                        entityId={loc.selected?.id ?? null}
                        defaultNamespace={primarySchemaNamespace(workspace.activeManifest()?.schemas, {
                          entityType: loc.selected?.entity_type,
                          fallback: workspace.activeModuleId(),
                        })}
                        editable={loc.archivingEntityId === null &&
                          !loc.selectedLoading &&
                          !loc.selectedLoadError &&
                          projectDiagnostics.length === 0 &&
                          !loc.aiBusy &&
                          !loc.aiRewriteOpen}
                        fullscreen={loc.editorFullscreen}
                        aiEnabled={projectInfo?.aiEnabled ?? false}
                        aiTemplates={aiPromptTemplates.filter((template) => template.kind === "editor")}
                        onChange={loc.updateDocumentBody}
                        onSelectionChange={loc.setAiSelection}
                        onAiRequest={loc.openAiAction}
                        onSaveRequest={() => void loc.flushAutoSave()}
                        onFullscreenChange={loc.setEditorFullscreen}
                        placeholder={loc.section === "writing" &&
                        loc.selected?.entity_type?.startsWith("daena.writing:")
                          ? $ui("Write this {0}…", workspace.entityTypeLabel(loc.selected.entity_type))
                          : loc.section === "maps"
                            ? $ui("Describe this map and the world it contains…")
                            : $messages.workspace.writeEntry} />
                    {/key}
                  {/if}
                  {#if loc.entityMutation.phase !== "idle"}
                    <div class="editor-footer">
                      <MutationStatus
                        snapshot={loc.entityMutation.snapshot}
                        onRetry={() => void entityActions.archiveSelected()}
                        onReload={() => void entityActions.reloadEntityEditFromServer()}
                        onReviewDraft={() => loc.entityMutation.reset()} />
                    </div>
                  {/if}
                {/if}
              {:else}
                <WorkbenchState
                  kind="empty"
                  message={loc.section === "maps"
                    ? $ui("Select a map from the list to open it and read its notes.")
                    : $ui("Select an entry from the list to open it.")} />
              {/if}
            {/if}
          {/snippet}
          <ContentPane
            fullscreen={loc.editorFullscreen}
            mapEditorActive={loc.section === "maps" &&
              loc.sandboxView?.renderer === "maps" &&
              Boolean(loc.sandboxView.view)}
            bind:element={loc.contentPaneElement}
            children={contentPaneBody} />
        {/if}

        {#if !loc.mapSurfaceOpen && loc.layout.resizable && loc.layout.inspector && workspace.workbenchSupportsInspector()}<PaneResizeHandle
            label={$messages.workspace.resizeInspector}
            value={loc.activePaneDimensions().inspectorWidth}
            min={inspectorPaneMin}
            max={inspectorPaneMax}
            direction={-1}
            onResize={(delta) => loc.resizeWorkbenchPane("inspector", delta)}
            onReset={() => loc.resetWorkbenchPane("inspector")} />{/if}

        {#if (loc.layout.inspector || loc.fieldsDialogOpen) && workspace.workbenchSupportsInspector() && loc.selected}
          {@const inspectedEntity = loc.selected}
          {#snippet inspectorBody()}
            <InspectorOverview
              typeLabel={workspace.entityTypeLabel(inspectedEntity.entity_type)}
              entityName={inspectedEntity.name}
              chips={inspector.entityFieldsTabs()}
              aiEnabled={Boolean(projectInfo?.aiEnabled && inspector.emptyInspectorDefinitions().length)}
              aiBusy={loc.aiFieldFillBusy}
              onFillAi={() => void loc.fillAiFields()}
              onOpenTab={inspector.openFieldsDialog}
              notice={fieldsNotice}
              details={inspectorDetails} />
          {/snippet}
          {#snippet fieldsNotice()}
            {#if loc.aiFieldFillOpen}<section class="inspector-ai-fill">
                <div class="inspector-ai-fill-heading">
                  <strong
                    >{loc.aiFieldFillBusy ? $ui("Finding field suggestions…") : $ui("Review field suggestions")}</strong
                  ><button
                    disabled={loc.aiFieldAccepting}
                    class="quiet-button"
                    type="button"
                    onclick={loc.closeAiFieldFill}>{loc.aiFieldFillBusy ? $ui("Cancel") : $ui("Close")}</button>
                </div>
                {#if !loc.aiFieldFillBusy && loc.aiFieldEvidence && Object.keys(loc.aiFieldSuggestions).length}
                  <AiEvidenceInspector evidence={loc.aiFieldEvidence} reader={loc.ctx.project} />
                {/if}
                {#if loc.aiFieldFillBusy}<p>
                    {$ui("Using this entry and related project context.")}
                  </p>{:else if loc.aiFieldError}<p role="alert">
                    {$ui(loc.aiFieldError)}
                  </p>{:else if Object.keys(loc.aiFieldSuggestions).length === 0}<p>
                    {$ui("No suggestions are available.")}
                  </p>{:else}{#each Object.entries(loc.aiFieldSuggestions) as [key, suggestion]}{@const definition =
                      workspace.definitions().find((candidate) => candidate.key === key)}
                    <div class="inspector-ai-suggestion">
                      <div class="inspector-ai-suggestion-heading">
                        <strong>{definition?.label ?? key}</strong><button
                          disabled={loc.aiFieldAccepting}
                          type="button"
                          class={`inspector-ai-confidence confidence-${suggestionConfidenceTone(suggestion.confidence)}`}
                          aria-label={$ui(
                            "{0} confidence{1}",
                            suggestionConfidenceLabel(suggestion.confidence),
                            suggestion.rationale ? $ui(". Show reasoning") : "",
                          )}
                          >{suggestionConfidenceLabel(suggestion.confidence)}{#if suggestion.rationale}<span
                              class="inspector-ai-reasoning"
                              role="tooltip">{suggestion.rationale}</span
                            >{/if}</button>
                      </div>
                      <span>{inspector.suggestionDisplayValue(key, suggestion)}</span>
                      <div>
                        <button
                          disabled={loc.aiFieldAccepting}
                          class="quiet-button"
                          type="button"
                          onclick={() => loc.acceptAiFieldSuggestion(key)}>{$ui("Accept")}</button
                        ><button
                          disabled={loc.aiFieldAccepting}
                          class="quiet-button"
                          type="button"
                          onclick={() => loc.discardAiFieldSuggestion(key)}>{$ui("Discard")}</button>
                      </div>
                    </div>{/each}{/if}
                {#if !loc.aiFieldFillBusy}<div class="inspector-ai-fill-actions">
                    {#if Object.keys(loc.aiFieldSuggestions).length > 0}<button
                        disabled={loc.aiFieldAccepting}
                        class="primary-button"
                        type="button"
                        onclick={() => void loc.acceptAllAiFieldSuggestions()}>{$ui("Accept all")}</button
                      >{/if}<button
                      disabled={loc.aiFieldAccepting}
                      class="quiet-button"
                      type="button"
                      onclick={() => void loc.fillAiFields()}>{$messages.inspector.retry}</button>
                  </div>{/if}
              </section>{/if}
          {/snippet}
          {#snippet inspectorDetails()}
            {#if inspector.hasDetailsSection()}
              <InspectorSection
                title={$messages.inspector.details}
                count={inspector.propertyDefinitions().length + inspector.chronologyDateDefinitions().length}>
                {#if reversedDateRange(loc.fields.birth, loc.fields.death)}<p class="chronology-warning" role="alert">
                    {$ui("Death is earlier than birth. Check these dates unless this is intentional.")}
                  </p>{/if}
                {#if inspector.hasChronologySection()}
                  <section class="inspector-section inspector-section-plain">
                    <h3>{$ui("Chronology")}</h3>
                    {#if inspector.eraRelationshipDefinition()}
                      {@const eraField = inspector.eraRelationshipDefinition()!}
                      <div class="property-field">
                        <span>{inspector.fieldLabel(eraField)}</span>
                        <RelationshipPicker
                          field={eraField}
                          search={inspector.searchEntitiesPaged(eraField)}
                          resolveSelected={inspector.resolveSelectedEntities}
                          selectedIds={inspector.selectedRelationshipIds(eraField)}
                          placeholder={$ui("Search eras…")}
                          onChange={(ids) => void loc.updateRelationshipField(eraField, ids)} />
                      </div>
                    {/if}
                    {#each loc.inspectorChronologyWarnings as warning}
                      <p class="chronology-warning" role="status">{$ui(warning)}</p>
                    {/each}
                    {#each inspector.chronologyDateDefinitions() as definition}
                      <InspectorDateField
                        label={inspector.fieldLabel(definition)}
                        fieldKey={definition.key}
                        value={loc.fields[definition.key]}
                        editorOpen={Boolean(loc.dateEditorOpen[definition.key])}
                        editorKey={`${loc.selected?.id ?? ""}:${definition.key}`}
                        calendar={inspector.definitionForDateField(definition.key)}
                        calendars={inspector.worldCalendars() as any}
                        selectedCalendarId={inspector.selectedCalendarId(definition.key)}
                        required={Boolean(definition.required)}
                        onChange={(next) => loc.updateInspectorDateField(definition.key, next)}
                        onClear={() => loc.clearDateField(definition.key)}
                        onSelectCalendar={(id) => loc.setDateCalendar(definition.key, id)}
                        onOpen={() => loc.openDateEditor(definition.key)} />
                    {/each}
                  </section>
                {/if}
                {#if inspector.propertyDefinitions().length > 0}
                  <section class="inspector-section inspector-section-plain">
                    <h3>{$messages.inspector.properties}</h3>
                    {#each inspector.propertyDefinitions() as definition}{#if definition.type === "date"}<InspectorDateField
                          label={inspector.fieldLabel(definition)}
                          fieldKey={definition.key}
                          value={loc.fields[definition.key]}
                          editorOpen={Boolean(loc.dateEditorOpen[definition.key])}
                          editorKey={`${loc.selected?.id ?? ""}:${definition.key}`}
                          calendar={inspector.definitionForDateField(definition.key)}
                          calendars={inspector.worldCalendars() as any}
                          selectedCalendarId={inspector.selectedCalendarId(definition.key)}
                          required={Boolean(definition.required)}
                          onChange={(next) => loc.updateInspectorDateField(definition.key, next)}
                          onClear={() => loc.clearDateField(definition.key)}
                          onSelectCalendar={(id) => loc.setDateCalendar(definition.key, id)}
                          onOpen={() => loc.openDateEditor(definition.key)} />{:else}<label class="property-field">
                          <span
                            >{inspector.fieldLabel(definition)}{#if definition.required}<b>*</b>{/if}</span
                          >{#if definition.type === "boolean"}<input
                              type="checkbox"
                              aria-required={Boolean(definition.required)}
                              checked={fieldInputValue(definition, loc.fields[definition.key]) === true}
                              onchange={(event) =>
                                loc.updateField(definition, event)} />{:else if definition.type === "number"}
                            {@const population =
                              loc.selected?.entity_type === "daena.lore:place" && definition.key === "population"}
                            <input
                              type="number"
                              min={population ? 0 : undefined}
                              aria-invalid={population && !!loc.populationProblem}
                              aria-required={Boolean(definition.required)}
                              value={fieldInputValue(definition, loc.fields[definition.key])}
                              placeholder={$messages.inspector.addField(inspector.fieldLabel(definition))}
                              oninput={population ? (event) => loc.updateField(definition, event) : undefined}
                              onchange={population ? undefined : (event) => loc.updateField(definition, event)} />
                            {#if population && loc.populationProblem}
                              <small role="alert">{$ui(loc.populationProblem)}</small>
                            {/if}
                          {:else if definition.type === "enum" && definition.options?.length}<select
                              aria-required={Boolean(definition.required)}
                              multiple={definition.multiple ?? false}
                              value={definition.multiple
                                ? Array.isArray(loc.fields[definition.key])
                                  ? loc.fields[definition.key]
                                  : []
                                : String(loc.fields[definition.key] ?? "")}
                              onchange={(event) => loc.updateField(definition, event)}
                              >{#each definition.options ?? [] as option}<option value={option}
                                  >{$manifestText(
                                    workspace.activeManifest()?.id,
                                    "option",
                                    definition.key + "/" + option,
                                    option,
                                  )}</option
                                >{/each}</select
                            >{:else if (definition as any).type === "oneof"}<select
                              aria-required={Boolean(definition.required)}
                              value={String(loc.fields[definition.key] ?? "")}
                              onchange={(event) => loc.updateField(definition, event)}
                              ><option value=""
                                >{$messages.inspector.chooseField(inspector.fieldLabel(definition))}</option
                              >{#each definition.options ?? [] as option}<option value={option}
                                  >{$manifestText(
                                    workspace.activeManifest()?.id,
                                    "option",
                                    definition.key + "/" + option,
                                    option,
                                  )}</option
                                >{/each}
                              {#each (definition as any).oneOf ?? [] as variant}
                                {#each variant.options ?? [] as opt}<option value={opt}
                                    >{$manifestText(
                                      workspace.activeManifest()?.id,
                                      "variant",
                                      definition.key,
                                      variant.label,
                                    )}: {$manifestText(
                                      workspace.activeManifest()?.id,
                                      "option",
                                      definition.key + "/" + opt,
                                      opt,
                                    )}</option
                                  >{/each}
                              {/each}</select
                            >{:else}<input
                              type="text"
                              aria-required={Boolean(definition.required)}
                              value={fieldInputValue(definition, loc.fields[definition.key])}
                              placeholder={$messages.inspector.addField(inspector.fieldLabel(definition))}
                              oninput={(event) => loc.updateField(definition, event)} />{/if}
                        </label>{/if}{/each}
                  </section>
                {/if}
                {#if inspector.hasCalendarEditorSection()}
                  <section class="inspector-section inspector-section-plain">
                    <CalendarEditor
                      bind:this={loc.calendarEditor}
                      askLeave={(canSave) =>
                        draftLeaveDialog({
                          title: $ui("Unsaved changes · {0}", $ui("Configure calendar")),
                          message: $ui("Discarding restores the saved calendar configuration."),
                          discardLabel: $ui("Discard changes"),
                          saveLabel: canSave ? $ui("Save") : undefined,
                        })}
                      context={workspace.contextFor("timeline")}
                      entityId={inspectedEntity.id as UUID}
                      onsaved={(definition) => {
                        if (loc.selected) {
                          calendarCache.setDefinition(loc.selected.id, definition);
                          inspector.syncCalendarCacheState();
                        }
                      }}
                      onOpenEra={(eraId) => {
                        const entity = entities.find((candidate) => candidate.id === eraId);
                        if (entity) void loc.selectEntity(entity);
                      }}
                      onEraCreated={(created) => {
                        void entityActions.refreshAfterEntityMutation({ entityId: created.id }).then(() =>
                          loc.selectEntity({
                            id: created.id,
                            name: created.name,
                            entity_type: created.type,
                            deleted: created.deleted,
                            created_at: created.createdAt,
                            updated_at: created.updatedAt,
                            revision: created.revision,
                          }),
                        );
                      }} />
                  </section>
                {/if}
              </InspectorSection>
            {/if}
          {/snippet}
          {#snippet fieldsRelationships()}
            <div class="fields-tab">
              {#snippet inspectorRelationshipField(definition: FieldDefinition)}<section
                  class="inspector-section inspector-section-plain relationship-field-section">
                  <RelationshipPicker
                    field={definition}
                    label={inspector.fieldLabel(definition)}
                    blocked={!!projectDiagnostics.length}
                    search={inspector.searchEntitiesPaged(definition)}
                    resolveSelected={inspector.resolveSelectedEntities}
                    selectedIds={inspector.selectedRelationshipIds(definition)}
                    hideChips
                    onChange={(ids) => loc.updateRelationshipField(definition, ids)}
                    onCreate={definition.relationshipType === "family_member_of"
                      ? (name) => inspector.createRelationshipTarget(definition, name)
                      : undefined}>
                    {#snippet links(busy)}
                      {#if loc.relationshipsForDefinition(definition).length > 0}<div
                          class="relationship-detail-list"
                          aria-label={$ui("{0} details", inspector.fieldLabel(definition))}>
                          {#each loc.relationshipsForDefinition(definition) as relationship (relationship.id)}
                            {@const relDefinition = inspector.definitionForRelationship(relationship) ?? definition}
                            {@const summary = inspector.relationshipMetadataSummary(relationship, relDefinition)}
                            {@const otherId = inspector.relationshipOtherId(definition, relationship)}
                            {@const type =
                              loc.referenceEntities.find((entry) => entry.id === otherId)?.entity_type ?? null}
                            {@const glyph = workspace.iconForEntityType(type)}
                            <div class="relationship-detail-row">
                              <button
                                type="button"
                                class="relationship-detail-copy related-item-trigger"
                                data-entity-id={inspector.relationshipOtherId(definition, relationship)}
                                aria-label={$ui(
                                  "Preview {0}",
                                  inspector.relationshipTargetName(relationship, definition),
                                )}>
                                <EntityGlyph
                                  icon={glyph.icon}
                                  iconColor={glyph.iconColor}
                                  pluginId={glyph.pluginId}
                                  size={18}
                                  box={24} />
                                <strong>{inspector.relationshipRowTitle(relationship, definition)}</strong>
                                <small
                                  >{workspace.entityTypeLabel(type)}{#if summary}
                                    · {summary}{/if}</small>
                              </button>
                              <div class="relationship-detail-actions">
                                {#if relDefinition.metadataFields?.length}
                                  <button
                                    class="relationship-details-button"
                                    disabled={busy}
                                    type="button"
                                    aria-label={$ui(
                                      "Edit details for {0} to {1}",
                                      inspector.fieldLabel(definition),
                                      inspector.relationshipTargetName(relationship, definition),
                                    )}
                                    onclick={(event) => {
                                      event.currentTarget.focus();
                                      inspector.openRelationshipMetadata(relationship);
                                    }}>{$ui("Edit details")}</button>
                                {/if}
                                <button
                                  class="relationship-remove-button"
                                  disabled={busy}
                                  type="button"
                                  aria-label={$ui(
                                    "Unlink {0} from {1}",
                                    inspector.relationshipTargetName(relationship, definition),
                                    inspector.fieldLabel(definition),
                                  )}
                                  onclick={() => void inspector.confirmRemoveRelationship(definition, relationship)}
                                  >{$ui("Unlink")}</button>
                              </div>
                            </div>
                          {/each}
                        </div>{/if}
                    {/snippet}
                  </RelationshipPicker>
                </section>{/snippet}
              {#each inspector.groupedInspectorRelationships() as group (`${inspectedEntity?.id ?? ""}:${group.moduleId}`)}
                {@const groupCount = inspector.relationshipGroupLinkCount(group.fields)}
                <InspectorSection
                  title={$manifestText(group.moduleId, "module", group.moduleId, group.moduleName)}
                  preview={group.fields
                    .slice(0, 3)
                    .map((field) => field.label)
                    .join(", ") + (group.fields.length > 3 ? ` +${group.fields.length - 3}` : "")}
                  count={groupCount}
                  open={groupCount > 0}
                  sticky>
                  {#each group.fields as definition (definition.key)}{@render inspectorRelationshipField(
                      definition,
                    )}{/each}
                </InspectorSection>
              {/each}
            </div>
          {/snippet}
          {#snippet fieldsProfile()}
            <div class="fields-tab">
              {#if loc.selected && inspector.canEditLoreProfile(loc.selected.entity_type) && projectInfo?.root}
                <ProfileEditor
                  search={inspector.searchEntitiesPaged()}
                  projectId={projectInfo.root}
                  entityId={loc.selected.id}
                  entityName={loc.selected.name}
                  entityType={loc.selected.entity_type}
                  entityTypeOptions={inspector.loreProfileEntityTypeOptions()}
                  bind:open={loc.profileEditorOpen} />
              {/if}
              {#if loc.selected && inspector.isTimelineEventEntity(loc.selected.entity_type) && projectInfo?.root}
                <section class="inspector-section inspector-section-plain">
                  <h3>{$ui("Profile Changes")}</h3>
                  <ProfileEventChanges
                    bind:this={profileChanges}
                    projectId={projectInfo.root}
                    eventId={loc.selected.id}
                    eventDate={loc.fields.startsAt}
                    ownerTypes={inspector.loreProfileOwnerTypes()}
                    search={inspector.searchEntitiesPaged()} />
                </section>
              {/if}
            </div>
          {/snippet}
          {#snippet fieldsAssets()}
            <div class="fields-tab">
              <section class="inspector-section inspector-section-plain">
                <div class="section-title">
                  <h3>{$messages.inspector.attachedFiles}</h3>
                  <span>{loc.assets.length}</span>
                </div>
                <button class="drop-zone" type="button" onclick={loc.attachAsset}
                  ><span><Plus size={16} strokeWidth={1.8} aria-hidden="true" /></span><strong
                    >{$messages.inspector.attachFile}</strong
                  ><small>{$messages.inspector.copiedToProject}</small></button
                >{#each loc.assets as asset (asset.id)}<button
                    type="button"
                    class:asset-main={asset.role === "profile"}
                    class="asset-row asset-row-button"
                    onclick={() => loc.openAssetDialog(asset)}
                    disabled={loc.assetBusyId === asset.id}
                    aria-label={$ui("Edit {0}", asset.filename)}>
                    <span class="asset-icon" aria-hidden="true">{asset.role === "profile" ? "◆" : "□"}</span>
                    <div class="asset-details">
                      <strong>{asset.filename}</strong><small
                        >{$ui(
                          "{0} KB · {1} · {2}",
                          Math.max(1, Math.round(asset.size / 1024)),
                          asset.reference_scope === "project" ? $ui("Project references allowed") : $ui("Entity only"),
                          asset.mime_type,
                        )}</small
                      >{#if asset.role === "profile"}<span class="asset-role">{$messages.inspector.mainFile}</span>{/if}
                    </div>
                    <span class="asset-row-edit-hint" aria-hidden="true">{$ui("Edit →")}</span>
                  </button>{/each}
              </section>
            </div>
          {/snippet}
          {#snippet fieldsBacklinks()}
            <div class="fields-tab">
              <div class="section-title">
                <h3>{$messages.inspector.backlinks}</h3>
                {#if loc.documentBacklinks}<span
                    >{inspector.backlinkRelationships().length + loc.documentBacklinks.length}</span
                  >{/if}
              </div>
              {#if loc.documentBacklinksError}
                <p role="alert">{$nativeErrorText(loc.documentBacklinksError)}</p>
              {:else if !loc.documentBacklinks}
                <p role="status">{$ui("Loading…")}</p>
              {/if}
              {#if inspector.backlinkRelationships().length === 0 && loc.documentBacklinks?.length === 0}<p
                  class="inspector-group-empty">
                  {$messages.inspector.noBacklinks}
                </p>{:else}<div
                  class="relationship-detail-list backlink-list"
                  aria-label={$messages.inspector.backlinks}>
                  {#each loc.documentBacklinks ?? [] as source (source.id)}
                    <div class="relationship-detail-row">
                      <button
                        type="button"
                        class="relationship-detail-copy related-item-trigger"
                        data-entity-id={source.id}
                        aria-label={$ui("Preview {0}", source.name)}>
                        <strong>{source.name}</strong><small
                          >{workspace.entityTypeLabel(source.entity_type)} · {$ui("Document link")}</small>
                      </button>
                    </div>
                  {/each}
                  {#each inspector.backlinkRelationships() as relationship (relationship.id)}<div
                      class="relationship-detail-row">
                      <button
                        type="button"
                        class="relationship-detail-copy related-item-trigger"
                        data-entity-id={relationship.source_id}
                        aria-label={$ui("Preview {0}", inspector.relationshipSourceName(relationship))}>
                        <strong>{inspector.relationshipSourceName(relationship)}</strong><small
                          >{workspace.entityTypeLabel(
                            entities.find((entity) => entity.id === relationship.source_id)?.entity_type ?? null,
                          )} · {$schemaLabels.relationship(relationship.relationship_type)}</small>
                      </button>
                    </div>{/each}
                </div>{/if}
            </div>
          {/snippet}
          {#snippet fieldsMaps()}
            <div class="fields-tab">
              <section
                class="inspector-section inspector-section-plain map-contribution"
                aria-label={$ui("Maps contribution")}>
                <div class="section-title">
                  <h3>{$messages.inspector.maps}</h3>
                  <span>{loc.mapLocations.filter((item) => item.resolution !== "unresolved").length}</span>
                </div>
                {#if loc.mapLocations.length === 0}<p class="inspector-group-empty">
                    {$ui("No map links yet.")}
                  </p>{:else}{#each loc.mapLocations as location (location.id)}<div class="map-location-row">
                      <div>
                        <strong>{location.label || location.role}</strong><small
                          >{location.role} · {location.mapName ||
                            $ui("Unavailable map")}{#if location.resolution === "unresolved"}
                            · <span class="map-unresolved-badge">{$ui("Unresolved")}</span>{/if}</small>
                      </div>
                      <div>
                        {#if location.resolution === "unresolved"}<span
                            class="map-unresolved-note"
                            title={$ui("The map feature this link pointed to was removed or renumbered.")}
                            >{$ui("Feature missing")}</span
                          >{:else}<button
                            class="quiet-button"
                            type="button"
                            onclick={() => void loc.openMapLocation(location)}>{$ui("Show on map")}</button
                          >{/if}<button
                          class="quiet-button"
                          type="button"
                          onclick={() => void inspector.editMapLocation(location)}>{$messages.workspace.edit}</button
                        ><button
                          class="quiet-button"
                          type="button"
                          onclick={() => void inspector.rebindMapLocation(location)}>{$ui("Rebind")}</button
                        ><button
                          class="quiet-button"
                          type="button"
                          onclick={() => void inspector.unlinkMapLocation(location)}>{$ui("Unlink")}</button>
                      </div>
                    </div>{/each}{/if}
              </section>
            </div>
          {/snippet}
          {#if loc.layout.inspector}<InspectorPane
              loading={loc.selectedLoading}
              error={loc.selectedLoadError}
              onDismiss={loc.layout.covered ? dismissPanel : undefined}
              bind:element={loc.inspectorPaneElement}
              children={inspectorBody}
              onRetry={() => void loc.reloadSelectedFromDisk()} />{/if}
          {#if loc.fieldsDialogOpen}
            <EntityFieldsDialog
              entities={loc.referenceEntities}
              isMac={workspace.isMac()}
              onOpenEntity={navigation.openEntityWithIntent}
              title={inspectedEntity.name}
              subtitle={workspace.entityTypeLabel(inspectedEntity.entity_type)}
              tabs={inspector.entityFieldsTabs()}
              bind:activeTab={loc.fieldsDialogTab}
              relationships={fieldsRelationships}
              profile={fieldsProfile}
              beforeLeaveProfile={profileChanges ? () => profileChanges!.canLeave() : undefined}
              assets={fieldsAssets}
              maps={fieldsMaps}
              backlinks={fieldsBacklinks}
              onClose={() => (loc.fieldsDialogOpen = false)} />
          {/if}
        {:else if loc.layout.inspector && workspace.workbenchSupportsInspector()}
          <InspectorPane bind:element={loc.inspectorPaneElement} empty />
        {/if}
      </section>
    {/if}
  {/if}
</div>

<style>
.location-view {
  min-width: 0;
  container: workbench / inline-size;
}
/* Continue the app-main flex column through the panel so plugin bounds follow the available height. */
.location-view.fill-surface {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
}

.projection-sandbox-shell {
  display: flex;
  min-width: 0;
  min-height: 0;
  height: 100%;
  flex: 1 1 auto;
  flex-direction: column;
  overflow: hidden;
}
.welcome {
  --launcher-art: url("/hero.png");
  --launcher-fade: color-mix(in srgb, var(--canvas) 92%, transparent) 330px, transparent 560px;
  min-height: 100vh;
  display: flex;
  align-items: center;
  padding: 48px clamp(38px, 6.5vw, 96px);
  background:
    linear-gradient(
      90deg,
      var(--canvas),
      color-mix(in srgb, var(--canvas) 92%, transparent) max(31%, 390px),
      transparent max(58%, 610px)
    ),
    var(--launcher-art) center / cover no-repeat;
}
:global(:root[data-theme="dark"]) .welcome {
  --launcher-art: url("/hero-dark.png");
  --launcher-fade: color-mix(in srgb, var(--canvas) 85%, transparent) 15rem, transparent 28.125rem;
}
.welcome-copy {
  width: min(100%, 320px);
  overflow-wrap: anywhere;
}
.overline,
.panel-kicker {
  display: block;
  color: var(--accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.18em;
}
.welcome h1 {
  margin: 0 0 14px;
  color: var(--ink);
  font: 500 3.125rem/1.15 var(--font-display);
  letter-spacing: -0.04em;
}
.welcome p {
  max-width: 300px;
  margin: 0;
  color: var(--secondary-ink);
  font-size: 1rem;
  line-height: 1.6;
}
.example {
  max-width: 300px;
  margin-top: 34px;
  padding-top: 12px;
  border-top: 1px solid var(--line-strong);
}
.example button {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 0;
  border: none;
  min-height: var(--control-min-height);
  background: transparent;
  color: var(--link-ink);
  text-align: start;
  font: 650 0.9375rem/1.4 var(--font-body);
  cursor: pointer;
}
.example button:hover {
  text-decoration: underline;
}
.example p {
  padding-inline-start: 29px;
  font-size: 0.8125rem;
}
.workspace-grid.language-surface,
.workspace-grid.writing-surface {
  flex: 1 1 auto;
  min-height: 0;
  grid-template-rows: minmax(0, 1fr);
  padding-bottom: 0;
}
.workspace-grid.language-surface :global(.collection-panel),
.workspace-grid.writing-surface :global(.editor-panel:not(.editor-fullscreen)),
.workspace-grid.writing-surface :global(.collection-panel),
.workspace-grid.writing-surface :global(.inspector-panel) {
  min-height: 0;
  border-bottom: 0;
  border-bottom-right-radius: 0;
  border-bottom-left-radius: 0;
}
.workspace-grid.writing-surface :global(.editor-panel:not(.editor-fullscreen)) {
  overflow: auto;
}
.language-mount,
.writing-mount {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
}
/* The Writing content column: the shell's notices sit in flow above the slot, so the slot shrinks to them. */
.writing-content {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
}
.writing-notices {
  display: grid;
  flex: 0 0 auto;
  gap: 6px;
  margin: 12px 16px 0;
}
.writing-notices .project-diagnostics {
  margin: 0;
}
.writing-notice {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid var(--theme-warning-border, #e5d4ba);
  border-radius: 9px;
  background: var(--warning-bg);
  color: var(--theme-warning-text, #765a39);
  font-size: 12px;
}
.writing-notice span {
  min-width: 0;
  flex: 1;
  overflow-wrap: anywhere;
}
.writing-notice button {
  border: 0;
  background: none;
  color: inherit;
  cursor: pointer;
  font-size: 17px;
}
.workbench-pane-toggles {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.workbench-pane-toggles > button {
  display: grid;
  place-items: center;
  width: var(--control-min-height);
  height: var(--control-min-height);
  padding: 0;
  border: 1px solid var(--control-border);
  border-radius: 6px;
  background: transparent;
  color: var(--ink-soft);
  cursor: pointer;
}
.workbench-pane-toggles button:disabled {
  cursor: default;
  opacity: 0.6;
}
.workbench-pane-toggles button:where(:hover:not(:disabled)) {
  background: var(--surface-muted);
  color: var(--ink);
}
.workbench-pane-toggles > button:is([aria-expanded="true"], [aria-pressed="true"]) {
  border-color: var(--action-bg);
  background: var(--action-bg);
  color: var(--action-ink);
}
.workbench-pane-toggles button:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 2px;
}
.layout-choices {
  position: absolute;
  top: calc(100% + 6px);
  right: -64px;
  z-index: 12;
  display: grid;
  width: 158px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}
.layout-choices button {
  border: 0;
  border-radius: 6px;
  padding: 8px;
  background: transparent;
  color: var(--ink);
  text-align: start;
  font-size: 12px;
  cursor: pointer;
}
.workspace-view-fallback {
  padding: 8px 40px;
  border-bottom: 1px solid var(--line);
}
.workspace-grid {
  --pane-radius: 4px;
  --pane-shadow: none;
  display: grid;
  position: relative;
  gap: 4px;
  padding: 0 40px 40px;
}
/* Keep editor state and native mount bounds while a panel occupies the track. */
.workspace-grid.covered > .writing-content,
.workspace-grid.covered > .language-mount,
.workspace-grid.covered > :global(.editor-panel) {
  position: absolute;
  inset: 0;
  min-height: 0;
  overflow: hidden;
  visibility: hidden;
  pointer-events: none;
}
.workspace-grid.map-surface-expanded {
  display: grid;
  min-height: 0;
  flex: 1 1 auto;
  grid-template-columns: minmax(0, 1fr);
  gap: 0;
  padding: 8px 10px 10px;
  align-items: stretch;
}
.workspace-grid.map-surface-expanded .map-editor-shell,
.workspace-grid.map-surface-expanded .map-surface {
  min-height: 0;
  height: 100%;
}
@container workbench (max-width: 1180px) {
  .workspace-grid.map-surface-expanded {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    padding: 8px 10px 10px;
  }
}
@container workbench (max-width: 760px) {
  .workspace-grid.map-surface-expanded {
    padding: 6px 8px 8px;
  }
}
.project-diagnostics {
  display: grid;
  gap: 5px;
  margin: 0 25px 14px;
  padding: 12px 14px;
  border: 1px solid var(--theme-warning-border, #e2b48c);
  border-radius: 9px;
  background: var(--theme-warning-bg, #fff5e9);
  color: var(--theme-warning-text, #765a39);
  font-size: 11px;
}
.editor-title .panel-kicker {
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-weight: 600;
  letter-spacing: 0.035em;
  overflow-wrap: anywhere;
  text-transform: uppercase;
}
.editor-header {
  min-height: 58px;
}
.editor-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 30px;
  margin-top: 5px;
}
.editor-title-icon {
  flex: none;
  display: inline-grid;
  place-items: center;
  width: 30px;
  height: 30px;
  margin: 0;
  padding: 0;
  line-height: 0;
}
.open-map {
  margin-top: 8px;
  max-width: 100%;
  overflow-wrap: anywhere;
}
.conflict-workbench-actions {
  width: min(560px, 100%);
}
.conflict-compare {
  margin: 8px 0 10px;
  padding: 8px 10px;
  border: 1px solid var(--theme-warning-border, #ead7c2);
  border-radius: 7px;
  background: var(--theme-warning-bg, #fffaf3);
}
.conflict-compare summary {
  cursor: pointer;
  font-size: 11px;
  font-weight: 700;
}
.conflict-compare pre {
  max-height: 180px;
  margin: 8px 0 0;
  overflow: auto;
  white-space: pre-wrap;
  font:
    11px/1.5 ui-monospace,
    monospace;
}
.conflict-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.map-editor-shell {
  display: flex;
  min-height: 0;
  flex: 1 1 auto;
  flex-direction: column;
}
.map-surface {
  position: relative;
  display: flex;
  width: 100%;
  min-height: 0;
  flex: 1 1 auto;
}
.map-surface :global(.native-vector-editor),
.map-surface :global(.generator) {
  width: 100%;
  height: 100%;
  min-height: 0;
}
.map-editor-notices {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  padding: 8px 18px;
  border-bottom: 1px solid var(--line);
  background: var(--surface);
}
.map-conflict-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 18px;
  border-bottom: 1px solid var(--theme-warning-border, #e2b48c);
  background: var(--theme-warning-bg, #fff5e9);
  color: var(--theme-warning-text, #765a39);
}
.map-conflict-copy strong {
  font-size: 12px;
}
.map-conflict-copy p {
  margin: 4px 0 0;
  font-size: 11px;
  line-height: 1.5;
}
.map-conflict-copy code {
  display: block;
  margin-top: 6px;
  font:
    11px ui-monospace,
    monospace;
}
.map-conflict-actions {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 6px;
}
.ai-rewrite-modal-backdrop {
  position: fixed;
  z-index: 80;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(34, 31, 26, 0.42);
  overscroll-behavior: contain;
}
.ai-rewrite-panel {
  display: grid;
  width: min(760px, 100%);
  max-height: min(82vh, 760px);
  gap: 12px;
  overflow: auto;
  padding: 14px;
  border: 1px solid var(--theme-warning-border, #d8c3a5);
  border-radius: 10px;
  background: var(--warning-bg);
  box-shadow: 0 24px 70px rgba(34, 31, 26, 0.24);
  overscroll-behavior: contain;
}
.ai-rewrite-heading,
.ai-rewrite-actions {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 10px;
}
.ai-retry-button {
  border-color: var(--theme-warning-border, #c9b486);
  background: var(--theme-warning-bg, #fffaf1);
  color: var(--theme-warning-text, #795a2e);
}
.ai-retry-button:hover {
  border-color: var(--theme-warning-border, #ae8e57);
  background: var(--theme-warning-bg, #fff4df);
  color: var(--theme-warning-text, #63471f);
}
.ai-discard-button {
  border-color: var(--theme-danger-border, #d8b2a8);
  background: var(--theme-danger-bg, #fff8f6);
  color: var(--danger);
}
.ai-discard-button:hover {
  border-color: var(--theme-danger-border, #bd8276);
  background: var(--theme-danger-bg, #fff0ec);
  color: var(--theme-danger-text, #813d32);
}
.ai-rewrite-heading strong {
  display: block;
  margin-top: 4px;
  color: var(--ink);
  font-size: 14px;
}
.ai-instruction {
  display: grid;
  gap: 5px;
  color: var(--ink-soft);
  font-size: 11px;
  font-weight: 700;
}
.ai-instruction textarea {
  width: 100%;
  resize: vertical;
  padding: 9px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface);
  color: var(--ink);
  font: 12px/1.45 var(--font-body);
}
@container workbench (max-width: 620px) {
  .ai-rewrite-modal-backdrop {
    align-items: end;
    padding: 10px;
  }
  .ai-rewrite-panel {
    max-height: 90vh;
  }
}
@container workbench (max-width: 760px) {
  .map-conflict-banner {
    align-items: flex-start;
    flex-direction: column;
  }
}
.editor-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 14px;
  color: var(--ink-faint);
  font-size: 11px;
}
.disabled-icon {
  display: grid;
  place-items: center;
  width: 52px;
  height: 52px;
  border-radius: 16px;
  background: var(--accent-dark);
  color: var(--on-accent);
  font-size: 23px;
}
.inspector-ai-fill {
  padding: 12px 16px;
  border-bottom: 1px solid var(--line);
  background: var(--warning-bg);
}
.inspector-ai-fill-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.inspector-ai-fill-heading strong {
  color: var(--ink);
  font-size: 11px;
}
.inspector-ai-fill p {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 10px;
  line-height: 1.45;
}
.inspector-ai-suggestion {
  display: grid;
  gap: 8px;
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--theme-warning-border, #ead7c2);
}
.inspector-ai-suggestion strong,
.inspector-ai-suggestion span {
  display: block;
}
.inspector-ai-suggestion strong {
  color: var(--ink-soft);
  font-size: 10px;
}
.inspector-ai-suggestion-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.inspector-ai-suggestion-heading strong {
  min-width: 0;
}
.inspector-ai-suggestion span {
  margin-top: 0;
  color: var(--ink);
  font-size: 11px;
  line-height: 1.45;
}
.inspector-ai-confidence {
  all: unset;
  box-sizing: border-box;
  position: relative;
  width: max-content;
  min-width: 0;
  max-width: 100%;
  height: 20px;
  min-height: 20px;
  max-height: 20px;
  margin-top: 4px;
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  padding: 3px 7px;
  border: 1px solid currentColor;
  border-radius: 999px;
  font: 700 9px/1 var(--font-body);
  font-size: 9px !important;
  line-height: 1 !important;
  white-space: nowrap;
  cursor: help;
}
.confidence-high {
  color: var(--theme-success-text, #46704d) !important;
  background: var(--theme-success-bg, #f1f8f1);
}
.confidence-medium {
  color: var(--theme-warning-text, #9a702f) !important;
  background: var(--theme-warning-bg, #fff8e8);
}
.confidence-low,
.confidence-unknown {
  color: var(--danger) !important;
  background: var(--theme-danger-bg, #fff3f0);
}
.inspector-ai-suggestion .inspector-ai-reasoning {
  position: absolute;
  z-index: 5;
  bottom: calc(100% + 7px);
  right: 0;
  display: none;
  width: min(280px, 70vw);
  height: auto;
  max-height: none;
  margin-top: 0;
  padding: 8px 9px;
  border: 1px solid var(--line-strong);
  border-radius: 7px;
  background: var(--ink);
  color: var(--surface) !important;
  font-size: 10px !important;
  font-weight: 400;
  line-height: 1.45;
  white-space: normal;
  overflow-wrap: anywhere;
  box-shadow: 0 6px 18px rgba(48, 44, 38, 0.18);
}
.inspector-ai-confidence:hover .inspector-ai-reasoning,
.inspector-ai-confidence:focus-visible .inspector-ai-reasoning {
  display: block;
}
.inspector-ai-suggestion > div:last-child {
  display: flex;
  gap: 6px;
}
.inspector-ai-fill-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  margin-top: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--theme-warning-border, #ead7c2);
}
.inspector-ai-suggestion .quiet-button:last-child {
  border-color: var(--theme-danger-border, #d8b2a8);
  background: var(--theme-danger-bg, #fff8f6);
  color: var(--danger);
}
.inspector-ai-suggestion .quiet-button:last-child:hover {
  border-color: var(--theme-danger-border, #bd8276);
  background: var(--theme-danger-bg, #fff0ec);
  color: var(--theme-danger-text, #813d32);
}
.chronology-warning {
  margin: 0;
  color: var(--theme-warning-text, #55351f);
  font-size: 12px;
  line-height: 1.45;
}
.inspector-section {
  padding: 18px 16px;
  border-bottom: 1px solid var(--line);
}
.inspector-section.inspector-section-plain {
  padding: 9px 0 0;
  border-bottom: 0;
}
.fields-tab {
  width: 100%;
  max-width: 640px;
  margin: 0 auto;
  padding: 14px 0 8px;
}
.fields-tab :global(.inspector-group) {
  margin: 0 0 4px;
  border-bottom: 1px solid var(--line);
}
.fields-tab :global(.inspector-group:last-child) {
  margin-bottom: 0;
  border-bottom: 0;
}
.fields-tab :global(.inspector-group summary strong) {
  font: var(--type-control);
  letter-spacing: normal;
  text-transform: none;
  color: var(--secondary-ink);
}
.fields-tab .inspector-group-empty {
  margin: 12px 0;
  color: var(--secondary-ink);
  font: var(--type-row);
  text-align: start;
}
.fields-tab .section-title {
  padding: 8px 0;
}
.fields-tab .section-title h3 {
  font: var(--type-control);
  text-transform: none;
  letter-spacing: normal;
}
.fields-tab .section-title span {
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
@container workbench (max-width: 640px) {
  .fields-tab {
    max-width: none;
  }
}
.inspector-section.inspector-section-plain + .inspector-section.inspector-section-plain {
  margin-top: 15px;
  padding-top: 15px;
  border-top: 1px solid var(--line);
}
.inspector-group-empty {
  margin: 8px 0 0;
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1.5;
}
.inspector-section h3,
.section-title h3 {
  margin: 0;
  color: var(--secondary-ink);
  font-size: 0.75rem;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  overflow-wrap: anywhere;
}
.property-field {
  display: block;
  margin-top: 14px;
}
.property-field span {
  display: block;
  margin-bottom: 4px;
  color: var(--secondary-ink);
  font: var(--type-secondary);
  overflow-wrap: anywhere;
}
.property-field small[role="alert"] {
  display: block;
  margin-top: 4px;
  color: var(--danger);
  font: var(--type-secondary);
}
.property-field b {
  margin-left: 3px;
  color: var(--ink);
}
.property-field input:not([type="checkbox"]),
.property-field select {
  box-sizing: border-box;
  width: 100%;
  min-height: var(--control-min-height);
  padding: 6px 9px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--canvas);
  color: var(--ink);
  font: var(--type-control);
  font-weight: 400;
}
.property-field select:not([multiple]) {
  appearance: none;
  -webkit-appearance: none;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%2377766d' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 8px center;
  padding-right: 26px;
  cursor: pointer;
}
.property-field select[multiple] {
  height: auto;
  min-height: 64px;
  padding: 6px 9px;
}
.property-field input:focus,
.property-field select:focus {
  border-color: var(--focus-ring-strong);
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 1px;
}
.section-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.section-title span {
  color: var(--ink-faint);
  font-size: 11px;
}
.relationship-detail-list {
  display: grid;
  gap: 6px;
}
.relationship-detail-row,
.relationship-detail-copy,
.relationship-detail-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  min-width: 0;
}
.relationship-detail-copy,
.relationship-detail-actions button {
  padding: 0;
  min-height: var(--control-min-height);
  border: 0;
  background: transparent;
  text-align: start;
  cursor: pointer;
  color: var(--ink);
  font: var(--type-control);
  overflow-wrap: anywhere;
}
.relationship-detail-copy {
  flex: 1 1 215px;
}
.relationship-detail-copy strong {
  font: var(--type-section);
}
.relationship-detail-copy small {
  font: var(--type-secondary);
  color: var(--secondary-ink);
}
.relationship-detail-actions {
  gap: 18px;
  margin-inline-start: auto;
}
.relationship-detail-actions .relationship-details-button {
  color: var(--link-ink);
}
.relationship-detail-actions .relationship-remove-button {
  color: var(--secondary-ink);
}
.relationship-detail-actions button:enabled:hover,
.relationship-detail-copy:hover strong {
  text-decoration: underline;
}
.relationship-detail-actions button:disabled {
  color: var(--unavailable-ink);
}
.asset-row strong,
.asset-row small {
  display: block;
}
.asset-row strong {
  font-size: 12px;
}
.asset-row small {
  margin-top: 3px;
  color: var(--ink-faint);
  font-size: 10px;
}
.drop-zone {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 10px;
  width: 100%;
  margin-top: 12px;
  padding: 14px 20px;
  border: 1px dashed var(--theme-warning-border, #d3c0a9);
  border-radius: 10px;
  background: var(--theme-warning-bg, #fcf8f1);
  color: var(--accent);
  text-align: center;
  cursor: pointer;
}
.drop-zone span {
  font-size: 16px;
  line-height: 1;
}
.drop-zone strong {
  color: var(--ink-soft);
  font-size: 11px;
  white-space: nowrap;
}
.drop-zone small {
  color: var(--ink-faint);
  font-size: 9px;
  white-space: nowrap;
}
.asset-row {
  display: flex;
  align-items: flex-start;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 10px;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
}
.asset-row-button {
  width: 100%;
  background: transparent;
  text-align: left;
  cursor: pointer;
  font: inherit;
}
.asset-row-button:hover {
  border-color: var(--line);
  background: var(--surface-muted);
}
.asset-row-button:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
.asset-row-button:focus-visible {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px rgba(180, 119, 63, 0.1);
  outline: none;
}
.asset-row.asset-main {
  border-color: var(--theme-warning-border, #d3c0a9);
  background: var(--theme-warning-bg, #fcf8f1);
}
.asset-details {
  min-width: 0;
  flex: 1;
}
.asset-role {
  display: inline-block;
  margin-top: 5px;
  padding: 2px 5px;
  border-radius: 999px;
  background: var(--theme-warning-bg, #ede2d2);
  color: var(--accent);
  font-size: 8px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.asset-row-edit-hint {
  align-self: center;
  color: var(--ink-faint);
  font-size: 10px;
  font-weight: 600;
}
.asset-icon {
  display: grid;
  place-items: center;
  width: 25px;
  height: 25px;
  border-radius: 6px;
  background: var(--theme-warning-bg, #ede9e0);
  color: var(--accent);
}
.map-location-row {
  display: grid;
  gap: 10px;
  margin-top: 12px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
}
.map-location-row > div:first-child {
  min-width: 0;
}
.map-location-row strong,
.map-location-row small {
  display: block;
  overflow-wrap: anywhere;
}
.map-location-row strong {
  color: var(--ink);
  font-size: 12px;
}
.map-location-row small {
  margin-top: 3px;
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1.5;
}
.map-location-row > div:last-child {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}
.map-location-row .quiet-button {
  padding: 7px 10px;
  font-size: 10px;
}
.map-unresolved-badge {
  color: var(--danger);
  font-weight: 700;
}
.map-unresolved-note {
  color: var(--danger);
  font-size: 9px;
}
.empty-workspace-state {
  display: grid;
  min-height: calc(100vh - var(--shell-topbar-height, 44px));
  place-content: center;
  justify-items: center;
  padding: 40px;
  text-align: center;
}
.empty-workspace-state h1 {
  margin: 12px 0 10px;
  font: 500 42px var(--font-display);
}
.empty-workspace-state p {
  max-width: 360px;
  margin: 0 0 24px;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.6;
}
@container workbench (max-width: 760px) {
  .welcome {
    align-items: flex-start;
    padding: 48px 24px;
    background:
      linear-gradient(var(--canvas), var(--launcher-fade)),
      var(--launcher-art) 62% center / cover no-repeat;
  }
  .welcome h1 {
    font-size: clamp(2rem, 8vw, 3rem);
  }
  .editor-footer {
    align-items: flex-end;
    gap: 10px;
  }
}
.search-announcement {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.filter-notice {
  font: var(--type-control);
  color: var(--secondary-ink);
}
.filter-notice button {
  min-height: var(--control-min-height);
  border: 0;
  padding: 4px;
  background: transparent;
  color: var(--ink);
  text-decoration: underline;
  cursor: pointer;
}
.collection-item.search-match,
.collection-search:has(> input:focus) {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 1px;
}
.collection-search {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 40px;
  margin: 0 10px 8px;
  padding: 0 2px 0 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--secondary-ink);
}
.collection-search span {
  flex: 0 0 auto;
  line-height: 1;
}
.collection-search > input {
  min-width: 0;
  min-height: var(--control-min-height);
  flex: 1;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font: var(--type-control);
}
.collection-search > input::placeholder,
.property-field input::placeholder {
  color: var(--secondary-ink);
  opacity: 1;
}
.filter-toggle {
  appearance: none;
  flex: 0 0 auto;
  display: grid;
  place-items: center;
  width: var(--control-min-height);
  height: var(--control-min-height);
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
}
.filter-toggle:hover,
.filter-toggle.active {
  background: var(--selection-bg);
  color: var(--link-ink);
}
.filter-toggle.active {
  box-shadow: inset 0 0 0 1px currentColor;
}
.filter-popover {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  right: 0;
  z-index: 100;
  display: grid;
  gap: 10px;
  max-height: min(420px, 50vh);
  overflow-y: auto;
  scroll-padding-block: 8px;
  padding: 12px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: var(--shadow-md, 0 4px 12px rgba(38, 42, 33, 0.12));
}
.filter-section {
  display: grid;
  min-width: 0;
  gap: 6px;
  margin: 0;
  padding: 4px 0 0;
  border: 0;
}
.filter-section legend {
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.filter-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 10px;
  align-items: center;
}
.filter-row label,
.filter-type-list label {
  display: flex;
  align-items: center;
  gap: 7px;
  min-height: var(--control-min-height);
  overflow-wrap: anywhere;
  color: var(--ink);
  font: var(--type-control);
  cursor: pointer;
}
.filter-type-list {
  display: grid;
  gap: 4px;
}
.sort-dir-toggle {
  appearance: none;
  display: grid;
  place-items: center;
  width: var(--control-min-height);
  height: var(--control-min-height);
  border: 1px solid var(--control-border);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink);
  font-size: 13px;
  cursor: pointer;
}
.sort-dir-toggle:hover {
  background: var(--selection-bg);
}
.collection-group-header {
  min-width: 0;
  min-height: var(--row-min-height);
  text-align: start;
  appearance: none;
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  margin: 4px 0 0;
  padding: 8px 6px;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  cursor: pointer;
}
.group-selection {
  color: var(--link-ink);
  font: var(--type-secondary);
}
.collection-group-header:hover {
  background: var(--canvas);
  border-radius: 6px;
}
.collection-group-header :global(.entity-glyph) {
  flex: 0 0 24px;
}
.collection-group-header strong {
  overflow-wrap: anywhere;
  font: var(--type-secondary);
  font-weight: 600;
  letter-spacing: 0.02em;
  text-transform: uppercase;
}
.collection-group-header small {
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-variant-numeric: tabular-nums;
}
.group-chevron {
  flex: 0 0 auto;
  width: 12px;
  color: var(--secondary-ink);
  font-size: 13px;
  line-height: 1;
  text-align: center;
}
.collection-group {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  align-content: start;
  gap: 2px;
}
.collection-group + .collection-group {
  margin-top: 6px;
}
.collection-loading,
.collection-error {
  margin: 10px 4px;
  padding: 10px 12px;
  color: var(--secondary-ink);
  font: var(--type-control);
}
.collection-error {
  border: 1px solid var(--theme-danger-border, #ecd7d0);
  border-radius: 8px;
  background: var(--theme-danger-bg, #fbefeb);
  color: var(--theme-danger-text, #9d4938);
}
.collection-pagination {
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  gap: 8px;
  padding: 9px 10px 10px;
  border-top: 1px solid var(--line);
  color: var(--secondary-ink);
  font: var(--type-secondary);
  text-align: center;
}
.collection-pagination button {
  padding: 6px 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink-soft);
  font: inherit;
  font-weight: 700;
  cursor: pointer;
}
.collection-pagination button:hover:not(:disabled) {
  border-color: var(--control-border);
  color: var(--ink);
}
.collection-pagination button:disabled {
  opacity: 0.45;
  cursor: default;
}
.collection-item {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  min-height: var(--row-min-height);
  padding-inline-start: min(30%, calc(var(--outline-depth, 0) * 16px));
  border-radius: 4px;
  color: var(--ink);
}
.collection-item-main {
  display: flex;
  min-width: 0;
  min-height: var(--row-min-height);
  flex: 1;
  align-self: stretch;
  align-items: center;
  gap: 8px;
  padding: 4px 6px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  text-align: start;
  cursor: pointer;
}
.collection-item-main:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: -2px;
}
.item-copy {
  display: grid;
  min-width: 0;
  gap: 2px;
  overflow-wrap: anywhere;
}
.item-copy strong {
  font: var(--type-row);
}
.item-copy small {
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
.collection-item:hover {
  background: var(--canvas);
}
.collection-item :global(.entity-glyph) {
  flex: 0 0 24px;
}
.flat-row .collection-item-main {
  padding-block: 8px;
}
.group-member {
  margin-inline-start: 8px;
}
.group-member .collection-item-main {
  padding-inline-start: 28px;
}
.collection-item.selected {
  background: var(--selection-bg);
  color: var(--link-ink);
  box-shadow: inset 3px 0 currentColor;
}
.collection-item.selected strong {
  font-weight: 700;
}
.collection-item.selected small {
  color: var(--ink);
}
@media (forced-colors: active) {
  .collection-item.selected {
    border-inline-start: 3px solid Highlight;
  }
}
.outline-toggle,
.outline-toggle-spacer {
  display: grid;
  width: 22px;
  height: 22px;
  flex-shrink: 0;
  place-items: center;
}
.outline-toggle {
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
}
.outline-toggle:hover,
.outline-toggle:focus-visible {
  color: var(--link-ink);
  background: var(--canvas);
}
.primary-button,
.quiet-button {
  transition:
    background 0.16s ease,
    color 0.16s ease,
    opacity 0.16s ease,
    transform 0.16s ease;
}
@container workbench (max-width: 1040px) {
  .workspace-grid {
    padding-inline: 28px;
  }
}

@container workbench (max-width: 760px) {
  .workspace-grid {
    gap: 12px;
    padding: 0 17px 25px;
  }
  .editor-header {
    min-height: 62px;
    gap: 10px;
  }
  .editor-footer {
    align-items: flex-start;
    flex-wrap: wrap;
  }
}

.map-reconcile-notice {
  min-width: 0;
  overflow: hidden;
  color: var(--theme-warning-text, #8a6a3b);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.map-unresolved-badge {
  display: inline-block;
  padding: 1px 6px;
  border-radius: 5px;
  background: var(--theme-danger-bg, #f7e6dd);
  color: var(--danger);
  font-weight: 700;
}
.map-unresolved-note {
  color: var(--danger);
  font-size: 10px;
  font-weight: 700;
  white-space: nowrap;
}

.host-view-back {
  margin: 24px 40px 0;
}
.map-provider-create {
  position: relative;
}
.map-provider-menu {
  position: absolute;
  z-index: 20;
  top: calc(100% + 6px);
  right: 0;
  display: grid;
  width: max-content;
  min-width: min(240px, 88cqi);
  max-width: min(320px, 88cqi);
  padding: 5px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.muted-note {
  color: var(--ink-faint);
  font-size: 10px;
}
</style>
