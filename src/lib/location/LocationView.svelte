<script lang="ts">
import { tick, untrack } from "svelte";
import { ui } from "$lib/i18n/ui";
import { messages } from "$lib/i18n";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { manifestText, schemaLabels } from "$lib/i18n/manifest-copy";
import type { LocationStore } from "$lib/location/location-store.svelte";
import { PROJECTION_SANDBOXES, type ProjectionSandboxKey } from "$lib/location/projection-sandboxes";
import {
  project,
  type Entity,
  type Relationship,
  type MapLocation,
  type ProjectModuleManifest,
  type ProjectInfo,
  type GitStatus,
  type PluginAdminEntry,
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
import CalendarEditor from "../../../packages/modules/timeline/src/CalendarEditor.svelte";
import { type CalendarDefinition } from "../../../packages/modules/timeline/src/calendar";
import HostView from "$lib/plugins/HostView.svelte";
import SandboxView from "$lib/plugins/SandboxView.svelte";
import { type WebviewInstanceRef, type WebviewMountPlan } from "$lib/plugins/webview-pool";
import { capabilityLabel, installedAtLabel, shortDigest } from "$lib/plugins/labels";
import MapCanvas from "$lib/maps/canvas/MapCanvas.svelte";
import NativeVectorMapEditor from "$lib/maps/native-vector/NativeVectorMapEditor.svelte";
import PhysicalMapEditor from "$lib/maps/physical/PhysicalMapEditor.svelte";
import WikiView from "$lib/lore/WikiView.svelte";
import ProjectHome from "$lib/shell/ProjectHome.svelte";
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
import WorkspaceTopbar from "$lib/layout/WorkspaceTopbar.svelte";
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
import { formatHouseMemberSummary } from "$lib/houses/fetch.ts";
import { treeHistoryKey, sameTreeSession, HOUSE_TYPE } from "$lib/houses/model.ts";
import { reversedDateRange } from "$lib/date";
import TreeSurface from "$lib/houses/TreeSurface.svelte";
import EntityAvatar from "$lib/EntityAvatar.svelte";
import EntityArchiveAction from "$lib/entity-lifecycle/EntityArchiveAction.svelte";
import EntityEmptyState from "$lib/entity-lifecycle/EntityEmptyState.svelte";
import EntityRowActions from "$lib/entity-lifecycle/EntityRowActions.svelte";
import MutationStatus from "$lib/entity-lifecycle/MutationStatus.svelte";
import {
  namesakeContext,
  type AsyncEntityOption,
  type AsyncEntitySearchFn,
} from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import { ENTITY_ACTIONS } from "$lib/entity-lifecycle/vocabulary.ts";
import {
  Pencil,
  Map as MapIcon,
  PanelLeft,
  PanelRight,
  LayoutGrid,
  Plus,
  Puzzle,
  ShieldCheck,
  X,
  Search,
  ChevronDown,
  ChevronRight,
  UsersRound,
  Sword,
  TreePine,
  CalendarRange,
  Network,
} from "@lucide/svelte";
import RichTextEditor from "$lib/editor/RichTextEditor.svelte";
import MarkdownArticle from "$lib/markdown/MarkdownArticle.svelte";
import { hasRemoteConsent } from "$lib/ai/remote";
import AiEvidenceInspector from "$lib/ai/AiEvidenceInspector.svelte";
import AiProposalPreview from "$lib/ai/AiProposalPreview.svelte";
import type { ProjectThemePack, ThemePackRef, ThemePreference } from "$lib/theme";
import { updatedDateLabel } from "$lib/date";
import { fieldInputValue, suggestionConfidenceLabel, suggestionConfidenceTone } from "$lib/fields/values";

import type { AiProviderSettings, InstalledVersionInfo, SchemaOverlayPreviewResult } from "$lib/project/types";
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
  updateChannelPreference: UpdateChannelPreference;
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
  adminBusy: boolean;
  pluginActionId: string | null;
  installing: boolean;
  installSummary: { id: string; version: string; signed: boolean; digest: string } | null;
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
    toggleCreateForm: () => void;
    openHouseTree: (entity: Entity) => Promise<void>;
  };
  webviews: {
    beginPooledWritingMount: (self: WebviewInstanceRef, mountKey: string) => WebviewMountPlan;
    prepareUnpooledMount: (self: WebviewInstanceRef) => WebviewMountPlan;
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
  extensionActions: {
    installFromPicker: () => Promise<void>;
    refreshPluginRegistry: () => Promise<void>;
    installFromCatalog: (entry: PluginCatalogEntry) => Promise<void>;
    previewUpgrade: (plugin: PluginAdminEntry, version: string) => Promise<void>;
    selectedUninstallableVersion: (plugin: PluginAdminEntry) => InstalledVersionInfo | null;
    confirmRollback: (plugin: PluginAdminEntry, version: string) => Promise<void>;
    confirmUninstall: (plugin: PluginAdminEntry, version: string) => Promise<void>;
    retryPlugin: (plugin: PluginAdminEntry) => Promise<void>;
    openDeleteData: (plugin: PluginAdminEntry) => Promise<void>;
    togglePluginEnabled: (plugin: PluginAdminEntry) => Promise<void>;
    reviewPluginCapabilities: (plugin: PluginAdminEntry) => Promise<void>;
  };
  administration: {
    closeAdministrationTab: () => void;
    beforeVisibleSettingsNavigate: (next: SettingsSection | null) => Promise<boolean>;
    beforeVisibleProjectNavigate: (next: ProjectSection | null) => Promise<boolean>;
    removeRecentProject: (root: string) => void;
    resolvedSwatchTokens: () => { accent: string; surface: string; canvas: string };
    themePackChoices: () => {
      pluginId: string;
      themeId: string;
      name: string;
      pluginName: string;
      accent: string;
      surface: string;
      canvas: string;
    }[];
    updateThemePreference: (preference: ThemePreference) => void;
    updateProjectThemePack: (next: ProjectThemePack) => Promise<void>;
    updateThemePack: (next: ThemePackRef | null) => void;
    updateUpdateChannelPreference: (preference: UpdateChannelPreference) => void;
    handleArchiveChanged: () => Promise<void>;
    openExternalImport: () => Promise<void>;
    seedExample: () => Promise<void>;
    rebuildSearchIndex: () => Promise<void>;
    importPortableCheckpoint: () => Promise<void>;
    createPortableBackup: () => Promise<string>;
    exportMarkdownProject: () => Promise<void>;
    createRecoveryBackup: () => Promise<string>;
    restoreRecoveryBackup: (path: string) => Promise<boolean>;
    restoreRecoveryCopy: (path: string) => Promise<string>;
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
    contextFor: (currentSection?: WorkspaceSection) => ModuleContext;
    workbenchSupportsInspector: () => boolean;
    workspaceGridStyle: () => string | undefined;
    sectionEntityTypes: () => string[];
    collectionResult: () => CollectionResult;
    manuscriptStructureMode: () => boolean;
    collectionIsEmpty: () => boolean;
    sectionLabel: () => string;
    createLabel: () => string;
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
  updateChannelPreference,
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
  adminBusy,
  pluginActionId,
  installing,
  installSummary,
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
const canvasHelpId = $props.id();
const physicalHelpId = canvasHelpId + "-physical";
let profileChanges = $state<ReturnType<typeof ProfileEventChanges>>();
const PROJECTION_ICONS: Record<ProjectionSandboxKey, typeof Network> = { lore: Network, timeline: CalendarRange };

function dismissMapConflict() {
  const mapId = loc.currentMapId();
  if (!mapId) return;
  loc.mapSaveStates[mapId] = { status: "clean", detail: null };
}

function mapConflictDetail(detail: unknown): { path?: string } {
  return typeof detail === "object" && detail !== null ? (detail as { path?: string }) : {};
}

let searching = $derived(Boolean(loc.collectionQuery.textSearch.trim()));
let noMatches = $derived(searching && !loc.collectionLoading && !loc.collectionError && !loc.collectionPage.total);
let firstEntry = $derived(
  !loc.selected &&
    !searching &&
    !loc.collectionQuery.excludedTypes.length &&
    !loc.collectionLoading &&
    !loc.collectionError &&
    workspace.collectionIsEmpty(),
);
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
  if (rowContext[entity.id]) return rowContext[entity.id];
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

function workspaceHeadingKicker() {
  return loc.section === "lore"
    ? $messages.workspace.worldBible
    : loc.section === "timeline"
      ? $ui("CHRONOLOGY")
      : loc.section === "maps"
        ? $ui("MAP ATLAS")
        : loc.section === "houses"
          ? $ui("HOUSES")
          : loc.section === "language"
            ? $ui("LANGUAGE WORKSHOP")
            : $ui("DRAFTING DESK");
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

function collectionKicker() {
  if (loc.section === "lore") return $messages.workspace.loreCollection;
  if (loc.section === "maps") return $ui("MAPS");
  if (loc.section === "houses") return $ui("HOUSES");
  if (loc.section === "language") return $ui("LANGUAGES");
  const tab = workspace.activeCollectionTab();
  if (loc.section === "timeline" && (tab?.id === "events" || !tab)) return $ui("TIMELINE");
  if (!tab) return $ui("ENTRIES");
  if (tab.id === "reference") return $ui("REFERENCE PAGES");
  return tab.label.toUpperCase();
}

function emptyEditorKicker() {
  if (loc.section === "lore") return $messages.workspace.loreEntry;
  if (loc.section === "maps") return $ui("MAP");
  if (loc.section === "houses") return $ui("HOUSE");
  const tab = workspace.activeCollectionTab();
  if (!tab) return $ui("ENTRY");
  if (tab.id === "events") return $ui("TIMELINE EVENT");
  if (tab.id === "calendars") return $ui("CALENDAR");
  if (tab.id === "manuscripts") return $ui("MANUSCRIPT");
  if (tab.id === "reference") return $ui("REFERENCE PAGE");
  return tab.label.toUpperCase();
}

let layoutButton = $state<HTMLButtonElement>();
let panelButton: HTMLButtonElement | undefined;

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

async function showPanel(pane: "collection" | "inspector", button: HTMLButtonElement) {
  loc.layoutMenuOpen = false;
  loc.togglePanel(pane);
  panelButton = button;
  button.focus();
  if (loc.openPanel !== pane) return;
  await tick();
  if (pane === "collection") loc.collectionPaneElement?.querySelector("input")?.focus();
  else loc.inspectorPaneElement?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
}

function handlePaneKey(event: KeyboardEvent) {
  if (event.key !== "Escape" || event.defaultPrevented || event.isComposing || loc.fieldsDialogOpen) return;
  // The editor handles its own search, formatting disclosure and full screen on window.
  if (event.target instanceof Element && event.target.closest(".editor-shell")) return;
  if (loc.filterOpen) {
    loc.filterOpen = false;
    loc.collectionPaneElement?.querySelector<HTMLElement>(".filter-toggle")?.focus();
  } else if (loc.layoutMenuOpen) {
    loc.layoutMenuOpen = false;
    layoutButton?.focus();
  } else if (loc.openPanel) {
    loc.openPanel = null;
    panelButton?.focus();
  } else if (loc.layoutMode && layoutButton?.isConnected) {
    chooseLayout(null);
  } else return;
  event.preventDefault();
  event.stopPropagation();
}

function observePanel(panel: HTMLElement) {
  const measure = () => loc.setPanelWidth(panel.getBoundingClientRect().width);
  untrack(measure);
  const observer = new ResizeObserver(measure);
  observer.observe(panel);

  // Handles and visibility toggles can resize the columns without resizing the panel.
  for (const pane of [loc.collectionPaneElement, loc.contentPaneElement, loc.inspectorPaneElement]) {
    if (pane) observer.observe(pane);
  }
  return () => observer.disconnect();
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
  class:fill-surface={Boolean(loc.sandboxView) || languagePaneShown || writingWebviewShown || loc.mapSurfaceOpen}>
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
      defaultSwatch={{
        accent: administration.resolvedSwatchTokens().accent,
        surface: administration.resolvedSwatchTokens().surface,
        canvas: administration.resolvedSwatchTokens().canvas,
      }}
      onThemePackChange={administration.updateThemePack}
      {updateChannelPreference}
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
      snapshotChangeCount={gitStatus?.canonical_changes.length ?? 0}
      snapshotRepository={gitStatus?.repository ?? false}
      snapshotBranch={gitStatus?.branch ?? null}
      {archivedCount}
      onClose={administration.closeAdministrationTab}
      onBeforeNavigate={administration.beforeVisibleProjectNavigate}
      onImportExternal={administration.openExternalImport}
      onExportMarkdown={administration.exportMarkdownProject}
      onPortableBackup={administration.createPortableBackup}
      onRecoveryBackup={administration.createRecoveryBackup}
      onRestoreRecoveryBackup={administration.restoreRecoveryBackup}
      onRestoreRecoveryCopy={administration.restoreRecoveryCopy}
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
        <div class="panel-hero">
          <div class="hero-icon">
            <Puzzle size={18} strokeWidth={1.8} aria-hidden="true" />
          </div>
          <div class="hero-copy">
            <span class="kicker">{$ui("EXTENSIONS")}</span>
            <strong>{$ui("Extensions")}</strong>
            <p>
              {$ui("Add and manage the tools that power this project. Installs, updates, and rollbacks are verified and reversible.")}
            </p>
          </div>
          <div class="hero-stats">
            <span class="stat-pill"
              ><Puzzle size={16} strokeWidth={1.8} aria-hidden="true" />
              {$ui("{0} installed", adminPlugins ? adminPlugins.length : 0)}</span>
            <span class="stat-pill"
              ><ShieldCheck size={16} strokeWidth={1.8} aria-hidden="true" />
              {$ui("{0} enabled", adminPlugins ? adminPlugins.filter((p) => p.enabled).length : 0)}</span>
          </div>
        </div>
        <div class="plugins-toolbar">
          <button
            type="button"
            class="primary-button"
            disabled={installing || adminBusy}
            onclick={() => void extensionActions.installFromPicker()}
            >{installing ? $ui("Installing…") : $ui("Install extension…")}</button>
          <button
            type="button"
            class="quiet-button"
            disabled={registryBusy || installing}
            onclick={() => void extensionActions.refreshPluginRegistry()}
            >{registryBusy ? $ui("Refreshing catalog…") : $ui("Refresh catalog")}</button>
          <span class="muted-note">{adminBusy ? $ui("Refreshing…") : ""}</span>
        </div>
        {#if registryError}
          <p class="plugin-muted">
            {$ui("Catalog unavailable. Local install still works. {0}", $nativeErrorText(registryError))}
          </p>
        {/if}
        {#if registryCatalog.length > 0}
          <div class="plugins-list">
            {#each registryCatalog as entry (entry.id + entry.version)}
              <article class="plugin-card">
                <header class="plugin-card-head">
                  <div class="plugin-card-title">
                    <strong>{$manifestText(entry.id, "module", entry.id, entry.name)}</strong><span class="plugin-id">{entry.id}</span>
                  </div>
                </header>
                <div class="plugin-card-meta">
                  <span>{$ui("v{0} · {1}", entry.version, entry.publisher)}</span>
                </div>
                <button
                  type="button"
                  class="quiet-button"
                  disabled={installing}
                  onclick={() => void extensionActions.installFromCatalog(entry)}>{$ui("Install from catalog")}</button>
              </article>
            {/each}
          </div>
        {/if}
        {#if installSummary}
          <div class="plugins-note">
            {$ui(
              "Installed {0} {1}{2}{3}.",
              installSummary.id,
              installSummary.version,
              installSummary.signed ? $ui(" (signed)") : $ui(" (unsigned)"),
              installSummary.digest ? ` · ${shortDigest(installSummary.digest)}` : "",
            )}
          </div>
        {/if}
        <div class="plugins-list">
          {#if adminPlugins === null}
            <p class="search-state">{$ui("Loading extensions…")}</p>
          {:else if adminPlugins.length === 0}
            <p class="search-state">{$ui("No extensions installed. Choose an extension package to get started.")}</p>
          {:else}
            {#each adminPlugins as plugin (plugin.id)}
              <article class="plugin-card">
                <header class="plugin-card-head">
                  <div class="plugin-card-title">
                    <strong>{$manifestText(plugin.id, "module", plugin.id, plugin.name)}</strong><span class="plugin-id">{plugin.id}</span>
                  </div>
                  <div class="plugin-badges">
                    <span class:badge-off={!plugin.enabled} class="plugin-badge"
                      >{plugin.enabled ? $ui("Enabled") : $ui("Disabled")}</span>
                    <span
                      class="plugin-badge"
                      title={plugin.distribution.management === "app"
                        ? $ui("This extension is included with Daena and managed by the application.")
                        : $ui("This extension was installed separately from the application.")}
                      >{plugin.distribution.origin === "bundled" ? $ui("Included with Daena") : $ui("Installed")}</span>
                    {#if plugin.stability === "beta"}<span
                        class="plugin-badge beta"
                        title={$ui("Beta release: this plugin is useful but may be unstable")}>{$ui("Beta · unstable")}</span
                      >{:else if plugin.stability === "experimental"}<span
                        class="plugin-badge experimental"
                        title={$ui("Experimental release: behavior may change")}>{$ui("Experimental")}</span
                      >{/if}
                    {#if plugin.lifecycle.failures > 0}<span
                        class="plugin-badge danger"
                        title={plugin.lifecycle.lastError ? $nativeErrorText(plugin.lifecycle.lastError) : ""}
                        >{$ui("{0} failure{1}", plugin.lifecycle.failures, plugin.lifecycle.failures === 1 ? "" : $ui("s"))}</span
                      >{/if}
                  </div>
                </header>
                <div class="plugin-card-meta">
                  <span>{$ui("v{0} · {1}", plugin.selectedVersion ?? plugin.version, plugin.publisher)}</span>
                </div>
                {#if !plugin.dependencyState.resolved}
                  <p class="plugin-warning">
                    {$ui(
                      "Dependency problem: {0}",
                      plugin.dependencyState.error
                        ? $nativeErrorText(plugin.dependencyState.error)
                        : $ui("could not resolve dependencies"),
                    )}
                  </p>
                {:else if plugin.dependencyState.order.length > 0}
                  <p class="plugin-muted">{$ui("Loads after: {0}", plugin.dependencyState.order.join(" → "))}</p>
                {/if}
                {#if plugin.lifecycle.lastError}
                  <p class="plugin-error" title={$nativeErrorText(plugin.lifecycle.lastError)}>
                    {$ui("Last failure: {0}", $nativeErrorText(plugin.lifecycle.lastError))}
                  </p>
                {/if}
                <div class="plugin-actions">
                  <button
                    type="button"
                    class:on={plugin.enabled}
                    class="plugin-toggle"
                    onclick={() => void extensionActions.togglePluginEnabled(plugin)}
                    disabled={adminBusy || pluginActionId !== null}
                    >{pluginActionId === plugin.id
                      ? $ui("Working…")
                      : plugin.enabled
                        ? $ui("Disable")
                        : $ui("Enable")}</button>
                  {#if plugin.enabled}<button
                      type="button"
                      class="quiet-button"
                      onclick={() => void extensionActions.reviewPluginCapabilities(plugin)}
                      disabled={adminBusy || pluginActionId !== null}>{$ui("Review capabilities")}</button
                    >{/if}
                  {#if extensionActions.selectedUninstallableVersion(plugin)}
                    <button
                      class="quiet-button"
                      onclick={() =>
                        extensionActions.confirmUninstall(
                          plugin,
                          extensionActions.selectedUninstallableVersion(plugin)!.version,
                        )}
                      disabled={adminBusy || plugin.enabled}
                      title={plugin.enabled
                        ? $ui("Disable the extension before uninstalling its selected code.")
                        : $ui("Remove the selected extension code while preserving project data.")}
                      >{plugin.enabled ? $ui("Disable to uninstall") : $ui("Uninstall code")}</button>
                  {/if}
                  {#if plugin.lifecycle.state === "quarantined"}<button
                      class="quiet-button"
                      onclick={() => extensionActions.retryPlugin(plugin)}
                      disabled={adminBusy}>{$messages.inspector.retry}</button
                    >{/if}
                  <button
                    class="quiet-button"
                    onclick={() => extensionActions.openDeleteData(plugin)}
                    disabled={adminBusy}>{$ui("Delete project data…")}</button>
                </div>
                {#if plugin.installedVersions.length > 0}
                  <div class="version-list">
                    {#each plugin.installedVersions as version (version.version)}
                      <div class="version-row">
                        <div class="version-copy">
                          <span class="version-name">
                            {$ui("v{0}", version.version)}
                            {#if version.isActiveCandidate}<span class="version-tag latest">{$ui("Latest")}</span>{/if}
                            {#if version.isSelected}<span class="version-tag selected">{$ui("Selected")}</span>{/if}
                            {#if version.bundled}<span class="version-tag bundled">{$ui("Bundled")}</span>{/if}
                            {#if version.signed}<span class="version-tag signed">{$ui("Signed")}</span
                              >{:else if !version.bundled}<span class="version-tag unsigned">{$ui("Unsigned")}</span>{/if}
                          </span>
                          <span class="version-detail"
                            >{version.publisher}{version.installedAt
                              ? $ui(" · installed {0}", installedAtLabel(version.installedAt))
                              : ""}{version.digest ? ` · ${shortDigest(version.digest)}` : ""}</span>
                        </div>
                        <div class="version-actions">
                          {#if version.isActiveCandidate && !version.isSelected}
                            <button
                              class="quiet-button"
                              onclick={() => extensionActions.previewUpgrade(plugin, version.version)}
                              disabled={adminBusy}>{$ui("Update to v{0}", version.version)}</button>
                          {/if}
                          {#if version.rollbackAvailable}
                            <button
                              class="quiet-button"
                              onclick={() => extensionActions.confirmRollback(plugin, version.version)}
                              disabled={adminBusy}>{$ui("Rollback")}</button>
                          {/if}
                          {#if !version.isSelected && plugin.distribution.canUninstall}
                            <button
                              class="quiet-button"
                              onclick={() => extensionActions.confirmUninstall(plugin, version.version)}
                              disabled={adminBusy}>{$ui("Uninstall code")}</button>
                          {/if}
                        </div>
                      </div>
                    {/each}
                  </div>
                {/if}
                <details class="plugin-details">
                  <summary>{$ui("Capabilities, namespaces, services & migrations")}</summary>
                  <p class="plugin-muted">{$ui("Kind: {0}", plugin.kind)}</p>
                  <p class="plugin-muted">{$ui("Compatibility: Host API {0}", plugin.hostApi)}</p>
                  <p class="plugin-muted">{$ui("Data format {0}", plugin.dataVersion)}</p>
                  <div class="plugin-details-grid">
                    <section class="plugin-detail-section">
                      <h4>{$ui("Capabilities")}</h4>
                      <ul class="plugin-detail-list">
                        {#each plugin.capabilities as capability}
                          {@const granted = plugin.grantedCapabilities.includes(capability)}
                          <li class:granted class="capability-row">
                            <span class="capability-name">{capabilityLabel(capability)}</span><span class="cap-mark"
                              >{granted ? "✓" : "—"}</span>
                          </li>
                        {/each}
                      </ul>
                    </section>
                    <section class="plugin-detail-section">
                      <h4>{$ui("Namespaces")}</h4>
                      <ul class="plugin-detail-list">
                        {#each plugin.namespaces as namespace}<li>{namespace}</li>{/each}
                      </ul>
                    </section>
                    <section class="plugin-detail-section">
                      <h4>{$ui("Services")}</h4>
                      <ul class="plugin-detail-list">
                        {#each plugin.services.provides as service}<li class="provides">
                            {$ui("provides")} <code>{service.name}@{service.major}</code>
                          </li>{/each}
                        {#each plugin.services.consumes as service}<li class="consumes">
                            {$ui("consumes")} <code>{service.name}@{service.major}</code>
                          </li>{/each}
                        {#if plugin.services.provides.length === 0 && plugin.services.consumes.length === 0}<li
                            class="muted-item">
                            {$ui("none")}
                          </li>{/if}
                      </ul>
                    </section>
                    <section class="plugin-detail-section">
                      <h4>{$ui("Events")}</h4>
                      <ul class="plugin-detail-list">
                        {#each plugin.events.publishes as event}<li class="provides">
                            {$ui("publishes")} <code>{event.name}@{event.version}</code>
                          </li>{/each}
                        {#each plugin.events.subscribes as event}<li class="consumes">
                            {$ui("subscribes")} <code>{event.name}@{event.version}</code>
                          </li>{/each}
                        {#if plugin.events.publishes.length === 0 && plugin.events.subscribes.length === 0}<li
                            class="muted-item">
                            {$ui("none")}
                          </li>{/if}
                      </ul>
                    </section>
                    <section class="plugin-detail-section">
                      <h4>{$ui("Migrations")}</h4>
                      <ul class="plugin-detail-list">
                        {#each plugin.migrations as migration}<li class="migration">
                            <code>{migration.from} → {migration.to}</code>{migration.recovery === "backup"
                              ? $ui(" · backs up")
                              : ""}
                          </li>{/each}
                        {#if plugin.migrations.length === 0}<li class="muted-item">{$ui("no data migrations")}</li>{/if}
                      </ul>
                    </section>
                  </div>
                </details>
              </article>
            {/each}
          {/if}
        </div>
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
          onToggleAi={(enabled) => void aiActions.setProjectAiEnabled(enabled)}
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
          beforeWrite={loc.flushAutoSave} />
      {/snippet}
    </ProjectCenter>
  {:else if !ready}
    <section class="welcome">
      <div class="welcome-copy">
        <span class="overline">{$messages.welcome.overline}</span>
        <h1>{$messages.welcome.heading}<br /><em>{$messages.welcome.emphasis}</em></h1>
        <p>{$messages.welcome.description}</p>
      </div>
      <div class="welcome-map" aria-hidden="true">
        <span class="map-marker marker-atlas"><MapIcon size={21} strokeWidth={1.65} /></span>
        <span class="map-marker marker-people"><UsersRound size={21} strokeWidth={1.65} /></span>
        <span class="map-marker marker-sword"><Sword size={21} strokeWidth={1.65} /></span>
        <span class="map-marker marker-tree"><TreePine size={21} strokeWidth={1.65} /></span>
      </div>
      <div class="art-card">
        <span>{$ui("ELDERMERE")}</span><strong>{$messages.welcome.artLine1}<br />{$messages.welcome.artLine2}</strong><small>{$messages.welcome.fragments}</small>
      </div>
    </section>
  {:else if loc.projectHomeOpen}
    <ProjectHome
      projectName={projectInfo?.name ?? $messages.workspace.project}
      activeEntityCount={entities.filter((entity) => !entity.deleted).length}
      snapshotChangeCount={gitStatus?.canonical_changes.length ?? 0}
      workspaces={workspace.enabledWorkspaceSections().map((target) => ({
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
          updatedLabel: updatedDateLabel(entity.updated_at),
        };
      })}
      onNewEntry={navigation.toggleCreateForm}
      onSnapshots={() => void navigation.openProjectCenterTab("snapshots")}
      onProjectCenter={() => void navigation.openProjectCenterTab()}
      onExtensions={() => void navigation.openProjectCenterTab("extensions")}
      onOpenWorkspace={(target) => void loc.switchSection(target)}
      onOpenEntity={(entity) => void loc.selectSearchResult(entity)} />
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
      <section class="projection-sandbox-shell" aria-label={$ui(projection.title)}>
        <WorkspaceTopbar
          title={$ui(projection.title)}
          subtitle={$ui(projection.subtitle)}
          icon={PROJECTION_ICONS[loc.projectionSandboxKey()!]}
          nav={workspaceViewNavShown ? workspaceViewSwitcher : undefined}
          onBack={() => void loc.closeProjectionView()} />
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
            title={$manifestText(loc.sandboxView.plugin.id, "module", loc.sandboxView.plugin.id, loc.sandboxView.plugin.name)}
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
      <p>{$ui("No workspace modules are enabled in this project. Enable one from Project → Extensions to start working.")}</p>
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
            aria-expanded={loc.mapProviderMenuOpen === "header"}
            onclick={() => (loc.mapProviderMenuOpen = loc.mapProviderMenuOpen === "header" ? null : "header")}
            >{$ui("Create map")}</button>
          {#if loc.mapProviderMenuOpen === "header"}<div class="map-provider-menu" role="menu">
              {@render mapCreationOptions()}
            </div>{/if}
        </div>
      {:else if loc.section === "writing" && loc.writingView === "manuscripts"}
        <div class="heading-create-group" role="group" aria-label={$ui("Create")}>
          <button
            class="primary-button"
            type="button"
            aria-label={$messages.workspace.newNamed(workspace.createLabel())}
            onclick={navigation.openContextualCreate}
            ><span style="display:inline-flex;vertical-align:middle" aria-hidden="true"
              ><Plus size={14} strokeWidth={1.8} /></span>
            {ENTITY_ACTIONS.new}
            {workspace.createLabel()}</button>
          {#if loc.selected && isManuscriptType(loc.selected.entity_type)}
            <button
              class="quiet-button"
              type="button"
              aria-label={ENTITY_ACTIONS.newInManuscript}
              onclick={navigation.openNewManuscriptInSelected}>{ENTITY_ACTIONS.newInManuscript}</button>
          {/if}
        </div>
      {:else if loc.section === "houses"}
        <div class="heading-create-group" role="group" aria-label={$ui("Create")}>
          <button
            class="primary-button"
            type="button"
            aria-label={ENTITY_ACTIONS.newHouse}
            onclick={navigation.openNewHouse}>{ENTITY_ACTIONS.newHouse}</button>
        </div>
      {:else}
        <button
          class="primary-button"
          type="button"
          data-guide="workspace-new"
          aria-label={$messages.workspace.newNamed(workspace.createLabel())}
          onclick={navigation.openContextualCreate}
          ><span style="display:inline-flex;vertical-align:middle" aria-hidden="true"
            ><Plus size={14} strokeWidth={1.8} /></span>
          {ENTITY_ACTIONS.new}
          {workspace.createLabel()}</button>
        {#if loc.section === "lore" || loc.section === "timeline"}
          <button type="button" class="quiet-button" onclick={navigation.toggleCreateForm}>{$ui("All templates")}</button>
        {/if}
      {/if}
    {/snippet}
    {#if !loc.mapSurfaceOpen}
      {#snippet workbenchPaneToggles()}
        {@const listLabel = loc.section === "writing" && loc.writingView === "manuscripts" ? $ui("Manuscripts") : $ui("Entries")}
        <div class="workbench-pane-toggles" role="group" aria-label={$messages.workspace.panes}>
          <button
            type="button"
            aria-label={listLabel}
            aria-pressed={loc.layout.collection}
            disabled={loc.layout.collection && loc.layout.covered && !loc.openPanel}
            title={loc.layout.collection
              ? $ui("Hide {0}", listLabel.toLowerCase())
              : $ui("Show {0}", listLabel.toLowerCase())}
            onclick={(event) => void showPanel("collection", event.currentTarget)}>
            <PanelLeft size={15} strokeWidth={1.8} aria-hidden="true" /></button>
          {#if workspace.workbenchSupportsInspector()}
            <button
              type="button"
              aria-label={$messages.inspector.title}
              aria-pressed={loc.layout.inspector}
              disabled={!loc.selected && !loc.layout.inspector}
              title={loc.layout.inspector ? $ui("Hide details") : $ui("Show details")}
              onclick={(event) => void showPanel("inspector", event.currentTarget)}>
              <PanelRight size={15} strokeWidth={1.8} aria-hidden="true" /></button>
          {/if}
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
        kicker={workspaceHeadingKicker()}
        title={workspace.sectionLabel()}
        description={workspaceHeadingDescription()}
        nav={workspaceViewNavShown ? workspaceViewSwitcher : undefined}
        layout={workbenchPaneToggles}
        actions={firstEntry ? undefined : workspaceHeaderActions}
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
    <section
      class:map-surface-expanded={loc.mapSurfaceOpen}
      class:language-surface={languagePaneShown}
      class:writing-surface={writingWebviewShown}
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
            onclick={() => (loc.filterOpen = !loc.filterOpen)}>⫶</button>
          {#if loc.filterOpen}<div class="filter-popover" role="dialog" aria-label={$messages.workspace.collectionFilters}>
              <fieldset class="filter-section">
                <legend>{$messages.workspace.sortBy}</legend>
                <div class="filter-row">
                  <label
                    ><input
                      type="radio"
                      name={`${panelId}-sortField`}
                      value="name"
                      checked={loc.collectionQuery.sortField === "name"}
                      onchange={() => (loc.collectionQuery.sortField = "name")} /> {$messages.workspace.name}</label
                  ><label
                    ><input
                      type="radio"
                      name={`${panelId}-sortField`}
                      value="created_at"
                      checked={loc.collectionQuery.sortField === "created_at"}
                      onchange={() => (loc.collectionQuery.sortField = "created_at")} /> {$messages.workspace.created}</label
                  ><label
                    ><input
                      type="radio"
                      name={`${panelId}-sortField`}
                      value="updated_at"
                      checked={loc.collectionQuery.sortField === "updated_at"}
                      onchange={() => (loc.collectionQuery.sortField = "updated_at")} /> {$messages.workspace.updated}</label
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
          {:else if searching && !loc.collectionLoading && !loc.collectionPage.total}{$ui("No matches.")}{/if}
        </div>
      {/snippet}
      {#snippet collectionItems()}
        {#if !noMatches && (selectedTypeHidden || outsideResults || (!loc.collectionLoading && workspace.collectionIsEmpty() && loc.collectionQuery.excludedTypes.length))}
          <div class="filter-notice">
            {#if selectedTypeHidden}{$ui("The selected type is filtered out.")}
            {:else if outsideResults}{$ui("The open entry is outside these results.")}
            {:else}{$ui("No entries match these filters.")}{/if}
            <button type="button" onclick={() => loc.clearCollectionFilters()}>{$ui("Clear filters")}</button>
          </div>
        {/if}
        {#if loc.collectionError}<p class="collection-error" role="alert">{$nativeErrorText(loc.collectionError)}</p>{/if}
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
          {#if loc.section === "maps"}
            <EntityEmptyState
              title={$ui("No maps yet.")}
              message={$ui("Create a map through an installed map integration.")}
              maps>
              {#snippet actions()}
                <div class="empty-create-actions">
                  <button
                    class="empty-create"
                    type="button"
                    aria-haspopup="menu"
                    aria-expanded={loc.mapProviderMenuOpen === "empty"}
                    onclick={() => (loc.mapProviderMenuOpen = loc.mapProviderMenuOpen === "empty" ? null : "empty")}
                    ><span style="display:inline-flex;vertical-align:middle" aria-hidden="true"
                      ><Plus size={16} strokeWidth={1.8} aria-hidden="true" /></span> {$ui("Create map")}</button>
                  {#if loc.mapProviderMenuOpen === "empty"}<div
                      class="map-provider-menu empty-map-provider-menu"
                      role="menu">
                      {@render mapCreationOptions()}
                    </div>{/if}
                </div>
              {/snippet}
            </EntityEmptyState>
          {:else}
            <EntityEmptyState
              title={$messages.workspace.empty(collectionLabel())}
              message={$messages.workspace.startCollection(workspace.createLabel())}
              actions={firstEntry ? workspaceHeaderActions : undefined} />
          {/if}{:else if workspace.manuscriptStructureMode()}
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
                onclick={(event) => void navigation.openEntityWithIntent(entity, openIntent(event, workspace.isMac()))}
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
                  box={40} /><span class="item-copy"
                  ><strong>{entity.name}</strong><small>{outlineRoleLabel(node, hasParent)}</small></span>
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
        {:else if loc.collectionQuery.viewMode === "grouped" && !searching}{#each workspace.collectionResult().groups ?? [] as group}{@const groupIcon =
              workspace.iconForEntityType(group.type === "__uncategorized" ? null : group.type)}
            <div class="collection-group">
              <button
                type="button"
                class="collection-group-header"
                aria-expanded={loc.expandedGroups.has(group.type)}
                onclick={() => loc.toggleGroup(group.type)}
                ><span class="group-chevron"
                  >{#if loc.expandedGroups.has(group.type)}<ChevronDown
                      size={16}
                      strokeWidth={1.8}
                      aria-hidden="true" />{:else}<ChevronRight
                      size={16}
                      strokeWidth={1.8}
                      aria-hidden="true" />{/if}</span
                ><EntityGlyph
                  icon={groupIcon.icon}
                  iconColor={groupIcon.iconColor}
                  pluginId={groupIcon.pluginId}
                  size={16}
                  box={22} /><strong>{group.label}</strong><small>{group.count}</small></button
              >{#if loc.expandedGroups.has(group.type)}{#each group.entities as entity (entity.id)}{@const rowIcon =
                    workspace.iconForEntityType(entity.entity_type)}
                  <div class:selected={loc.selected?.id === entity.id} class="collection-item">
                    <button
                      type="button"
                      class="collection-item-main"
                      data-collection-id={entity.id}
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
                        box={40} /><span class="item-copy"
                        ><strong>{entity.name}</strong><small>{collectionRowSubtitle(entity)}</small></span>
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
                  </div>{/each}{/if}
            </div>{/each}{:else}{#each loc.collectionPage.items as entity (entity.id)}{@const rowIcon =
              workspace.iconForEntityType(entity.entity_type)}
            <div
              class:selected={loc.selected?.id === entity.id}
              class:search-match={activeMatch?.id === entity.id}
              class="collection-item">
              <button
                type="button"
                class="collection-item-main"
                data-collection-id={entity.id}
                onclick={(event) => void navigation.openEntityWithIntent(entity, openIntent(event, workspace.isMac()))}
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
                  box={40} /><span class="item-copy"
                  ><strong>{entity.name}</strong><small>{collectionRowSubtitle(entity)}</small></span>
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
            </div>{/each}{/if}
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
              onclick={() => (loc.collectionQuery.page = Math.max(0, loc.collectionQuery.page - 1))}>{$messages.workspace.previous}</button>
            <span>{range}</span>
            <button
              type="button"
              disabled={!(outline?.hasMore ?? loc.collectionPage.has_more) || loading}
              onclick={() => (loc.collectionQuery.page += 1)}>{$messages.workspace.next}</button>
          </nav>
        {/if}
      {/snippet}
      <CollectionPane
        kicker={collectionKicker()}
        count={collectionHeadingCount()}
        label={collectionLabel()}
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
                  <span>{$nativeErrorText(error)}</span><button aria-label={$ui("Dismiss")} onclick={() => (error = "")}
                    ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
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
      {:else if loc.workbenchPaneVisibility.content && !loc.writingEntrySelected}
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
                    <button type="button" class="quiet-button" onclick={() => loc.cancelMapPick()}>{$ui("Cancel · Esc")}</button>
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
                      onclick={loc.restoreMapDraft}>{loc.mapRecoveryBusy ? $ui("Restoring…") : $ui("Restore draft")}</button
                    ><button class="quiet-button" type="button" onclick={loc.reloadMapOriginal}>{$ui("Reload original")}</button
                    ><button class="quiet-button" type="button" onclick={dismissMapConflict}>{$ui("Keep editing")}</button>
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
                      onback={() => void loc.leavePluginView()}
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
                      oncancel={() => {
                        void loc.leavePluginView();
                      }} />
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
            <div class="editor-header">
              <div class="editor-title">
                <span class="panel-kicker"
                  >{loc.selected
                    ? workspace.entityTypeLabel(loc.selected.entity_type).toUpperCase()
                    : emptyEditorKicker()}</span>
                <div class="editor-title-row">
                  <h2
                    ondblclick={() => {
                      if (loc.selected) void entityActions.openEntityEditDialog();
                    }}
                    title={loc.selected?.name}
                    style={loc.selected ? "cursor:text" : undefined}>
                    {loc.selected?.name ?? (loc.section === "maps" ? $ui("Choose a map") : $messages.workspace.chooseEntry)}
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
              </div>
              {#snippet editorStatusActions()}
                {#if loc.section === "maps"}<button
                    class="quiet-button"
                    type="button"
                    onclick={() => void loc.openSelectedMapEditor()}
                    >{loc.selected?.entity_type === "daena.maps:canvas" ? $ui("Open canvas") : $ui("Open map editor")}</button
                  >{/if}
              {/snippet}
              <div class="editor-header-controls">
                {#if loc.selected}
                  <div class="document-actions">
                    <div class="document-mode-toggle" aria-label={$messages.workspace.documentMode}>
                      <button
                        type="button"
                        class:active={loc.documentMode === "read"}
                        aria-pressed={loc.documentMode === "read"}
                        disabled={loc.selectedLoading || Boolean(loc.selectedLoadError)}
                        onclick={() => void loc.setDocumentMode("read")}>{$messages.workspace.article}</button
                      ><button
                        type="button"
                        class:active={loc.documentMode === "edit"}
                        aria-pressed={loc.documentMode === "edit"}
                        disabled={loc.selectedLoading || Boolean(loc.selectedLoadError)}
                        onclick={() => void loc.setDocumentMode("edit")}>{$messages.workspace.edit}</button>
                    </div>
                    <EntryActions name={loc.selected.name} onEdit={() => void entityActions.openEntityEditDialog()}>
                      <EntityArchiveAction
                        entityName={loc.selected.name}
                        busy={loc.entityMutation.busy}
                        disabled={loc.selectedLoading || projectDiagnostics.length > 0}
                        dangerClass="archive-command"
                        onArchive={() => entityActions.archiveSelected()} />
                    </EntryActions>
                  </div>{/if}
                <StatusSummary
                  visible={Boolean(loc.selected)}
                  loading={loc.selectedLoading}
                  loadError={loc.selectedLoadError}
                  saving={loc.isSaving}
                  saveError={loc.saveError}
                  dirty={loc.hasUnsavedChanges}
                  savedAt={loc.savedAt}
                  actions={editorStatusActions}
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
                        <button class="quiet-button" type="button" onclick={loc.reloadConflict}>{$ui("Reload disk")}</button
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
                        ? $ui("The saved entry changed again. Review the updated document and details before overwriting.")
                        : $ui("Your unsaved document and details are preserved. Choose how to reconcile them before saving.")}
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
                        if (event.key === "Escape" && !loc.aiBusy) loc.closeAiRewrite();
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
                            )}
                          ></textarea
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
                        {#if loc.aiPartial}<p role="status">{$ui("Partial draft · The request reached its time limit.")}</p>{/if}
                        {#if loc.aiEvidence}<AiEvidenceInspector
                            evidence={loc.aiEvidence}
                            reader={loc.ctx.project} />{/if}
                      {/if}
                      {#if loc.aiUsage}<p class="muted-note">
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
                            disabled={loc.aiTextAccepting || !loc.aiPreviewOutput.trim()}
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
                          <button class="quiet-button" type="button" onclick={loc.closeAiRewrite}>{$ui("Cancel")}</button>
                        </div>{/if}
                    </div>
                  </div>
                {/if}
                {#if loc.documentMode === "read"}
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
                      placeholder={loc.section === "writing"
                        ? $ui("Write this {0}…", workspace.createLabel())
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
                title={loc.section === "maps"
                  ? $ui("Your map notes are waiting.")
                  : loc.section === "writing"
                    ? loc.writingView === "manuscripts"
                      ? $ui("Your draft is waiting.")
                      : loc.writingView === "reference"
                        ? $ui("Your reference desk is waiting.")
                        : $messages.workspace.canvasWaiting
                    : $messages.workspace.canvasWaiting}
                message={loc.section === "maps"
                  ? $ui("Select a map from the atlas, or create one with a map integration.")
                  : $messages.workspace.selectOrCreate} />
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
                <strong>{loc.aiFieldFillBusy ? $ui("Finding field suggestions…") : $ui("Review field suggestions")}</strong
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
                    onclick={() => void loc.fillAiFields()}>{$messages.inspector.retry}</button
                  ><button
                    disabled={loc.aiFieldAccepting}
                    class="quiet-button"
                    type="button"
                    onclick={loc.closeAiFieldFill}>{$ui("Close")}</button>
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
                      <span>{eraField.label}</span>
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
                    <p class="chronology-warning" role="status">{warning}</p>
                  {/each}
                  {#each inspector.chronologyDateDefinitions() as definition}
                    <InspectorDateField
                      label={definition.label}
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
                        label={definition.label}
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
                        onOpen={() => loc.openDateEditor(definition.key)} />{:else}<div class="property-field">
                        <span
                          >{definition.label}{#if definition.required}<b>*</b>{/if}</span
                        >{#if definition.type === "boolean"}<input
                            type="checkbox"
                            aria-label={definition.label}
                            checked={fieldInputValue(definition, loc.fields[definition.key]) === true}
                            onchange={(event) =>
                              loc.updateField(definition, event)} />{:else if definition.type === "number"}<input
                            type="number"
                            aria-label={definition.label}
                            value={fieldInputValue(definition, loc.fields[definition.key])}
                            placeholder={$messages.inspector.addField(definition.label)}
                            onchange={(event) =>
                              loc.updateField(
                                definition,
                                event,
                              )} />{:else if definition.type === "enum" && definition.options?.length}<select
                            aria-label={definition.label}
                            multiple={definition.multiple ?? false}
                            value={definition.multiple
                              ? Array.isArray(loc.fields[definition.key])
                                ? loc.fields[definition.key]
                                : []
                              : String(loc.fields[definition.key] ?? "")}
                            onchange={(event) => loc.updateField(definition, event)}
                            >{#each definition.options ?? [] as option}<option value={option}>{$manifestText(workspace.activeManifest()?.id, "option", definition.key + "/" + option, option)}</option
                              >{/each}</select
                          >{:else if (definition as any).type === "oneof"}<select
                            aria-label={definition.label}
                            value={String(loc.fields[definition.key] ?? "")}
                            onchange={(event) => loc.updateField(definition, event)}
                            ><option value="">{$messages.inspector.chooseField(definition.label)}</option
                            >{#each definition.options ?? [] as option}<option value={option}>{$manifestText(workspace.activeManifest()?.id, "option", definition.key + "/" + option, option)}</option>{/each}
                            {#each (definition as any).oneOf ?? [] as variant}
                              {#each variant.options ?? [] as opt}<option value={opt}>{$manifestText(workspace.activeManifest()?.id, "variant", definition.key, variant.label)}: {$manifestText(workspace.activeManifest()?.id, "option", definition.key + "/" + opt, opt)}</option
                                >{/each}
                            {/each}</select
                          >{:else}<input
                            type="text"
                            value={fieldInputValue(definition, loc.fields[definition.key])}
                            placeholder={$messages.inspector.addField(definition.label)}
                            oninput={(event) => loc.updateField(definition, event)} />{/if}
                      </div>{/if}{/each}
                </section>
              {/if}
              {#if inspector.hasCalendarEditorSection()}
                <section class="inspector-section inspector-section-plain">
                  <CalendarEditor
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
            {#if inspector.otherRelationshipDefinitions().length === 0}<p class="inspector-group-empty">
                {$messages.inspector.noRelationships}
              </p>{:else}{#snippet inspectorRelationshipField(definition: FieldDefinition)}<section
                  class="inspector-section inspector-section-plain relationship-field-section">
                  <div class="section-title">
                    <h3>{definition.label}</h3>
                    <span>{inspector.selectedRelationshipIds(definition).length}</span>
                  </div>
                  <RelationshipPicker
                    field={definition}
                    search={inspector.searchEntitiesPaged(definition)}
                    resolveSelected={inspector.resolveSelectedEntities}
                    selectedIds={inspector.selectedRelationshipIds(definition)}
                    hideChips
                    onChange={(ids) => void loc.updateRelationshipField(definition, ids)}
                    onCreate={definition.relationshipType === "family_member_of"
                      ? (name) => inspector.createRelationshipTarget(definition, name)
                      : undefined} />
                  {#if loc.relationshipsForDefinition(definition).length > 0}<div
                      class="relationship-detail-list"
                      aria-label={$ui("{0} details", definition.label)}>
                      {#each loc.relationshipsForDefinition(definition) as relationship (relationship.id)}
                        {@const relDefinition = inspector.definitionForRelationship(relationship) ?? definition}
                        {@const summary = inspector.relationshipMetadataSummary(relationship, relDefinition)}
                        <div class="relationship-detail-row">
                          <button
                            type="button"
                            class="relationship-detail-copy related-item-trigger"
                            data-entity-id={inspector.relationshipOtherId(definition, relationship)}
                            aria-label={$ui("Preview {0}", inspector.relationshipTargetName(relationship, definition))}>
                            <strong>{inspector.relationshipRowTitle(relationship, definition)}</strong>
                            <small
                              >{workspace.entityTypeLabel(
                                entities.find(
                                  (entity) => entity.id === inspector.relationshipOtherId(definition, relationship),
                                )?.entity_type ?? null,
                              )}{#if summary}
                                · {summary}{/if}</small>
                          </button>
                          <div class="relationship-detail-actions">
                            {#if relDefinition.metadataFields?.length}
                              <button
                                class="quiet-button relationship-details-button"
                                type="button"
                                aria-label={$ui("Edit details for {0} to {1}", definition.label, inspector.relationshipTargetName(relationship, definition))}
                                onclick={(event) => {
                                  event.currentTarget.focus();
                                  inspector.openRelationshipMetadata(relationship);
                                }}><Pencil size={16} strokeWidth={1.8} aria-hidden="true" /></button>
                            {/if}
                            <button
                              class="quiet-button relationship-remove-button"
                              type="button"
                              aria-label={$ui("Remove {0} from {1}", inspector.relationshipTargetName(relationship, definition), definition.label)}
                              onclick={() => void inspector.confirmRemoveRelationship(definition, relationship)}
                              ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
                          </div>
                        </div>
                      {/each}
                    </div>{/if}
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
              {/each}{/if}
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
            {#if inspector.backlinkRelationships().length === 0}<p class="inspector-group-empty">
                {$messages.inspector.noBacklinks}
              </p>{:else}<div class="relationship-detail-list backlink-list" aria-label={$messages.inspector.backlinks}>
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
                <span>{loc.mapLocations.length}</span>
              </div>
              {#if loc.mapLocations.length === 0}<small>{$ui("No map links yet.")}</small
                >{:else}{#each loc.mapLocations as location (location.id)}<div class="map-location-row">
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
            bind:element={loc.inspectorPaneElement}
            children={inspectorBody}
            onRetry={() => void loc.reloadSelectedFromDisk()} />{/if}
        {#if loc.fieldsDialogOpen}
          <EntityFieldsDialog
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
</div>

{#snippet mapCreationOptions()}
  <div class="map-provider-row">
    <button type="button" role="menuitem" aria-describedby={canvasHelpId} onclick={() => void loc.createMap("canvas")}
      >{$ui("New canvas")}</button>
    <span class="map-help-wrapper">
      <button type="button" class="map-help" aria-label={$ui("Help for New canvas")} aria-describedby={canvasHelpId}>?</button>
      <span id={canvasHelpId} class="map-help-tooltip" role="tooltip"
        >{$ui("Draw maps, import images or editable GeoJSON, or place existing maps together on a canvas.")}</span>
    </span>
  </div>
  <div class="map-provider-row">
    <button
      type="button"
      role="menuitem"
      aria-describedby={physicalHelpId}
      onclick={() => void loc.createMap("physical")}>{$ui("Generate physical world")}</button>
    <span class="map-help-wrapper">
      <button
        type="button"
        class="map-help"
        aria-label={$ui("Help for Generate physical world")}
        aria-describedby={physicalHelpId}>?</button>
      <span id={physicalHelpId} class="map-help-tooltip" role="tooltip"
        >{$ui("Generate continents, oceans, climate and hazards. Copy parts of the base world to an editable layer to change them.")}</span>
    </span>
  </div>
{/snippet}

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
  position: relative;
  isolation: isolate;
  min-height: 100vh;
  overflow: hidden;
  display: flex;
  align-items: center;
  padding: clamp(60px, 8vh, 100px) clamp(38px, 6vw, 96px);
  background: var(--theme-warning-bg, #f6f2ea) url("/hero.png") center / cover no-repeat;
}
.welcome::after {
  content: "";
  position: absolute;
  inset: 0;
  z-index: -1;
  pointer-events: none;
  background: linear-gradient(90deg, rgba(250, 247, 240, 0.58) 0%, rgba(250, 247, 240, 0.18) 36%, transparent 58%);
}
:global(:root[data-theme="dark"]) .welcome::after {
  background: linear-gradient(90deg, rgba(14, 23, 20, 0.9) 0%, rgba(14, 23, 20, 0.64) 38%, rgba(14, 23, 20, 0.12) 68%);
}
.welcome-copy {
  position: relative;
  z-index: 2;
  width: min(44%, 500px);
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
  margin: 20px 0 18px;
  color: var(--ink);
  font: 500 clamp(48px, 6vw, 78px)/0.98 var(--font-display);
  letter-spacing: -0.04em;
}
.welcome h1 em {
  color: var(--accent);
  font-style: italic;
}
.welcome p {
  max-width: 380px;
  margin: 0;
  color: var(--ink-soft);
  font-size: 16px;
  line-height: 1.7;
}
.welcome-map {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.map-marker {
  position: absolute;
  z-index: 1;
  display: grid;
  place-items: center;
  width: 48px;
  height: 48px;
  border: 1px solid rgba(93, 83, 65, 0.14);
  border-radius: 50%;
  background: rgba(255, 253, 247, 0.96);
  color: var(--accent);
  box-shadow: 0 9px 24px rgba(52, 50, 40, 0.16);
}
.marker-atlas {
  top: 10%;
  left: 67%;
  background: #294a39;
  color: #f4efe5;
}
.marker-people {
  top: 25%;
  left: 56%;
  background: #b87a3d;
  color: #fff9ee;
}
.marker-sword {
  top: 54%;
  left: 49%;
}
.marker-tree {
  top: 74%;
  left: 56%;
  background: var(--accent-dark);
  color: #f4efe5;
}
.art-card {
  position: absolute;
  top: 41%;
  right: 11%;
  z-index: 2;
  width: 260px;
  padding: 25px 25px 22px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 72%, transparent);
  border-radius: 13px;
  background: color-mix(in srgb, var(--surface) 93%, transparent);
  box-shadow: 0 18px 42px rgba(40, 48, 38, 0.18);
  backdrop-filter: blur(4px);
}
.art-card span,
.art-card small {
  display: block;
  color: var(--accent);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.16em;
}
.art-card strong {
  display: block;
  margin: 16px 0 28px;
  color: var(--ink);
  font: 500 21px/1.2 var(--font-display);
}
.art-card small {
  color: var(--ink-faint);
  font-weight: 500;
  letter-spacing: 0;
}
.primary-button,
.quiet-button {
  border: 0;
  border-radius: 8px;
  cursor: pointer;
}
.primary-button {
  padding: 10px 15px;
  border: 1px solid rgba(255, 255, 255, 0.08);
  background: var(--accent-dark);
  color: #fff;
  font-weight: 700;
  font-size: 12px;
  box-shadow:
    0 2px 0 #263d30,
    0 7px 16px rgba(42, 68, 51, 0.16);
  transition:
    background 0.16s ease,
    box-shadow 0.16s ease,
    transform 0.16s ease;
}
.primary-button:hover {
  background: #2b4535;
  box-shadow:
    0 2px 0 #263d30,
    0 10px 20px rgba(42, 68, 51, 0.2);
  transform: translateY(-1px);
}
.primary-button:active {
  box-shadow:
    0 1px 0 #263d30,
    0 3px 8px rgba(42, 68, 51, 0.14);
  transform: translateY(1px);
}
.primary-button:focus-visible {
  outline: 3px solid rgba(180, 119, 63, 0.32);
  outline-offset: 2px;
}
.primary-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
  box-shadow: none;
  transform: none;
}
.quiet-button {
  padding: 10px 12px;
  border: 1px solid var(--theme-warning-border, #ded8cd);
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 12px;
  box-shadow: 0 1px 2px rgba(48, 45, 38, 0.05);
  transition:
    background 0.16s ease,
    border-color 0.16s ease,
    box-shadow 0.16s ease,
    color 0.16s ease,
    transform 0.16s ease;
}
.quiet-button:hover {
  border-color: var(--theme-warning-border, #cbbda9);
  background: var(--surface-muted);
  color: var(--ink);
  box-shadow: 0 3px 8px rgba(48, 45, 38, 0.08);
  transform: translateY(-1px);
}
.quiet-button:active {
  box-shadow: 0 1px 2px rgba(48, 45, 38, 0.05);
  transform: translateY(1px);
}
.quiet-button:focus-visible {
  outline: 3px solid rgba(180, 119, 63, 0.24);
  outline-offset: 2px;
}
.quiet-button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
  box-shadow: none;
  transform: none;
}
.workspace-grid.language-surface,
.workspace-grid.writing-surface {
  flex: 1 1 auto;
  min-height: 0;
  grid-template-rows: minmax(0, 1fr);
  padding-bottom: 0;
}
.workspace-grid.language-surface :global(.collection-panel),
.workspace-grid.writing-surface :global(.collection-panel),
.workspace-grid.writing-surface :global(.inspector-panel) {
  min-height: 0;
  border-bottom: 0;
  border-bottom-right-radius: 0;
  border-bottom-left-radius: 0;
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
.document-actions,
.workbench-pane-toggles {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.workbench-pane-toggles > button {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 1px solid var(--line);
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
  border-color: var(--accent);
  background: var(--accent-dark);
  color: var(--on-accent, white);
}
.workbench-pane-toggles button:focus-visible {
  outline: 2px solid var(--accent);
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
.editor-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  min-height: 58px;
  gap: 16px;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--line);
}
.editor-header h2 {
  margin: 0;
  min-width: 0;
  display: -webkit-box;
  line-clamp: 2;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
  font: 500 22px/1.1 var(--font-display);
}
.editor-title {
  min-width: 0;
  flex: 1;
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
.editor-header-controls {
  display: flex;
  flex: 0 0 auto;
  align-items: flex-end;
  flex-direction: column;
  gap: 7px;
}
.document-mode-toggle {
  display: flex;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--canvas);
}
.document-mode-toggle button {
  padding: 5px 9px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-faint);
  cursor: pointer;
  font-size: 10px;
  font-weight: 700;
}
.document-mode-toggle button.active {
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  color: var(--ink);
}
.document-mode-toggle button:disabled {
  cursor: not-allowed;
  opacity: 0.45;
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
.fields-tab .section-title h3 {
  font-size: 11px;
  letter-spacing: 0.06em;
}
.fields-tab .section-title span {
  font-size: 11px;
}
.fields-tab .inspector-group-empty {
  margin: 12px 0;
  padding: 14px;
  border: 1px dashed var(--line);
  border-radius: 10px;
  background: var(--canvas);
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.6;
  text-align: center;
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
  color: var(--ink-soft);
  font-size: 10px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.property-field {
  display: block;
  margin-top: 14px;
}
.property-field span {
  display: block;
  margin-bottom: 5px;
  color: var(--ink-soft);
  font-size: 10px;
}
.property-field b {
  margin-left: 3px;
  color: var(--accent);
}
.property-field input:not([type="checkbox"]),
.property-field select {
  box-sizing: border-box;
  width: 100%;
  height: 32px;
  min-height: 32px;
  padding: 0 9px;
  border: 1px solid var(--line);
  border-radius: 7px;
  outline: 0;
  background: var(--canvas);
  color: var(--ink);
  font-size: 11px;
  line-height: 1.4;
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
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px rgba(180, 119, 63, 0.1);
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
  gap: 8px;
  margin-top: 12px;
}
.relationship-detail-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
}
.relationship-detail-row:hover {
  border-color: var(--line-strong, var(--line));
}
.relationship-detail-copy {
  min-width: 0;
  flex: 1;
  padding: 0;
  border: 0;
  background: transparent;
  text-align: left;
  cursor: pointer;
}
.relationship-detail-copy:hover strong,
.relationship-detail-copy:focus-visible strong {
  color: var(--accent-dark);
  text-decoration: underline;
}
.relationship-detail-copy:focus-visible {
  border-radius: 4px;
  outline: 2px solid color-mix(in srgb, var(--accent-soft) 40%, transparent);
  outline-offset: 3px;
}
.relationship-detail-copy strong,
.relationship-detail-copy small {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.relationship-detail-copy strong {
  color: var(--ink);
  font-size: 12px;
}
.relationship-detail-copy small {
  margin-top: 3px;
  color: var(--ink-faint);
  font-size: 10px;
}
.relationship-detail-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
}
.relationship-details-button {
  flex: none;
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  padding: 0;
  border-radius: 8px;
  line-height: 1;
  color: var(--ink-faint);
}
.relationship-details-button:hover,
.relationship-details-button:focus-visible {
  background: var(--theme-warning-bg, #f0e6d8);
  color: var(--ink);
}
.relationship-details-button :global(svg) {
  width: 14px;
  height: 14px;
}
.relationship-remove-button {
  flex: none;
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  padding: 0;
  border-radius: 8px;
  font-size: 14px;
  line-height: 1;
  color: var(--theme-danger-text, #a1482f);
}
.relationship-remove-button:hover,
.relationship-remove-button:focus-visible {
  background: var(--theme-danger-bg, #f8ece8);
  color: var(--theme-danger-text, #8f3f28);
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
.map-contribution > small {
  display: block;
  color: var(--ink-faint);
  font-size: 10px;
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
    min-height: 720px;
    align-items: flex-start;
    padding: 55px 24px;
    background-position: 61% center;
  }
  .welcome::after {
    background: linear-gradient(180deg, rgba(250, 247, 240, 0.96) 0%, rgba(250, 247, 240, 0.78) 36%, transparent 68%);
  }
  .welcome-copy {
    width: 100%;
    max-width: 460px;
  }
  .welcome h1 {
    font-size: 52px;
  }
  .map-marker {
    transform: scale(0.84);
  }
  .marker-atlas {
    top: 46%;
    left: 72%;
  }
  .marker-people {
    top: 57%;
    left: 48%;
  }
  .marker-sword {
    top: 72%;
    left: 18%;
  }
  .marker-tree {
    top: 84%;
    left: 37%;
  }
  .art-card {
    top: auto;
    right: 24px;
    bottom: 48px;
    width: 235px;
    padding: 21px;
  }
  .editor-header h2 {
    font-size: 24px;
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
  font-size: 12px;
  color: var(--ink-soft);
}
.filter-notice button {
  border: 0;
  padding: 4px;
  background: transparent;
  color: var(--ink);
  text-decoration: underline;
  cursor: pointer;
}
.collection-item.search-match,
.collection-search:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.collection-search {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 40px;
  margin: 0 10px 8px;
  padding: 0 10px;
  border: 1px solid var(--theme-warning-border, #ebe7de);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: 0 1px 2px rgba(38, 42, 33, 0.03);
  color: var(--ink-faint);
}
.collection-search span {
  flex: 0 0 auto;
  font-size: 17px;
  line-height: 1;
}
.collection-search input {
  min-width: 0;
  flex: 1;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-size: 11px;
}
.filter-toggle {
  appearance: none;
  flex: 0 0 auto;
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-faint);
  font-size: 14px;
  cursor: pointer;
}
.filter-toggle:hover,
.filter-toggle.active {
  background: var(--theme-warning-bg, #f0ece5);
  color: var(--accent-dark);
}
.filter-popover {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  right: 0;
  z-index: 100;
  display: grid;
  gap: 10px;
  padding: 12px;
  border: 1px solid var(--theme-warning-border, #ebe7de);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: var(--shadow-md, 0 4px 12px rgba(38, 42, 33, 0.12));
}
.filter-section {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  border: 0;
}
.filter-section legend {
  color: var(--ink-faint);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.filter-row {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 10px;
  align-items: center;
}
.filter-row label,
.filter-type-list label {
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--ink);
  font-size: 11px;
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
  width: 24px;
  height: 24px;
  border: 1px solid var(--theme-warning-border, #ebe7de);
  border-radius: 6px;
  background: var(--surface);
  color: var(--ink);
  font-size: 13px;
  cursor: pointer;
}
.sort-dir-toggle:hover {
  background: var(--theme-warning-bg, #f0ece5);
}
.collection-group-header {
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
.collection-group-header:hover {
  background: var(--theme-warning-bg, #f8f5ef);
  border-radius: 6px;
}
.collection-group-header :global(.entity-glyph) {
  flex: 0 0 22px;
}
.collection-group-header strong {
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.02em;
  text-transform: uppercase;
}
.collection-group-header small {
  color: var(--ink-faint);
  font-size: 10px;
}
.group-chevron {
  flex: 0 0 auto;
  width: 12px;
  color: var(--ink-faint);
  font-size: 13px;
  line-height: 1;
  text-align: center;
}
.collection-group {
  display: grid;
  align-content: start;
  gap: 6px;
}
.collection-group + .collection-group {
  margin-top: 6px;
}
.collection-group .collection-item {
  margin-left: 6px;
}
.collection-item {
  appearance: none;
  border: 1px solid transparent;
  box-shadow: 0 1px 2px rgba(38, 42, 33, 0.03);
}
.collection-item:hover {
  border-color: var(--theme-warning-border, #e5d8c6);
  box-shadow: var(--shadow-sm);
}
.collection-item.selected {
  border-color: var(--theme-warning-border, #d8c3a5);
  box-shadow:
    inset 3px 0 var(--accent),
    var(--shadow-sm);
}
.collection-loading,
.collection-error {
  margin: 10px 4px;
  padding: 10px 12px;
  color: var(--ink-faint);
  font-size: 11px;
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
  color: var(--ink-faint);
  font-size: 10px;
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
  border-color: var(--theme-warning-border, #d8c3a5);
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
  width: 100%;
  height: 58px;
  min-height: 58px;
  max-height: 58px;
  margin: 0;
  padding: 4px 6px 4px calc(4px + var(--outline-depth, 0) * 16px);
  overflow: visible;
  border: 1px solid var(--theme-warning-border, #ebe7de);
  border-radius: 9px;
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  line-height: 1.2;
  text-align: left;
  text-decoration: none;
}
.collection-item-main {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  gap: 9px;
  height: 100%;
  padding: 5px 6px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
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
  color: var(--ink-faint);
  cursor: pointer;
}
.outline-toggle:hover,
.outline-toggle:focus-visible {
  color: var(--accent);
  background: var(--canvas);
}
.collection-item-main:focus-visible {
  outline: 3px solid rgba(180, 119, 63, 0.25);
  outline-offset: 0;
}
.collection-item:focus-visible {
  outline: 3px solid rgba(180, 119, 63, 0.25);
  outline-offset: 1px;
}
.collection-item :global(.entity-glyph) {
  flex: 0 0 40px;
}
.collection-item .item-copy {
  display: grid;
  min-width: 0;
  align-content: center;
  gap: 4px;
  overflow: hidden;
}
.collection-item .item-copy strong {
  overflow: hidden;
  color: var(--ink);
  font-size: 13px;
  font-weight: 700;
  line-height: 1.15;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.collection-item .item-copy small {
  width: max-content;
  max-width: 220px;
  margin: 0;
  padding: 3px 6px;
  border-radius: 4px;
  background: var(--theme-warning-bg, #f4f0e8);
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  white-space: nowrap;
}
.plugins-list .search-state {
  margin: 0;
  padding: 28px 16px;
  color: var(--ink-faint);
  font-size: 11px;
  text-align: center;
}
.primary-button:active {
  transform: translateY(1px);
}
.editor-header > div:first-child {
  min-width: 0;
}
.editor-header h2 {
  overflow-wrap: anywhere;
}
.collection-search,
.property-field input,
.property-field select {
  transition:
    border-color 0.16s ease,
    box-shadow 0.16s ease;
}
.collection-search:focus-within {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px rgba(180, 119, 63, 0.1);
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
  .welcome {
    min-height: 680px;
    padding-top: 42px;
  }
  .welcome h1 {
    font-size: clamp(43px, 13vw, 56px);
  }
  .welcome p {
    font-size: 14px;
  }
  .workspace-grid {
    gap: 12px;
    padding: 0 17px 25px;
  }
  .editor-header {
    min-height: 62px;
    gap: 10px;
  }
  .editor-header-controls {
    align-items: flex-end;
  }
  .editor-footer {
    align-items: flex-start;
    flex-wrap: wrap;
  }
}

@container workbench (max-width: 430px) {
  .welcome {
    min-height: 650px;
    padding: 38px 18px;
  }
  .welcome h1 {
    font-size: clamp(40px, 12vw, 50px);
  }
  .welcome p {
    max-width: 34ch;
  }
  .marker-sword {
    left: 8%;
  }
  .marker-tree {
    left: 31%;
  }
  .art-card {
    right: 18px;
    bottom: 34px;
    width: 218px;
    padding: 18px;
  }
  .art-card strong {
    margin: 13px 0 20px;
    font-size: 18px;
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
.empty-create {
  padding: 9px 11px;
  border: 1px solid var(--theme-warning-border, #d8c3a5);
  border-radius: 8px;
  background: var(--accent-dark);
  color: var(--on-accent);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.empty-create-actions {
  position: relative;
  display: grid;
  gap: 8px;
  width: max-content;
  max-width: 100%;
}
.empty-create-actions .empty-create {
  width: 100%;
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
  min-width: 220px;
  max-width: min(320px, calc(100vw - 48px));
  padding: 5px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.map-provider-menu button {
  border: 0;
  border-radius: 5px;
  padding: 8px 9px;
  background: transparent;
  color: var(--ink);
  text-align: left;
  font: inherit;
  white-space: nowrap;
  cursor: pointer;
}
.map-provider-menu button:hover,
.map-provider-menu button:focus-visible {
  background: var(--surface-muted);
}
.map-provider-menu button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.map-provider-menu button:disabled:hover {
  background: transparent;
}
.map-provider-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.map-provider-row [role="menuitem"] {
  flex: 1;
  display: flex;
  align-items: center;
}
.map-help {
  flex: 0 0 24px;
  width: 24px;
  height: 24px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid rgba(255, 255, 255, 0.18);
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.08);
  color: #f4f1ea;
  font:
    700 12px/1 Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
  line-height: 1;
  text-align: center;
  cursor: help;
}
.map-help:hover,
.map-help:focus-visible {
  border-color: rgba(255, 255, 255, 0.28);
  background: rgba(255, 255, 255, 0.12);
  color: #ffffff;
}
.map-help-wrapper {
  position: relative;
  display: flex;
  align-items: center;
}
.map-help-tooltip {
  position: absolute;
  top: calc(100% + 8px);
  right: 0;
  width: 240px;
  padding: 8px 10px;
  border-radius: 6px;
  background: var(--ink);
  color: var(--surface);
  font: 400 11px/1.4 var(--font-body, system-ui, sans-serif);
  box-shadow: 0 8px 20px rgba(38, 42, 33, 0.18);
  opacity: 0;
  visibility: hidden;
  transform: translateY(4px);
  transition:
    opacity 0.15s ease,
    transform 0.15s ease,
    visibility 0.15s;
  z-index: 3;
  pointer-events: none;
}
.map-help-tooltip::after {
  content: "";
  position: absolute;
  top: -5px;
  right: 6px;
  width: 10px;
  height: 10px;
  background: var(--ink);
  transform: rotate(45deg);
}
.map-help-wrapper:hover .map-help-tooltip,
.map-help:focus-visible + .map-help-tooltip,
.map-help:focus + .map-help-tooltip {
  opacity: 1;
  visibility: visible;
  transform: translateY(0);
  pointer-events: auto;
}
.empty-map-provider-menu {
  z-index: 30;
  top: auto;
  bottom: calc(100% + 6px);
  right: auto;
  left: 50%;
  width: 240px;
  transform: translateX(-50%);
}
/* Keep help inside the empty collection's scroll viewport. */
.empty-map-provider-menu .map-provider-row {
  flex-wrap: wrap;
}
.empty-map-provider-menu .map-help-wrapper {
  display: contents;
}
.empty-map-provider-menu .map-help-tooltip {
  display: none;
  position: static;
  /* Grow upward so revealing help never moves the pointer off the button. */
  order: -1;
  flex: 0 0 100%;
  width: auto;
  white-space: normal;
  text-align: left;
}
.empty-map-provider-menu .map-help-tooltip::after {
  display: none;
}
.empty-map-provider-menu .map-help:hover + .map-help-tooltip,
.empty-map-provider-menu .map-help:focus + .map-help-tooltip {
  display: block;
  opacity: 1;
  visibility: visible;
}
.empty-create:hover {
  background: var(--warning-line);
}

.plugins-toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 0 12px;
}
.muted-note {
  color: var(--ink-faint);
  font-size: 10px;
}
.plugins-note {
  margin: 0 0 10px;
  padding: 9px 12px;
  border: 1px solid var(--theme-success-border, #d9e6db);
  border-radius: 8px;
  background: var(--theme-success-bg, #f2f8f3);
  color: var(--theme-success-text, #3f6b4c);
  font-size: 11px;
}
.plugins-list {
  min-height: 200px;
  max-height: min(620px, calc(100vh - 260px));
  overflow-y: auto;
  padding: 4px 0 8px;
}
.panel-hero {
  display: grid;
  grid-template-columns: 40px 1fr;
  gap: 14px;
  padding: 16px 16px 14px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
}
.panel-hero .hero-icon {
  width: 40px;
  height: 40px;
  display: grid;
  place-items: center;
  border-radius: 11px;
  background: var(--accent-dark);
  color: var(--on-accent);
}
.hero-copy .kicker {
  color: var(--accent);
  font:
    700 10px/1 Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.hero-copy strong {
  display: block;
  margin-top: 3px;
  color: var(--ink);
  font: 600 16px/1.15 var(--font-display, Georgia, serif);
}
.hero-copy p {
  margin: 6px 0 0;
  max-width: 640px;
  color: var(--ink-soft);
  font:
    400 12.5px/1.5 Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.hero-stats {
  grid-column: 2;
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 2px;
}
.stat-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 9px;
  border-radius: 999px;
  background: var(--surface-warm);
  border: 1px solid var(--line-soft);
  color: var(--ink-muted);
  font:
    600 11px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.plugin-card {
  padding: 18px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  box-shadow:
    0 1px 0 rgba(48, 44, 38, 0.03),
    0 8px 24px rgba(48, 44, 38, 0.04);
  transition:
    border-color 0.14s ease,
    box-shadow 0.14s ease,
    transform 0.14s ease;
}
.plugin-card:hover {
  border-color: var(--theme-warning-border, #e0d6c4);
  box-shadow: 0 8px 24px rgba(48, 44, 38, 0.08);
  transform: translateY(-1px);
}
.plugin-card + .plugin-card {
  margin-top: 14px;
}
.plugin-card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.plugin-card-title {
  min-width: 0;
}
.plugin-card-title strong {
  display: block;
  font: 500 17px/1.2 var(--font-display);
}
.plugin-id {
  display: block;
  margin-top: 3px;
  color: var(--ink-faint);
  font-size: 10px;
}
.plugin-badges {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 5px;
}
.plugin-badge {
  padding: 3px 7px;
  border-radius: 5px;
  background: var(--theme-warning-bg, #f0ece5);
  color: var(--ink-soft);
  font-size: 9px;
  font-weight: 800;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.plugin-badge.badge-off {
  background: var(--theme-warning-bg, #efe9dd);
  color: var(--ink-faint);
}
.plugin-badge.beta {
  background: var(--theme-warning-bg, #f7ead3);
  color: var(--theme-warning-text, #936525);
}
.plugin-badge.experimental {
  background: var(--theme-danger-bg, #f5e0da);
  color: var(--theme-danger-text, #a1482f);
}
.plugin-badge.danger {
  background: var(--theme-danger-bg, #f5e0da);
  color: var(--theme-danger-text, #a1482f);
}
.plugin-card-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 13px;
  margin-top: 10px;
  color: var(--ink-faint);
  font-size: 10px;
}
.plugin-warning {
  margin: 10px 0 0;
  padding: 8px 10px;
  border: 1px solid var(--theme-warning-border, #ecd9bb);
  border-radius: 7px;
  background: var(--theme-warning-bg, #fcf5ea);
  color: var(--warning);
  font-size: 11px;
  line-height: 1.45;
}
.plugin-error {
  margin: 8px 0 0;
  color: var(--theme-danger-text, #a1482f);
  font-size: 11px;
  line-height: 1.45;
}
.plugin-muted {
  margin: 8px 0 0;
  color: var(--ink-faint);
  font-size: 10px;
}
.plugin-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 11px;
}
.plugin-actions .quiet-button {
  padding: 7px 10px;
  font-size: 11px;
}
.plugin-toggle {
  padding: 8px 16px;
  border: 1px solid var(--accent);
  border-radius: 8px;
  background: var(--accent);
  color: var(--on-bright-accent);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
  box-shadow: 0 4px 10px rgba(180, 119, 63, 0.18);
  transition:
    background 0.16s ease,
    transform 0.16s ease;
}
.plugin-toggle:hover {
  background: #a86b37;
}
.plugin-toggle.on {
  background: var(--surface);
  border-color: var(--theme-warning-border, #d8c3a5);
  color: var(--ink-soft);
  box-shadow: none;
}
.plugin-toggle.on:hover {
  background: var(--surface-muted);
  color: var(--ink);
}
.plugin-toggle:disabled {
  opacity: 0.55;
  cursor: wait;
}
.plugin-toggle:active {
  transform: translateY(1px);
}
.version-list {
  margin-top: 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  overflow: hidden;
}
.version-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 9px 11px;
  background: var(--surface);
}
.version-row + .version-row {
  border-top: 1px solid var(--line);
}
.version-copy {
  min-width: 0;
}
.version-name {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px;
  color: var(--ink);
  font-size: 12px;
  font-weight: 700;
}
.version-detail {
  display: block;
  margin-top: 3px;
  color: var(--ink-faint);
  font-size: 10px;
}
.version-tag {
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--theme-warning-bg, #f0ece5);
  color: var(--ink-soft);
  font-size: 8px;
  font-weight: 800;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.version-tag.latest {
  background: var(--theme-success-bg, #e4efdf);
  color: var(--theme-success-text, #3f6b4c);
}
.version-tag.selected {
  background: var(--accent-dark);
  color: var(--on-accent);
}
.version-tag.bundled {
  background: var(--theme-info-bg, #e8e4ee);
  color: var(--theme-info-text, #6a5b8a);
}
.version-tag.signed {
  background: var(--theme-success-bg, #e4efdf);
  color: var(--theme-success-text, #3f6b4c);
}
.version-tag.unsigned {
  background: var(--theme-danger-bg, #f5e0da);
  color: var(--theme-danger-text, #a1482f);
}
.version-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 3px;
}
.version-actions .quiet-button {
  padding: 6px 8px;
  font-size: 10px;
}
.plugin-details {
  margin-top: 12px;
}
.plugin-details summary {
  color: var(--ink-soft);
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
}
.plugin-details-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 10px;
  margin-top: 11px;
}
.plugin-detail-section {
  padding: 11px 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--canvas);
}
.plugin-detail-section h4 {
  margin: 0 0 7px;
  color: var(--ink-soft);
  font-size: 9px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
}
.plugin-detail-list {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.plugin-detail-list li {
  color: var(--ink-soft);
  font-size: 11px;
  line-height: 1.35;
}
.plugin-detail-list li.capability-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
}
.capability-name {
  min-width: 0;
  overflow-wrap: anywhere;
}
.plugin-detail-list li.granted {
  color: var(--ink);
}
.plugin-detail-list li.provides {
  color: var(--theme-success-text, #3f6b4c);
}
.plugin-detail-list li.consumes {
  color: var(--warning);
}
.plugin-detail-list li.muted-item {
  color: var(--ink-faint);
}
.plugin-detail-list code {
  color: var(--accent-dark);
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.95em;
}
.cap-mark {
  flex: 0 0 auto;
  margin-left: auto;
  color: var(--ink-faint);
}
li.granted .cap-mark {
  color: var(--theme-success-text, #6fa276);
}

@container workbench (max-width: 600px) {
  .version-row {
    align-items: flex-start;
    flex-direction: column;
  }
  .version-actions {
    justify-content: flex-start;
  }
  .plugin-card-head {
    flex-direction: column;
  }
  .plugin-badges {
    justify-content: flex-start;
  }
}
</style>
