<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { isBundledLabel, manifestText, schemaLabels, setPackageLocalizations } from "$lib/i18n/manifest-copy";
import { ui } from "$lib/i18n/ui";
import { displayLanguage, menuCatalogs, messages } from "$lib/i18n";
import { loreFieldLabel, loreTypeLabel } from "$lib/i18n/lore-labels";
import { remoteTarget } from "$lib/ai/remote";
import { onMount, tick, untrack } from "svelte";
import { MediaQuery } from "svelte/reactivity";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { appVersion, appVersionSyncFallback } from "$lib/appVersion";
const logoUrl = "/branding/logo.png";
import { revokeAllResolvedAssetUrls } from "$lib/assets/resolve";
import CheckpointReviewDialog from "$lib/CheckpointReviewDialog.svelte";
import type { RecentProjectSetting as RecentProject } from "$lib/project/types";
import type { CheckpointChoice, CheckpointReview } from "$lib/project/client";
import LocationView from "$lib/location/LocationView.svelte";
import { LocationStore, isRevisionConflict, type PluginNavigationItem } from "$lib/location/location-store.svelte";
import { installShellEditorHost, setShellEntityOpener, shellEditorHost } from "$lib/editor/shell-host";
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
  type PluginPackageReview,
  type PluginUpgradePlan,
  type AiSettings,
  type AiConnection,
  type AiProviderStatus,
  type AiStreamEvent,
  type AiIndexStatus,
  type ModuleSchemaOverlay,
  type EntityTypeColor,
  type MapFeatureSearchResult,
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
} from "../../packages/module-api/src/index";
import { buildModuleContext } from "$lib/modules/context";
import { fieldAppliesToEntity as fieldAppliesToEnabledTypes } from "$lib/modules/fields";
import {
  contributedRelationshipFields,
  counterpartId,
  counterpartIds,
  coveredRelationshipIds,
  groupedRelationshipFields,
  manifestOwningRelationshipType,
} from "$lib/modules/contributed-fields";
import { isManuscriptType, WRITING_FEATURES } from "$lib/writing/outline";
import {
  emptyShellNavigationHistory,
  shellHistoryBack,
  shellHistoryForward,
  type ShellLocation,
  type ShellNavigationHistory,
} from "$lib/navigation/history";
import { type OpenIntent } from "$lib/navigation/open-intent";
import {
  isTabShortcut,
  captureTabGroupShortcut,
  tabShortcutForKey,
  type TabShortcut,
} from "$lib/navigation/tab-shortcuts";
import {
  activeGroup,
  activeTab,
  activateTab,
  canDuplicateTab,
  closeAllTabs,
  closeOtherTabs,
  closeTab,
  closeTabsToRight,
  createTabsState,
  discardTab,
  duplicateTab,
  findTab,
  findTabByIdentity,
  mostRecentTabForSection,
  liveEntryId,
  moveTab,
  focusGroup,
  groupActiveTab,
  moveTabToGroup,
  setSplitRatio,
  type ShellTabGroup,
  parseTabsState,
  pruneTabs,
  reopenClosedTab,
  serializeTabsState,
  setTabPinned,
  tabIdentity,
  tabsStorageKey,
  type NewTab,
  type ShellTab,
  type ShellTabsState,
  type TabIcon,
} from "$lib/navigation/tabs";
import {
  presentCollectionPage,
  type LanguagePane,
  type WorkspaceSection,
  type ProjectSection,
  type SettingsSection,
  type CollectionResult,
  workspaceCollectionTabs,
  workspaceSectionViewNav,
  workspaceModuleId,
} from "$lib/modules/workspace";
import {
  LANGUAGE_HOST_SURFACE,
  WRITING_HOST_SURFACE,
  schemaEntityTypeIds,
  viewRenderer,
  workspaceSectionLabel,
} from "$lib/modules/workspace-presentation";
import {
  chronologyRangeError,
  chronologyWarnings,
  firstEraCalendarId,
  isChronologyDateKey,
  isChronologyPropertyField,
  isEraRelationshipField,
  type EraContext,
} from "$lib/modules/chronology";
import { referenceLabel } from "$lib/entity-lifecycle/referenceLabels";
import * as calendarCache from "$lib/chronology/calendarCache";
import * as eraContextCache from "$lib/chronology/eraContextCache";
import { formatWithCalendar, type CalendarDefinition } from "../../packages/modules/timeline/src/calendar";
import { observeModalDialogs } from "$lib/shell/modal-dialogs";
import { anyRectOverlaps, reserveMenuSpace } from "$lib/plugins/popover-overlap";
import {
  createWebviewFocusRouter,
  hasPaneControlFocus,
  runWebviewOperation,
  sameWebviewInstance,
  type WebviewMountPlan,
  emptyWebviewPool,
  evicted,
  findWebviewEntry,
  markReady,
  pruneHidden,
  prunePlugins,
  pruneTabs as pruneWebviewPoolTabs,
  removeWebviews,
  retainSet,
  touch as touchWebviewPool,
  webviewRefs,
  type WebviewInstanceRef,
  type WebviewPool,
} from "$lib/plugins/webview-pool";
import ExtensionDialog from "$lib/plugins/ExtensionDialog.svelte";
import ExtensionPermissions from "$lib/plugins/ExtensionPermissions.svelte";
import { CatalogRefresh } from "$lib/plugins/catalog-refresh.svelte";
import { matchesRelease, type ExtensionNotice, type InstallProgress } from "$lib/plugins/extensions";
import { LocationGroups, type NewTabOptions } from "$lib/location/location-groups";
import { isHistoryShortcut } from "../../packages/modules/history-shortcuts";
import {
  emptyAiProvider,
  mergePromptTemplates,
  overlayFromTemplates,
  type PromptOverlay,
  type PromptTemplate,
} from "$lib/ai/promptTemplates";
import AppSidebar from "$lib/shell/AppSidebar.svelte";
import GlobalToolbar from "$lib/shell/GlobalToolbar.svelte";
import PaneResizeHandle from "$lib/shell/PaneResizeHandle.svelte";
import { MIN_PANE_WIDTH, splitPosition } from "$lib/shell/split-layout";
import type { TabDropTarget } from "$lib/shell/tab-drag";
import TabStrip from "$lib/shell/TabStrip.svelte";
import { focusTabControl, watchTabStripLayout } from "$lib/shell/tab-strip-focus.svelte";
import {
  breadcrumbViewLabel,
  houseTreeTabPresentation,
  inactiveTabLabels,
  shellBreadcrumbs,
  tabTitleFromBreadcrumbs,
} from "$lib/shell/breadcrumbs";
import { workspaceIcon } from "$lib/shell/workspace-icons";
import HostGuide from "$lib/guides/HostGuide.svelte";
import { LORE_GUIDE_ID, loreGuideSteps, TIMELINE_GUIDE_ID, timelineGuideSteps } from "$lib/guides";
import type { GuideStep } from "$lib/guides/types.ts";
import { type EntityFieldsTab, type EntityFieldsTabId } from "$lib/shell/entityFields";
import { ensureProjectProfilePresets } from "$lib/lore/profileStore";
import { canEditLoreProfile as entityTypeCanHaveProfile } from "$lib/lore/profile";
import { notifyProfileTimelineChanged } from "$lib/lore/profileStore";
import { backupSummary, backupView, monitorBackup, refreshBackup } from "$lib/git/backup";
import StatusCenter, { type StatusCenterItem, type StatusCenterTone } from "$lib/shell/StatusCenter.svelte";
import "$lib/shell/appearance.css";
import "$lib/shell/controls.css";
import QuickOpen from "$lib/shell/QuickOpen.svelte";
import TemplateGallery, { type TemplateGroup } from "$lib/shell/TemplateGallery.svelte";
import type { HomeCreation } from "$lib/shell/ProjectHome.svelte";
import EntityGlyph from "$lib/entity-colors/EntityGlyph.svelte";
import { DEFAULT_TYPE_COLOR } from "$lib/entity-colors/presets";
import { FALLBACK_ICON } from "$lib/entity-icons/catalog";
import { trapModalTab } from "$lib/shell/modalFocus";
import { quickOpenCreation, quickOpenDestination, rankQuickOpenItems, type QuickOpenItem } from "$lib/quick-open/model";
import SchemaFieldInput from "$lib/schema-workbench/SchemaFieldInput.svelte";
import {
  overlayValidationStatus,
  primarySchemaNamespace,
  summarizePackageCounts,
  managedSchemaPluginReason,
  schemaOverlayWorkbenchAllowed,
} from "$lib/schema-workbench";
import { allowLeaveSchemaEditor, isSchemaEditorDirty } from "$lib/schemaEditorGuard";
import RelationshipMetadataDialog from "$lib/RelationshipMetadataDialog.svelte";
import AssetDialog from "$lib/AssetDialog.svelte";
import ExternalImportDialog from "$lib/ExternalImportDialog.svelte";
import EntityHoverCard from "$lib/EntityHoverCard.svelte";
import { confirmDialog, dialogState, promptDialog, recentProjectDialog, saveDiscardDialog } from "$lib/dialogs.svelte";
import DialogHost from "$lib/DialogHost.svelte";
import loreManifestJson from "../../packages/modules/lore/manifest.json";
import timelineManifestJson from "../../packages/modules/timeline/manifest.json";
import writingManifestJson from "../../packages/modules/writing/manifest.json";
import { lexiconExport, normalizeLexeme, type LexemeValue } from "../../packages/modules/language/src/lexeme";
import languageManifestJson from "../../packages/modules/language/manifest.json";
import housesManifestJson from "../../packages/modules/houses/manifest.json";
import {
  cacheUpdateChannelPreference,
  DOWNLOAD_PAGE,
  normalizeUpdateChannelPreference,
  openDownloadPage,
  updateInstall,
  type UpdateChannelPreference,
} from "$lib/appUpdate.ts";
import { AppUpdates } from "$lib/app-updates.svelte";
import { HOUSE_TYPE, PERSON_TYPE } from "$lib/houses/model.ts";
import EntityIdentityDialog from "$lib/entity-lifecycle/EntityIdentityDialog.svelte";
import MutationStatus from "$lib/entity-lifecycle/MutationStatus.svelte";
import { archiveConfirmOptions } from "$lib/entity-lifecycle/archive.ts";
import {
  namesakeContext,
  describeNamesakes,
  toAsyncEntityPage,
  toShellSortDirection,
  toShellSortField,
  type AsyncEntityOption,
  type AsyncEntitySearchFn,
  type AsyncEntitySearchQuery,
} from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import { ENTITY_ACTIONS } from "$lib/entity-lifecycle/vocabulary.ts";
import { Boxes, Home, Plus, Puzzle, Settings, X, ChevronLeft, ChevronRight } from "@lucide/svelte";
import { LANGUAGE_PLUGIN_ID, languageResumeMessage, parseLanguageStateEvent } from "$lib/modules/language-bridge";
import { WRITING_PLUGIN_ID, parseWritingStateEvent, type WritingBridgeShortcut } from "$lib/modules/writing-bridge";
import {
  applyThemePreference,
  normalizeProjectThemePack,
  cacheThemePackTokens,
  cacheThemePreference,
  collectInstalledThemePacks,
  normalizeThemePackRef,
  normalizeThemePreference,
  overlayForThemePack,
  readCachedThemePackTokens,
  readCachedThemePreference,
  resolveAppliedTokens,
  resolveTheme,
  resolvedPackTokenCache,
  type InstalledThemePack,
  type ThemePackRef,
  type ThemePreference,
} from "$lib/theme";
import {
  GREGORIAN_CALENDAR_ID,
  compareRuntimeTimestamps,
  reversedDateRange,
  isCompleteCalendarDate,
  isGregorianCalendarId,
  parseCalendarDate,
  serializeCalendarDate,
  type CalendarDate,
} from "$lib/date";
import { isEmptyFieldValue } from "$lib/fields/persistence";
import { fieldDisplayValue } from "$lib/fields/values";
import { populationError } from "$lib/lore/place";
import { createFieldChanged, defaultCreateFieldValue, isCreateValuePopulated } from "$lib/shell/create-form-values";
import { friendlyError, rawErrorMessage } from "$lib/shell/errors";
import { isMapsProviderField } from "$lib/maps/provider-fields";
installShellEditorHost();
setShellEntityOpener((entityId, options) => {
  const loc = focusedLocation();
  if (locations.redirectEntry(loc, entityId)) return;
  void openEntityById(entityId, loc, false, options?.newTab);
});

type InstalledModule = ProjectModuleManifest;
type AiFieldSuggestion = { value: unknown; rationale: string; confidence: string };
type CreateOption = { key: string; module: InstalledModule; template: EntityTemplate };
type CreateField = { namespace: string; field: FieldDefinition; required: boolean };
type CreateDialogView = "templates" | "form";
type WorkspaceNavigationItem = {
  kind: "workspace";
  plugin: PluginAdminEntry;
  key: string;
  section: WorkspaceSection;
  title: string;
  beta: boolean;
  renderer: "workspace" | "maps";
  view?: PluginAdminEntry["views"][number];
};
type NavigationItem = WorkspaceNavigationItem | PluginNavigationItem;

const recentProjectsKey = "daena.recent-projects";
let settingsMigrated = false;
const initialThemePreference = readCachedThemePreference();
const initialCachedPackTokens = readCachedThemePackTokens();
const initialSystemPrefersDark =
  typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)").matches : false;
let themePreference = $state<ThemePreference>(initialThemePreference);
let themePack = $state<ThemePackRef | null>(null);
let projectThemePack = $state<ReturnType<typeof normalizeProjectThemePack>>({ mode: "follow" });
let themePacks = $state<InstalledThemePack[]>([]);
const appUpdates = new AppUpdates({
  projectRoot: () => projectInfo?.root ?? null,
  confirm: (tag) =>
    confirmDialog({
      title: $messages.settings.installTitle(tag),
      message: ready ? $messages.settings.installPrompt : $messages.settings.installLauncherPrompt,
      confirmLabel: $messages.settings.installUpdate,
      cancelLabel: $messages.settings.later,
    }),
  prepare: prepareUpdateInstall,
  finish: finishUpdateInstall,
});
let updateSettingsLoaded = $state(false);
$effect(() => {
  if (updateSettingsLoaded && appUpdates.enabled) return untrack(() => appUpdates.watch());
});
applyThemePreference(
  initialThemePreference,
  document.documentElement,
  initialSystemPrefersDark,
  initialCachedPackTokens?.[resolveTheme(initialThemePreference, initialSystemPrefersDark)] ?? null,
);

let ready = $state(false);
let error = $state("");
let projectTransitionBusy = $state(false);
let projectTransitionMessage = $state("");
let projectTransitionClosing = $state(false);
function homeNewTab(): NewTab {
  return { id: crypto.randomUUID(), location: { kind: "home" }, title: $ui("Home"), icon: { kind: "home" } };
}
function freshShellTabs(): ShellTabsState {
  return createTabsState(homeNewTab(), "main", Date.now());
}
let shellTabs = $state<ShellTabsState>(freshShellTabs());
const shellNavigationHistory = $derived(activeTab(shellTabs).history);
$effect(() => {
  void shellTabs;
  void ready;
  if (typeof window === "undefined") return;
  const timer = window.setTimeout(() => persistShellTabs(), 400);
  return () => window.clearTimeout(timer);
});
let shellNavigationBusy = $state(false);
let finalizingClose = $state(false);
let closingWebviews = $state(false);
/**
 * Embedded webviews the shell keeps alive (Writing and Language). The host owns what exists; this record decides which
 * instances the next mount keeps (`retainSet`) and which are unmounted when their tab or plugin goes. Shell-global:
 * one pool for every location. Each SandboxView owns visibility after its native mount.
 */
let webviewPool = $state<WebviewPool>(emptyWebviewPool);
/**
 * The pane each Language instance was created with, and for which language. The mount key contains it (it is the
 * mount's `state` param), so the pane the user moved to since would make every later mount look like a different
 * document and recreate the webview. A pooled instance keeps the state it was created with; `language.resume`
 * carries the current pane. Used only while the pool still knows the instance (see `languageMountState`).
 */
const languageCreatedState = new Map<string, { entityId: string | undefined; pane: LanguagePane }>();
let calendarDefinitions = $state<Record<string, CalendarDefinition>>({});
/** Bounded calendar entity list from paged queries — avoids scanning the full entity cache. */
let calendarEntities = $state<Entity[]>([]);
let entities = $state<Entity[]>([]);
let createEraContexts = $state<EraContext[]>([]);
let entityEditDialog = $state<{
  owner: LocationStore;
  returnFocus: () => void;
  entity: Entity;
  name: string;
  entityType: string | null;
  busy: boolean;
} | null>(null);
const locations = new LocationGroups({
  read: () => shellTabs,
  write: publishTabs,
  create: createLocation,
  hideWebviews,
  presentation: (store) => currentTabPresentation(store),
  canLeaveSettings: async (store) =>
    store.settingsSurface !== "project" || store.projectSection !== "fields" || allowLeaveSchemaEditor(),
});

// Publish the editor and its tabs in the same Svelte update. An outgoing
// panel can still read its previous props while its group is being removed.
let loc = $state.raw(locations.all()[0]);

function publishTabs(state: ShellTabsState) {
  loc = locations.get(state.activeGroupId);
  shellTabs = state;
}

function focusedLocation(): LocationStore {
  return loc;
}

function createLocation(groupId: string): LocationStore {
  const store: LocationStore = new LocationStore({
    project,
    get entities() {
      return entities;
    },
    get projectDiagnostics() {
      // The portable conflict still blocks export. During review, let both
      // editors commit their revision-checked drafts to SQLite first.
      return savingDraftsForReview ? [] : projectDiagnostics;
    },
    get calendarDefinitions() {
      return calendarDefinitions;
    },
    get ready() {
      return ready;
    },
    get projectInfo() {
      return projectInfo;
    },
    get adminPlugins() {
      return adminPlugins;
    },
    get moduleCount() {
      return modules.length;
    },
    get workspaceSectionOrder() {
      return workspaceSectionOrder;
    },
    confirmDialog: (options) => confirmDialog(options),
    saveDiscardDialog,
    setError: (message) => {
      error = message;
    },
    resetSelectionShellState: () => {
      if (createOwner === store || !createOwner) createEraContexts = [];
      if (createOwner === store) {
        showCreateForm = false;
        createOwner = null;
      }
    },
    recordShellDeparture: (location) => recordShellDeparture(location, store),
    redirectEntry: (id) => locations.redirectEntry(store, id),
    entrySaved: (id) => locations.entrySaved(store, id),
    mapLocationSaved: (id) => {
      for (const pane of locations.all()) {
        if (pane.selected?.id === id) {
          void pane.refreshSelectedMapLocations(id).catch((cause) => {
            error = friendlyError(cause);
          });
        }
      }
    },
    closePluginWebview: async (pluginId, instanceId) => {
      await runWebviewOperation(() => project.unmountPluginWebview(pluginId, instanceId)).catch(() => {});
    },
    dismissSettings: () => dismissSettings(store),
    openSettings: (nextSection) => openSettings(nextSection, store),
    openProjectCenter: (nextSection) => openProjectCenter(nextSection, store),
    clearGlobalQuery: () => {
      globalQuery = "";
    },
    refreshAdmin: async () => {
      await refreshAdmin();
    },
    pluginNavigationItemByKey: (key) => pluginNavigationItemByKey(key),
    appendEntityToCache: (entity) => {
      entities = [...entities, entity];
    },
    contextFor: (target) => contextFor(target ?? store.section),
    contextOwningRelationshipType: (relationshipType) => contextOwningRelationshipType(relationshipType, store),
    activeManifest: () => manifestForWorkspaceSection(store.section),
    activeModuleId: () => workspaceModuleId(store.section),
    definitions: () => definitions(store),
    chronologyDateDefinitions: () => chronologyDateDefinitions(store),
    namespaceForField: (definition) => namespaceForField(definition, store),
    sectionEnabled: () => sectionEnabled(store),
    mapsEnabled: () => mapsEnabled(),
    sectionEntityTypes: () => sectionEntityTypes(store),
    activeTabEntityTypes: () => activeTabEntityTypes(store),
    manifestForWorkspaceSection: (target) => manifestForWorkspaceSection(target),
    collectionTabsFor: (target) => collectionTabsFor(target),
    enabledWorkspaceSections: () => enabledWorkspaceSections(),
    allEntityTypesForSection: (target) => allEntityTypesForSection(target),
    sectionForEntityType: (entityType) => sectionForEntityType(entityType),
    collectionResult: () => collectionResult(store),
    housesModuleContext: () =>
      buildModuleContext(housesManifestJson as unknown as ModuleManifest, projectInfo?.root ?? "", {
        availableServices: enabledServices(),
      }),
    upsertEntityInCache: (entity) => upsertEntityInCache(entity),
    refreshAfterEntityMutation: (options) => {
      if (options?.removed && options.entityId) {
        pendingPluginRemovals = [...pendingPluginRemovals, { id: options.entityId, root: projectInfo?.root }];
        return Promise.resolve();
      }
      return refreshAfterEntityMutation(options);
    },
    loadEraContexts: (eraIds) => loadEraContexts(eraIds),
    notifyProfileTimelineChanged: (eventId) => notifyProfileTimelineChanged(eventId),
    loadProjectStatus: (includeGit) => loadProjectStatus(includeGit),
    get shownWebviewInstance() {
      return shellTabs.groups.find((group) => group.id === groupId)?.activeTabId ?? "";
    },
    get writingWebviewShown() {
      return writingShownFor(store);
    },
    get aiProvider() {
      return aiProvider;
    },
    get aiPromptTemplates() {
      return aiPromptTemplates;
    },
    markShownWebviewReady: (pluginId) => {
      webviewPool = markReady(webviewPool, { pluginId, instanceId: store.ctx.shownWebviewInstance }, true);
    },
    openExternal: (href) => {
      void shellEditorHost.openExternal(href);
    },
    openEntityFromWebview: (entityId, newTab, instanceId) => {
      if (shellNavigationBusy || projectTransitionBusy || closingWebviews) return;
      const external = instanceId === null;
      if (!external) {
        if (store.ctx.shownWebviewInstance !== instanceId || !webviewVisibleFor(store)) return;
        focusShellGroup(groupId);
      }
      if (store !== focusedLocation() || locations.redirectEntry(store, entityId)) return;
      void openEntityById(entityId, store, external, newTab);
    },
    runShellShortcut: (shortcut) => {
      if (!webviewVisibleFor(store)) return;
      focusShellGroup(groupId);
      if (focusedLocation() === store) runShellShortcut(shortcut);
    },
    openEntityEditDialog: (entity) => {
      void openEntityEditDialog(entity, store, true);
    },
    confirmWritingArchive: (entityId) => {
      void confirmWritingArchive(entityId, store);
    },
    mapsNavigationItem: () => mapsNavigationItem(),
    emptyInspectorDefinitions: () => emptyInspectorDefinitions(store),
    selectedRelationshipIds: (definition) => selectedRelationshipIds(definition, store),
    listenAiStream: (requestId, handler) =>
      listen<AiStreamEvent>(`ai-stream:${requestId}`, (event) => handler(event.payload)),
  });
  return store;
}
type LifecycleToast = { message: string; actionLabel?: string; onAction?: () => void };
let lifecycleToast = $state<LifecycleToast | null>(null);
let lifecycleToastHovered = $state(false);
let lifecycleToastFocused = $state(false);
let modules = $state<InstalledModule[]>([]);
let installedLocalizations = $state<InstalledModule[]>([]);
$effect(() => setPackageLocalizations(modules.length ? modules : installedLocalizations));
let globalQuery = $state("");
let quickOpenOpen = $state(false);
let quickOpenSearchLoading = $state(false);
let lastLanguageSyncKey = "";
$effect(() => {
  document.documentElement.lang = $displayLanguage;
  const menu = menuCatalogs[$displayLanguage];
  const windowTitles = Object.fromEntries(
    modules.map(({ id, name }) => [id, { source: name, title: $manifestText(id, "module", id, name) }]),
  );
  const key = JSON.stringify([$displayLanguage, menu, windowTitles]);
  if (key === lastLanguageSyncKey) return;
  lastLanguageSyncKey = key;
  void project.pluginLanguageSync($displayLanguage, menu, windowTitles).catch(() => {
    if (lastLanguageSyncKey === key) lastLanguageSyncKey = "";
  });
});
// At desktop zoom a stacked navigation bar can consume the entire viewport.
// Keep the user's rail preference intact when zoom returns to normal.
const compactWindow = new MediaQuery("(max-width: 760px) and (max-height: 600px)");
let railCollapsed = $state(localStorage.getItem("daena:rail-collapsed") === "true");

let name = $state("");
let selectedCreateKey = $state("");
let creationError = $state("");
let createFieldValues = $state<Record<string, unknown>>({});
let createDateCalendarByField = $state<Record<string, string>>({});
let createDocumentBody = $state("");
let showDiscardPrompt = $state(false);
let discardDialog = $state<HTMLElement | null>(null);
let discardReturnFocus: HTMLElement | null = null;
let pendingCreateDiscard = $state<(() => void) | null>(null);
let projectDiagnostics = $state<string[]>([]);
let savingDraftsForReview = $state(false);
let checkpointPrompt = $state<{ review: CheckpointReview; choose: (choice: CheckpointChoice | null) => void } | null>(
  null,
);
let archivedCount = $state(0);
let statusCenterOpen = $state(false);
let popoverGroup = $state<string | null>(null);
const tabStripPopoverOpen = $derived(popoverGroup !== null);
let railMenuOpen = $state(false);
let moduleSchemaOverlay = $state<ModuleSchemaOverlay>({ version: 1 });
let moduleSchemaPackage = $state<{
  schemas: Array<{ namespace: string; entityTypes: EntityTypeDefinition[]; fields: FieldDefinition[] }>;
  templates: EntityTemplate[];
} | null>(null);
let moduleSchemaBusy = $state(false);
let moduleSchemaMessage = $state("");
let moduleSchemaMessageIsError = $state(false);
let moduleSchemaRevision = $state(0);
let moduleSchemaContentRevision = $state("");
let moduleSchemaConflict = $state(false);
let moduleSchemaSaveRequestId = $state<string | null>(null);
let schemaPluginId = $state<string | null>(null);
let schemaPluginName = $state("");
let schemaEditorDirty = $state(false);
let schemaOverlayLoadToken = 0;
let schemaOverlayCache = $state<Record<string, ModuleSchemaOverlay>>({});
let schemaEntityCountsByType = $state<Record<string, number>>({});
let schemaEntityCountsLoaded = $state(false);
let displayVersion = $state(appVersionSyncFallback());

const MAP_NAVIGATION_SERVICE = "daena.maps/navigation";

function enabledServices() {
  return new Set(
    modules
      .filter((module) => module.enabled)
      .flatMap((module) => module.services.provides.map((service) => `${service.name}@${service.major}`)),
  );
}

function serviceAvailable(name: string, major: number) {
  return enabledServices().has(`${name}@${major}`);
}

function mapsEnabled() {
  return serviceAvailable(MAP_NAVIGATION_SERVICE, 1);
}

function schemaOverlayCandidates() {
  return modules
    .filter(
      (module) =>
        module.enabled &&
        schemaOverlayWorkbenchAllowed(module.id, module.capabilities) &&
        (module.schemas ?? []).some((schema) => (schema.entityTypes?.length ?? 0) > 0),
    )
    .map((module) => {
      const overlay =
        schemaPluginId === module.id ? moduleSchemaOverlay : (schemaOverlayCache[module.id] ?? { version: 1 });
      const counts = summarizePackageCounts(
        { schemas: module.schemas ?? [], templates: module.templates ?? [] },
        overlay,
      );
      const validation = overlayValidationStatus(overlay);
      return {
        id: module.id,
        name: module.name,
        typeCount: counts.types,
        fieldCount: counts.fields,
        templateCount: counts.templates,
        customization: counts.customized ? ("customized" as const) : ("default" as const),
        validationStatus: validation.status,
        validationMessage: validation.message,
      };
    })
    .sort((left, right) => left.name.localeCompare(right.name));
}

function managedSchemaPlugins() {
  return modules
    .filter(
      (module) =>
        module.enabled &&
        !schemaOverlayWorkbenchAllowed(module.id, module.capabilities) &&
        (module.schemas ?? []).some(
          (schema) => (schema.entityTypes?.length ?? 0) > 0 || (schema.fields?.length ?? 0) > 0,
        ),
    )
    .map((module) => ({
      id: module.id,
      name: module.name,
      reason: managedSchemaPluginReason(module.id),
    }))
    .sort((left, right) => left.name.localeCompare(right.name));
}

function moduleSupportsSchemaOverlay(moduleId: string) {
  return schemaOverlayCandidates().some((candidate) => candidate.id === moduleId);
}

function schemaReferenceEntityTypes(moduleId: string | null) {
  if (!moduleId) return [];
  const module = modules.find((candidate) => candidate.id === moduleId);
  if (!module) return [];
  const required = Object.entries(module.dependencies ?? {})
    .filter(([, dependency]) => dependency.required)
    .map(([id]) => id);
  const types: { id: string; name: string }[] = [];
  const seen = new Set<string>();
  for (const dependencyId of required) {
    const dependency = modules.find((candidate) => candidate.id === dependencyId && candidate.enabled);
    if (!dependency) continue;
    for (const schema of dependency.schemas ?? []) {
      for (const entityType of schema.entityTypes ?? []) {
        if (seen.has(entityType.id)) continue;
        seen.add(entityType.id);
        types.push({ id: entityType.id, name: $manifestText(dependency.id, "type", entityType.id, entityType.name) });
      }
    }
  }
  return types;
}
let aiSettings = $state<AiSettings>({
  connections: [],
  savedBindings: {},
  projectBindings: {},
  imageProvider: {
    enabled: false,
    id: "comfyui-local",
    name: "ComfyUI",
    adapter: "comfyui",
    endpoint: "http://127.0.0.1:8188",
    model: "",
  },
  consents: [],
});
let aiPromptTemplates = $state<PromptTemplate[]>(mergePromptTemplates());
let aiStatus = $state<AiProviderStatus | null>(null);
let aiModels = $state<string[]>([]);
let aiStructuredModels = $state<string[]>([]);
let aiModelsBusy = $state(false);
let aiModelsMessage = $state("");
let aiModelsMessageTimer: number | null = null;
let aiStatusTimer: number | null = null;
let aiIndexStatus = $state<AiIndexStatus | null>(null);
let aiIndexBusy = $state(false);
let aiIndexMessage = $state("");
let aiIndexMessageTimer: number | null = null;
let aiStatusRequest = 0;
let providerGeneration = 0;
let adminPlugins = $state<PluginAdminEntry[] | null>(null);
let missingPlugins = $state<MissingProjectPlugin[]>([]);
let adminBusy = $state(false);
let adminError = $state("");
let pluginActionId = $state<string | null>(null);
let installing = $state<InstallProgress>(null);
let installReview = $state<{ path: string; review: PluginPackageReview; downloaded: boolean } | null>(null);
let extensionNotice = $state<ExtensionNotice | null>(null);
let extensionTrigger = $state.raw<HTMLButtonElement | null>(null);
let extensionDialogError = $state("");
const catalogRefresh = new CatalogRefresh();
let catalogSavedAt = $state<number | null>(null);
let catalogSource = $state<"none" | "saved" | "fresh">("none");
let registryCatalog = $state<PluginCatalogEntry[]>([]);
let registryBusy = $state(false);
let registryError = $state("");
let upgradePreview = $state<{ entry: PluginAdminEntry; version: string; plan: PluginUpgradePlan } | null>(null);
let upgradeBusy = $state(false);
let confirmAction = $state<{
  title: string;
  message: string;
  confirmLabel: string;
  run: (granted: string[]) => Promise<void>;
  missingProjects?: string[];
  capabilities?: string[];
  selectedCapabilities?: string[];
} | null>(null);
let confirmBusy = $state(false);
let deleteTarget = $state<PluginAdminEntry | null>(null);
let deleteInput = $state("");
let deleteBusy = $state(false);
let deleteBackupPath = $state("");
let projectInfo = $state<ProjectInfo | null>(null);
const aiProvider = $derived(
  projectInfo?.root ? (aiSettings.projectBindings[projectInfo.root] ?? emptyAiProvider()) : emptyAiProvider(),
);
let projectStatusEpoch = 0;
let gitStatus = $state<GitStatus | null>(null);
let backupRoot = $derived(ready ? (projectInfo?.root ?? "") : "");
$effect(() => monitorBackup(backupRoot));
let showProjectMenu = $state(false);
let showExternalImport = $state(false);
let recentProjects = $state<RecentProject[]>([]);
let searchMatches = $state<Entity[] | null>(null);
let mapFeatureMatches = $state<MapFeatureSearchResult[] | null>(null);
let searchRequest = 0;
let showCreateForm = $state(false);
let createOwner: LocationStore | null = null;
let createDialogView = $state<CreateDialogView>("templates");
let templateQuery = $state("");
let returnToTemplate = $state<string>();
let createMoreDetailsOpen = $state(false);
let createBusy = $state(false);
let createDialogElement = $state<HTMLElement | null>(null);
let createDialogReturnFocus: HTMLElement | null = null;

const toastDurationMs = 3500;
function showToast(message: string) {
  error = message;
}
function showLifecycleToast(toast: LifecycleToast) {
  lifecycleToast = toast;
}
function dismissLifecycleToast() {
  lifecycleToast = null;
  lifecycleToastHovered = false;
  lifecycleToastFocused = false;
}
$effect(() => {
  if (!lifecycleToast || lifecycleToastHovered || lifecycleToastFocused) return;
  const timer = window.setTimeout(dismissLifecycleToast, toastDurationMs);
  return () => window.clearTimeout(timer);
});
$effect(() => {
  if (!error) return;
  const timeout = window.setTimeout(() => {
    error = "";
  }, toastDurationMs);
  return () => window.clearTimeout(timeout);
});
$effect(() => {
  const modalOpen =
    quickOpenOpen ||
    showCreateForm ||
    loc.aiRewriteOpen ||
    loc.editorFullscreen ||
    upgradePreview !== null ||
    confirmAction !== null ||
    deleteTarget !== null ||
    installReview !== null ||
    loc.metadataDialog !== null ||
    loc.assetDialog !== null ||
    deleteBackupPath !== "" ||
    showExternalImport ||
    entityEditDialog !== null ||
    loc.profileEditorOpen ||
    loc.fieldsDialogOpen;
  document.body.classList.toggle("modal-open", modalOpen);
  if (!modalOpen) return;
  const onKey = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || checkpointPrompt || dialogState.open) return;
    if (quickOpenOpen) {
      event.preventDefault();
      closeQuickOpen();
    } else if (showCreateForm) {
      if (event.isComposing) return;
      event.preventDefault();
      if (showDiscardPrompt) keepCreateEditing();
      else if (createDialogView === "templates" && templateQuery) {
        templateQuery = "";
        createDialogElement?.querySelector<HTMLInputElement>('[role="searchbox"]')?.focus();
      } else if (!createBusy) closeCreateForm();
    } else if (loc.profileEditorOpen) {
      // Profile and its nested preset dialog handle Escape after checking drafts.
      return;
    } else if (entityEditDialog) {
      event.preventDefault();
      if (!entityEditDialog.busy) closeEntityEditDialog();
    } else if (deleteBackupPath || deleteTarget || upgradePreview || installReview || confirmAction) {
      return; // The native dialog owns Escape, including its busy state.
    } else if (loc.aiRewriteOpen) {
      event.preventDefault();
      loc.dismissAiRewrite();
    } else if (loc.metadataDialog) {
      event.preventDefault();
      loc.metadataDialog = null;
    } else if (loc.assetDialog) {
      event.preventDefault();
      loc.assetDialog = null;
    }
    // EntityFieldsDialog owns Escape so it can await the Profile leave decision.
  };
  window.addEventListener("keydown", onKey, true);
  return () => {
    window.removeEventListener("keydown", onKey, true);
    document.body.classList.remove("modal-open");
  };
});

const activeModuleId = () => workspaceModuleId(loc.section);
const activeManifest = () => manifestForWorkspaceSection(loc.section);
const workspaceSectionOrder: WorkspaceSection[] = ["lore", "houses", "timeline", "writing", "language", "maps"];
function manifestForWorkspaceSection(target: WorkspaceSection): ModuleManifest | null {
  const moduleId = workspaceModuleId(target);
  const fromProject = modules.find((module) => module.id === moduleId);
  if (fromProject) return fromProject as unknown as ModuleManifest;
  if (target === "lore") return loreManifestJson as unknown as ModuleManifest;
  if (target === "timeline") return timelineManifestJson as unknown as ModuleManifest;
  if (target === "writing") return writingManifestJson as unknown as ModuleManifest;
  if (target === "language") return languageManifestJson as unknown as ModuleManifest;
  if (target === "houses") return housesManifestJson as unknown as ModuleManifest;
  return null;
}
function sectionEntityTypeDefs(target: WorkspaceSection) {
  return (
    manifestForWorkspaceSection(target)?.schemas.flatMap((schema) =>
      schema.entityTypes.map((entityType) => ({
        id: entityType.id,
        name: $manifestText(workspaceModuleId(target), "type", entityType.id, entityType.name),
      })),
    ) ?? []
  );
}
function builtinCollectionLabel(id: string, label: string) {
  if (id === "events") return $ui("Events");
  if (id === "calendars") return $ui("Calendars");
  if (id === "manuscripts") return $ui("Manuscripts");
  if (id === "reference") return $ui("Reference");
  return label;
}
function collectionTabsFor(target: WorkspaceSection) {
  return workspaceCollectionTabs(target, sectionEntityTypeDefs(target)).map((tab) => ({
    ...tab,
    label: builtinCollectionLabel(tab.id, tab.label),
  }));
}
function activeCollectionTab(
  target: WorkspaceSection = focusedLocation().section,
  loc: LocationStore = focusedLocation(),
) {
  const tabs = collectionTabsFor(target);
  const id = target === "timeline" ? loc.timelineView : target === "writing" ? loc.writingView : null;
  return (id ? tabs.find((tab) => tab.id === id) : undefined) ?? tabs[0];
}
function workspaceViewNavItems(loc: LocationStore) {
  const views = workspaceSectionViewNav(loc.section, sectionEntityTypeDefs(loc.section));
  if (loc.section === "lore") {
    const { library, wiki, graph } = $messages.workspace;
    const labels: Record<string, string> = { library, wiki, graph };
    return views.map((view) => ({ ...view, label: labels[view.id] ?? view.label }));
  }
  if (loc.section === "houses") {
    return views.map((view) => ({
      ...view,
      label: view.id === "tree" ? $messages.workspace.tree : $messages.sections.houses,
    }));
  }
  return views.map((view) => ({
    ...view,
    label: view.id === "timeline" ? $ui("Timeline") : builtinCollectionLabel(view.id, view.label),
  }));
}
function enabledWorkspaceSections() {
  return workspaceSectionOrder.filter((target) =>
    modules.some((module) => module.id === workspaceModuleId(target) && module.enabled),
  );
}
function entityTypePresentation(entityType: string | null): {
  definition: EntityTypeDefinition;
  pluginId: string;
} | null {
  if (!entityType) return null;
  for (const module of modules) {
    for (const schema of module.schemas) {
      const definition = schema.entityTypes.find((candidate) => candidate.id === entityType);
      if (definition) return { definition, pluginId: module.id };
    }
  }
  return null;
}
function iconForEntityType(entityType: string | null): {
  icon: IconRef;
  pluginId: string | null;
  iconColor: EntityTypeColor;
} {
  const presentation = entityTypePresentation(entityType);
  return presentation
    ? {
        icon: presentation.definition.icon,
        pluginId: presentation.pluginId,
        iconColor: presentation.definition.iconColor,
      }
    : { icon: FALLBACK_ICON, pluginId: null, iconColor: DEFAULT_TYPE_COLOR };
}
function workspaceEntityCount(target: WorkspaceSection) {
  const entityTypes = new Set(manifestForWorkspaceSection(target)?.schemas.flatMap(schemaEntityTypeIds) ?? []);
  return entities.filter((entity) => !entity.deleted && entityTypes.has(entity.entity_type ?? "")).length;
}
function recentlyUpdatedEntities() {
  return [...entities]
    .filter((entity) => !entity.deleted)
    .sort((left, right) => compareRuntimeTimestamps(right.updated_at, left.updated_at))
    .slice(0, 6);
}
function workspaceNavigationItems(): WorkspaceNavigationItem[] {
  return workspaceSectionOrder.flatMap((target) => {
    const plugin = (adminPlugins ?? []).find(
      (candidate) =>
        candidate.id === workspaceModuleId(target) && candidate.enabled && candidate.lifecycle.state === "active",
    );
    if (!plugin) return [];
    const view =
      target === "maps"
        ? plugin.views.find(
            (candidate) => viewRenderer(plugin, candidate) === "maps" && candidate.renderer?.type === "host-surface",
          )
        : target === "language" || target === "writing"
          ? plugin.views.find(
              (candidate) =>
                candidate.renderer?.type === "host-surface" &&
                candidate.renderer.id === (target === "language" ? LANGUAGE_HOST_SURFACE : WRITING_HOST_SURFACE),
            )
          : undefined;
    return [
      {
        kind: "workspace",
        plugin,
        key: `workspace:${plugin.id}`,
        section: target,
        title: workspaceSectionLabel(target, $messages.sections),
        beta: target === "maps",
        renderer: target === "maps" && view ? "maps" : "workspace",
        ...(view ? { view } : {}),
      },
    ];
  });
}
function enabledEntityTypes() {
  return new Set(
    modules.filter((module) => module.enabled).flatMap((module) => module.schemas.flatMap(schemaEntityTypeIds)),
  );
}
function loreProfileOwnerTypes() {
  const lore = modules.find((module) => module.id === "daena.lore" && module.enabled);
  return lore?.schemas.flatMap((schema) => schema.entityTypes.map((type) => type.id)) ?? [];
}
function loreProfileEntityTypeOptions() {
  const lore = modules.find((module) => module.id === "daena.lore" && module.enabled);
  return (
    lore?.schemas.flatMap((schema) =>
      schema.entityTypes.map((type) => ({
        id: type.id.includes(":") ? type.id : `daena.lore:${type.id}`,
        label: $manifestText(lore.id, "type", type.id, type.name),
      })),
    ) ?? []
  );
}
function canEditLoreProfile(entityType: string | null | undefined) {
  return entityTypeCanHaveProfile(entityType, loreProfileOwnerTypes());
}
function isTimelineEventEntity(entityType: string | null | undefined) {
  return entityType === "daena.timeline:event" || entityType === "daena.timeline:encounter";
}
function fieldAppliesToEntity(field: FieldDefinition, entityType?: string | null, moduleId = activeModuleId()) {
  return fieldAppliesToEnabledTypes(
    field,
    entityType,
    modules.length === 0 ? null : enabledEntityTypes(),
    schemaPluginId === moduleId ? moduleSchemaOverlay : null,
  );
}
function availableEditTypes(): string[] {
  const types = new Set<string>();
  for (const mod of modules) {
    if (!mod.enabled) continue;
    for (const schema of mod.schemas) for (const t of schema.entityTypes) types.add(t.id);
  }
  // Keep current selection visible even if its type is disabled/custom or from maps
  if (loc.selected?.entity_type) types.add(loc.selected.entity_type);
  if (entityEditDialog?.entity.entity_type) types.add(entityEditDialog.entity.entity_type);
  // Ensure map type is selectable if maps module exists in any state
  const hasMapDecl = modules.some((m) =>
    m.schemas.some((s) => schemaEntityTypeIds(s).includes("daena.maps:world-map")),
  );
  if (hasMapDecl) types.add("daena.maps:world-map");
  return [...types].sort((a, b) => entityTypeLabel(a).localeCompare(entityTypeLabel(b)));
}
function groupedEditTypes(): Array<{ heading: string; types: string[] }> {
  const enabled = new Set<string>();
  for (const mod of modules) {
    if (!mod.enabled) continue;
    for (const schema of mod.schemas) for (const t of schema.entityTypes) enabled.add(t.id);
  }
  if (loc.selected?.entity_type) enabled.add(loc.selected.entity_type);
  if (entityEditDialog?.entity.entity_type) enabled.add(entityEditDialog.entity.entity_type);
  if (modules.some((m) => m.schemas.some((s) => schemaEntityTypeIds(s).includes("daena.maps:world-map"))))
    enabled.add("daena.maps:world-map");
  const groups: Array<{ heading: string; types: string[] }> = [];
  for (const sec of workspaceSectionOrder) {
    const manifest = manifestForWorkspaceSection(sec);
    if (!manifest) continue;
    const secTypes = manifest.schemas.flatMap(schemaEntityTypeIds).filter((t) => enabled.has(t));
    if (secTypes.length === 0) continue;
    secTypes.sort((a, b) => entityTypeLabel(a).localeCompare(entityTypeLabel(b)));
    groups.push({ heading: workspaceSectionLabel(sec, $messages.sections), types: secTypes });
    for (const t of secTypes) enabled.delete(t);
  }
  if (enabled.size > 0) {
    const remaining = [...enabled].sort((a, b) => entityTypeLabel(a).localeCompare(entityTypeLabel(b)));
    groups.push({ heading: $ui("Other"), types: remaining });
  }
  return groups;
}
function sectionForEntityType(entityType: string | null): WorkspaceSection | null {
  if (!entityType) return null;
  for (const target of workspaceSectionOrder) {
    const types = manifestForWorkspaceSection(target)?.schemas.flatMap(schemaEntityTypeIds) ?? [];
    if (types.includes(entityType)) return target;
  }
  // Custom type not mapped to a known section - keep current section
  return null;
}
function editTypeWarning(): string | null {
  if (!entityEditDialog) return null;
  const from = entityEditDialog.entity.entity_type;
  const to = entityEditDialog.entityType;
  if (from === to) return null;
  // Maps and physical events have locked provider fields
  if (from === "daena.maps:world-map" || to === "daena.maps:world-map") {
    return $ui(
      "Maps store provider fields that only apply to maps. Changing away will hide map layers and source, changing into a map cannot restore them.",
    );
  }
  if (from === "daena.language:language" || to === "daena.language:language") {
    return $ui(
      "Languages own lexemes, phonemes and grammar records. Those records require the language type and will become read-only if the type changes.",
    );
  }
  // Generic field/relationship hiding
  const hasPopulated =
    Object.entries(loc.fields).some(([, v]) => !isEmptyFieldValue(v)) || loc.relationships.length > 0;
  if (hasPopulated)
    return $ui(
      "Fields and relationships that don't apply to the new type will be hidden but preserved. You can revert the type to restore them.",
    );
  return $ui("The entry will move to the collection for the new type.");
}
const definitions = (loc: LocationStore = focusedLocation()) => {
  const entityType =
    loc.selected?.entity_type ??
    (loc.section === "timeline" || loc.section === "writing"
      ? activeCollectionTab(loc.section, loc)?.entityTypes[0]
      : undefined);
  const active = manifestForWorkspaceSection(loc.section);
  if (!active) return [];
  return contributedRelationshipFields<FieldDefinition>(
    active,
    entityType,
    modules.filter((module) => module.enabled),
    modules.length === 0 ? null : enabledEntityTypes(),
    schemaPluginId === active.id ? moduleSchemaOverlay : null,
  );
};
function namespaceForField(definition: FieldDefinition, loc: LocationStore = focusedLocation()): string {
  const manifest = manifestForWorkspaceSection(loc.section);
  return primarySchemaNamespace(manifest?.schemas, {
    entityType: loc.selected?.entity_type,
    fieldKey: definition.key,
    fallback: workspaceModuleId(loc.section),
  });
}
function createOptions(): CreateOption[] {
  return modules
    .filter((module) => module.enabled)
    .flatMap((module) =>
      module.templates.map((template) => ({ key: `${module.id}:${template.id}`, module, template })),
    );
}
function createGroups(): TemplateGroup[] {
  const groups = new Map<string, TemplateGroup>();
  for (const option of createOptions()) {
    const { id, name } = option.module;
    const group: TemplateGroup = groups.get(id) ?? { id, label: $manifestText(id, "module", id, name), options: [] };
    group.options.push({
      key: option.key,
      label: templateName(option),
      description: templateDescription(option),
      ...iconForCreateOption(option),
    });
    groups.set(id, group);
  }
  // Installed manifests can arrive in a different order from the rail.
  const order = workspaceSectionOrder.map(workspaceModuleId);
  const rank = (group: TemplateGroup) => (order.includes(group.id) ? order.indexOf(group.id) : order.length);
  return [...groups.values()].sort((a, b) => rank(a) - rank(b));
}
function templateName(option: CreateOption) {
  return $manifestText(option.module.id, "template", option.template.id, option.template.name);
}
function templateActionName(option: CreateOption) {
  const label = templateName(option);
  return isBundledLabel(option.module.id, "template", option.template.id, option.template.name)
    ? label.toLocaleLowerCase($displayLanguage)
    : label;
}
function homeCreation(): HomeCreation {
  const options = createOptions();
  const defaults = [
    ["daena.writing", "manuscript", $ui("Start a story or a chapter.")],
    ["daena.lore", "person", $ui("Give a character a name and a history.")],
    ["daena.lore", "place", $ui("Describe a location you can return to.")],
  ];
  const templates = options.map((option) => {
    const { module, template } = option;
    const id = template.id.replace(module.id + ":", "");
    const copy = template.description;
    const preset = defaults.find(
      ([owner, name]) => owner === module.id && name === id && template.entityType === owner + ":" + name,
    );
    return {
      key: option.key,
      group: $manifestText(module.id, "module", module.id, module.name),
      name: templateName(option),
      label: $messages.workspace.newNamed(templateActionName(option)),
      description:
        preset && copy && isBundledLabel(module.id, "templateDescription", id, copy)
          ? preset[2]
          : templateDescription(option),
      ...iconForCreateOption(option),
    };
  });
  const shortcuts = defaults.flatMap(([moduleId, id]) => {
    const qualified = moduleId + ":" + id;
    const index = options.findIndex(
      ({ module, template }) =>
        module.id === moduleId &&
        (template.id === id || template.id === qualified) &&
        template.entityType === qualified,
    );
    return index < 0 ? [] : [templates[index]];
  });
  return {
    templates,
    shortcuts,
    hasTemplates: templates.length > 0,
    canLinkPerson:
      canLinkPersonFromWriting() &&
      entities.some((entry) => !entry.deleted && entry.entity_type === PERSON_TYPE) &&
      options.some(({ module, template }) => module.id === "daena.writing" && isManuscriptType(template.entityType)),
  };
}
function templateDescription(option: CreateOption) {
  const text = option.template.description;
  if (text?.trim()) return $manifestText(option.module.id, "templateDescription", option.template.id, text);
  const label = entityTypeLabel(option.template.entityType, "");
  return label ? $ui("Entry type: {0}", label) : $ui("Create an entry from this template.");
}
function iconForCreateOption(option: CreateOption): { icon: IconRef; pluginId: string; iconColor: EntityTypeColor } {
  const entityType = option.module.schemas
    .flatMap((schema) => schema.entityTypes)
    .find((candidate) => candidate.id === option.template.entityType);
  return {
    icon: option.template.icon ?? entityType?.icon ?? FALLBACK_ICON,
    pluginId: option.module.id,
    iconColor: entityType?.iconColor ?? DEFAULT_TYPE_COLOR,
  };
}
function selectedCreateOption() {
  return createOptions().find((option) => option.key === selectedCreateKey) ?? null;
}
function defaultCreateOption(options: CreateOption[], loc: LocationStore = focusedLocation()) {
  const moduleId = workspaceModuleId(loc.section);
  if (
    loc.section === "language" ||
    (loc.section === "timeline" && (loc.timelineView === "events" || loc.projectionSandboxOpen("timeline")))
  ) {
    const type = loc.section === "language" ? "language" : "event";
    return (
      options.find(
        ({ module, template }) =>
          module.id === moduleId && (template.entityType === type || template.entityType === moduleId + ":" + type),
      ) ?? null
    );
  }
  const tabTypes =
    loc.section === "timeline" || loc.section === "writing"
      ? (activeCollectionTab(loc.section, loc)?.entityTypes ?? [])
      : null;
  return (
    options.find(
      (option) => option.module.id === moduleId && (tabTypes ? tabTypes.includes(option.template.entityType) : true),
    ) ??
    options.find((option) => tabTypes?.includes(option.template.entityType)) ??
    null
  );
}
function createFieldsFor(option: CreateOption | null = selectedCreateOption()): CreateField[] {
  if (!option) return [];
  return option.module.schemas
    .filter((schema) => schemaEntityTypeIds(schema).includes(option.template.entityType))
    .flatMap((schema) =>
      schema.fields
        .filter(
          (field) =>
            fieldAppliesToEntity(field, option.template.entityType, option.module.id) && !isMapsProviderField(field),
        )
        .map((field) => ({
          namespace: schema.namespace,
          field,
          required: option.template.requiredFields?.includes(field.key) ?? false,
        })),
    );
}
function createRelationshipValues(key: string) {
  const value = createFieldValues[key];
  return Array.isArray(value) ? value.filter((targetId): targetId is string => typeof targetId === "string") : [];
}
function setCreateRelationshipValues(key: string, values: string[]) {
  createFieldValues = { ...createFieldValues, [key]: values };
  if (key === "era") {
    void loadEraContexts(values).then((contexts) => {
      createEraContexts = contexts;
      hintCreateDateCalendarsFromEras(contexts);
    });
  }
}
function resetCreateFields(option: CreateOption | null) {
  createFieldValues = Object.fromEntries(
    createFieldsFor(option).map(({ field }) => [field.key, defaultCreateFieldValue(field, option!.template)]),
  );
  createDateCalendarByField = {};
  createEraContexts = [];
  createDocumentBody = option?.template.document ?? "";
  createMoreDetailsOpen = false;
}
function requiredCreateFields(option: CreateOption | null = selectedCreateOption()) {
  return createFieldsFor(option).filter((item) => item.required && !isChronologyPropertyField(item.field));
}
function optionalCreateFields(option: CreateOption | null = selectedCreateOption()) {
  return createFieldsFor(option).filter((item) => !item.required && !isChronologyPropertyField(item.field));
}
function optionalFieldHint(option: CreateOption, fields: CreateField[]) {
  const labels = fields.slice(0, 3).map(({ field }, index) => {
    const label = $manifestText(option.module.id, "field", field.key, field.label);
    return index && isBundledLabel(option.module.id, "field", field.key, field.label)
      ? label.toLocaleLowerCase($displayLanguage)
      : label;
  });
  const more = fields.length > labels.length;
  const list = new Intl.ListFormat($displayLanguage, { type: more ? "unit" : "conjunction" }).format(labels);
  if (option.module.id !== "daena.lore") return more ? $ui("{0} and more.", list) : list;
  if (more) return $ui("{0} and more. You can edit these later in Details.", list);
  if (labels.length === 1) return $ui("{0}. You can edit this later in Details.", list);
  return $ui("{0}. You can edit these later in Details.", list);
}
function missingRequiredValues(option: CreateOption) {
  return createFieldsFor(option).some(
    ({ required, field }) => required && !isCreateValuePopulated(createFieldValues[field.key]),
  );
}
function chronologyCreateFields(option: CreateOption | null = selectedCreateOption()) {
  const items = createFieldsFor(option).filter((item) => isChronologyPropertyField(item.field));
  return [
    ...items.filter((item) => isEraRelationshipField(item.field)),
    ...items.filter((item) => item.field.type === "date"),
  ];
}
function createChronologyWarnings() {
  const moduleId = selectedCreateOption()?.module.id;
  return chronologyWarnings(
    chronologyCreateFields()
      .filter((item) => item.field.type === "date")
      .map((item) => ({
        label: $manifestText(moduleId, "field", item.field.key, item.field.label),
        value: createFieldValues[item.field.key],
      })),
    createEraContexts,
    calendarDefinitions,
  );
}
function setCreateField(key: string, value: unknown) {
  createFieldValues = { ...createFieldValues, [key]: value };
}
function updateCreateEnumField(key: string, event: Event, multiple: boolean) {
  const target = event.currentTarget as HTMLSelectElement;
  setCreateField(key, multiple ? Array.from(target.selectedOptions, (option) => option.value) : target.value);
}
function hasCreateValues() {
  const option = selectedCreateOption();
  if (!option) return false;
  return (
    Boolean(name.trim()) ||
    createDocumentBody !== (option.template.document ?? "") ||
    createFieldsFor(option).some(({ field }) =>
      createFieldChanged(field, option.template, createFieldValues[field.key]),
    )
  );
}
function requestCreateDiscard(action: () => void) {
  if (!hasCreateValues()) {
    action();
    return;
  }
  discardReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  pendingCreateDiscard = action;
  showDiscardPrompt = true;
  void tick().then(() => discardDialog?.querySelector("button")?.focus());
}
function keepCreateEditing() {
  showDiscardPrompt = false;
  pendingCreateDiscard = null;
  const target = discardReturnFocus;
  discardReturnFocus = null;
  void tick().then(() => target?.focus());
}
function discardCreateValues() {
  const action = pendingCreateDiscard;
  discardReturnFocus = null;
  showDiscardPrompt = false;
  pendingCreateDiscard = null;
  action?.();
}
function createDateForField(key: string) {
  return parseCalendarDate(createFieldValues[key]);
}
function worldCalendars() {
  return calendarEntities;
}
function calendarDefinitionForId(calendarId: string | undefined): CalendarDefinition | null {
  if (isGregorianCalendarId(calendarId)) return null;
  return calendarDefinitions[calendarId!] ?? null;
}
function calendarIdForStoredDate(date: Partial<CalendarDate> | null | undefined, fallback: string | undefined): string {
  if (date?.calendar) return date.calendar;
  return fallback || GREGORIAN_CALENDAR_ID;
}
function createCalendarDefinition(key: string): CalendarDefinition | null {
  return calendarDefinitionForId(calendarIdForStoredDate(createDateForField(key), createDateCalendarByField[key]));
}
function setCreateDateCalendar(key: string, calendarId: string) {
  createDateCalendarByField = { ...createDateCalendarByField, [key]: calendarId };
  const previous = createDateForField(key);
  if (!previous) return;
  setCreateField(key, serializeCalendarDate({ ...previous, calendar: calendarId }));
}
function clearCreateDateField(key: string) {
  setCreateField(key, "");
  const next = { ...createDateCalendarByField };
  delete next[key];
  createDateCalendarByField = next;
}

function contextFor(currentSection = loc.section): ModuleContext {
  if (!projectInfo?.root) throw new Error($ui("No project is open"));
  const moduleId =
    currentSection === "lore"
      ? "daena.lore"
      : currentSection === "timeline"
        ? "daena.timeline"
        : currentSection === "writing"
          ? "daena.writing"
          : currentSection === "language"
            ? "daena.language"
            : currentSection === "houses"
              ? "daena.houses"
              : "daena.maps";
  const fromProject = modules.find((module) => module.id === moduleId);
  const fallback =
    currentSection === "lore"
      ? loreManifestJson
      : currentSection === "timeline"
        ? timelineManifestJson
        : currentSection === "writing"
          ? writingManifestJson
          : currentSection === "language"
            ? languageManifestJson
            : currentSection === "houses"
              ? housesManifestJson
              : languageManifestJson;
  return buildModuleContext((fromProject ?? fallback) as unknown as ModuleManifest, projectInfo.root, {
    availableServices: enabledServices(),
  });
}

function sectionEnabled(loc: LocationStore = focusedLocation()) {
  return modules.find((module) => module.id === workspaceModuleId(loc.section))?.enabled ?? false;
}

async function closeNativePluginWebviews(includeDetached = true) {
  try {
    await runWebviewOperation(() => project.closeAllPluginWebviews(includeDetached));
    return true;
  } catch {
    // Browser previews can navigate without native webviews. An install must stop.
    return false;
  }
}

/** The Language workspace is an isolated webview drawn in the content column of the Languages section. */
function languageShownFor(loc: LocationStore) {
  return (
    ready &&
    loc.section === "language" &&
    !!loc.selected &&
    loc.workbenchPaneVisibility.content &&
    !loc.projectHomeOpen &&
    !loc.showSettings &&
    !loc.hostView &&
    !loc.sandboxView &&
    !loc.loreWikiOpen &&
    enabledWorkspaceSections().includes("language")
  );
}
const languagePaneShown = $derived(languageShownFor(loc));

/**
 * The Writing webview is the content column's editor for manuscripts and reference pages. It stays mounted while the
 * selection moves between them.
 */
function writingShownFor(loc: LocationStore) {
  return (
    loc.writingEntrySelected &&
    ready &&
    loc.workbenchPaneVisibility.content &&
    !loc.projectHomeOpen &&
    !loc.showSettings &&
    !loc.hostView &&
    !loc.sandboxView &&
    !loc.loreWikiOpen &&
    enabledWorkspaceSections().includes("writing")
  );
}
const writingWebviewShown = $derived(writingShownFor(loc));
/** The content column fills the window while the Writing webview is in full screen (see `writingFullscreen`). */
const writingFullscreenShown = $derived(writingWebviewShown && loc.writingFullscreen);
/** Same gate the standalone view row used: Lore, Timeline, Writing, and Houses, not a full plugin sandbox. */
function workspaceViewNavShown(loc: LocationStore) {
  return (
    ready &&
    !loc.showSettings &&
    !loc.projectHomeOpen &&
    !loc.hostView &&
    (!loc.sandboxView || loc.projectionSandboxOpen()) &&
    (loc.section === "lore" || loc.section === "timeline" || loc.section === "writing" || loc.section === "houses")
  );
}

/**
 * Modal shell overlays, which cover the whole window. Plugin webviews are native children drawn above
 * the main webview, so while one of these is open every embedded plugin webview is hidden.
 * Toasts are not here: they are anchored clear of the content column instead (see `.toast-left`).
 * The collection filter popover and the rail tooltip are left out: they never overlap the content column.
 * The anchored popovers (project switcher, status center, tab menu, tab list, rail menu) are in
 * `anchoredPopoverOpen` instead.
 */
let renderedModalOpen = $state(false);
const modalOverlayOpen = $derived(
  renderedModalOpen ||
    quickOpenOpen ||
    showCreateForm ||
    showDiscardPrompt ||
    projectTransitionBusy ||
    locations
      .all()
      .some(
        (store) =>
          store.editorFullscreen ||
          store.aiRewriteOpen ||
          store.metadataDialog !== null ||
          store.assetDialog !== null ||
          store.profileEditorOpen ||
          store.fieldsDialogOpen,
      ) ||
    upgradePreview !== null ||
    confirmAction !== null ||
    deleteTarget !== null ||
    deleteBackupPath !== "" ||
    installReview !== null ||
    showExternalImport ||
    entityEditDialog !== null ||
    dialogState.open,
);

/**
 * Anchored popovers: the project switcher (inline in the sidebar, or a flyout when the rail is collapsed),
 * the status center, the tab strip menus, workspace layout menu and rail context menu, which opens
 * beside the rail. Top menus temporarily move the native child below the menu. Other overlapping
 * popovers hide it until dismissed.
 */
const anchoredPopoverOpen = $derived(
  showProjectMenu ||
    statusCenterOpen ||
    tabStripPopoverOpen ||
    railMenuOpen ||
    locations.all().some((store) => store.layoutMenuOpen),
);
let coveredWebviews = $state<WebviewInstanceRef[]>([]);

function shownWebviewFor(store: LocationStore): WebviewInstanceRef | undefined {
  const instanceId = store.ctx.shownWebviewInstance;
  if (writingShownFor(store)) return { pluginId: WRITING_PLUGIN_ID, instanceId };
  if (languageShownFor(store)) return { pluginId: LANGUAGE_PLUGIN_ID, instanceId };
  if (
    ready &&
    !store.showSettings &&
    !store.projectHomeOpen &&
    !store.hostView &&
    !store.loreWikiOpen &&
    store.sandboxView?.renderer === "webview"
  )
    return { pluginId: store.sandboxView.plugin.id, instanceId };
}

// Ownership survives overlays and folds. Visibility and focus are separate decisions.
const shownWebviews = $derived(
  locations
    .all()
    .map(shownWebviewFor)
    .filter((ref) => ref !== undefined),
);

function webviewVisibleFor(store: LocationStore): boolean {
  const ref = shownWebviewFor(store);
  return (
    !!ref &&
    !((ref.pluginId === WRITING_PLUGIN_ID || ref.pluginId === LANGUAGE_PLUGIN_ID) && store.layout.covered) &&
    (ref.pluginId !== WRITING_PLUGIN_ID || (store.writingLoadStatus === "sent" && !store.selectedLoading)) &&
    !store.webviewFrozen &&
    !finalizingClose &&
    !closingWebviews &&
    !modalOverlayOpen &&
    !splitDrop &&
    (!folded || store === foldedStore) &&
    !coveredWebviews.some((covered) => sameWebviewInstance(covered, ref))
  );
}

function visibleWebviewOwner(ref: WebviewInstanceRef) {
  const store = locations.forWebview(shownWebviews, ref.pluginId, ref);
  if (store && webviewVisibleFor(store)) return store;
}

function focusWebviewOwner(store: LocationStore) {
  const group = locations.owner(store);
  if (group) focusShellGroup(group.id);
  if (store === focusedLocation()) return store;
}

function focusWebview(payload: unknown) {
  const { pluginId, instanceId } = (payload ?? {}) as Partial<WebviewInstanceRef>;
  if (typeof pluginId !== "string" || typeof instanceId !== "string") return;
  const store = visibleWebviewOwner({ pluginId, instanceId });
  if (store) return focusWebviewOwner(store);
}

const webviewFocus = createWebviewFocusRouter(visibleWebviewOwner, focusWebviewOwner, () => {
  // Native pointer events never reach the shell's outside-click handlers.
  for (const store of locations.all()) store.layoutMenuOpen = false;
  popoverGroup = null;
  showProjectMenu = false;
  railMenuOpen = false;
  statusCenterOpen = false;
});

$effect(() => {
  if (!shellNavigationBusy) untrack(webviewFocus.resume);
});

async function measureAnchoredPopovers() {
  await tick();
  const menus: DOMRect[] = [];
  const popovers: DOMRect[] = [];
  if (anchoredPopoverOpen) {
    for (const el of document.querySelectorAll<HTMLElement>("[data-shell-popover]")) {
      const topMenu = ["workspace-layout", "tab-list", "tab-menu"].includes(el.dataset.shellPopover ?? "");
      (topMenu ? menus : popovers).push(el.getBoundingClientRect());
    }
  }
  const covered: WebviewInstanceRef[] = [];
  for (const el of document.querySelectorAll<HTMLElement>(".sandbox-view-container")) {
    const { pluginId, instanceId } = el.dataset;
    if (!pluginId || !instanceId) continue;
    if (!reserveMenuSpace(el, menus) || anyRectOverlaps(popovers, [el.getBoundingClientRect()])) {
      covered.push({ pluginId, instanceId });
    }
  }
  coveredWebviews = covered;
}

$effect(() => {
  // Re-measured when a popover opens or closes, and when the layout around it changes.
  void anchoredPopoverOpen;
  void popoverGroup;
  void splitAt;
  void shownWebviews;
  void foldedStore;
  void railCollapsed;
  void languagePaneShown;
  void writingWebviewShown;
  void measureAnchoredPopovers();
});

$effect(() => {
  // Watch both the overlay and its targets while open. Either pane can change size independently.
  if (!anchoredPopoverOpen) return;
  const onResize = () => void measureAnchoredPopovers();
  window.addEventListener("resize", onResize);
  void shownWebviews;
  void popoverGroup;
  const observer = new ResizeObserver(onResize);
  for (const el of document.querySelectorAll("[data-shell-popover], .sandbox-view-shell")) observer.observe(el);
  return () => {
    observer.disconnect();
    window.removeEventListener("resize", onResize);
  };
});

let previousShown: readonly WebviewInstanceRef[] = [];
/** Stable across focus changes. */
const liveTabIdKey = $derived(shellTabs.groups.flatMap((group) => group.tabs.map((tab) => tab.id)).join(","));

$effect(() => {
  // One place covers every way a pooled instance loses its owner: closing a tab (also close others, to the
  // right, all, archive and a disabled plugin, which close tabs), and a project switch (fresh tabs). The tab's
  // `SandboxView` only suspends when it is torn down, so the instance is unmounted here, never left suspended.
  // Suspend and unmount can arrive in either order: suspend only hides, so neither order can bring it back.
  const live = new Set(liveTabIdKey === "" ? [] : liveTabIdKey.split(","));
  const enabled = new Set(modules.filter((module) => module.enabled).map((module) => module.id));
  const modulesKnown = modules.length > 0;
  const shown = shellNavigationBusy ? null : shownWebviews;
  untrack(() => {
    let next = pruneWebviewPoolTabs(webviewPool, live);
    // A project that is still loading has no module list; that is not "every plugin is disabled".
    if (modulesKnown) next = prunePlugins(next, enabled);
    // Leaving for a native shell surface may add a fourth hidden editor without another mount.
    if (shown) {
      next = pruneHidden(next, previousShown, shown, Date.now());
      previousShown = shown;
    }
    if (next === webviewPool) return;
    const dropped = evicted(webviewPool, webviewRefs(next));
    webviewPool = next;
    for (const instance of dropped) {
      if (instance.pluginId === LANGUAGE_PLUGIN_ID) languageCreatedState.delete(instance.instanceId);
      void runWebviewOperation(() => project.unmountPluginWebview(instance.pluginId, instance.instanceId)).catch(
        () => undefined,
      );
    }
  });
});

const languageRef = (instanceId: string): WebviewInstanceRef => ({ pluginId: LANGUAGE_PLUGIN_ID, instanceId });

/** Commit eviction when submitting the mount. A late answer must never prune a newer neighbour. */
function retainForMount(self: WebviewInstanceRef) {
  const retain = retainSet(webviewPool, [self, ...shownWebviews]);
  const dropped = evicted(webviewPool, retain);
  webviewPool = removeWebviews(webviewPool, dropped);
  for (const ref of dropped) if (ref.pluginId === LANGUAGE_PLUGIN_ID) languageCreatedState.delete(ref.instanceId);
  return retain;
}

/** Register the entry before the host can emit ready. A failed adoption leaves the previous ready bit available for retry. */
function beginPooledMount(self: WebviewInstanceRef, mountKey: string): WebviewMountPlan {
  const before = findWebviewEntry(webviewPool, self);
  const known = Boolean(before && before.mountKey === mountKey);
  webviewPool = markReady(touchWebviewPool(webviewPool, self, mountKey, Date.now()), self, false);
  return {
    retain: retainForMount(self),
    reuse: known,
    restoreReady() {
      if (known && before?.ready && findWebviewEntry(webviewPool, self)?.mountKey === mountKey)
        webviewPool = markReady(webviewPool, self, true);
    },
  };
}

function prepareUnpooledMount(self: WebviewInstanceRef): WebviewMountPlan {
  return { retain: retainForMount(self), reuse: false };
}

let exportingLexicon = false;
async function exportSelectedLexicon(store: LocationStore, entityId: string) {
  const entity = store.selected;
  const root = projectInfo?.root;
  if (exportingLexicon || !root || store.section !== "language" || entity?.id !== entityId || !sectionEnabled(store))
    return;
  exportingLexicon = true;
  try {
    const context = buildModuleContext(languageManifestJson as unknown as ModuleManifest, root);
    const words: LexemeValue[] = [];
    for (let offset = 0; ; offset += 100) {
      const batch = await context.records.list<LexemeValue>("lexemes", entityId as UUID, {
        limit: 100,
        offset,
        sort: "lemma",
      });
      if (projectInfo?.root !== root || store.selected?.id !== entityId) return;
      words.push(...batch.map((row) => normalizeLexeme(row.value)));
      if (batch.length < 100) break;
    }
    const saved = await project.saveLexiconJson(lexiconExport(entity.name, words));
    if (saved) showToast(`Exported ${words.length} words from ${entity.name}.`);
  } catch (cause) {
    error = friendlyError(cause);
  } finally {
    exportingLexicon = false;
  }
}

function writingMounted(outcome: "reused" | "created", self: WebviewInstanceRef) {
  const loc = locations.forWebview(shownWebviews, self.pluginId, self);
  if (!loc) return;
  // A reused webview already loaded its document and will not report ready again. A webview that is still
  // loading reports it later, through the state event. `writing.load` is posted by the load effect, as for a
  // new webview: the tracker above left `writingLoad` and `writingLoadKey` empty.
  if (outcome === "reused" && findWebviewEntry(webviewPool, self)?.ready && !loc.writingWebview.ready) {
    loc.writingWebview.ready = true;
    loc.writingReadyCount += 1;
  }
}

/**
 * The `state` param of a Language mount. It is part of the mount key, so it must not follow the pane the user moved
 * to inside a kept instance: that would make the next mount of the same tab look like a different document and
 * recreate the webview. A pooled instance is mounted with the state it was created with (for the same language);
 * the current pane reaches it through `language.resume`. Anything the pool does not know starts on the current pane.
 */
function languageMountState(instanceId: string): { pane: LanguagePane } {
  const loc = locations.forInstance(instanceId);
  if (!loc) return { pane: "overview" };
  const created = languageCreatedState.get(instanceId);
  const pooled = Boolean(findWebviewEntry(webviewPool, languageRef(instanceId)));
  return { pane: created && pooled && created.entityId === loc.selected?.id ? created.pane : loc.languagePane };
}

/** Called by the pooled Language `SandboxView` right before the host mount. See `beginPooledMount`. */
function beginPooledLanguageMount(self: WebviewInstanceRef, mountKey: string): WebviewMountPlan {
  const state = languageMountState(self.instanceId);
  const loc = locations.forInstance(self.instanceId);
  const plan = beginPooledMount(self, mountKey);
  if (!plan.reuse) languageCreatedState.set(self.instanceId, { entityId: loc?.selected?.id, pane: state.pane });
  return plan;
}

/**
 * The host finished mounting the pooled Language instance (`self` is the one on screen). A reused instance loaded
 * long ago and reports ready only once, so it is marked ready here and told to read its data again with
 * `language.resume`: the language and the pane's records may have changed in another tab. A created instance, or one
 * still loading, reports ready itself, and the ready handler corrects its pane.
 */
function languageMounted(outcome: "reused" | "created", self: WebviewInstanceRef) {
  const loc = locations.forWebview(shownWebviews, self.pluginId, self);
  if (!loc) return;
  if (outcome !== "reused" || !findWebviewEntry(webviewPool, self)?.ready || loc.languageWebview.ready) return;
  loc.languageWebview.ready = true;
  loc.languagePaneRequest = null;
  loc.languageLeave.releaseAll();
  const entityId = loc.selected?.id;
  if (entityId) void loc.postLanguageMessage(languageResumeMessage(entityId, loc.languagePane), self.instanceId);
}

/**
 * A `ready` report from an instance the shell is not showing. The shell ignores such events, but the pool must know
 * that instance's document loaded, or a later reuse would wait for a report that already came.
 */
function noteHiddenWebviewReady(pluginId: string, payload: unknown) {
  const instanceId = (payload as { instanceId?: unknown } | null)?.instanceId;
  if (typeof instanceId !== "string") return;
  const event = pluginId === LANGUAGE_PLUGIN_ID ? parseLanguageStateEvent(payload) : parseWritingStateEvent(payload);
  if (event?.kind === "ready") webviewPool = markReady(webviewPool, { pluginId, instanceId }, true);
}

/** Moves among the tabs of the active group. A missing index does nothing. One tab does not cycle. */
function runTabShortcut(shortcut: TabShortcut) {
  if (shortcut === "tab-new") {
    void openInNewTab(loc.openProjectHome, { position: "end", dedupe: false });
    return;
  }
  if (shortcut === "tab-close") {
    void closeShellTab(activeTab(shellTabs).id);
    return;
  }
  if (shortcut === "tab-reopen") {
    void reopenShellTab();
    return;
  }
  if (shortcut === "tab-move-to-side" || shortcut === "tab-focus-left" || shortcut === "tab-focus-right") {
    void runGroupShortcut(shortcut);
    return;
  }
  const tabs = activeGroup(shellTabs).tabs;
  if (shortcut === "tab-next" || shortcut === "tab-previous") {
    if (tabs.length < 2) return;
    const index = tabs.findIndex((tab) => tab.id === activeTab(shellTabs).id);
    if (index < 0) return;
    const next = shortcut === "tab-next" ? (index + 1) % tabs.length : (index - 1 + tabs.length) % tabs.length;
    void switchToTab(tabs[next].id);
    return;
  }
  const target = shortcut === "tab-last" ? tabs[tabs.length - 1] : tabs[Number(shortcut.slice("tab-".length)) - 1];
  if (target) void switchToTab(target.id);
}

/**
 * Runs a shell shortcut. The window listeners, the macOS menu and the keys a plugin webview forwards all come
 * here. Quick open toggles, create opens the template gallery unless another dialog is open, and history moves
 * back or forward. Tab shortcuts do nothing while a modal overlay is open. That overlay includes Quick Open,
 * so a close-tab chord cannot dismiss a dialog or close the window.
 */
function runShellShortcut(shortcut: WritingBridgeShortcut | TabShortcut) {
  if (!ready) return;
  if (shortcut === "quick-open" && quickOpenOpen) return closeQuickOpen();
  if (modalOverlayOpen || shellNavigationBusy) return;
  if (isTabShortcut(shortcut)) runTabShortcut(shortcut);
  else if (shortcut === "history-back") void navigateShellHistory("back");
  else if (shortcut === "history-forward") void navigateShellHistory("forward");
  else if (shortcut === "quick-open") openQuickOpen();
  else openCreationMenu();
}

/** The webview's Archive button: the same confirmation as the entry's own Archive button, then the shell's archive. */
async function confirmWritingArchive(entityId: string, loc: LocationStore = focusedLocation()) {
  const target = loc.selected;
  if (
    !target ||
    target.id !== entityId ||
    loc.selectedLoading ||
    projectDiagnostics.length > 0 ||
    loc.entityMutation.busy
  )
    return;
  if (!(await confirmDialog(archiveConfirmOptions(target.name, { copy: $messages.inspector })))) {
    returnToWritingActions(loc, entityId);
    return;
  }
  // The confirmation is modal, but archiving acts on whatever is selected, so the entry is checked again.
  if (!locations.owner(loc) || loc.selected?.id !== entityId) return;
  await archiveSelected(loc);
}

function pluginViewLabel(item: { plugin: { id: string; name: string }; view: { id: string; title: string } }) {
  const name = $manifestText(item.plugin.id, "module", item.plugin.id, item.plugin.name);
  const title = $manifestText(item.plugin.id, "view", item.view.id, item.view.title);
  return item.plugin.name === item.view.title ? name : `${name} · ${title}`;
}

function workspaceNavigationActive(target: WorkspaceSection) {
  if (loc.projectHomeOpen) return false;
  if (target === "maps") {
    return (
      loc.section === "maps" &&
      !loc.hostView &&
      (!loc.sandboxView || loc.sandboxView.plugin.id === workspaceModuleId(target))
    );
  }
  return !loc.hostView && !loc.sandboxView && loc.section === target;
}

function pluginNavigationActive(item: PluginNavigationItem) {
  if (item.renderer === "host") {
    return loc.hostView?.plugin.id === item.plugin.id && loc.hostView.view.id === item.view.id;
  }
  return loc.sandboxView?.plugin.id === item.plugin.id && loc.sandboxView.view?.id === item.view.id;
}

function navigationActive(item: NavigationItem) {
  return item.kind === "workspace" ? workspaceNavigationActive(item.section) : pluginNavigationActive(item);
}

function workbenchSupportsInspector(loc: LocationStore) {
  return loc.section !== "language" && (loc.section !== "maps" || loc.sandboxView?.renderer !== "maps");
}

function workspaceGridStyle(loc: LocationStore) {
  if (loc.mapSurfaceOpen) return undefined;
  // Full screen hides the other panes, so the content column is the only track.
  if (writingFullscreenShown) return "grid-template-columns: minmax(0, 1fr)";
  const panes = loc.activePaneDimensions();
  const { collection, inspector, covered, wide } = loc.layout;
  const fluid = "minmax(0, 1fr)";
  if (covered) return `grid-template-columns: ${fluid}`;
  const details = inspector && workbenchSupportsInspector(loc);
  // Keep at least 360px for the document, including at the largest saved widths.
  const columns: string[] = [];
  if (collection) {
    const available = panes.viewportWidth - 80 - 360 - 36 - (details ? panes.inspectorWidth : 0);
    columns.push(wide ? `${Math.min(available, panes.collectionWidth)}px 10px` : "min(32%, 245px)");
  }
  columns.push(fluid);
  if (details) columns.push(wide ? `10px ${panes.inspectorWidth}px` : "min(36%, 290px)");
  return `grid-template-columns: ${columns.join(" ")}`;
}

function recordCurrentShellLocation(loc = focusedLocation()) {
  recordShellDeparture(loc.currentShellLocation(), loc);
}

function recordShellDeparture(location: ShellLocation, loc = focusedLocation()) {
  if (ready) locations.record(loc, location);
}

async function openTreePerson(entityId: string, loc: LocationStore = focusedLocation()) {
  if (locations.redirectEntry(loc, entityId)) return;
  let entity = entities.find((candidate) => candidate.id === entityId) ?? null;
  if (!entity) {
    try {
      entity = await project.getEntity(entityId);
      if (entity && !entities.some((candidate) => candidate.id === entity!.id)) entities = [...entities, entity];
    } catch (cause) {
      error = friendlyError(cause);
      return;
    }
  }
  if (!entity || entity.deleted) return;
  if (!(await loc.flushAutoSave())) return;
  const departure = loc.currentShellLocation();
  if (!(await loc.leavePluginView()) || locations.redirectEntry(loc, entityId)) return;
  recordShellDeparture(departure, loc);
  loc.showEntryWorkspace("lore");
  await loc.selectEntity(entity, false);
}

function pluginViews(): PluginNavigationItem[] {
  const workspaceViewKeys = new Set(
    workspaceNavigationItems()
      .filter((item): item is WorkspaceNavigationItem & { view: PluginAdminEntry["views"][number] } =>
        Boolean(item.view),
      )
      .map((item) => `${item.plugin.id}:${item.view.id}`),
  );
  return (adminPlugins ?? [])
    .filter((plugin) => plugin.enabled && plugin.lifecycle.state === "active")
    .flatMap((plugin) =>
      plugin.views
        .filter((view) => !workspaceViewKeys.has(`${plugin.id}:${view.id}`))
        .filter(
          (view) =>
            view.renderer?.type === "host-surface" || plugin.kind === "sandboxed" || (view.components?.length ?? 0) > 0,
        )
        .map(
          (view) =>
            ({
              kind: "plugin",
              plugin,
              view,
              key: `${plugin.id}:${view.id}`,
              renderer: viewRenderer(plugin, view),
            }) satisfies PluginNavigationItem,
        ),
    )
    .sort((left, right) => left.view.title.localeCompare(right.view.title));
}

function mapsNavigationItem(): PluginNavigationItem | null {
  const workspace = workspaceNavigationItems().find((item) => item.renderer === "maps");
  if (workspace?.view) {
    return {
      kind: "plugin",
      plugin: workspace.plugin,
      view: workspace.view,
      key: `${workspace.plugin.id}:${workspace.view.id}`,
      renderer: "maps",
    };
  }
  return pluginViews().find((item) => item.renderer === "maps") ?? null;
}

function pluginNavigationItemByKey(key: string): PluginNavigationItem | null {
  const maps = mapsNavigationItem();
  if (maps?.key === key) return maps;
  return pluginViews().find((item) => item.key === key) ?? null;
}

async function openNavigationItem(item: NavigationItem, loc: LocationStore = focusedLocation(), resume = false) {
  if (item.kind === "workspace") {
    await loc.switchSection(item.section, resume);
    return;
  }
  await loc.openPluginView(item);
}

function mostRecentPluginTab(state: ShellTabsState, key: string): ShellTab | null {
  let best: ShellTab | null = null;
  for (const group of state.groups) {
    for (const tab of group.tabs) {
      if (tab.location.kind !== "plugin" || tab.location.key !== key) continue;
      if (!best || tab.lastActiveAt > best.lastActiveAt) best = tab;
    }
  }
  return best;
}

function openSidebarNavigationItem(key: string, intent: OpenIntent = "current") {
  const item = [...workspaceNavigationItems(), ...pluginViews()].find((candidate) => candidate.key === key);
  if (!item) return;
  if (intent !== "current") {
    void openInNewTab((store) => openNavigationItem(item, store), {
      dedupe: false,
      group: intent === "side" ? "other" : "same",
    });
    return;
  }
  const state = snapshotActiveTab();
  const currentId = activeTab(state).id;
  const existing =
    item.kind === "workspace" ? mostRecentTabForSection(state, item.section) : mostRecentPluginTab(state, item.key);
  if (existing && existing.id !== currentId) {
    void switchToTab(existing.id);
    return;
  }
  void openNavigationItem(item, focusedLocation(), true);
}

function openHomeWithIntent(intent: OpenIntent) {
  if (intent !== "current") {
    void openInNewTab((store) => store.openProjectHome(), {
      destination: "home",
      group: intent === "side" ? "other" : "same",
    });
    return;
  }
  const state = snapshotActiveTab();
  const home = findTabByIdentity(state, "home");
  if (home && home.id !== activeTab(state).id) {
    void switchToTab(home.id);
    return;
  }
  void loc.openProjectHome();
}

function updateRailCollapsed(collapsed: boolean) {
  railCollapsed = collapsed;
  localStorage.setItem("daena:rail-collapsed", String(collapsed));
}

$effect(() => {
  if (!loc.mapProviderMenuOpen) return;
  const handlePointerDown = (event: PointerEvent) => {
    const target = event.target as Element | null;
    if (target?.closest(".map-provider-menu") || target?.closest('[aria-haspopup="menu"]')) return;
    loc.mapProviderMenuOpen = null;
  };
  document.addEventListener("pointerdown", handlePointerDown, true);
  return () => document.removeEventListener("pointerdown", handlePointerDown, true);
});

type SavedMapEntry = Entity & { size: number };
let savedMapsCache = $state<SavedMapEntry[] | null>(null);
let savedMapsRequest = 0;
$effect(() => {
  const mapsWorkspaceOpen = loc.section === "maps";
  void entities;
  if (!ready || !mapsWorkspaceOpen) {
    savedMapsCache = null;
    return;
  }
  const request = ++savedMapsRequest;
  void (async () => {
    try {
      const maps: Entity[] = [];
      let offset = 0;
      while (true) {
        const page = await project.queryEntities({
          entityTypes: ["daena.maps:world-map"],
          sortField: "updated_at",
          sortDirection: "desc",
          offset,
          limit: 200,
        });
        maps.push(...page.items);
        if (!page.has_more) break;
        offset += page.items.length;
      }
      const entries: SavedMapEntry[] = [];
      for (const map of maps) {
        const fields = await project.listFields(map.id);
        const field = fields.find((item) => item.namespace === "maps" && item.key === "map") ?? null;
        let descriptor = (field?.value ?? null) as {
          schemaVersion?: number;
          provider?: { id: string; adapterVersion: number; sourceFormat: string };
          sourceAssetId?: string | null;
          previewAssetId?: string | null;
          defaultView?: { center: [number, number]; zoom: number };
        } | null;
        const assets = await project.listAssets(map.id);
        const mapAssets = assets
          .filter((asset) => asset.namespace === "maps" && asset.size > 0)
          .sort((left, right) => right.created_at.localeCompare(left.created_at));
        let sourceId = descriptor?.sourceAssetId ?? null;
        // Legacy drafts without a source asset are not openable; drop them quietly.
        if (!sourceId || mapAssets.length === 0) {
          if (!sourceId && mapAssets.length === 0) {
            await project.deleteEntity(map.id).catch(() => undefined);
          }
          continue;
        }
        const source = mapAssets.find((asset) => asset.id === sourceId);
        if (!source) continue;
        entries.push({ ...map, size: source.size });
      }
      entries.sort((left, right) => right.updated_at.localeCompare(left.updated_at));
      if (request === savedMapsRequest) savedMapsCache = entries;
    } catch {
      // Keep the previous cache on transient failures; retry on next change.
    }
  })();
});

function savedMaps() {
  return savedMapsCache ?? [];
}

async function saveCurrentMap() {
  try {
    if (loc.mapsEditorMode === "physical") return;
    await loc.vectorSession.current?.save();
  } catch (cause) {
    error = friendlyError(cause);
  }
}

function sectionEntityTypes(loc: LocationStore = focusedLocation()): string[] {
  return manifestForWorkspaceSection(loc.section)?.schemas.flatMap(schemaEntityTypeIds) ?? [];
}

function activeTabEntityTypes(loc: LocationStore = focusedLocation()): string[] | undefined {
  if (loc.section !== "writing" && loc.section !== "timeline") return undefined;
  return activeCollectionTab(loc.section, loc)?.entityTypes ?? [];
}

function collectionResult(loc: LocationStore = focusedLocation()): CollectionResult {
  return presentCollectionPage(loc.collectionPage, loc.collectionQuery.viewMode, entityTypeLabel);
}

function manuscriptStructureMode(loc: LocationStore) {
  return (
    loc.section === "writing" &&
    loc.writingView === "manuscripts" &&
    loc.collectionQuery.viewMode === "grouped" &&
    !loc.collectionQuery.textSearch.trim()
  );
}

function collectionIsEmpty(loc: LocationStore = focusedLocation()) {
  if (manuscriptStructureMode(loc)) {
    return !loc.manuscriptOutlineLoading && loc.manuscriptOutline.length === 0;
  }
  return collectionResult(loc).total === 0;
}

function dismissTransientMenus(): boolean {
  let dismissed = false;
  if (loc.filterOpen) {
    loc.filterOpen = false;
    dismissed = true;
  }
  if (showProjectMenu) {
    showProjectMenu = false;
    dismissed = true;
  }
  if (quickOpenOpen) {
    closeQuickOpen();
    dismissed = true;
  }
  if (showCreateForm) {
    closeCreateForm();
    // closeCreateForm may prompt; treat as dismissed
    dismissed = true;
  }
  if (tabStripPopoverOpen) {
    popoverGroup = null;
    dismissed = true;
  }
  if (railMenuOpen) {
    railMenuOpen = false;
    dismissed = true;
  }
  return dismissed;
}

function projectSectionLabel(destination: ProjectSection) {
  if (destination === "data") return $ui("Project · Data & recovery");
  if (destination === "extensions") return $ui("Project · Extensions");
  if (destination === "fields") return $ui("Project · Fields & Types");
  if (destination === "ai") return $ui("Project · AI");
  if (destination === "snapshots") return $ui("Project · Snapshots");
  if (destination === "archive") return $ui("Project · Archive");
  if (destination === "advanced") return $ui("Project · Advanced");
  return $messages.workspace.project;
}

function sectionLabel(loc: LocationStore = focusedLocation()) {
  if (loc.showSettings)
    return loc.settingsSurface === "application" ? $messages.common.settings : projectSectionLabel(loc.projectSection);
  if (loc.projectHomeOpen) return $messages.workspace.home;
  return workspaceSectionLabel(loc.section, $messages.sections);
}

function currentTabPresentation(loc: LocationStore = focusedLocation()): {
  title: string;
  tooltip: string;
  icon: TabIcon;
} {
  const tab = activeCollectionTab(loc.section, loc);
  const tabLabel = tab ? (tab.id === "reference" ? $ui("Reference pages") : tab.label) : null;
  const owner = loc.selected ? sectionForEntityType(loc.selected.entity_type) : null;
  const entityBelongs = Boolean(loc.selected) && (!owner || owner === loc.section);
  const plugin =
    loc.hostView ??
    (loc.sandboxView?.view && loc.sandboxView.renderer !== "maps" && !loc.projectionSandboxOpen()
      ? { plugin: loc.sandboxView.plugin, view: loc.sandboxView.view }
      : null);
  if (!loc.projectHomeOpen && !loc.showSettings && !plugin && loc.section === "houses" && loc.housesView === "tree")
    return houseTreeTabPresentation(loc, entities);
  const entityName =
    entityBelongs && !loc.projectHomeOpen && !loc.showSettings && !plugin ? (loc.selected?.name ?? null) : null;
  const specs = shellBreadcrumbs({
    home: loc.projectHomeOpen && !loc.showSettings,
    homeLabel: $messages.workspace.home,
    settingsLabel: loc.showSettings ? sectionLabel(loc) : null,
    sectionLabel: workspaceSectionLabel(loc.section, $messages.sections),
    viewLabel: breadcrumbViewLabel({
      section: loc.section,
      view: loc.currentWorkspaceLocationView(),
      tabLabel,
    }),
    entityName,
    pluginLabel: plugin ? pluginViewLabel(plugin) : null,
  });
  const { title, tooltip } = tabTitleFromBreadcrumbs(specs);
  const icon: TabIcon =
    loc.projectHomeOpen && !loc.showSettings
      ? { kind: "home" }
      : loc.showSettings && loc.settingsSurface === "project"
        ? { kind: "project" }
        : loc.showSettings
          ? { kind: "settings" }
          : plugin
            ? { kind: "plugin", key: `${plugin.plugin.id}:${plugin.view.id}` }
            : entityName && loc.selected
              ? { kind: "entity", section: loc.section, entityType: loc.selected.entity_type ?? "" }
              : { kind: "section", section: loc.section };
  return { title, tooltip, icon };
}

function inactiveTabTitle(tab: ShellTab): string {
  if (tab.location.kind === "home") return $messages.workspace.home;
  if (tab.location.kind === "project") return projectSectionLabel(tab.location.section);
  if (tab.location.kind === "settings") return $messages.common.settings;
  if (tab.icon.kind === "plugin") {
    const item = pluginNavigationItemByKey(tab.icon.key);
    if (item) return pluginViewLabel(item);
  }
  if (tab.icon.kind !== "entity") return tab.title;
  const entityId = tab.location.kind === "workspace" || tab.location.kind === "plugin" ? tab.location.entityId : null;
  if (!entityId) return tab.title;
  return entities.find((candidate) => candidate.id === entityId)?.name ?? tab.title;
}

const collectionLabels = $derived({
  writing: new Map(collectionTabsFor("writing").map((tab) => [tab.id, tab.label])),
  timeline: new Map(collectionTabsFor("timeline").map((tab) => [tab.id, tab.label])),
});

function inactiveTabPresentation(tab: ShellTab) {
  const { location } = tab;
  if (location.kind === "workspace" && location.section === "houses" && location.view === "tree")
    return houseTreeTabPresentation(location, entities);
  const title = inactiveTabTitle(tab);
  const label =
    location.kind === "workspace" && (location.section === "writing" || location.section === "timeline")
      ? collectionLabels[location.section].get(location.view)
      : undefined;
  return { ...inactiveTabLabels(tab, title, label), icon: tab.icon };
}

function contextualTemplateLabel(loc: LocationStore) {
  if (loc.section === "houses") return createOptionKeyForEntityType(HOUSE_TYPE) ? $ui("house") : null;
  const option = defaultCreateOption(createOptions(), loc);
  return option ? templateActionName(option) : null;
}

function canLinkPersonFromWriting() {
  const lore = modules.find((module) => module.enabled && module.id === "daena.lore");
  return (
    !!lore &&
    (lore.templates.some((template) => template.entityType === PERSON_TYPE) ||
      entities.some((entry) => !entry.deleted && entry.entity_type === PERSON_TYPE))
  );
}

function createLabel(loc: LocationStore = focusedLocation()) {
  if (loc.section === "lore") {
    return contextualTemplateLabel(loc) ?? $messages.workspace.entry.toLocaleLowerCase($displayLanguage);
  }
  if (loc.section === "language") return $ui("language");
  if (loc.section === "maps") return $ui("map");
  if (loc.section === "houses") return $ui("house");
  const tab = activeCollectionTab(loc.section, loc);
  if (!tab) return $ui("entry");
  if (tab.id === "events") return $ui("event");
  if (tab.id === "calendars") return $ui("calendar");
  if (tab.id === "manuscripts") return $ui("manuscript");
  if (tab.id === "reference") return $ui("reference page");
  return tab.label.toLowerCase();
}

function entityTypeLabel(entityType: string | null, fallback?: string) {
  if (!entityType) return $messages.workspace.uncategorized;
  const presentation = entityTypePresentation(entityType);
  if (!presentation) return $schemaLabels.type(entityType, fallback);
  return presentation.pluginId === "daena.lore"
    ? loreTypeLabel($messages.loreTypes, entityType, presentation.definition.name)
    : $manifestText(presentation.pluginId, "type", entityType, presentation.definition.name);
}
function openEntryLabel(entityType: string | null) {
  const type = entityTypePresentation(entityType);
  const label = entityTypeLabel(entityType);
  const bundled = type && isBundledLabel(type.pluginId, "type", type.definition.id, type.definition.name);
  return $ui("Open {0}", bundled ? label.toLocaleLowerCase($displayLanguage) : label);
}
function allEntityTypesForSection(target: WorkspaceSection) {
  return new Set(manifestForWorkspaceSection(target)?.schemas.flatMap(schemaEntityTypeIds) ?? []);
}

async function handleLoreGuidePrimary(step: GuideStep) {
  if (step.action === "library") await loc.openLoreLibrary();
  if (step.action === "wiki") await loc.openLoreWiki();
  if (step.action === "graph") await loc.openProjection();
  if (step.action === "inspector") {
    await loc.openLoreLibrary();
    if (!loc.layout.inspector) loc.togglePanel("inspector");
  }
}

async function handleTimelineGuidePrimary(step: GuideStep) {
  if (step.action === "events") await loc.switchTimelineView("events");
  if (step.action === "calendars") await loc.switchTimelineView("calendars");
  if (step.action === "timeline") await loc.openWorkspaceView("timeline");
}

function shellLocationAvailable(target: ShellLocation) {
  if (target.kind === "workspace") return enabledWorkspaceSections().includes(target.section);
  if (target.kind === "plugin") return pluginNavigationItemByKey(target.key) !== null;
  return true;
}

async function navigateShellHistory(direction: "back" | "forward", loc: LocationStore = focusedLocation()) {
  if (modalOverlayOpen || shellNavigationBusy) return;
  if (dismissTransientMenus()) return;
  const current = loc.currentShellLocation();
  const tab = locations.tab(loc);
  if (!tab) return;
  let history = tab.history;
  let transition = direction === "back" ? shellHistoryBack(history, current) : shellHistoryForward(history, current);
  while (transition && !shellLocationAvailable(transition.target)) {
    history =
      direction === "back"
        ? { ...history, back: history.back.slice(0, -1) }
        : { ...history, forward: history.forward.slice(1) };

    transition = direction === "back" ? shellHistoryBack(history, current) : shellHistoryForward(history, current);
  }
  if (!transition) {
    if (history !== tab.history) locations.setHistory(loc, history);
    return;
  }
  const { target, history: nextHistory } = transition;
  // A singleton opened since this departure owns its own history. Keep
  // the source tab intact when following the link to that other tab.
  if (target.kind === "settings" || target.kind === "project") {
    const existing = otherTabByIdentity(snapshotActiveTab(), target.kind, [tab.id]);
    if (existing) {
      if (!(await switchToTab(existing.id))) return;
      if (target.kind === "settings") await openSettings(target.section);
      else await openProjectCenter(target.section);
      return;
    }
  }
  const entityId = liveEntryId(target) ?? undefined;
  shellNavigationBusy = true;
  try {
    await locations.navigate(loc, entityId, async () => {
      await locations.release(loc);
      if ((await loc.restoreShellLocation(target)) && locations.tab(loc)?.id === tab.id)
        locations.setHistory(loc, nextHistory);
    });
  } finally {
    shellNavigationBusy = false;
  }
}

function snapshotActiveTab(): ShellTabsState {
  return locations.snapshot();
}

function persistShellTabs() {
  if (!ready || !projectInfo) return;
  try {
    localStorage.setItem(tabsStorageKey(projectInfo.root), serializeTabsState(snapshotActiveTab()));
  } catch {
    // Quota and private-mode storage failures leave the previous save in place.
  }
}

function loadShellTabs(info: ProjectInfo): ShellTabsState {
  try {
    const parsed = parseTabsState(localStorage.getItem(tabsStorageKey(info.root)));
    if (!parsed) return freshShellTabs();
    return pruneTabs(parsed, (tab) => shellLocationAvailable(tab.location), homeNewTab(), Date.now());
  } catch {
    return freshShellTabs();
  }
}

function otherTabByIdentity(state: ShellTabsState, identity: string, exceptIds: string[]): ShellTab | null {
  let best: ShellTab | null = null;
  for (const group of state.groups) {
    for (const tab of group.tabs) {
      if (exceptIds.includes(tab.id) || tabIdentity(tab.location) !== identity) continue;
      if (!best || tab.lastActiveAt > best.lastActiveAt) best = tab;
    }
  }
  return best;
}

async function switchToTab(tabId: string): Promise<boolean> {
  if (!ready || shellNavigationBusy) return false;
  const found = findTab(shellTabs, tabId);
  if (!found) return false;
  if (found.group.id === shellTabs.activeGroupId && found.tab.id === activeTab(shellTabs).id) return true;
  if (!shellLocationAvailable(found.tab.location)) {
    await closeShellTab(tabId);
    error = $ui("That tab's workspace is no longer available.");
    return false;
  }
  const changed = await applyTabsChange((state) => activateTab(state, tabId, Date.now()));
  return changed && activeTab(shellTabs).id === tabId;
}

/**
 * Opens a new tab and navigates in it. `position: "end"` (the + button) adds it at the far right; the default
 * puts it right after the current tab, since a link opened from a tab belongs next to it.
 * `dedupe` (default true) switches to an existing tab that shows the same place instead. Opening a whole
 * workspace passes false: the workspace restores its last view and entry, which another tab may already show,
 * and the user asked for another tab of it.
 */
async function openInNewTab(
  navigate: (store: LocationStore) => Promise<unknown>,
  options: NewTabOptions & { group?: "same" | "other" } = {},
  loc: LocationStore = focusedLocation(),
): Promise<void> {
  if (!ready || shellNavigationBusy) return;
  if (loc !== focusedLocation()) return;
  const restoreFocus = captureTabStripFocus();
  dismissTransientMenus();
  shellNavigationBusy = true;
  try {
    const id = crypto.randomUUID();
    if (options.group === "other") {
      await locations.openToSide(loc, id, options.entityId, async (target) => {
        try {
          await navigate(target);
        } finally {
          locations.setHistory(target, emptyShellNavigationHistory());
        }
      });
      return;
    }
    let navigateError: unknown = null;
    const origin = await locations.openNewTab(loc, id, options, async () => {
      try {
        await navigate(loc);
      } catch (cause) {
        navigateError = cause;
      } finally {
        locations.setHistory(loc, emptyShellNavigationHistory());
      }
    });
    if (!origin) return;
    // Opening the current location deliberately makes a copy. Other duplicates switch to the existing tab.
    const originId = origin.id;
    const originIdentity = tabIdentity(origin.location);
    const identity = tabIdentity(loc.currentShellLocation());
    const existing =
      options.dedupe === false
        ? null
        : identity === originIdentity
          ? null
          : otherTabByIdentity(shellTabs, identity, [id, originId]);
    if (existing) {
      await locations.apply((state) => activateTab(discardTab(state, id), existing.id, Date.now()));
    } else {
      publishTabs(snapshotActiveTab());
    }
    if (navigateError) throw navigateError;
  } finally {
    shellNavigationBusy = false;
    await restoreFocus?.();
  }
}

// Follow keyboard activation only when navigation started in the strip.
// A leave prompt or the user may have moved focus while the tab was saving.
function captureTabStripFocus() {
  const focused = document.activeElement;
  if (!focused?.matches('.tab-strip [role="tab"], .tab-strip .tab-narrow')) return;
  const previous = activeTab(shellTabs).id;
  return async () => {
    await tick();
    const id = activeTab(shellTabs).id;
    if (id === previous && focused.isConnected) return;
    if (!modalOverlayOpen && (document.activeElement === focused || document.activeElement === document.body))
      focusTabControl(id);
  };
}

async function applyTabsChange(change: (state: ShellTabsState) => ShellTabsState): Promise<boolean> {
  if (!ready || shellNavigationBusy) return false;
  const restoreFocus = captureTabStripFocus();
  dismissTransientMenus();
  shellNavigationBusy = true;
  try {
    return await locations.apply(change);
  } finally {
    shellNavigationBusy = false;
    await restoreFocus?.();
  }
}

async function closeShellTab(tabId: string): Promise<void> {
  await applyTabsChange((state) => closeTab(state, tabId, Date.now(), homeNewTab()));
}

async function duplicateShellTab(sourceId: string) {
  const originalGroup = shellTabs.activeGroupId;
  const id = crypto.randomUUID();
  const changed = await applyTabsChange((state) => {
    const source = findTab(state, sourceId);
    if (!source) return state;
    if (!shellLocationAvailable(source.tab.location)) {
      error = "That tab's workspace is no longer available.";
      return state;
    }
    return duplicateTab(state, sourceId, id, Date.now());
  });
  // A peer can acquire the entry during the save. That redirects focus
  // even though the tab change itself was cancelled.
  if (!changed && shellTabs.activeGroupId === originalGroup) return;
  await tick();
  // The menu restores focus to its source. Follow the copy or the live
  // entry in the other group unless the user already moved focus.
  if (document.activeElement?.id === `shell-tab-${sourceId}`)
    document.getElementById(`shell-tab-${activeTab(shellTabs).id}`)?.focus({ preventScroll: true });
}

async function pinShellTab(id: string, pinned: boolean) {
  await applyTabsChange((state) => setTabPinned(state, id, pinned));
}

async function moveShellTab(id: string, toIndex: number) {
  await applyTabsChange((state) => moveTab(state, id, toIndex));
}

async function closeOtherShellTabs(id: string) {
  await applyTabsChange((state) => closeOtherTabs(state, id, Date.now()));
}

async function closeShellTabsToRight(id: string) {
  await applyTabsChange((state) => closeTabsToRight(state, id, Date.now()));
}

async function closeAllShellTabs(id: string) {
  await applyTabsChange((state) => closeAllTabs(state, id, Date.now(), homeNewTab()));
}

async function reopenShellTab() {
  await applyTabsChange((state) => reopenClosedTab(state, Date.now()));
}

async function pruneUnavailableShellTabs(disabledId: string, confirmed: LocationStore[]) {
  // Inspect live locations before reconciliation can turn a disabled
  // workspace into the fallback section. Home and administration survive
  // even when the store underneath them was using the disabled module.
  let needsPruning = false;
  const applied = await locations.apply((state) => {
    const next = pruneTabs(
      state,
      ({ location }) => {
        if (location.kind === "workspace") return workspaceModuleId(location.section) !== disabledId;
        if (location.kind === "plugin") return !location.key.startsWith(disabledId + ":");
        return true;
      },
      homeNewTab(),
      Date.now(),
    );
    needsPruning = next !== state;
    return next;
  }, confirmed);
  // apply also returns false when this module had no tabs.
  return !needsPruning || applied;
}

async function openAdministrationFromRail(surface: "settings" | "project", intent: OpenIntent) {
  if (!ready || intent !== "side") {
    return surface === "settings" ? openSettingsTab() : openProjectCenterTab();
  }
  // Each surface owns one tab. Keep its section and history when opening it beside another tab.
  const state = snapshotActiveTab();
  const existing = findTabByIdentity(state, surface);
  if (existing) {
    const group = activeGroup(state);
    if (group.tabs.length > 1 && group.tabs.some((tab) => tab.id === existing.id)) {
      await moveToSide(existing.id);
    } else {
      await switchToTab(existing.id);
    }
    return;
  }
  await openInNewTab(
    (store) => (surface === "settings" ? openSettings("general", store) : openProjectCenter("overview", store)),
    { group: "other" },
  );
}

async function openSettingsTab(nextSection?: SettingsSection) {
  if (!ready || loc.currentShellLocation().kind === "settings") {
    await openSettings(nextSection ?? "general");
    return;
  }
  const existing = findTabByIdentity(snapshotActiveTab(), "settings");
  if (existing) {
    if (!(await switchToTab(existing.id))) return;
    if (nextSection !== undefined) await openSettings(nextSection);
    return;
  }
  await openInNewTab((store) => openSettings(nextSection ?? "general", store));
}

async function openAppUpdates() {
  await openSettingsTab("general");
  await tick();
  const heading = document.querySelector<HTMLElement>('.location-view[data-focused="true"] [data-app-updates]');
  heading?.focus({ preventScroll: true });
  heading?.scrollIntoView({ block: "start" });
}

async function openProjectCenterTab(nextSection?: ProjectSection) {
  if (loc.currentShellLocation().kind === "project") {
    await openProjectCenter(nextSection ?? "overview");
    return;
  }
  const existing = findTabByIdentity(snapshotActiveTab(), "project");
  if (existing) {
    if (!(await switchToTab(existing.id))) return;
    if (nextSection !== undefined) await openProjectCenter(nextSection);
    return;
  }
  await openInNewTab((store) => openProjectCenter(nextSection ?? "overview", store));
}

function keyChanged(connection: AiConnection) {
  if (aiProvider.id !== connection.id || aiProvider.endpoint !== connection.endpoint) return;
  providerGeneration++;
  aiStatus = null;
  aiModels = [];
  aiStructuredModels = [];
  aiModelsMessage = "";
  aiModelsBusy = false;
  aiStatusRequest++;
  aiIndexBusy = false;
  aiIndexStatus = null;
  showAiIndexMessage("");
  if (connection.adapter !== "anthropic-compatible") void refreshAiIndexStatus();
}

async function saveConnection(connection: AiConnection) {
  const updated = await project.aiSaveConnection(connection);
  aiSettings.connections = updated.connections;
}

async function selectConnection(connection: AiConnection) {
  const root = projectInfo?.root;
  if (!root) return;
  const updated = await project.aiSelectConnection(root, connection, remoteTarget(aiProvider));
  aiSettings.projectBindings[root] = updated.projectBindings[root];
  aiSettings.savedBindings[root] = updated.savedBindings[root] ?? [];
  if (projectInfo?.root !== root) return;
  keyChanged(connection);
}

function updateAiSetting(key: keyof typeof aiProvider, value: string | string[] | number | boolean) {
  const root = projectInfo?.root;
  if (!root || !aiProvider.endpoint) return;
  aiStatus = null;
  const current = aiProvider;
  const { id, name, adapter, endpoint } = current;
  const expected = { id, name, adapter, endpoint };
  const next = { ...current, ...(key === "model" ? { contextWindow: 0 } : {}), [key]: value };
  if (key === "model" && adapter === "anthropic-compatible" && String(value).trim() !== current.model.trim()) {
    next.capabilities = current.capabilities.filter((c) => c !== "text.generate.structured");
  }
  aiSettings.projectBindings[root] = next;
  void project.settingsUpdate({ ai: { projectId: root, provider: { expected, [key]: value } } }).catch((cause) => {
    if (projectInfo?.root !== root || aiProvider.id !== id || aiProvider.endpoint !== endpoint) return;
    if (aiProvider[key] === value) aiSettings.projectBindings[root] = { ...aiProvider, [key]: current[key] };
    showAiIndexMessage(friendlyError(cause));
  });
}
async function saveAiPromptTemplates(templates: PromptTemplate[]) {
  aiPromptTemplates = templates;
  try {
    await project.aiPromptsSet(overlayFromTemplates(templates));
  } catch (cause) {
    showAiIndexMessage(friendlyError(cause));
  }
}
async function loadAiPromptTemplates() {
  try {
    const overlay = (await project.aiPromptsGet()) as PromptOverlay;
    aiPromptTemplates = mergePromptTemplates(overlay);
  } catch {
    aiPromptTemplates = mergePromptTemplates();
  }
}
function updateAiImageSetting(
  key: "enabled" | "id" | "name" | "adapter" | "endpoint" | "model",
  value: string | boolean,
) {
  aiSettings = {
    ...aiSettings,
    imageProvider: { ...aiSettings.imageProvider, [key]: value },
  };
  void project.settingsUpdate({ ai: { imageProvider: { [key]: value } } });
}
function showAiIndexMessage(message: string) {
  if (aiIndexMessageTimer !== null) window.clearTimeout(aiIndexMessageTimer);
  aiIndexMessage = message;
  if (!message) {
    aiIndexMessageTimer = null;
    return;
  }
  aiIndexMessageTimer = window.setTimeout(() => {
    aiIndexMessage = "";
    aiIndexMessageTimer = null;
  }, toastDurationMs);
}
function capturesProvider(root: string) {
  const { id, endpoint } = aiProvider;
  const generation = providerGeneration;
  return () =>
    generation === providerGeneration &&
    projectInfo?.root === root &&
    aiProvider.id === id &&
    aiProvider.endpoint === endpoint;
}
async function setProjectAiEnabled(enabled: boolean) {
  if (!projectInfo) return;
  if (enabled) {
    const confirmed = await confirmDialog({
      title: $ui("Enable AI for this project?"),
      message: $ui(
        "AI features become available in this project. Requests run through the configured provider; remote providers still require per-project consent before any context leaves this machine.",
      ),
      confirmLabel: $ui("Enable AI"),
    });
    if (!confirmed) return;
  }
  try {
    projectInfo = await project.setAiEnabled(enabled);
    rememberProjectTheme(projectInfo);
  } catch (cause) {
    showAiIndexMessage(friendlyError(cause));
  }
}
async function setRemoteConsent(allowed: boolean) {
  if (
    !projectInfo?.root ||
    !aiProvider.endpoint.trim().toLowerCase().startsWith("https://") ||
    !aiProvider.id ||
    !aiProvider.endpoint
  )
    return;
  const expected = remoteTarget(aiProvider);
  const root = projectInfo.root;
  try {
    const consents = await project.aiRemoteSetConsent(root, allowed, expected);
    aiSettings.consents = consents;
  } catch (cause) {
    showAiIndexMessage(friendlyError(cause));
  }
}
async function connectAiProvider() {
  const root = projectInfo?.root;
  if (!root) return;
  const endpoint = aiProvider.endpoint.trim();
  if (!endpoint) {
    aiModelsMessage = $ui("Enter an endpoint before connecting.");
    return;
  }
  if (aiStatusTimer !== null) window.clearTimeout(aiStatusTimer);
  const current = capturesProvider(root);
  const model = aiProvider.model;
  aiModelsBusy = true;
  aiModelsMessage = "";
  try {
    const result = await project.aiProviderConnect(root);
    if (!current() || aiProvider.model !== model) return;
    aiStatus = result.status;
    aiModels = result.models;
    aiStructuredModels = result.structuredModels;
    if (
      aiProvider.adapter === "anthropic-compatible" &&
      !result.status.error &&
      aiProvider.capabilities.includes("text.generate.structured") &&
      !aiStructuredModels.includes(model.trim())
    ) {
      updateAiSetting(
        "capabilities",
        aiProvider.capabilities.filter((c) => c !== "text.generate.structured"),
      );
    }
    if (aiModels.length === 0) {
      aiModelsMessage = result.status.error ?? $ui("No models were returned.");
    } else {
      aiModelsMessage = $ui(aiModels.length === 1 ? "{0} model available." : "{0} models available.", aiModels.length);
      if (!aiProvider.model.trim() && aiModels.length === 1) updateAiSetting("model", aiModels[0]);
    }
  } catch (cause) {
    if (!current() || aiProvider.model !== model) return;
    aiModels = [];
    aiStructuredModels = [];
    aiStatus = {
      endpoint: aiProvider.endpoint,
      model: aiProvider.model,
      available: false,
      modelAvailable: false,
      embeddingAvailable: false,
      credentialAvailable: false,
      error: friendlyError(cause),
    };
    aiModelsMessage = friendlyError(cause);
  } finally {
    if (current()) aiModelsBusy = false;
  }
}
async function refreshAiIndexStatus() {
  const request = ++aiStatusRequest;
  if (!projectInfo?.aiEnabled) {
    aiIndexStatus = { available: false, state: null, provider: null, embeddingAvailable: false, message: null };
    return;
  }
  const root = projectInfo?.root;
  if (!root) return;
  try {
    const status = await project.aiIndexStatus(root);
    if (projectInfo?.root !== root || request !== aiStatusRequest) return;
    aiIndexStatus = status;
  } catch (cause) {
    if (projectInfo?.root !== root || request !== aiStatusRequest) return;
    aiIndexStatus = {
      available: false,
      state: "failed",
      provider: null,
      embeddingAvailable: false,
      message: friendlyError(cause),
    };
  }
}
async function rebuildAiIndex() {
  if (!projectInfo?.aiEnabled) {
    showAiIndexMessage($ui("AI is disabled for this project. Enable AI in Project first."));
    return;
  }
  if (!aiProvider.endpoint.trim() || !aiProvider.model.trim()) {
    showAiIndexMessage($ui("Configure the active provider endpoint and model before building the semantic index."));
    return;
  }
  aiIndexBusy = true;
  showAiIndexMessage("");
  const root = projectInfo.root;
  const current = capturesProvider(root);
  try {
    const result = await project.aiIndexRebuild(root);
    if (!current()) return;
    aiIndexStatus = {
      available: true,
      state: result.state,
      provider: aiProvider.id,
      embeddingAvailable: true,
      message: null,
    };
    showAiIndexMessage(
      $ui(
        result.chunkCount === 1
          ? "Indexed {0} chunk ({1} embedded, {2} reused)."
          : "Indexed {0} chunks ({1} embedded, {2} reused).",
        result.chunkCount,
        result.embeddedCount,
        result.reusedCount,
      ),
    );
  } catch (cause) {
    if (!current()) return;
    showAiIndexMessage(friendlyError(cause));
  } finally {
    if (current()) {
      aiIndexBusy = false;
      void refreshAiIndexStatus();
    }
  }
}
async function cancelAiIndex() {
  const root = projectInfo?.root;
  if (!root) return;
  const current = capturesProvider(root);
  try {
    await project.aiIndexCancel(root);
    if (!current()) return;
    showAiIndexMessage($ui("Cancellation requested."));
  } catch (cause) {
    if (!current()) return;
    showAiIndexMessage(friendlyError(cause));
  }
}
function emptyInspectorDefinitions(loc: LocationStore = focusedLocation()) {
  return definitions(loc).filter((definition) => {
    if (isMapsProviderField(definition)) return false;
    return definition.type === "relationship"
      ? selectedRelationshipIds(definition, loc).length === 0
      : isEmptyFieldValue(loc.fields[definition.key]);
  });
}
async function persistRecentProjects(next: RecentProject[]) {
  recentProjects = next;
  try {
    const settings = await project.settingsUpdate({ general: { recentProjects: next } });
    recentProjects = settings.general.recentProjects;
  } catch {
    localStorage.setItem(recentProjectsKey, JSON.stringify(next));
  }
}
function rememberProject(info: ProjectInfo, relocatedFrom?: string) {
  void persistRecentProjects(
    [
      { name: info.name, root: info.root, projectId: info.projectId },
      ...recentProjects.filter((entry) => entry.root !== info.root && entry.root !== relocatedFrom),
    ].slice(0, 6),
  );
}
function removeRecentProject(root: string) {
  void persistRecentProjects(recentProjects.filter((entry) => entry.root !== root));
}
function effectiveThemePack(): ThemePackRef | null {
  if (!projectInfo || projectThemePack.mode === "follow") return themePack;
  if (projectThemePack.mode === "builtin") return null;
  return { pluginId: projectThemePack.pluginId, themeId: projectThemePack.themeId };
}
function currentThemeOverlay(systemPrefersDark = matchMedia("(prefers-color-scheme: dark)").matches) {
  const resolved = resolveTheme(themePreference, systemPrefersDark);
  return overlayForThemePack(themePacks, effectiveThemePack(), resolved);
}

function applyCurrentAppearance(
  systemPrefersDark = matchMedia("(prefers-color-scheme: dark)").matches,
  catalogReady = true,
) {
  const overlay = currentThemeOverlay(systemPrefersDark);
  const resolved = applyThemePreference(themePreference, document.documentElement, systemPrefersDark, overlay);
  const cached = resolvedPackTokenCache(themePacks, themePack);
  if (cached) cacheThemePackTokens(cached);
  else if (!themePack || catalogReady) cacheThemePackTokens(null);
  const appliedPack = effectiveThemePack();
  const payload = {
    preference: themePreference,
    resolved,
    pack: catalogReady ? appliedPack : null,
    tokens: resolveAppliedTokens(resolved, overlay),
  };
  void project.pluginAppearanceSync(payload).catch(() => {
    void project
      .pluginAppearanceSync({
        preference: themePreference,
        resolved,
        pack: null,
        tokens: resolveAppliedTokens(resolved, null),
      })
      .catch(() => {});
  });
}

function themePackChoices() {
  return themePacks.map((pack) => ({
    pluginId: pack.pluginId,
    themeId: pack.themeId,
    name: $manifestText(pack.pluginId, "theme", pack.themeId, pack.name),
    pluginName: $manifestText(pack.pluginId, "module", pack.pluginId, pack.pluginName),
  }));
}

function updateThemePreference(preference: ThemePreference) {
  themePreference = preference;
  cacheThemePreference(preference);
  applyCurrentAppearance();
  void project.settingsUpdate({ general: { appearance: { theme: preference } } }).catch(() => {});
}
function rememberProjectTheme(info: ProjectInfo | null) {
  projectThemePack = normalizeProjectThemePack(info?.themePack);
}
async function updateProjectThemePack(next: ReturnType<typeof normalizeProjectThemePack>) {
  const epoch = projectStatusEpoch;
  const root = projectInfo?.root ?? null;
  const previous = projectThemePack;
  projectThemePack = next;
  applyCurrentAppearance();
  try {
    const info = await project.setThemePack(next);
    if (epoch !== projectStatusEpoch || projectInfo?.root !== root) return;
    projectInfo = info;
    rememberProjectTheme(info);
    applyCurrentAppearance();
  } catch {
    if (epoch !== projectStatusEpoch || projectInfo?.root !== root) return;
    projectThemePack = previous;
    applyCurrentAppearance();
  }
}
function updateThemePack(next: ThemePackRef | null) {
  themePack = next;
  applyCurrentAppearance();
  void project.settingsUpdate({ general: { appearance: { themePack: next } } }).catch(() => {});
}
function updateUpdateChannelPreference(preference: UpdateChannelPreference) {
  appUpdates.setChannel(preference);
  cacheUpdateChannelPreference(preference);
  void project.settingsUpdate({ general: { appearance: { updateChannel: preference } } }).catch(() => {});
}
async function loadRecentProjects() {
  try {
    const settings = await project.settingsGet();
    recentProjects = settings.general.recentProjects.slice(0, 6);
    themePreference = normalizeThemePreference(settings.general.appearance.theme);
    themePack = normalizeThemePackRef(settings.general.appearance.themePack);
    cacheThemePreference(themePreference);
    appUpdates.setChannel(normalizeUpdateChannelPreference(settings.general.appearance.updateChannel));
    cacheUpdateChannelPreference(appUpdates.channel);
    await loadThemePacks();
    aiSettings = settings.ai;
    if (projectInfo) await loadAiPromptTemplates();
    if (recentProjects.length > 0 || settingsMigrated) return;
    const stored = JSON.parse(localStorage.getItem(recentProjectsKey) ?? "[]");
    if (Array.isArray(stored)) {
      const migrated = stored
        .filter((item): item is RecentProject => typeof item?.name === "string" && typeof item?.root === "string")
        .slice(0, 6);
      if (migrated.length > 0) {
        await persistRecentProjects(migrated);
        localStorage.removeItem(recentProjectsKey);
      }
    }
    settingsMigrated = true;
  } catch {
    try {
      const stored = JSON.parse(localStorage.getItem(recentProjectsKey) ?? "[]");
      if (Array.isArray(stored))
        recentProjects = stored
          .filter((item): item is RecentProject => typeof item?.name === "string" && typeof item?.root === "string")
          .slice(0, 6);
    } catch {
      recentProjects = [];
    }
  }
}
async function loadEntities() {
  entities = await project.listEntities();
}

function syncCalendarCacheState() {
  const snap = calendarCache.snapshot();
  calendarDefinitions = snap.definitions;
  calendarEntities = snap.entities;
}

async function ensureCalendarCache(force = false) {
  if (!projectInfo?.root) {
    calendarCache.invalidate();
    syncCalendarCacheState();
    return;
  }
  await calendarCache.ensureLoaded(projectInfo.root, project, contextFor("timeline"), upsertEntityInCache, force);
  syncCalendarCacheState();
}

function entityAffectsKinshipTree(entity: Entity | null | undefined) {
  if (!entity?.entity_type) return false;
  const type = entity.entity_type;
  return type === PERSON_TYPE || type === HOUSE_TYPE || type.endsWith(":person") || type.endsWith(":house");
}

function upsertEntityInCache(entity: Entity) {
  const index = entities.findIndex((candidate) => candidate.id === entity.id);
  if (index >= 0) {
    entities = entities.map((candidate) => (candidate.id === entity.id ? entity : candidate));
  } else {
    entities = [...entities, entity];
  }
  for (const store of locations.all()) if (store.selected?.id === entity.id) store.selected = entity;
}

function removeEntityFromCache(id: string) {
  entities = entities.filter((entity) => entity.id !== id);
}

// Language may report a committed deletion while a tab is changing. Let that
// operation finish before taking the snapshot used to close the entry's tabs.
let pendingPluginRemovals = $state.raw<{ id: string; root?: string }[]>([]);
$effect(() => {
  if (!ready || shellNavigationBusy || projectTransitionBusy || !pendingPluginRemovals.length) return;
  const [next, ...rest] = pendingPluginRemovals;
  pendingPluginRemovals = rest;
  if (next.root !== projectInfo?.root) return;
  shellNavigationBusy = true;
  void untrack(() => refreshAfterEntityMutation({ entityId: next.id, removed: true }))
    .catch((cause) => (error = friendlyError(cause)))
    .finally(() => (shellNavigationBusy = false));
});

/** Patch one entity (or drop it) and re-query the current collection page/counts. */
async function refreshAfterEntityMutation(options?: { entityId?: string; removed?: boolean; replacement?: NewTab }) {
  let affectedEntity = options?.entityId ? entities.find((entity) => entity.id === options.entityId) : undefined;
  if (options?.removed && options.entityId) {
    removeEntityFromCache(options.entityId);
    await locations.entryRemoved(options.entityId, options.replacement ?? homeNewTab());
  } else if (options?.entityId) {
    try {
      const loaded = await project.getEntity(options.entityId);
      if (!loaded || loaded.deleted) {
        removeEntityFromCache(options.entityId);
        if (loaded) affectedEntity = loaded;
      } else {
        upsertEntityInCache(loaded);
        // Newly created entities are not in `entities` yet; use the loaded row so
        // calendar/era caches refresh without requiring an app restart.
        affectedEntity = loaded;
      }
    } catch {
      // Keep the prior cache entry; collection re-query still runs.
    }
  }
  if (affectedEntity?.entity_type === "daena.timeline:calendar") await ensureCalendarCache(true);
  const era = affectedEntity?.entity_type === "daena.timeline:era" ? affectedEntity.id : null;
  if (era) eraContextCache.invalidate(era);
  for (const store of locations.all()) {
    store.bumpCollectionRefresh();
    if (options?.entityId) store.vectorSession.current?.refreshFrame?.(options.entityId);
    if (entityAffectsKinshipTree(affectedEntity)) store.bumpKinshipRefresh();
    else if (store.selected && store.selected.id !== options?.entityId) void store.refreshSelectedKinship();
    if (era && store.selected && store.eraContexts.some((context) => context.id === era)) {
      const id = store.selected.id;
      const contexts = await loadEraContexts(store.eraContexts.map((context) => context.id));
      if (store.selected?.id === id) store.eraContexts = contexts;
    }
  }
  await refreshArchivedCount();
}

function searchEntitiesPaged(field?: FieldDefinition): AsyncEntitySearchFn {
  return async (query: AsyncEntitySearchQuery) => {
    const page = await project.queryEntities({
      query: query.text || undefined,
      entityTypes: query.entityTypes ?? field?.targetEntityTypes,
      excludedEntityTypes: query.excludedEntityTypes,
      sortField: toShellSortField(query.sortField),
      sortDirection: toShellSortDirection(query.sortDirection),
      offset: query.offset,
      limit: query.limit,
    });
    const result = toAsyncEntityPage(page, { excludeIds: query.excludeIds });
    return describeNamesakes(result, project.listDocuments);
  };
}

async function resolveSelectedEntities(ids: string[]): Promise<AsyncEntityOption[]> {
  if (ids.length === 0) return [];
  const byId = new Map(entities.filter((entity) => !entity.deleted).map((entity) => [entity.id, entity]));
  const missing = ids.filter((id) => !byId.has(id));
  if (missing.length > 0) {
    const loaded = await Promise.all(
      missing.map(async (id) => {
        try {
          return await project.getEntity(id);
        } catch {
          return null;
        }
      }),
    );
    for (const entity of loaded) {
      if (entity && !entity.deleted) {
        upsertEntityInCache(entity);
        byId.set(entity.id, entity);
      }
    }
  }
  return ids.map((id) => {
    const cached = byId.get(id);
    if (cached) {
      return {
        id: cached.id,
        name: cached.name,
        entityType: cached.entity_type,
        revision: cached.revision,
      };
    }
    return { id, name: id, entityType: null };
  });
}

async function refreshArchivedCount() {
  try {
    const page = await project.queryEntities({ archived: true, limit: 1 });
    archivedCount = page.total;
  } catch {
    archivedCount = 0;
  }
}

async function handleArchiveChanged() {
  const root = projectInfo?.root;
  const refreshed = await project.listEntities().catch(() => null);
  if (root !== projectInfo?.root) return;
  if (refreshed) entities = refreshed;
  await ensureCalendarCache(true);
  for (const store of locations.all()) store.bumpCollectionRefresh();
  await refreshArchivedCount();
}

async function refreshGit(epoch = projectStatusEpoch) {
  try {
    const status = await project.gitStatus();
    if (epoch !== projectStatusEpoch) return;
    gitStatus = status;
  } catch {
    if (epoch !== projectStatusEpoch) return;
    gitStatus = null;
  }
}

async function applyProjectInfo(info: ProjectInfo | null, epoch: number) {
  if (epoch !== projectStatusEpoch) return;
  if (info) {
    projectInfo = info;
    const previous = projectThemePack;
    rememberProjectTheme(info);
    if (previous.mode !== projectThemePack.mode || JSON.stringify(previous) !== JSON.stringify(projectThemePack)) {
      applyCurrentAppearance();
    }
  }
}

async function loadProjectStatus(includeGit: boolean) {
  if (!ready) return;
  const epoch = ++projectStatusEpoch;
  try {
    const info = await project.info();
    applyProjectInfo(info, epoch);
  } catch (cause) {
    if (epoch !== projectStatusEpoch) return;
    error = friendlyError(cause);
  }
  if (!includeGit || epoch !== projectStatusEpoch) return;
  await refreshGit(epoch);
}

function checkpointStatusChanged() {
  // The last checkpoint can emit while the host is releasing the old project.
  // Explicit refreshes during checkpoint review still need to run.
  if (ready && !closingWebviews) void refreshProjectStatus();
}

async function refreshProjectStatus() {
  await loadProjectStatus(true);
  if (projectInfo?.root) void refreshBackup(projectInfo.root);
}

function openStatusDestination(section: ProjectSection) {
  statusCenterOpen = false;
  void openProjectCenterTab(section);
}

function statusCenterItems(): StatusCenterItem[] {
  if (!ready || !projectInfo) return [];
  const items: StatusCenterItem[] = [];
  for (const group of shellTabs.groups) {
    const store = locations.get(group.id);
    if (!store.selected) continue;
    const id = "save-" + group.activeTabId;
    const entry = store.selected.name;
    const returnToDraft = () => {
      statusCenterOpen = false;
      focusShellGroup(group.id);
    };

    if (!store.documentConflict && store.saveValidation) {
      items.push({
        id,
        label: $ui(store.saveValidation.label),
        detail: `${entry} — ${$ui(store.saveValidation.message)}`,
        tone: "warning",
        actionLabel: $ui("Details"),
        onAction: () => {
          returnToDraft();
          if (!store.layout.inspector) store.togglePanel("inspector");
        },
      });
      continue;
    }

    items.push(
      store.documentConflict
        ? {
            id,
            label: $ui("Document conflict"),
            detail: $ui("{0} has conflicting edits. Compare or recover before continuing.", entry),
            tone: "danger",
            actionLabel: $ui("Return to draft"),
            onAction: returnToDraft,
          }
        : store.saveError || store.hasPendingWritingDraft
          ? {
              id,
              label: $ui("Save paused"),
              detail: store.hasPendingWritingDraft
                ? $ui("{0} has a Writing draft awaiting transfer.", entry)
                : `${entry} — ${store.saveError}`,
              tone: "danger",
              actionLabel: $ui("Retry"),
              onAction: () => {
                returnToDraft();
                void store.flushAutoSave();
              },
            }
          : store.isSaving
            ? { id, label: $ui("Saving entry"), detail: store.selected.name, tone: "busy" }
            : store.hasUnsavedChanges
              ? {
                  id,
                  label: $ui("Unsaved changes"),
                  detail: $ui("{0} is queued for local save.", store.selected.name),
                  tone: "warning",
                }
              : {
                  id,
                  label: $ui("Entry saved"),
                  detail: store.savedAt
                    ? $ui("{0} saved locally at {1}.", entry, store.savedAt)
                    : $ui("{0} has no pending edits.", entry),
                  tone: "success",
                },
    );
  }

  const sync = projectInfo.sync;
  items.push(
    sync.export_error || projectDiagnostics.length
      ? {
          id: "checkpoint",
          label: $ui("Checkpoint needs attention"),
          detail: sync.export_error || projectDiagnostics[0],
          tone: "danger",
          actionLabel: $ui("Review"),
          onAction: () => void importPortableCheckpoint(),
        }
      : sync.state === "pending"
        ? {
            id: "checkpoint",
            label: $ui("Checkpoint pending"),
            popoverOnly: true,
            detail: $ui(
              sync.dirty_count === 1
                ? "{0} portable change waiting to be written."
                : "{0} portable changes waiting to be written.",
              sync.dirty_count,
            ),
            tone: "busy",
            actionLabel: $ui("Project data"),
            onAction: () => openStatusDestination("data"),
          }
        : {
            id: "checkpoint",
            label: $ui("Checkpoint current"),
            detail: $ui("Portable project files match the local project state."),
            tone: "success",
            actionLabel: $ui("Project data"),
            onAction: () => openStatusDestination("data"),
          },
  );

  const conflicts = gitStatus?.unmerged_paths.length ?? 0;
  items.push({
    id: "snapshot",
    label: !gitStatus
      ? $ui("Snapshots")
      : conflicts
        ? $ui("Snapshot conflicts")
        : gitStatus?.repository
          ? $ui("Snapshots ready")
          : $ui("Snapshots not configured"),
    detail: !gitStatus
      ? $ui("Could not check history. Open Snapshots to try again.")
      : conflicts
        ? $ui(
            conflicts === 1
              ? "{0} unresolved Git conflict. Review it in Snapshots."
              : "{0} unresolved Git conflicts. Review them in Snapshots.",
            conflicts,
          )
        : gitStatus?.repository
          ? `${
              gitStatus.head
                ? $ui("Latest snapshot · {0}.", gitStatus.head.slice(0, 10))
                : $ui("No local snapshots yet.")
            } ${$ui(
              gitStatus.canonical_changes.length === 1
                ? "{0} project change outside snapshots."
                : "{0} project changes outside snapshots.",
              gitStatus.canonical_changes.length,
            )}`
          : $ui("Set up project history when you are ready to preserve milestones."),
    tone: conflicts || (gitStatus?.repository && gitStatus.canonical_changes.length) ? "warning" : "neutral",
    popoverOnly: !conflicts,
    actionLabel: gitStatus && !gitStatus.repository ? $ui("Set up Snapshots") : $ui("Open Snapshots"),
    onAction: () => openStatusDestination("snapshots"),
  });

  if (gitStatus?.repository && $backupView.root === projectInfo.root) {
    const { needsAttention, ...backup } = backupSummary($backupView, gitStatus.head);
    items.push({
      id: "snapshot-backup",
      ...backup,
      popoverOnly: !needsAttention,
      actionLabel: $ui("Review backups"),
      onAction: () => openStatusDestination("snapshots"),
    });
  }

  const mapStates = locations.all().flatMap((store) => Object.values(store.mapSaveStates).map((state) => state.status));
  const backgroundBusy =
    projectTransitionBusy ||
    aiIndexBusy ||
    moduleSchemaBusy ||
    mapStates.some((status) => ["saving", "restoring", "loading"].includes(status));
  const backgroundFailed = mapStates.some((status) => status === "error" || status === "conflict");
  const diagnostic = projectDiagnostics[0];
  items.push(
    diagnostic || backgroundFailed
      ? {
          id: "background",
          label: diagnostic ? $ui("Project conflict") : $ui("Background task needs attention"),
          detail: diagnostic ?? $ui("A map save or recovery task did not complete cleanly."),
          tone: "danger",
          actionLabel: diagnostic ? $ui("Diagnostics") : undefined,
          onAction: diagnostic ? () => void importPortableCheckpoint() : undefined,
        }
      : backgroundBusy
        ? {
            id: "background",
            label: $ui("Background work in progress"),
            detail:
              projectTransitionMessage ||
              (aiIndexBusy
                ? $ui("Building the semantic index…")
                : moduleSchemaBusy
                  ? $ui("Saving Fields & Types…")
                  : $ui("Saving map changes…")),
            tone: "busy",
          }
        : {
            id: "background",
            label: $ui("No background work"),
            detail: $ui("No other maintenance tasks are running."),
            tone: "neutral",
          },
  );
  return items;
}

function statusCenterIndicator(items: StatusCenterItem[]): { tone: StatusCenterTone; summary: string } {
  const visible = items.filter((item) => !item.popoverOnly);
  if (visible.some((item) => item.tone === "danger")) return { tone: "danger", summary: $ui("Needs attention") };
  const entries = visible.filter((item) => item.id.startsWith("save-"));
  if (visible.some((item) => item.tone === "warning" && !item.id.startsWith("save-")))
    return { tone: "warning", summary: $ui("Needs attention") };
  if (entries.some((item) => item.tone === "busy")) return { tone: "busy", summary: $ui("Saving…") };
  if (entries.some((item) => item.tone === "warning")) return { tone: "warning", summary: $ui("Unsaved changes") };
  if (visible.some((item) => item.tone === "busy")) return { tone: "busy", summary: $ui("Working…") };
  if (entries.length) return { tone: "success", summary: $ui("Saved locally") };
  return { tone: "neutral", summary: $ui("Project status") };
}

async function finishOpening(info?: ProjectInfo, relocatedFrom?: string) {
  projectInfo = info ?? (await project.info());
  if (!projectInfo) throw new Error($ui("The project did not return an identity"));
  if (projectInfo.sync.export_error) handlePortableFilesChanged(["checkpoint.json"]);
  rememberProjectTheme(projectInfo);
  applyCurrentAppearance();
  aiStatus = null;
  aiModels = [];
  aiStructuredModels = [];
  aiModelsMessage = "";
  providerGeneration++;
  aiModelsBusy = false;
  aiStatusRequest++;
  aiIndexStatus = null;
  aiIndexBusy = false;
  showAiIndexMessage("");
  await loadAiPromptTemplates();
  modules = await project.listModuleManifests();
  if (modules.some((module) => module.id === "daena.lore" && module.enabled)) {
    try {
      await ensureProjectProfilePresets(projectInfo.root);
    } catch (cause) {
      error = friendlyError(cause);
    }
  }
  await loc.reconcileWorkspaceSection();
  rememberProject(projectInfo, relocatedFrom);
  await loadEntities();
  await ensureCalendarCache();
  await refreshArchivedCount();
  await refreshGit();
  await refreshAdmin();
  locations.install(projectInfo ? loadShellTabs(projectInfo) : freshShellTabs());
  ready = true;
  shellNavigationBusy = true;
  try {
    for (const group of shellTabs.groups) {
      const store = locations.get(group.id);
      store.projectHomeOpen = true;
      if (locations.tab(store)?.location.kind !== "home") await locations.restore(group.id);
    }
  } finally {
    publishTabs(snapshotActiveTab());
    shellNavigationBusy = false;
  }
}

async function runProjectTransition(message: string, operation: () => Promise<void>, { closing = false } = {}) {
  if (projectTransitionBusy) return;
  projectTransitionBusy = true;
  if (closingWebviews) projectStatusEpoch += 1;
  projectTransitionMessage = message;
  projectTransitionClosing = closing;
  error = "";
  try {
    await operation();
  } catch (cause) {
    error = friendlyError(cause);
  } finally {
    closingWebviews = false;
    projectTransitionBusy = false;
    projectTransitionMessage = "";
    projectTransitionClosing = false;
  }
}

async function openWorkspace() {
  await runProjectTransition($ui("Opening workspace…"), async () => {
    await project.openDefault();
    await finishOpening();
  });
}

/** Wait for the hiding render and native IPC before asking for final drafts.
 * A failed hide must never authorize a move or a project close. */
async function hideWebviews(stores: LocationStore[]) {
  await tick();
  try {
    await runWebviewOperation(async () => {
      for (const store of stores) {
        const ref = shownWebviewFor(store);
        if (ref) await project.setPluginWebviewVisible(ref.pluginId, ref.instanceId, false);
      }
    });
    return true;
  } catch (cause) {
    error = friendlyError(cause);
    return false;
  }
}

/** Guard both groups, including a folded editor, before the overlay hides a Language prompt. */
async function prepareProjectClose(onFailedSave?: () => void): Promise<boolean> {
  // A confirmation (including Restore) belongs to the project that opened it.
  if (dialogState.open || shellNavigationBusy || projectTransitionBusy || closingWebviews) return false;
  shellNavigationBusy = true;
  let approved = false;
  try {
    const mapChecks = locations.all().map((store) => store.captureMapClose());
    const refusal = await locations.guard();
    if (refusal) {
      if (refusal === "save") {
        error = "The project stayed open because a draft could not be saved.";
        onFailedSave?.();
      }
      return false;
    }
    // Leave prompts need live children. Freeze input only once they finish, keeping
    // the bridges attached until even the last debounced Writing edit is saved.
    finalizingClose = true;
    if (!(await locations.finishNativeEdits())) {
      onFailedSave?.();
      error = "The project stayed open because the last edits could not be confirmed.";
      return false;
    }
    if (!mapChecks.every((check) => check())) {
      error = "New edits arrived while closing. Review your changes and try again.";
      return false;
    }
    persistShellTabs();
    closingWebviews = true;
    const closed = await closeNativePluginWebviews();
    // A partial close also invalidates the pool. Rebuild it on a failed install.
    webviewPool = emptyWebviewPool;
    languageCreatedState.clear();
    if (!closed && appUpdates.installing) return false;
    // Input already queued in the shell can arrive while the host is closing.
    approved = locations.draftsClean() && mapChecks.every((check) => check());
    if (!approved) error = "New edits arrived while closing. Review your changes and try again.";
    return approved;
  } finally {
    finalizingClose = false;
    if (!approved) closingWebviews = false;
    shellNavigationBusy = false;
  }
}

async function prepareUpdateInstall() {
  if (projectTransitionBusy || shellNavigationBusy || closingWebviews || dialogState.open) return false;
  if (ready !== Boolean(projectInfo)) return false;
  if (ready && !(await prepareProjectClose())) return false;
  closingWebviews = true;
  projectStatusEpoch++;
  projectTransitionBusy = true;
  projectTransitionMessage = $messages.settings.installingUpdate;
  return true;
}

function finishUpdateInstall(closed: boolean) {
  projectTransitionBusy = false;
  projectTransitionMessage = "";
  closingWebviews = false;
  if (closed) {
    resetProjectSessionState();
    void openAppUpdates();
  }
}

async function reportUpdateOutcome() {
  const outcome = await updateInstall.outcome().catch(() => null);
  if (!outcome) return;
  if (outcome.installed && outcome.expected) {
    showLifecycleToast({ message: $messages.settings.updateInstalled("v" + outcome.expected) });
    return;
  }
  const view = await confirmDialog({
    title: $messages.settings.incompleteTitle,
    message: $messages.settings.incompleteUpdate(await appVersion()),
    confirmLabel: $ui("View release"),
    cancelLabel: $messages.settings.later,
  });
  if (view) {
    const page = outcome.expected ? `${DOWNLOAD_PAGE}/tag/v${outcome.expected}` : DOWNLOAD_PAGE;
    await openDownloadPage(page).catch((cause) => showToast(friendlyError(cause)));
  }
}

async function openExistingProject(path: string, expectedProjectId?: string, relocatedFrom?: string) {
  let recoveryNotice = "";
  let info: ProjectInfo;
  try {
    info = await project.openDirectory(path, expectedProjectId);
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : String(cause);
    if (!message.includes("Portable recovery available")) throw cause;
    const details = message.split("Portable recovery available. ").at(-1) ?? "";
    const approved = await confirmDialog({
      title: "Recover a separate copy?",
      message: `Daena can validate the remaining files in a new folder beside the original. Missing files cannot be recovered this way. ${details}`,
      confirmLabel: "Recover a copy",
    });
    if (!approved) throw cause;
    const copy = await project.recoverPortableCopy(path);
    info = await project.openDirectory(copy);
    // A recovery copy is separate. Keep the original shortcut for a later repair.
    relocatedFrom = undefined;
    recoveryNotice = `Opened the recovered project at ${copy}. Check the copy against a backup. Original inventory issue — ${details}`;
  }
  resetProjectSessionState();
  await finishOpening(info, relocatedFrom);
  if (recoveryNotice) error = [recoveryNotice, error].filter(Boolean).join(" ");
}

async function switchProjectDirectory(path: string, intent: "create" | "open", recent?: RecentProject) {
  let expectedId: string | null;
  while (true) {
    let title: string;
    let message: string;
    try {
      expectedId = await project.inspectDirectory(path, intent === "create");
      if (!recent?.projectId || expectedId === recent.projectId) break;
      title = $ui("Different project found");
      message = $ui("This folder contains a different project. Locate “{0}” to update its shortcut.", recent.name);
    } catch (cause) {
      if (!recent) throw cause;
      const missing = rawErrorMessage(cause) === "Project folder not found.";
      title = missing ? $ui("Project folder not found") : $ui("Cannot open project folder");
      message = missing
        ? $ui("“{0}” may have been moved, renamed or deleted, or its drive may be disconnected.", recent.name)
        : $ui("Daena could not open “{0}”. {1}", recent.name, friendlyError(cause));
    }
    const action = await recentProjectDialog(title, message + "\n\n" + path);
    if (action === "remove") removeRecentProject(recent.root);
    if (action !== "locate") return;
    const selection = await project.pickDirectory($ui("Locate project"));
    if (typeof selection !== "string" || !selection) return;
    path = selection;
  }

  if (intent === "open" && projectInfo?.root === path && projectInfo.projectId === expectedId) return;
  // Ask before the overlay hides the Language webview. Native code validates the
  // identity again and keeps the current session until the destination is ready.
  if (!(await prepareProjectClose())) return;
  await runProjectTransition(
    intent === "create" ? $messages.projectSwitcher.creating : $messages.projectSwitcher.opening,
    async () => {
      if (intent === "create") {
        const info = await project.create(path);
        resetProjectSessionState();
        await finishOpening(info);
      } else {
        await openExistingProject(path, expectedId ?? undefined, recent?.root);
      }
    },
  );
}

async function pickAndOpenProject(intent: "create" | "open") {
  if (projectTransitionBusy) return;
  showProjectMenu = false;
  try {
    const selection = await project.pickDirectory(
      intent === "create" ? $messages.projectSwitcher.chooseNewFolder : $messages.projectSwitcher.chooseExistingFolder,
    );
    if (typeof selection === "string" && selection) await switchProjectDirectory(selection, intent);
  } catch (cause) {
    error = friendlyError(cause);
  }
}

async function exploreEldermere() {
  if (ready || projectTransitionBusy) return;
  await runProjectTransition($ui("Creating a copy of Eldermere…"), async () => {
    const parent = await project.pickDirectory($ui("Choose where to create the Eldermere folder"));
    if (typeof parent !== "string" || !parent || ready) return;
    const copy = await project.createExampleCopy(parent);
    await openExistingProject(copy);
  });
}

async function createProjectDirectory() {
  await pickAndOpenProject("create");
}

async function openProjectDirectory() {
  await pickAndOpenProject("open");
}

async function openRecentProject(path: string) {
  if (projectTransitionBusy) return;
  showProjectMenu = false;
  try {
    await switchProjectDirectory(
      path,
      "open",
      recentProjects.find((entry) => entry.root === path),
    );
  } catch (cause) {
    error = friendlyError(cause);
  }
}

async function closeProject() {
  if (projectTransitionBusy) return;
  showProjectMenu = false;
  if (!(await prepareProjectClose())) return;
  await runProjectTransition($messages.projectSwitcher.closing, async () => {
    await project.close();
    resetProjectSessionState();
  });
}

async function unlinkMapLocation(location: MapLocation, loc: LocationStore = focusedLocation()) {
  if (
    !loc.selected ||
    !(await confirmDialog({
      title: $ui("Unlink this location?"),
      message: $ui(
        "{0} will be unlinked from {1}. The entity and map feature will remain.",
        location.label || $ui("This location"),
        loc.selected.name,
      ),
      confirmLabel: $ui("Unlink"),
      danger: true,
    }))
  )
    return;
  try {
    await project.unlinkMapLocation(loc.selected.id, location.id);
    loc.mapLocations = await project.listMapLocations(loc.selected.id);
  } catch (cause) {
    error = friendlyError(cause);
  }
}

async function editMapLocation(location: MapLocation, loc: LocationStore = focusedLocation()) {
  if (!loc.selected) return;
  const role = await promptDialog({
    title: $ui("Edit location role"),
    message: $ui("Describe what this location represents for this entity."),
    value: location.role,
    placeholder: $ui("e.g. Birthplace, Residence"),
    confirmLabel: $ui("Save"),
  });
  if (role === null) return;
  const nextRole = role.trim();
  if (!nextRole) return;
  try {
    await project.upsertMapLocation(loc.selected.id, { ...location, role });
    loc.mapLocations = await project.listMapLocations(loc.selected.id);
  } catch (cause) {
    error = friendlyError(cause);
  }
}

// A map can already own the other pane. Deliver the action there as well as focusing it.
function mapNavigationDestination(source: LocationStore, mapId: string) {
  if (source.hasMapFrame(mapId) || source.isEditingMap(mapId)) return source;
  const direct = mapDestination(source, mapId);
  if (direct !== source) return direct;
  const canvas = locations.all().find((store) => store.hasMapFrame(mapId));
  if (!canvas) return source;
  const group = locations.owner(canvas);
  if (group) focusShellGroup(group.id);
  return canvas === focusedLocation() ? canvas : null;
}

function mapDestination(source: LocationStore, mapId: string) {
  if (!locations.redirectEntry(source, mapId)) return source;
  const owner = focusedLocation();
  return owner !== source && owner.currentMapId() === mapId ? owner : null;
}

async function rebindMapLocation(location: MapLocation, loc: LocationStore = focusedLocation()) {
  if (!loc.selected) return;
  try {
    await mapDestination(loc, location.mapEntityId)?.beginMapPick({
      kind: "rebind",
      entityId: loc.selected.id,
      location,
      mapEntityId: location.mapEntityId,
    });
  } catch (cause) {
    error = friendlyError(cause);
  }
}

function openHoveredEntity(entity: Entity, intent: OpenIntent, originTabId?: string) {
  const origin = originTabId ? locations.forInstance(originTabId) : focusedLocation();
  if (!origin || shellNavigationBusy) return;
  const group = locations.owner(origin);
  if (!group) return;
  focusShellGroup(group.id);
  openEntityWithIntent(entity, intent, origin);
}

function openEntityWithIntent(entity: Entity, intent: OpenIntent, loc: LocationStore = focusedLocation()) {
  if (locations.redirectEntry(loc, entity.id)) return;
  if (loc.projectHomeOpen) {
    const open = (target: LocationStore) => target.selectSearchResult(entity);
    if (intent === "current") void open(loc);
    else
      void openInNewTab(
        open,
        { group: intent === "side" ? "other" : "same", destination: "search", entityId: entity.id },
        loc,
      );
  } else if (intent === "side") {
    const section = loc.section;
    void openInNewTab(
      async (store) => {
        await store.switchSection(section);
        await store.selectEntity(entity);
      },
      { group: "other", entityId: entity.id },
      loc,
    );
  } else if (intent === "new-tab") void openInNewTab(() => loc.selectEntity(entity), { entityId: entity.id }, loc);
  else void loc.selectEntity(entity);
}

/**
 * Opens a live link or directs the author to Archive for a known archived reference. From the Language
 * section the switch goes through selectSearchResult, which runs the Language leave guard and moves a
 * non-language entity into its own section; everywhere else it is the same selectEntity path as the hover card.
 */
async function openEntityById(entityId: string, loc: LocationStore, external = false, newTab = false) {
  const root = projectInfo?.root;
  const tabId = locations.tab(loc)?.id;
  const origin = tabIdentity(loc.currentShellLocation());
  const current = () =>
    ready &&
    !modalOverlayOpen &&
    !shellNavigationBusy &&
    !projectTransitionBusy &&
    !closingWebviews &&
    root === projectInfo?.root &&
    loc === focusedLocation() &&
    locations.tab(loc)?.id === tabId &&
    tabIdentity(loc.currentShellLocation()) === origin;
  // Resolve references before committing a new tab. A stale link can still
  // be in the local entity list after its target has been archived.
  let entity = newTab ? null : entities.find((candidate) => candidate.id === entityId);
  if (!entity) {
    try {
      entity = await project.getEntity(entityId);
    } catch (cause) {
      if (current()) error = friendlyError(cause);
      return;
    }
    if (!current() || locations.redirectEntry(loc, entityId)) return;
  }
  if (!entity || entity.deleted) {
    if (loc.archivedReferences.some((entry) => entry.id === entityId)) await openProjectCenterTab("archive");
    return;
  }
  const target = entity;
  if (!entities.some((candidate) => candidate.id === target.id)) entities = [...entities, target];
  const navigate = async () => {
    if (external || loc.section === "language") {
      await loc.selectSearchResult(target);
      return;
    }
    await loc.selectEntity(target);
  };
  if (newTab) {
    await openInNewTab(
      navigate,
      { entityId, destination: external || loc.section === "language" ? "search" : undefined },
      loc,
    );
  } else await navigate();
}

async function openGraphEntity(payload: unknown) {
  const { pluginId, instanceId, entityId } = (payload ?? {}) as {
    pluginId?: unknown;
    instanceId?: unknown;
    entityId?: unknown;
  };
  if (pluginId !== "daena.lore" || (instanceId !== null && typeof instanceId !== "string")) return;
  if (typeof entityId !== "string" || !entityId || entityId.length > 128 || entityId.trim() !== entityId) return;
  const blocked = () => !ready || modalOverlayOpen || shellNavigationBusy || projectTransitionBusy || closingWebviews;
  if (blocked()) return;
  const ref = instanceId === null ? null : { pluginId, instanceId };
  const owner = () => (ref ? visibleWebviewOwner(ref) : focusedLocation());
  const store = owner();
  if (!store || (ref && !store.projectionSandboxOpen("lore")) || !focusWebviewOwner(store)) return;
  // Reopening the graph creates a new view under the same tab and webview IDs.
  const graphView = store.sandboxView;
  const tabId = locations.tab(store)?.id;
  const root = projectInfo?.root;
  // The graph is a snapshot. Check both the entry and its source again before creating a tab.
  const current = () =>
    !blocked() &&
    root === projectInfo?.root &&
    locations.tab(store)?.id === tabId &&
    store === focusedLocation() &&
    owner() === store &&
    (!ref || (store.sandboxView === graphView && store.projectionSandboxOpen("lore")));
  try {
    const entity = await project.getEntity(entityId);
    if (!current() || !entity || entity.deleted || sectionForEntityType(entity.entity_type) !== "lore") return;
    if (locations.redirectEntry(store, entityId)) return;
    if (!entities.some((candidate) => candidate.id === entityId)) entities = [...entities, entity];
    await openInNewTab((target) => target.selectSearchResult(entity), { entityId, destination: "search" }, store);
  } catch (cause) {
    if (current()) error = friendlyError(cause);
  }
}

function handlePortableFilesChanged(paths: string[]) {
  if (paths.length === 0) return;
  projectDiagnostics = [$ui("Portable files changed. Review both versions before the next checkpoint.")];
}

async function createWithOption(
  option: CreateOption,
  requestedName: string,
  values: Record<string, unknown>,
  openingDocument: string,
  loc: LocationStore = focusedLocation(),
) {
  if (
    populationError(option.template.entityType, values.population) ||
    chronologyRangeError(values, calendarDefinitions) ||
    projectDiagnostics.length > 0 ||
    createBusy ||
    !requestedName.trim() ||
    !option.module.enabled
  )
    return false;
  const departure = loc.currentShellLocation();
  creationError = "";
  createBusy = true;
  try {
    // The new entry changes the section and the selection, so unsent text in the open entry is saved first.
    if (!(await loc.flushAutoSave()) || projectDiagnostics.length) return false;
    const fieldsForCreate: Record<string, unknown> = {};
    const relationshipsForCreate: Record<string, UUID[]> = {};
    for (const { field, required } of createFieldsFor(option)) {
      const label = $manifestText(option.module.id, "field", field.key, field.label);
      const value = values[field.key];
      if (!isCreateValuePopulated(value)) {
        if (required) throw new Error($ui("{0} is required", label));
        continue;
      }
      if (field.type === "relationship") {
        if (!Array.isArray(value)) throw new Error($ui("{0} must contain one or more entities", label));
        relationshipsForCreate[field.key] = value as UUID[];
      } else if (field.type === "number") {
        const numberValue = typeof value === "number" ? value : Number(value);
        if (!Number.isFinite(numberValue)) throw new Error($ui("{0} must be a number", label));
        fieldsForCreate[field.key] = numberValue;
      } else if (field.type === "date") {
        const parsed = parseCalendarDate(value);
        if (
          !parsed ||
          (parsed.precision === "month"
            ? !parsed.month
            : parsed.precision !== "year" && !isCompleteCalendarDate(parsed))
        )
          throw new Error($ui("Complete or clear {0}.", label));
        fieldsForCreate[field.key] = parsed;
      } else {
        fieldsForCreate[field.key] = value;
      }
    }
    const context = buildModuleContext(option.module, projectInfo?.root ?? "", {
      availableServices: enabledServices(),
    });
    const openingNote = openingDocument.trim();
    const writesDocuments = option.module.capabilities.includes("document.write");
    const created = await context.entities.create({
      name: requestedName.trim(),
      type: option.template.entityType,
      fields: fieldsForCreate,
      relationships: relationshipsForCreate,
      document: writesDocuments && openingNote ? { body: openingNote, format: "markdown" } : undefined,
    });
    // The opening note expects an absent document, even if another writer acts during creation.
    let openingNoteError = "";
    if (!writesDocuments && openingNote) {
      try {
        await project.saveEntry({
          document: { entity_id: created.id, body: openingNote, format: "markdown" },
          fields: [],
        });
      } catch (cause) {
        openingNoteError = $ui(
          "{0} was created, but its opening note was not saved: {1}",
          created.name,
          friendlyError(cause),
        );
      }
    }
    recordShellDeparture(departure, loc);
    const createdType = option.template.entityType ?? "";
    const isHouse = createdType === HOUSE_TYPE || createdType === "house" || createdType.endsWith(":house");
    const isPerson = createdType === PERSON_TYPE || createdType.endsWith(":person");
    const fromTree = departure.kind === "workspace" && departure.section === "houses" && departure.view === "tree";
    loc.projectHomeOpen = false;
    name = "";
    showCreateForm = false;
    createOwner = null;
    createDialogView = "templates";
    const returnFocus = createDialogReturnFocus;
    createDialogReturnFocus = null;
    resetCreateFields(null);
    await refreshAfterEntityMutation({ entityId: created.id });
    if (fromTree && (isHouse || isPerson)) {
      loc.section = "houses";
      loc.housesView = "tree";
      loc.treeRootId = created.id;
      loc.treeSession = {
        expansions: [],
        selectedPersonId: null,
        selectedRelationshipId: null,
        viewport: null,
        houseId: isHouse ? created.id : null,
      };
      loc.treeRestoreNonce += 1;
      loc.clearSelection();
    } else {
      const section =
        workspaceSectionOrder.find((target) =>
          manifestForWorkspaceSection(target)?.schemas.some((schema) =>
            schemaEntityTypeIds(schema).includes(option.template.entityType),
          ),
        ) ?? loc.section;
      loc.showEntryWorkspace(section);
      loc.applyCollectionTabForEntityType(option.template.entityType);
      await loc.selectEntity(
        {
          id: created.id,
          name: created.name,
          entity_type: created.type,
          deleted: created.deleted,
          created_at: created.createdAt,
          updated_at: created.updatedAt,
          revision: "",
        },
        false,
      );
    }
    // selectEntity clears `error` while it loads. Set the note failure after that.
    if (openingNoteError) error = openingNoteError;
    void tick().then(() => returnFocus?.focus());
    return true;
  } catch (cause) {
    creationError = friendlyError(cause);
    return false;
  } finally {
    createBusy = false;
  }
}

async function createEntity(event: SubmitEvent) {
  event.preventDefault();
  const option = selectedCreateOption();
  if (!option) return;
  const owner = createOwner ?? focusedLocation();
  if (locations.owner(owner)) await createWithOption(option, name, createFieldValues, createDocumentBody, owner);
}

function closeCreateForm() {
  const loc = createOwner ?? focusedLocation();
  requestCreateDiscard(() => {
    showCreateForm = false;
    createOwner = null;
    createDialogView = "templates";
    name = "";
    loc.pendingManuscriptParentId = null;
    resetCreateFields(null);
    const returnFocus = createDialogReturnFocus;
    createDialogReturnFocus = null;
    void tick().then(() => {
      if (returnFocus?.getClientRects().length) returnFocus.focus();
      else focusTabControl(activeTab(shellTabs).id);
    });
  });
}

function rememberCreateReturnFocus() {
  if (showCreateForm) return;
  selectedCreateKey = "";
  creationError = "";
  templateQuery = "";
  returnToTemplate = undefined;
  createOwner = focusedLocation();
  createDialogReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
}

function activateCreateOption(option: CreateOption, initialName = "") {
  const loc = createOwner ?? focusedLocation();
  const switchingTemplate = option.key !== selectedCreateKey;
  if (switchingTemplate) {
    name = initialName;
    selectedCreateKey = option.key;
    resetCreateFields(option);
  } else if (initialName) name = initialName;
  if (
    loc.pendingManuscriptParentId &&
    (option.template.entityType === "daena.writing:manuscript" ||
      option.template.entityType === "manuscript" ||
      option.template.entityType.endsWith(":manuscript"))
  ) {
    setCreateRelationshipValues("parent", [loc.pendingManuscriptParentId]);
    loc.pendingManuscriptParentId = null;
  }
  creationError = "";
  createDialogView = "form";
  showCreateForm = true;
  void tick().then(() => document.getElementById("new-entity")?.focus());
}

function openFocusedCreate(optionKey?: string, initialName = "") {
  const options = createOptions();
  if (options.length === 0) {
    error = $ui("Enable a module with a creation template to get started.");
    return;
  }
  const option = optionKey ? options.find((candidate) => candidate.key === optionKey) : defaultCreateOption(options);
  if (!option) {
    error = $ui("The requested template is unavailable. Enable its workspace in Project → Extensions.");
    return;
  }
  rememberCreateReturnFocus();
  const activate = () => activateCreateOption(option, initialName);
  if (option.key !== selectedCreateKey && hasCreateValues()) requestCreateDiscard(activate);
  else activate();
}

function openNewManuscriptInSelected() {
  if (!loc.selected || !isManuscriptType(loc.selected.entity_type)) return;
  const key = createOptionKeyForEntityType("daena.writing:manuscript") ?? createOptionKeyForEntityType("manuscript");
  if (!key) {
    error = $ui("Enable Writing Studio with a Manuscript template to create manuscripts.");
    return;
  }
  loc.pendingManuscriptParentId = loc.selected.id;
  openFocusedCreate(key);
}

function createOptionKeyForEntityType(entityType: string) {
  return (
    createOptions().find((option) => option.template.entityType === entityType)?.key ??
    createOptions().find((option) => option.template.entityType.endsWith(`:${entityType.split(":").at(-1)}`))?.key ??
    null
  );
}

function openNewPerson() {
  const key = createOptionKeyForEntityType(PERSON_TYPE);
  if (!key) {
    error = $ui("Enable Lore with a Person template to create people.");
    return;
  }
  openFocusedCreate(key);
}

function openNewHouse() {
  const key = createOptionKeyForEntityType(HOUSE_TYPE) ?? createOptionKeyForEntityType("house");
  if (!key) {
    error = $ui("Enable Houses with a House template to create houses.");
    return;
  }
  openFocusedCreate(key);
}

function openCreationMenu() {
  const options = createOptions();
  if (options.length === 0) {
    error = $ui("Enable a module with a creation template to get started.");
    return;
  }
  rememberCreateReturnFocus();
  createDialogView = "templates";
  showCreateForm = true;
}

function openContextualCreate(event?: MouseEvent) {
  if (event && event.currentTarget instanceof HTMLButtonElement) event.currentTarget.focus();
  if (loc.section === "houses" && loc.housesView === "tree") {
    openNewPerson();
    return;
  }
  const options = createOptions();
  if (options.length === 0) {
    error = $ui("Enable a module with a creation template to get started.");
    return;
  }
  const option = defaultCreateOption(options);
  if (!option) {
    error = $ui("No template is available for this workspace. Check Project → Extensions.");
    return;
  }
  openFocusedCreate(option.key);
}

function returnToCreationMenu() {
  returnToTemplate = selectedCreateKey;
  createDialogView = "templates";
}

function toggleCreateForm(event?: MouseEvent) {
  if (showCreateForm) closeCreateForm();
  else {
    if (event && event.currentTarget instanceof HTMLButtonElement) event.currentTarget.focus();
    openCreationMenu();
  }
}

function isMac() {
  return typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
}

function quickOpenShortcutLabel() {
  return isMac() ? $ui("⌘K") : $ui("Ctrl K");
}

let quickContext = $state.raw<Record<string, string>>({});
$effect(() => {
  const matches = quickOpenOpen ? (globalQuery.trim() ? searchMatches : recentlyUpdatedEntities()) : null;
  let current = true;
  quickContext = {};
  if (matches)
    void namesakeContext(matches, project.listDocuments).then((context) => {
      if (current) quickContext = context;
    });
  return () => {
    current = false;
  };
});

function quickOpenItems(): QuickOpenItem[] {
  const query = globalQuery.trim();
  const entityItems: QuickOpenItem[] = (query ? (searchMatches ?? []) : recentlyUpdatedEntities().slice(0, 7)).map(
    (entity) => {
      const presentation = iconForEntityType(entity.entity_type);
      return {
        id: `entity:${entity.id}`,
        category: query ? "Results" : "Recent",
        label: entity.name,
        description: [entityTypeLabel(entity.entity_type), quickContext[entity.id]].filter(Boolean).join(" · "),
        keywords: [entity.entity_type ?? ""],
        icon: presentation.icon,
        pluginId: presentation.pluginId,
        iconColor: presentation.iconColor,
        action: { kind: "entity", entityId: entity.id },
      };
    },
  );
  const mapFeatureItems: QuickOpenItem[] = query
    ? (mapFeatureMatches ?? []).map((feature) => ({
        id: `map-feature:${feature.mapEntityId}:${feature.featureId}`,
        category: "Results",
        label: feature.name,
        description: `${feature.semanticType} · ${feature.layerName} · ${feature.mapName}`,
        keywords: [feature.featureId, feature.semanticType, feature.layerName, feature.mapName],
        action: { kind: "map-feature", mapEntityId: feature.mapEntityId, featureId: feature.featureId },
      }))
    : [];
  const destinations: QuickOpenItem[] = [
    {
      id: "destination:home",
      category: "Destinations",
      label: $ui("Project Home"),
      ...quickOpenDestination("home"),
      action: { kind: "destination", destination: "home" },
    },
    ...workspaceNavigationItems().map((item): QuickOpenItem => ({
      id: `destination:${item.key}`,
      category: "Destinations",
      label: item.title,
      ...quickOpenDestination(item.section),
      action: { kind: "destination", destination: `navigation:${item.key}` },
    })),
    ...pluginViews().map((item): QuickOpenItem => ({
      id: `destination:${item.key}`,
      category: "Destinations",
      label: pluginViewLabel(item),
      description: $ui("Plugin tool"),
      keywords: [item.plugin.name, item.view.title, "tool"],
      action: { kind: "destination", destination: `navigation:${item.key}` },
    })),
  ];
  const creation: QuickOpenItem[] = createOptions().map((option) => {
    const presentation = iconForCreateOption(option);
    return {
      id: `create:${option.key}`,
      category: "Create",
      label: $ui("Create {0}", templateName(option)),
      ...quickOpenCreation($manifestText(option.module.id, "module", option.module.id, option.module.name), [
        option.module.name,
        option.template.entityType,
        templateDescription(option),
      ]),
      icon: presentation.icon,
      pluginId: presentation.pluginId,
      iconColor: presentation.iconColor,
      action: { kind: "create", templateKey: option.key },
    };
  });
  const commands: QuickOpenItem[] = [
    {
      id: "command:template-gallery",
      category: "Commands",
      label: $ui("Browse creation templates"),
      description: $ui("Choose from every enabled template"),
      keywords: ["new", "create", "gallery", "template"],
      action: { kind: "command", command: "template-gallery" },
    },
    {
      id: "command:archive",
      category: "Commands",
      label: $ui("Open Archive"),
      description: $ui("Review and restore archived entries"),
      keywords: ["Open Archive", "restore", "archived", "recover"],
      action: { kind: "command", command: "archive" },
    },
    {
      id: "command:snapshots",
      category: "Commands",
      label: $ui("Open Snapshots"),
      description: $ui("Review project history and checkpoint changes"),
      keywords: ["git", "history", "checkpoint"],
      action: { kind: "command", command: "snapshots" },
    },
    {
      id: "command:plugins",
      category: "Commands",
      label: $ui("Manage Extensions"),
      description: $ui("Enable, disable, or inspect project extensions"),
      keywords: ["extensions", "modules", "tools"],
      action: { kind: "command", command: "plugins" },
    },
    {
      id: "command:settings",
      category: "Commands",
      label: $ui("Open Settings"),
      description: $ui("Application preferences"),
      keywords: ["preferences", "configuration", "theme", "provider"],
      action: { kind: "command", command: "settings" },
    },
  ];
  return rankQuickOpenItems([...mapFeatureItems, ...entityItems, ...destinations, ...creation, ...commands], query, 80);
}

function openQuickOpen() {
  if (!ready || modalOverlayOpen || shellNavigationBusy) return;
  quickOpenOpen = true;
}

function closeQuickOpen() {
  quickOpenOpen = false;
  globalQuery = "";
  searchMatches = null;
  mapFeatureMatches = null;
  quickOpenSearchLoading = false;
  searchRequest += 1;
}

async function selectQuickOpenItem(item: QuickOpenItem, intent: OpenIntent = "current") {
  const loc = focusedLocation();
  const action = item.action;
  const matchedEntity =
    action.kind === "entity"
      ? [...(searchMatches ?? []), ...entities].find((candidate) => candidate.id === action.entityId)
      : null;
  closeQuickOpen();
  await tick();
  const entityId =
    action.kind === "entity" ? action.entityId : action.kind === "map-feature" ? action.mapEntityId : undefined;
  if (action.kind === "map-feature") {
    const target = mapNavigationDestination(loc, action.mapEntityId);
    if (!target) return;
    if (target !== loc || target.hasMapFrame(action.mapEntityId) || target.isEditingMap(action.mapEntityId)) {
      await target.handleMapsNavigation(action);
      return;
    }
  } else if (entityId !== undefined && locations.redirectEntry(loc, entityId)) {
    if (focusedLocation() !== loc) await focusActiveGroupPanel();
    return;
  }
  const run = async (loc: LocationStore) => {
    if (action.kind === "entity") {
      if (matchedEntity) await loc.selectSearchResult(matchedEntity);
      return;
    }
    if (action.kind === "map-feature") {
      await loc.handleMapsNavigation(action);
      return;
    }
    if (action.kind === "destination") {
      if (action.destination === "home") await loc.openProjectHome();
      else if (action.destination.startsWith("navigation:")) {
        const key = action.destination.slice("navigation:".length);
        const navItem = [...workspaceNavigationItems(), ...pluginViews()].find((candidate) => candidate.key === key);
        if (navItem) await openNavigationItem(navItem, loc);
      }
      return;
    }
    if (action.kind === "create") {
      const option = createOptions().find((candidate) => candidate.key === action.templateKey);
      if (!option) return;
      openFocusedCreate(option.key);
      return;
    }
    if (action.kind === "command" && action.command === "template-gallery") openCreationMenu();
  };
  if (action.kind === "command" && action.command !== "template-gallery") {
    if (action.command === "snapshots" || action.command === "archive") await openProjectCenterTab(action.command);
    else if (action.command === "plugins") await openProjectCenterTab("extensions");
    else await openSettingsTab();
    return;
  }
  const workspaceDestination = action.kind === "destination" && action.destination.startsWith("navigation:");
  const destination =
    action.kind === "entity"
      ? "search"
      : action.kind === "map-feature"
        ? "map"
        : action.kind === "destination" && action.destination === "home"
          ? "home"
          : undefined;
  if (intent !== "current") {
    await openInNewTab(
      run,
      { dedupe: !workspaceDestination, entityId, destination, group: intent === "side" ? "other" : "same" },
      loc,
    );
    if (focusedLocation() !== loc) await focusActiveGroupPanel();
  } else await run(loc);
}

function returnToWritingActions(loc: LocationStore, entityId: string) {
  // Let the modal finish restoring shell focus before handing it back to the native child.
  requestAnimationFrame(() => {
    if (focusedLocation() !== loc || loc.selected?.id !== entityId || !writingShownFor(loc) || !webviewVisibleFor(loc))
      return;
    void focusActiveGroupPanel();
  });
}

async function openEntityEditDialog(
  target: Entity | null = focusedLocation().selected,
  loc: LocationStore = focusedLocation(),
  fromWriting = false,
) {
  if (shellNavigationBusy || projectTransitionBusy || projectDiagnostics.length > 0) return;
  if (!target || locations.redirectEntry(loc, target.id)) return;
  const trigger = document.activeElement;
  const returnFocus = () => {
    if (loc.selected?.id !== target.id) return;
    if (fromWriting) returnToWritingActions(loc, target.id);
    else if (trigger instanceof HTMLElement) void tick().then(() => trigger.focus());
  };
  const tabId = locations.tab(loc)?.id;
  const canOpen = () =>
    !shellNavigationBusy &&
    !projectTransitionBusy &&
    locations.tab(loc)?.id === tabId &&
    loc.selected?.id === target.id;
  if (loc.selected?.id === target.id) {
    if (!(await loc.flushAutoSave())) return;
  } else {
    await loc.selectEntity(target);
    if (!(await loc.flushAutoSave())) return;
  }
  if (!canOpen()) return;
  try {
    const loaded = await project.getEntity(target.id);
    if (!canOpen()) return;
    if (loaded && !loaded.deleted) upsertEntityInCache(loaded);
  } catch {}
  const current = entities.find((entity) => entity.id === target.id) ?? loc.selected ?? target;
  if (!canOpen()) return;
  entityEditDialog = {
    owner: loc,
    returnFocus,
    entity: current,
    name: current.name,
    entityType: current.entity_type,
    busy: false,
  };
  loc.entityMutation.reset();
  setTimeout(() => document.getElementById("entity-edit-name")?.focus(), 0);
}
function closeEntityEditDialog() {
  if (!entityEditDialog) return;
  const { owner: loc, returnFocus } = entityEditDialog;
  entityEditDialog = null;
  returnFocus();
  loc.entityMutation.reset();
  loc.clearSavedMutationTimer();
}

async function saveEntityEditDialog() {
  const dialog = entityEditDialog;
  if (!dialog || dialog.busy) return;
  const loc = dialog.owner;
  const trimmed = dialog.name.trim();
  if (!trimmed) {
    error = $ui("Name cannot be empty.");
    return;
  }
  const current = dialog.entity;
  const fresh = entities.find((e) => e.id === current.id) ?? current;
  const nameChanged = trimmed !== fresh.name;
  const typeChanged = (dialog.entityType ?? null) !== (fresh.entity_type ?? null);
  if (!nameChanged && !typeChanged) {
    closeEntityEditDialog();
    return;
  }
  dialog.busy = true;
  try {
    if (!fresh.revision) {
      try {
        const loaded = await project.getEntity(current.id);
        if (loaded && !loaded.deleted) {
          upsertEntityInCache(loaded);
          dialog.entity = loaded;
        }
      } catch {}
      if (entityEditDialog !== dialog) return;
      const refreshed = entities.find((e) => e.id === current.id) ?? dialog.entity;
      if (!refreshed?.revision) {
        error = "The entity revision is unavailable. Reload the project and try again.";
        return;
      }
      dialog.entity = refreshed;
    }
    const target = entities.find((e) => e.id === current.id) ?? dialog.entity;
    const result = await loc.entityMutation.run(async () => {
      return project.updateEntity(
        target.id,
        nameChanged ? trimmed : null,
        typeChanged ? (dialog.entityType ?? null) : null,
        { expectedRevision: target.revision },
      );
    }, trimmed);
    if (!result.ok) {
      error = friendlyError(result.error);
      return;
    }
    const updated = result.value;
    if (loc.selected?.id === updated.id) loc.selected = updated;
    await refreshAfterEntityMutation({ entityId: updated.id });
    if (entityEditDialog !== dialog) return;
    if (!locations.owner(loc) || loc.selected?.id !== updated.id) {
      closeEntityEditDialog();
      return;
    }
    if (typeChanged) {
      const newSection = sectionForEntityType(updated.entity_type);
      if (newSection && newSection !== loc.section) loc.section = newSection;
      loc.applyCollectionTabForEntityType(updated.entity_type);
      await loc.loadSelectedState(updated);
    } else {
      await loc.loadSelectedState(updated).catch(() => {});
    }
    // Keep Saved chrome in the editor footer briefly; cancel path still resets via closeEntityEditDialog.
    if (entityEditDialog !== dialog) return;
    entityEditDialog = null;
    dialog.returnFocus();
    loc.scheduleClearSavedMutation();
  } finally {
    dialog.busy = false;
  }
}
async function renameSelected() {
  return openEntityEditDialog();
}

// A filtered collection refresh can finish after the archive guard releases the panel.
let archiveFocus = $state.raw<{ tab: string; index: number; previous: Element | null } | null>(null);
$effect(() => {
  const pending = archiveFocus;
  if (!pending || loc.collectionLoading || loc.manuscriptOutlineLoading) return;
  archiveFocus = null;
  void tick().then(() => {
    if (activeTab(shellTabs).id !== pending.tab || modalOverlayOpen) return;
    if (document.activeElement !== document.body && document.activeElement !== pending.previous) return;
    const rows = loc.collectionListElement?.querySelectorAll<HTMLElement>("[data-collection-id]");
    const row = rows?.[Math.min(pending.index, rows.length - 1)];
    const start = document
      .getElementById(panelId(activeGroup(shellTabs)))
      ?.querySelector<HTMLElement>(".workspace-start button:enabled");
    (row ?? loc.collectionPaneElement?.querySelector("input") ?? start)?.focus();
  });
});

async function archiveEntity(
  target: Entity,
  options?: { skipConfirm?: boolean; returnFocus?: HTMLElement | null },
  loc: LocationStore = focusedLocation(),
) {
  if (shellNavigationBusy || projectTransitionBusy || projectDiagnostics.length > 0) return false;
  const section = loc.section;
  const rows = loc.collectionListElement?.querySelectorAll<HTMLElement>("[data-collection-id]");
  const index = Array.from(rows ?? []).findIndex((row) => row.dataset.collectionId === target.id);
  shellNavigationBusy = true;
  try {
    if (target.entity_type === "daena.maps:world-map") {
      const open = locations.all().map((s) => s.vectorSession.current);
      if (open.some((api) => api?.frameBusy?.(target.id))) {
        error = "Finish and save your edits in the linked frame before archiving this map.";
        return false;
      }
      try {
        const map = (await project.canvasMaps()).find((m) => m.id === target.id);
        if (map && (map.canvases.length || open.some((api) => api?.hasFrame?.(target.id)))) {
          const owners = map.canvases.length ? map.canvases.join(", ") : $ui("an unsaved canvas layout");
          if (
            !(await confirmDialog(
              archiveConfirmOptions(target.name, {
                dirtyNote: $ui("Linked frames in {0} will be unavailable until you restore this map.", owners),
                copy: $messages.inspector,
              }),
            ))
          )
            return false;
        }
      } catch (cause) {
        error = friendlyError(cause);
        return false;
      }
    }
    const archived = await locations.withArchiveGuard(loc, target.id, () => commitArchive(target, loc));
    await tick();
    if (!archived) {
      options?.returnFocus?.focus();
    } else if (loc === focusedLocation() && loc.section === section && (loc.layout.collection || !loc.selected)) {
      archiveFocus = { tab: activeTab(shellTabs).id, index, previous: document.activeElement };
    } else {
      focusTabControl(activeTab(shellTabs).id);
    }
    return archived;
  } finally {
    shellNavigationBusy = false;
  }
}

async function commitArchive(target: Entity, loc: LocationStore) {
  const owning = contextOwningEntityType(target.entity_type ?? "", loc);
  const result = await loc.entityMutation.run(async () => {
    const loaded = await project.getEntity(target.id);
    const current = loaded && !loaded.deleted ? loaded : (entities.find((entity) => entity.id === target.id) ?? target);
    if (!current.revision)
      throw new Error($ui("The entity revision is unavailable. Reload the project and try again."));
    if (loc.selected?.id === target.id && !locations.draftsClean([loc]))
      throw new Error($ui("The entry changed while archiving. Save your edits and try again."));
    await owning.entities.delete(current.id as UUID, { expectedRevision: current.revision });
    return current.name;
  }, target.name);
  if (!result.ok) {
    error = friendlyError(result.error);
    return false;
  }
  // Toast is the success signal for archive; do not leave a lingering Saved chrome.
  loc.entityMutation.reset();
  if (isTimelineEventEntity(target.entity_type)) notifyProfileTimelineChanged(target.id);
  // If the archived document was the last tab, keep its collection and search.
  const current = loc.currentShellLocation();
  const replacement: NewTab | undefined =
    current.kind === "workspace" && current.entityId === target.id
      ? {
          id: crypto.randomUUID(),
          location: { ...current, entityId: null },
          title: workspaceSectionLabel(current.section),
          icon: { kind: "section", section: current.section },
        }
      : undefined;
  await refreshAfterEntityMutation({ entityId: target.id, removed: true, replacement });
  showLifecycleToast({
    message: $messages.inspector.archived(result.value),
    actionLabel: $messages.inspector.viewArchive,
    onAction: () => {
      dismissLifecycleToast();
      void openProjectCenterTab("archive");
    },
  });
  return true;
}

async function archiveSelected(loc: LocationStore = focusedLocation()) {
  if (!loc.selected) return;
  await archiveEntity(
    loc.selected,
    {
      returnFocus: document.activeElement instanceof HTMLElement ? document.activeElement : null,
    },
    loc,
  );
}

async function reloadEntityEditFromServer() {
  if (!entityEditDialog) return;
  const loc = entityEditDialog.owner;
  try {
    const loaded = await project.getEntity(entityEditDialog.entity.id);
    if (!loaded || loaded.deleted) {
      error = $ui("This entry is no longer available.");
      closeEntityEditDialog();
      return;
    }
    entities = entities.map((entity) => (entity.id === loaded.id ? loaded : entity));
    if (loc.selected?.id === loaded.id) loc.selected = loaded;
    entityEditDialog = {
      owner: loc,
      returnFocus: entityEditDialog.returnFocus,
      entity: loaded,
      name: loaded.name,
      entityType: loaded.entity_type,
      busy: false,
    };
    loc.entityMutation.reset();
  } catch (cause) {
    error = friendlyError(cause);
  }
}

async function openHouseTree(entity: Entity, loc: LocationStore = focusedLocation()) {
  if (entity.entity_type !== HOUSE_TYPE || locations.redirectEntry(loc, entity.id)) return;
  if (!(await loc.flushAutoSave())) return;
  const departure = loc.currentShellLocation();
  if (!(await loc.leavePluginView()) || locations.redirectEntry(loc, entity.id)) return;
  recordShellDeparture(departure, loc);
  loc.projectHomeOpen = false;
  loc.section = "houses";
  loc.housesView = "tree";
  loc.treeRootId = entity.id;
  loc.treeSession = {
    expansions: [],
    selectedPersonId: null,
    selectedRelationshipId: null,
    viewport: null,
    houseId: entity.id,
  };
  loc.treeRestoreNonce += 1;
  loc.clearSelection();
}
function selectedRelationshipIds(definition: FieldDefinition, loc: LocationStore = focusedLocation()) {
  if (!loc.selected || !definition.relationshipType) return [];
  return counterpartIds(loc.selected.id, loc.relationships, definition);
}
function chronologyDateDefinitions(loc: LocationStore = focusedLocation()) {
  return definitions(loc).filter((candidate) => candidate.type === "date" && isChronologyDateKey(candidate.key));
}
$effect(() => {
  if (!loc.selected) {
    if (loc.fieldsDialogOpen) loc.fieldsDialogOpen = false;
    return;
  }
  if (!loc.fieldsDialogOpen) return;
  const tabs = locationActions(loc).inspector.entityFieldsTabs();
  if (!tabs.some((tab) => tab.id === loc.fieldsDialogTab) && tabs[0]) loc.fieldsDialogTab = tabs[0].id;
});
async function loadEraContexts(eraIds: string[]): Promise<EraContext[]> {
  return eraContextCache.getMany(eraIds, {
    listFields: (entityId) => project.listFields(entityId),
    listRelationships: (entityId) => project.listRelationships(entityId),
    entityName: (entityId) => entities.find((entity) => entity.id === entityId)?.name ?? entityId,
  });
}
function hintCreateDateCalendarsFromEras(contexts: EraContext[]) {
  const calendarId = firstEraCalendarId(contexts);
  if (!calendarId) return;
  for (const key of ["startsAt", "endsAt"]) {
    const current = createDateForField(key);
    if (current && !isGregorianCalendarId(current.calendar)) continue;
    createDateCalendarByField = { ...createDateCalendarByField, [key]: calendarId };
    if (current) setCreateField(key, serializeCalendarDate({ ...current, calendar: calendarId }));
  }
}
function relationshipMetadataSummary(relationship: Relationship, definition: FieldDefinition | null) {
  let metadata: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(relationship.metadata || "{}");
    if (typeof parsed === "object" && parsed !== null && !Array.isArray(parsed)) {
      metadata = parsed as Record<string, unknown>;
    }
  } catch {
    return $ui("Metadata needs repair");
  }
  const fieldByKey = new Map((definition?.metadataFields ?? []).map((field) => [field.key, field]));
  const owner = manifestOwningRelationshipType(relationship.relationship_type, modules)?.id;
  return Object.entries(metadata)
    .filter(([, value]) => value !== undefined && value !== null && value !== "")
    .slice(0, 3)
    .map(([key, value]) => {
      const field = fieldByKey.get(key);
      const path = relationship.relationship_type + "/" + key;
      const label = field ? $manifestText(owner, "metadata", path, field.label) : key;
      if (field?.type === "date") {
        const parsed = parseCalendarDate(value);
        if (parsed) {
          const calendar = calendarDefinitionForId(parsed.calendar);
          const formatted = formatWithCalendar(value, calendar);
          if (formatted !== "Undated") return `${label}: ${formatted}`;
        }
      }
      const display =
        (field?.type === "enum" || field?.type === "oneof") && typeof value === "string"
          ? $manifestText(owner, "metadataOption", path, value)
          : fieldDisplayValue(value);
      return `${label}: ${display}`;
    })
    .join(" · ");
}
async function saveRelationshipMetadata(relationship: Relationship, metadata: Record<string, unknown>) {
  const updated = await project.updateRelationship(relationship.id, metadata, {
    expectedRevision: relationship.revision,
  });
  for (const store of locations.all()) {
    if (store.loreWikiOpen) store.bumpCollectionRefresh();
    if (store.relationships.some((row) => row.id === updated.id))
      store.relationships = store.relationships.map((current) => (current.id === updated.id ? updated : current));
  }
}
function contextOwningRelationshipType(
  relationshipType: string,
  loc: LocationStore = focusedLocation(),
): ModuleContext {
  const owner = manifestOwningRelationshipType(
    relationshipType,
    modules.filter((module) => module.enabled),
  );
  if (owner && projectInfo?.root) {
    return buildModuleContext(owner as unknown as ModuleManifest, projectInfo.root, {
      availableServices: enabledServices(),
    });
  }
  return contextFor(loc.section);
}
function contextOwningEntityType(entityType: string, loc: LocationStore = focusedLocation()): ModuleContext {
  const owner = modules.find(
    (module) =>
      module.enabled &&
      (module.schemas ?? []).some((schema) => (schema.entityTypes ?? []).some((type) => type.id === entityType)),
  );
  if (owner && projectInfo?.root) {
    return buildModuleContext(owner as unknown as ModuleManifest, projectInfo.root, {
      availableServices: enabledServices(),
    });
  }
  return contextFor(loc.section);
}
async function createRelationshipTarget(definition: FieldDefinition, name: string): Promise<string | null> {
  const targetType = definition.targetEntityTypes?.[0];
  if (!targetType || projectDiagnostics.length > 0) return null;
  try {
    const created = await contextOwningEntityType(targetType).entities.create(
      { name: name.trim(), type: targetType },
      { requestId: crypto.randomUUID() },
    );
    await refreshAfterEntityMutation({ entityId: created.id });
    return created.id;
  } catch (cause) {
    error = friendlyError(cause);
    return null;
  }
}
function canWriteAssets() {
  return loc.section === "lore" && (activeManifest()?.capabilities.includes("asset.write:self") ?? false);
}
async function disableModule(id: string) {
  if (shellNavigationBusy || projectTransitionBusy || closingWebviews) return false;
  const affected = locations
    .all()
    .filter(
      (store) =>
        workspaceModuleId(store.section) === id ||
        store.sandboxView?.plugin.id === id ||
        store.hostView?.plugin.id === id,
    );
  shellNavigationBusy = true;
  try {
    for (const store of affected) {
      if (
        !(await store.flushAutoSave()) ||
        !(await store.canLeaveLanguageSection()) ||
        !(await store.resolveDirtyMapSession())
      )
        return false;
    }
    return await locations.withConfirmedWebviews(
      affected,
      "The plugin stayed enabled because the last edits could not be confirmed.",
      async () => {
        // Keep the old manifests available for any queued shell edit until
        // its save and the guarded removal have both succeeded.
        const grants = adminPlugins?.find((plugin) => plugin.id === id)?.grantedCapabilities;
        await project.disableModule(id);
        try {
          if (!(await locations.saveFrozenDrafts(affected)) || !(await pruneUnavailableShellTabs(id, affected)))
            throw new Error("An editor still has pending changes.");
        } catch (cause) {
          try {
            await project.enableModule(id, grants);
          } catch (restoreError) {
            throw new Error(
              `Could not restore the plugin after tab cleanup failed. Keep the draft open. ${friendlyError(restoreError)}`,
            );
          }
          error = `The plugin was re-enabled. ${friendlyError(cause)}`;
          return false;
        }
        setAdminPluginEnabled(id, false);
        modules = await project.listModuleManifests();
        await reconcileModules();
        return true;
      },
    );
  } finally {
    shellNavigationBusy = false;
  }
}

async function reconcileModules() {
  for (const store of locations.all()) {
    await store.refreshSelectedMapLocations();
    await store.reconcileWorkspaceSection();
  }
}

async function toggleModule(id: ModuleId) {
  const installed = modules.find((module) => module.id === id);
  if (!installed) return;
  if (!installed.enabled) {
    extensionTrigger = null;
    askConfirm(
      $ui("Enable {0}?", $manifestText(installed.id, "module", installed.id, installed.name)),
      $ui(
        "Choose what {0} can do in this project. Some features may need permissions you leave unchecked.",
        $manifestText(installed.id, "module", installed.id, installed.name),
      ),
      $ui("Enable extension"),
      async (granted) => {
        await project.enableModule(id, granted);
        modules = await project.listModuleManifests();
        await reconcileModules();
        await refreshAdmin();
      },
      installed.capabilities,
    );
    return;
  }
  try {
    if (!(await disableModule(id))) return;
    await refreshAdmin();
    if (!selectedCreateOption()) selectedCreateKey = "";
    if (showCreateForm && !selectedCreateOption()) closeCreateForm();
  } catch (cause) {
    error = friendlyError(cause);
  }
}
async function loadThemePacks() {
  try {
    const view = await project.adminView();
    installedLocalizations = view.plugins.filter((plugin) => plugin.localization);
    themePacks = collectInstalledThemePacks(view.plugins);
    applyCurrentAppearance();
  } catch {
    themePacks = [];
    applyCurrentAppearance();
  }
}
async function reloadExtensionState() {
  await refreshAdmin({ reloadModules: true });
}
async function refreshAdmin({ reloadModules = false } = {}) {
  adminBusy = true;
  try {
    const view = await project.adminView();
    if (reloadModules) modules = await project.listModuleManifests();
    adminError = "";
    adminPlugins = view.plugins;
    installedLocalizations = view.plugins.filter((plugin) => plugin.localization);
    missingPlugins = view.missing;
    themePacks = collectInstalledThemePacks(view.plugins);
    applyCurrentAppearance();
    if (registryBusy) return view.plugins;
    try {
      const registry = await project.pluginRegistryCatalog();
      registryCatalog = registry.catalog?.plugins ?? [];
      catalogSavedAt = registry.savedAt ?? null;
      catalogSource = registry.cached ? "saved" : "none";
      registryError = registry.error ?? "";
    } catch (cause) {
      registryCatalog = [];
      catalogSavedAt = null;
      catalogSource = "none";
      registryError = friendlyError(cause);
    }
    return view.plugins;
  } catch (cause) {
    adminPlugins = null;
    adminError = friendlyError(cause);
    if (!loc.showSettings || loc.settingsSurface !== "project" || loc.projectSection !== "extensions") {
      error = adminError;
    }
  } finally {
    adminBusy = false;
  }
}
function setAdminPluginEnabled(id: string, enabled: boolean) {
  if (!adminPlugins) return;
  adminPlugins = adminPlugins.map((plugin) =>
    plugin.id === id ? { ...plugin, enabled, runtimeRunning: enabled ? plugin.runtimeRunning : false } : plugin,
  );
}
async function openSettings(nextSection: SettingsSection = "general", loc: LocationStore = focusedLocation()) {
  if (!(await loc.flushAutoSave())) return;
  if (loc.showSettings && loc.settingsSurface === "application" && loc.settingsSection === nextSection) return;
  if (!loc.showSettings && loc.section === "language" && !(await loc.canLeaveLanguageSection())) return;
  const departure = loc.currentShellLocation();
  if (loc.showSettings && !(await beforeAdministrationNavigate(null, loc))) return;
  if (!(await loc.leavePluginView())) return;
  recordShellDeparture(departure, loc);
  loc.showSettings = true;
  loc.settingsSurface = "application";
  loc.settingsSection = nextSection;
  extensionTrigger = null;
  extensionNotice = null;
  deleteBackupPath = "";
  showProjectMenu = false;
}
async function openProjectCenter(nextSection: ProjectSection = "overview", loc: LocationStore = focusedLocation()) {
  if (!ready || !(await loc.flushAutoSave())) return;
  if (loc.showSettings && loc.settingsSurface === "project" && loc.projectSection === nextSection) return;
  if (!loc.showSettings && loc.section === "language" && !(await loc.canLeaveLanguageSection())) return;
  const departure = loc.currentShellLocation();
  const wasEditingFields =
    loc.showSettings && loc.settingsSurface === "project" && loc.projectSection === "fields" && !!schemaPluginId;
  if (loc.showSettings && !(await beforeAdministrationNavigate(nextSection, loc))) return;
  if (!(await loc.leavePluginView())) return;
  recordShellDeparture(departure, loc);
  loc.showSettings = true;
  loc.settingsSurface = "project";
  loc.projectSection = nextSection;
  extensionTrigger = null;
  extensionNotice = null;
  deleteBackupPath = "";
  showProjectMenu = false;
  if (nextSection === "extensions") {
    adminPlugins = null;
    await refreshAdmin();
  }
  if (nextSection === "fields") {
    if (schemaPluginId && !moduleSupportsSchemaOverlay(schemaPluginId)) {
      schemaPluginId = null;
      schemaPluginName = "";
      moduleSchemaPackage = null;
    }
    if (schemaPluginId && (!wasEditingFields || !isSchemaEditorDirty())) {
      await refreshModuleSchemaEditor(schemaPluginId);
    }
  }
  if (nextSection === "ai") {
    showAiIndexMessage("");
    await refreshAiIndexStatus();
  }
  await refreshArchivedCount();
}
function closeSettings() {
  recordCurrentShellLocation();
  loc.showSettings = false;
  loc.settingsSurface = "application";
  loc.settingsSection = "general";
  loc.projectSection = "overview";
  statusCenterOpen = false;
}
function closeAdministrationTab(loc: LocationStore) {
  const kind = loc.currentShellLocation().kind;
  const openCount = shellTabs.groups.reduce((count, group) => count + group.tabs.length, 0);
  if (openCount > 1 && (kind === "settings" || kind === "project")) {
    const tab = locations.tab(loc);
    if (tab) void closeShellTab(tab.id);
    return;
  }
  closeSettings();
}
function setSchemaEditorDirty(dirty: boolean) {
  schemaEditorDirty = dirty;
}
async function beforeSettingsNavigate(next: SettingsSection | null, loc: LocationStore): Promise<boolean> {
  if (next && next !== loc.settingsSection) recordCurrentShellLocation(loc);
  return true;
}
async function beforeProjectNavigate(
  next: ProjectSection | null,
  loc: LocationStore = focusedLocation(),
): Promise<boolean> {
  if (loc.projectSection === "fields" && next === "fields") return true;
  if (loc.projectSection === "fields") {
    if (!(await allowLeaveSchemaEditor())) return false;
    schemaEditorDirty = false;
  }
  if (next && next !== loc.projectSection) recordCurrentShellLocation(loc);
  return true;
}
async function beforeVisibleSettingsNavigate(next: SettingsSection | null, loc: LocationStore): Promise<boolean> {
  return beforeSettingsNavigate(next, loc);
}
async function beforeVisibleProjectNavigate(next: ProjectSection | null, loc: LocationStore): Promise<boolean> {
  return beforeProjectNavigate(next, loc);
}
async function beforeAdministrationNavigate(
  nextProjectSection: ProjectSection | null = null,
  loc: LocationStore = focusedLocation(),
): Promise<boolean> {
  if (!loc.showSettings || loc.settingsSurface === "application") return true;
  return beforeProjectNavigate(nextProjectSection, loc);
}
/** Close settings from outside SettingsView (rail, plugin open, etc.). */
async function dismissSettings(loc: LocationStore = focusedLocation()): Promise<boolean> {
  if (!(await beforeAdministrationNavigate(null, loc))) return false;
  loc.showSettings = false;
  return true;
}
async function refreshModuleSchemaEditor(moduleId: string) {
  if (!ready) return;
  const token = ++schemaOverlayLoadToken;
  try {
    const editor = await project.loadModuleSchemaEditor(moduleId);
    if (token !== schemaOverlayLoadToken || schemaPluginId !== moduleId) return;
    schemaPluginName = editor.name;
    moduleSchemaPackage = { schemas: editor.schemas, templates: editor.templates };
    moduleSchemaOverlay = editor.overlay;
    moduleSchemaContentRevision = editor.revision;
    schemaOverlayCache = { ...schemaOverlayCache, [moduleId]: editor.overlay };
    moduleSchemaRevision += 1;
    moduleSchemaMessageIsError = false;
    moduleSchemaMessage = "";
    moduleSchemaConflict = false;
    moduleSchemaSaveRequestId = null;
    void refreshSchemaEntityCounts();
  } catch (cause) {
    if (token !== schemaOverlayLoadToken || schemaPluginId !== moduleId) return;
    moduleSchemaMessageIsError = true;
    moduleSchemaMessage = friendlyError(cause);
  }
}

async function refreshSchemaEntityCounts() {
  if (!ready) return;
  try {
    const page = await project.queryEntities({ limit: 1, offset: 0 });
    const next: Record<string, number> = {};
    for (const entry of page.type_counts ?? []) {
      if (entry.entity_type) next[entry.entity_type] = entry.count;
    }
    schemaEntityCountsByType = next;
    schemaEntityCountsLoaded = true;
  } catch {
    schemaEntityCountsLoaded = false;
  }
}

function schemaEntityCountForType(typeId: string): number | null {
  if (!schemaEntityCountsLoaded) return null;
  return schemaEntityCountsByType[typeId] ?? 0;
}

async function reassignSchemaEntities(fromTypeId: string, toTypeId: string) {
  const limit = 100;
  let offset = 0;
  let moved = 0;
  for (;;) {
    const page = await project.queryEntities({
      entityTypes: [fromTypeId],
      offset,
      limit,
      archived: false,
    });
    for (const entity of page.items) {
      await project.updateEntity(entity.id, null, toTypeId, {
        expectedRevision: entity.revision,
      });
      moved += 1;
    }
    if (!page.has_more || page.items.length === 0) break;
    offset += page.items.length;
  }
  await refreshSchemaEntityCounts();
  for (const store of locations.all()) store.bumpCollectionRefresh();
  if (moved > 0) {
    moduleSchemaMessageIsError = false;
    moduleSchemaMessage = $ui(
      moved === 1 ? "Reassigned {0} entity to the chosen type." : "Reassigned {0} entities to the chosen type.",
      moved,
    );
  }
}
function selectSchemaPlugin(moduleId: string | null) {
  if (moduleId && !moduleSupportsSchemaOverlay(moduleId)) {
    schemaPluginId = null;
    schemaPluginName = "";
    moduleSchemaPackage = null;
    moduleSchemaMessageIsError = false;
    moduleSchemaMessage = "";
    moduleSchemaConflict = false;
    moduleSchemaContentRevision = "";
    moduleSchemaSaveRequestId = null;
    return;
  }
  schemaPluginId = moduleId;
  moduleSchemaMessageIsError = false;
  moduleSchemaMessage = "";
  moduleSchemaConflict = false;
  moduleSchemaSaveRequestId = null;
  if (!moduleId) {
    schemaPluginName = "";
    moduleSchemaPackage = null;
    moduleSchemaContentRevision = "";
    return;
  }
  schemaPluginName = schemaOverlayCandidates().find((candidate) => candidate.id === moduleId)?.name ?? moduleId;
  moduleSchemaPackage = { schemas: [], templates: [] };
  moduleSchemaOverlay = { version: 1 };
  moduleSchemaContentRevision = "";
  moduleSchemaRevision += 1;
  void refreshModuleSchemaEditor(moduleId);
}
$effect(() => {
  if (!schemaPluginId) return;
  if (!moduleSupportsSchemaOverlay(schemaPluginId)) {
    schemaPluginId = null;
    schemaPluginName = "";
    moduleSchemaPackage = null;
  }
});
async function previewModuleSchemaOverlay(overlay: ModuleSchemaOverlay) {
  if (!schemaPluginId) {
    return {
      ok: false,
      changeKind: "additive" as const,
      requiresAcknowledgement: false,
      errors: [{ kind: "overlay", id: "overlay", message: $ui("No plugin selected.") }],
      warnings: [],
      affectedTypes: [],
      affectedFields: [],
      affectedTemplates: [],
      relationshipMetadataKeys: [],
      compatibilityNotes: [],
      unresolvedTypeRemovals: [],
    };
  }
  if (!moduleSchemaSaveRequestId) {
    moduleSchemaSaveRequestId = crypto.randomUUID();
  }
  return project.previewModuleSchemaOverlay(schemaPluginId, overlay);
}

async function saveModuleSchemaOverlay(overlay: ModuleSchemaOverlay, options?: { acknowledgeImpact?: boolean }) {
  if (!schemaPluginId) {
    moduleSchemaMessageIsError = true;
    moduleSchemaMessage = $ui("Could not save: no plugin selected.");
    return;
  }
  const moduleId = schemaPluginId;
  moduleSchemaBusy = true;
  moduleSchemaMessageIsError = false;
  moduleSchemaMessage = "";
  const requestId = moduleSchemaSaveRequestId ?? crypto.randomUUID();
  moduleSchemaSaveRequestId = requestId;
  try {
    const saved = await project.setModuleSchemaOverlay(moduleId, overlay, {
      expectedRevision: moduleSchemaContentRevision || undefined,
      requestId,
      acknowledgeImpact: options?.acknowledgeImpact,
    });
    if (schemaPluginId !== moduleId) return;
    moduleSchemaOverlay = saved.overlay;
    moduleSchemaContentRevision = saved.revision;
    schemaOverlayCache = { ...schemaOverlayCache, [moduleId]: saved.overlay };
    moduleSchemaRevision += 1;
    schemaEditorDirty = false;
    moduleSchemaConflict = false;
    moduleSchemaSaveRequestId = null;
    modules = await project.listModuleManifests();
    moduleSchemaMessageIsError = false;
    moduleSchemaMessage = $ui("Saved.");
    void refreshSchemaEntityCounts();
  } catch (cause) {
    if (isRevisionConflict(cause)) {
      moduleSchemaConflict = true;
      moduleSchemaMessage = $ui(
        "Compare current vs draft, reload current values, or reapply the draft onto the current revision.",
      );
    } else {
      moduleSchemaConflict = false;
      moduleSchemaMessageIsError = true;
      moduleSchemaMessage = $ui("Could not save: {0}", friendlyError(cause));
      // Keep request id only for revision conflicts so retries stay idempotent.
      moduleSchemaSaveRequestId = null;
    }
  } finally {
    moduleSchemaBusy = false;
  }
}
$effect(() => {
  if (!loc.showSettings || loc.settingsSurface !== "project" || loc.projectSection !== "extensions" || !ready) return;
  void refreshAdmin();
});
async function installFromPicker() {
  try {
    const source = await project.pickPluginPackage();
    if (typeof source !== "string" || !source) return;
    installing = "checking";
    const review = await project.reviewPlugin(source);
    installReview = { path: source, review, downloaded: false };
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    installing = null;
  }
}
async function refreshPluginRegistry() {
  if (registryBusy) return;
  registryBusy = true;
  try {
    const view = await project.refreshPluginRegistry();
    registryCatalog = view.catalog.plugins;
    catalogSavedAt = view.savedAt ?? null;
    catalogSource = view.error ? (view.cached ? "saved" : "none") : "fresh";
    registryError = view.error ?? "";
  } catch (cause) {
    if (catalogSource === "fresh") catalogSource = "saved";
    registryError = friendlyError(cause);
  } finally {
    registryBusy = false;
  }
}
async function installFromCatalog(entry: PluginCatalogEntry) {
  installing = "checking";
  try {
    const prepared = await project.prepareCatalogPlugin(entry.artifactUrl);
    installReview = { path: prepared.archive, review: prepared.review, downloaded: true };
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    installing = null;
  }
}
async function closeInstallReview() {
  const current = installReview;
  installReview = null;
  if (current?.downloaded) {
    try {
      await project.discardPreparedPlugin(current.path);
    } catch (cause) {
      extensionNotice = { message: friendlyError(cause), error: true };
    }
  }
}
async function confirmReviewedInstall() {
  if (!installReview || installing) return;
  const { path, review } = installReview;
  installing = { id: review.pluginId, version: review.version, publisher: review.publisher, digest: review.digest };
  try {
    const installed = await project.installPlugin(path, review);
    extensionNotice = {
      message: $ui("Installed {0} v{1} in your profile.", review.name, installed.version),
      installed,
    };
    await reloadExtensionState();
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    installing = null;
    await closeInstallReview();
  }
}
async function previewUpgrade(plugin: PluginAdminEntry, version: string) {
  pluginActionId = plugin.id;
  try {
    const plan = await project.pluginUpgradePlan(plugin.id, version);
    extensionDialogError = "";
    upgradePreview = { entry: plugin, version, plan };
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    pluginActionId = null;
  }
}
async function confirmUpgrade() {
  const preview = upgradePreview;
  if (!preview || upgradeBusy) return;
  upgradeBusy = true;
  try {
    await project.upgradePlugin(preview.entry.id, preview.version, preview.plan.consent.requiresRenewal);
    const plugins = await refreshAdmin();
    upgradePreview = null;
    modules = await project.listModuleManifests();
    if (!plugins) return;
    extensionNotice = {
      message: $ui(
        "Upgraded {0} to {1}.",
        $manifestText(preview.entry.id, "module", preview.entry.id, preview.entry.name),
        preview.version,
      ),
    };
  } catch (cause) {
    extensionDialogError = friendlyError(cause);
  } finally {
    upgradeBusy = false;
  }
}
function askConfirm(
  title: string,
  message: string,
  confirmLabel: string,
  run: (granted: string[]) => Promise<void>,
  capabilities?: string[],
  selectedCapabilities?: string[],
) {
  extensionDialogError = "";
  confirmAction = {
    title,
    message,
    confirmLabel,
    run,
    capabilities,
    selectedCapabilities: capabilities ? [...(selectedCapabilities ?? capabilities)] : undefined,
  };
}
function toggleConfirmCapability(capability: string) {
  if (!confirmAction?.selectedCapabilities) return;
  const selected = new Set(confirmAction.selectedCapabilities);
  if (selected.has(capability)) selected.delete(capability);
  else selected.add(capability);
  confirmAction = { ...confirmAction, selectedCapabilities: [...selected] };
}
async function runConfirm() {
  const action = confirmAction;
  if (!action || confirmBusy) return;
  confirmBusy = true;
  try {
    await action.run(action.selectedCapabilities ?? []);
    confirmAction = null;
  } catch (cause) {
    extensionDialogError = friendlyError(cause);
  } finally {
    confirmBusy = false;
  }
}
async function confirmRollback(plugin: PluginAdminEntry, version: string) {
  askConfirm(
    $ui("Roll back {0}?", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
    $ui(
      "Restore {0} to version {1}? This changes the code used by this project. Rollback is blocked if the update migrated project data.",
      $manifestText(plugin.id, "module", plugin.id, plugin.name),
      version,
    ),
    $ui("Roll back"),
    async () => {
      await project.rollbackPlugin(plugin.id, version);
      await refreshAdmin();
      modules = await project.listModuleManifests();
      extensionNotice = {
        message: $ui("Rolled {0} back to {1}.", $manifestText(plugin.id, "module", plugin.id, plugin.name), version),
      };
    },
  );
}
async function confirmUninstall(plugin: PluginAdminEntry, version: string) {
  pluginActionId = plugin.id;
  try {
    const missingProjects = await project.reviewUninstall(plugin.id, version);
    extensionDialogError = "";
    confirmAction = {
      title: $ui("Uninstall {0} {1}?", $manifestText(plugin.id, "module", plugin.id, plugin.name), version),
      message: $ui("This removes the code from your profile. Project data and other versions are kept."),
      missingProjects,
      confirmLabel: missingProjects.length ? $ui("Forget locations and uninstall") : $ui("Uninstall"),
      run: async () => {
        await project.uninstallPluginCode(plugin.id, version, missingProjects);
        await refreshAdmin();
        modules = await project.listModuleManifests();
        extensionNotice = {
          message: $ui("Uninstalled {0} {1}.", $manifestText(plugin.id, "module", plugin.id, plugin.name), version),
        };
      },
    };
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    pluginActionId = null;
  }
}
async function retryPlugin(plugin: PluginAdminEntry) {
  pluginActionId = plugin.id;
  try {
    await project.retryPlugin(plugin.id);
    modules = await project.listModuleManifests();
    await reconcileModules();
    await refreshAdmin();
    extensionNotice = {
      message: $ui("Retried {0}.", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
    };
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    pluginActionId = null;
  }
}
async function openDeleteData(plugin: PluginAdminEntry) {
  deleteInput = "";
  deleteBackupPath = "";
  extensionDialogError = "";
  deleteTarget = plugin;
}
async function confirmDeleteData() {
  const target = deleteTarget;
  if (!target || deleteBusy || deleteInput.trim() !== target.id) return;
  deleteBusy = true;
  try {
    deleteBackupPath = await project.deletePluginData(target.id, deleteInput.trim());
    deleteTarget = null;
    await refreshAdmin();
    modules = await project.listModuleManifests();
  } catch (cause) {
    extensionDialogError = friendlyError(cause);
  } finally {
    deleteBusy = false;
  }
}
async function togglePluginEnabled(plugin: PluginAdminEntry) {
  if (!plugin.enabled) {
    askConfirm(
      $ui("Enable {0}?", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
      $ui(
        "Choose what {0} can do in this project. Some features may need permissions you leave unchecked.",
        $manifestText(plugin.id, "module", plugin.id, plugin.name),
      ),
      $ui("Enable extension"),
      async (granted) => {
        pluginActionId = plugin.id;
        try {
          await project.enableModule(plugin.id, granted);
          modules = await project.listModuleManifests();
          await reconcileModules();
          if (!(await refreshAdmin())) return;
          extensionNotice = {
            message: $ui("Enabled {0} in this project.", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
          };
        } finally {
          pluginActionId = null;
        }
      },
      plugin.capabilities,
    );
    return;
  }
  pluginActionId = plugin.id;
  try {
    if (!(await disableModule(plugin.id))) return;
    await refreshAdmin();
    extensionNotice = {
      message: $ui("Disabled {0}. Project data is kept.", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
    };
  } catch (cause) {
    extensionNotice = { message: friendlyError(cause), error: true };
  } finally {
    pluginActionId = null;
  }
}
async function reviewPluginCapabilities(plugin: PluginAdminEntry) {
  askConfirm(
    $ui("Permissions for {0}", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
    $ui(
      "Choose what {0} can do in this project. Some features may need permissions you leave unchecked.",
      $manifestText(plugin.id, "module", plugin.id, plugin.name),
    ),
    $ui("Save permissions"),
    async (granted) => {
      pluginActionId = plugin.id;
      try {
        await project.enableModule(plugin.id, granted);
        await refreshAdmin();
        modules = await project.listModuleManifests();
        extensionNotice = {
          message: $ui("Updated permissions for {0}.", $manifestText(plugin.id, "module", plugin.id, plugin.name)),
        };
      } finally {
        pluginActionId = null;
      }
    },
    plugin.capabilities,
    plugin.grantedCapabilities,
  );
}
function resetProjectSessionState() {
  dismissLifecycleToast();
  archiveFocus = null;
  try {
    revokeAllResolvedAssetUrls();
  } catch {}
  calendarCache.invalidate();
  eraContextCache.clear();
  // A new project can reuse the same group ids, but never its previous editors.
  locations.destroy();
  closingWebviews = false;
  createEraContexts = [];
  projectDiagnostics = [];
  locations.install(freshShellTabs());
  webviewPool = emptyWebviewPool;
  previousShown = [];
  languageCreatedState.clear();
  shellNavigationBusy = false;
  createOwner = null;
  entityEditDialog = null;
  loc.resetProjectWorkbench();
  loc.projectHomeOpen = true;
  showExternalImport = false;
  projectInfo = null;
  rememberProjectTheme(null);
  projectStatusEpoch += 1;
  modules = [];
  adminPlugins = null;
  adminError = "";
  extensionNotice = null;
  extensionTrigger = null;
  missingPlugins = [];
  loc.hostView = null;
  loc.sandboxView = null;
  gitStatus = null;
  loc.resetMapEditorSession();
  searchMatches = null;
  globalQuery = "";
  quickOpenOpen = false;
  quickOpenSearchLoading = false;
  loc.showSettings = false;
  loc.settingsSurface = "application";
  loc.settingsSection = "general";
  loc.projectSection = "overview";
  statusCenterOpen = false;
  showCreateForm = false;
  createDialogView = "templates";
  createMoreDetailsOpen = false;
  createDialogReturnFocus = null;
  schemaPluginId = null;
  schemaPluginName = "";
  moduleSchemaPackage = null;
  moduleSchemaOverlay = { version: 1 };
  moduleSchemaContentRevision = "";
  moduleSchemaMessageIsError = false;
  moduleSchemaMessage = "";
  moduleSchemaConflict = false;
  moduleSchemaSaveRequestId = null;
  schemaEditorDirty = false;
  schemaOverlayLoadToken += 1;
  ready = false;
  applyCurrentAppearance();
}
async function openExternalImport() {
  showProjectMenu = false;
  if (!(await loc.flushAutoSave())) return;
  showExternalImport = true;
}
async function seedExample() {
  try {
    if (!(await loc.flushAutoSave())) return;
    await project.seedExample();
    loc.clearSelection();
    await loadEntities();
    await ensureCalendarCache(true);
    modules = await project.listModuleManifests();
    error = $ui("Example world seeded.");
  } catch (cause) {
    throw new Error(friendlyError(cause));
  }
}
async function rebuildSearchIndex() {
  const request = ++searchRequest;
  try {
    await project.rebuildSearch();
    const term = globalQuery.trim();
    if (!term || request !== searchRequest) return;
    const [matches, features] = await Promise.all([project.search(term), project.searchMapFeatures(term)]);
    if (request === searchRequest) {
      searchMatches = matches;
      mapFeatureMatches = features;
    }
  } catch (cause) {
    if (request === searchRequest) throw new Error(friendlyError(cause));
  }
}
async function reviewDuringCreation() {
  const view = createDialogView;
  const details = createMoreDetailsOpen;
  await importPortableCheckpoint();
  // Choosing portable files remounts the project and replaces the owning pane.
  // The form values are shell state and remain available in the new pane.
  if (!showCreateForm && ready && selectedCreateOption()) {
    createOwner = focusedLocation();
    createDialogView = view;
    createMoreDetailsOpen = details;
    showCreateForm = true;
  }
}

async function importPortableCheckpoint() {
  if (projectTransitionBusy || shellNavigationBusy || savingDraftsForReview) return;
  statusCenterOpen = false;
  savingDraftsForReview = true;
  try {
    if (!(await prepareProjectClose())) return;
  } finally {
    savingDraftsForReview = false;
  }
  await runProjectTransition($ui("Comparing checkpoint files…"), async () => {
    const review = await project.reviewCheckpoint();
    const choice = await new Promise<CheckpointChoice | null>((choose) => {
      checkpointPrompt = { review, choose };
    });
    checkpointPrompt = null;
    if (!choice) return;
    if (!locations.draftsClean()) throw new Error($ui("New edits arrived. Save them and review the files again."));
    projectTransitionMessage = $ui("Preserving both project versions…");
    const [archive, warning] = await project.resolveCheckpoint(review.token, choice);
    projectDiagnostics = [];
    if (choice === "external") {
      resetProjectSessionState();
      await finishOpening();
    } else {
      await refreshProjectStatus();
    }
    const message = `Both project versions were saved in ${archive}`;
    error = warning ? `${message}. Project refresh needs attention. ${warning}` : message;
  });
}
async function createPortableBackup() {
  if (!(await locations.flushDrafts())) throw new Error($ui("Save all drafts before creating a backup."));
  return project.backup();
}
async function exportMarkdownProject() {
  if (projectTransitionBusy) return;
  showProjectMenu = false;
  try {
    const selection = await project.pickDirectory();
    const destination = typeof selection === "string" ? selection : null;
    if (!destination) return;
    let output = "";
    await runProjectTransition($ui("Exporting Markdown…"), async () => {
      if (!(await locations.flushDrafts())) throw new Error($ui("Save all drafts before exporting Markdown."));
      output = await project.exportMarkdown(destination);
    });
    if (output) error = $ui("Markdown export written to {0}", output);
  } catch (cause) {
    throw new Error(friendlyError(cause));
  }
}
async function createRecoveryBackup() {
  if (!(await locations.flushDrafts())) throw new Error($ui("Save all drafts before creating a recovery backup."));
  return project.recoveryBackup();
}
async function restoreRecoveryBackup(path: string) {
  if (projectTransitionBusy) return false;
  if (!(await prepareProjectClose())) return false;
  let restored = false;
  await runProjectTransition($ui("Restoring recovery backup…"), async () => {
    const warning = await project.restoreRecoveryBackup(path);
    resetProjectSessionState();
    await finishOpening();
    restored = true;
    if (warning) error = warning;
  });
  return restored;
}
$effect(() => {
  const term = globalQuery.trim();
  if (!ready || !quickOpenOpen || !term) {
    searchMatches = null;
    mapFeatureMatches = null;
    quickOpenSearchLoading = false;
    return;
  }
  const request = ++searchRequest;
  quickOpenSearchLoading = true;
  void Promise.all([project.search(term), project.searchMapFeatures(term)])
    .then(([matches, features]) => {
      if (request === searchRequest) {
        searchMatches = matches;
        mapFeatureMatches = features;
      }
    })
    .catch((cause) => {
      if (request === searchRequest) error = friendlyError(cause);
    })
    .finally(() => {
      if (request === searchRequest) quickOpenSearchLoading = false;
    });
});
onMount(() => {
  const stopObservingDialogs = observeModalDialogs(document.body, (open) => (renderedModalOpen = open));
  void appVersion().then((v) => (displayVersion = v));
  void reportUpdateOutcome();
  void loadRecentProjects().then(() => (updateSettingsLoaded = true));
  void closeNativePluginWebviews();
  const themeMedia = matchMedia("(prefers-color-scheme: dark)");
  const handleSystemThemeChange = () => {
    if (themePreference === "system") applyCurrentAppearance(themeMedia.matches);
  };
  themeMedia.addEventListener("change", handleSystemThemeChange);
  const handleBeforeUnload = (event: BeforeUnloadEvent) => {
    persistShellTabs();
    if (!locations.hasPendingChanges()) return;
    event.preventDefault();
    event.returnValue = "";
  };
  const handleHistoryKey = (event: KeyboardEvent) => {
    if (!ready || modalOverlayOpen || !event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return;
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    // In a text field or editor, Alt+arrows move the caret by word.
    if (
      event.target instanceof Element &&
      event.target.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])')
    )
      return;
    event.preventDefault();
    runShellShortcut(event.key === "ArrowLeft" ? "history-back" : "history-forward");
  };
  const handleQuickOpenKey = (event: KeyboardEvent) => {
    const modifier = event.metaKey || event.ctrlKey;
    if (!ready || !modifier || event.altKey || event.shiftKey || event.repeat) return;
    const key = event.key.toLowerCase();
    if (key === "k") {
      event.preventDefault();
      runShellShortcut("quick-open");
    } else if (key === "n") {
      event.preventDefault();
      runShellShortcut("create");
    }
  };
  const handleGroupKey = (event: KeyboardEvent) => {
    const shortcut = captureTabGroupShortcut(event, isMac());
    if (shortcut === null) return;
    runShellShortcut(shortcut);
  };
  const handleTabKey = (event: KeyboardEvent) => {
    const shortcut = tabShortcutForKey(event, isMac());
    if (shortcut === null) return;
    event.preventDefault();
    runShellShortcut(shortcut);
  };
  const handleWritingFullscreenKey = (event: KeyboardEvent) => {
    // Escape with focus in the shell. Inside the webview, its editor reports the change itself.
    if (event.key === "Escape") loc.exitWritingFullscreen();
  };
  window.addEventListener("beforeunload", handleBeforeUnload);
  window.addEventListener("keydown", handleHistoryKey);
  window.addEventListener("keydown", handleQuickOpenKey);
  window.addEventListener("keydown", handleGroupKey, true);
  const handleShellPointer = () => {
    const now = Date.now();
    if (webviewFocus.shellPointer(now)) {
      // Supersede a command already in transit to the native host.
      void project.focusTabGroup(undefined, now).catch((cause) => {
        error = friendlyError(cause);
      });
    }
  };
  window.addEventListener("pointerdown", handleShellPointer, true);
  window.addEventListener("keydown", handleTabKey);
  window.addEventListener("keydown", handleWritingFullscreenKey);
  let closeListenerDisposed = false;
  let unlistenWindowClose: (() => void) | undefined;
  // Close handshake with the native side (src-tauri/src/app_close.rs). Checked against tauri 2.11.6 and
  // @tauri-apps/api 2.11.1:
  // - Rust holds every main-window close open with prevent_close(). Tauri's own window handler also prevents
  //   the close when a JS listener exists, and it emits tauri://close-requested to the window either way, so
  //   this listener always runs.
  // - runtime-wry reads the prevent signal synchronously after the handlers return, so the decision is final
  //   before this async handler runs. Nothing here can reach Rust later through the event.
  // - The JS wrapper awaits this handler and then calls window.destroy() unless event.preventDefault() was
  //   called. preventDefault therefore only stops that JS-side destroy, which would race the native teardown.
  //   It does not reach Rust.
  // So the handler always prevents the default. Its first await acknowledges the request (appCloseAck), which
  // disarms the native fallback timer. The shell then answers with appCloseConfirm (close now) or appCloseCancel
  // (keep open). A silent shell gets a native choice after 8 s. Once acknowledged, only an additional
  // close request after the grace period can offer that choice. A timer cannot overtake a leave dialog.
  let closeDecisionPending = false;
  void getCurrentWindow()
    .onCloseRequested(async (event) => {
      event.preventDefault();
      // Native Quit supersedes a pending install. Never run a second set
      // of leave guards concurrently or release an active installer freeze.
      if (appUpdates.installing) {
        void project.appCloseCancel().catch(() => {});
        return;
      }
      // A second request while one is being decided is already held open natively, so it needs no decision.
      if (closeDecisionPending) return;
      closeDecisionPending = true;
      const keepWindowOpen = () => project.appCloseCancel().catch(() => {});
      try {
        await project.appCloseAck();
        if (!ready) {
          await project.appCloseConfirm();
          return;
        }
        const root = projectInfo?.root;
        let failedSave = false;
        if (!(await prepareProjectClose(() => (failedSave = true)))) {
          if (failedSave && root) await project.appCloseAfterFailedSave(root);
          else await keepWindowOpen();
          return;
        }
        await project.appCloseConfirm();
      } catch (cause) {
        closingWebviews = false;
        error = $ui("The window stayed open because closing failed: {0}", friendlyError(cause));
        await keepWindowOpen();
      } finally {
        closeDecisionPending = false;
      }
    })
    .then((cleanup) => {
      if (closeListenerDisposed) cleanup();
      else unlistenWindowClose = cleanup;
    })
    .catch(() => {});
  let unlisten: (() => void) | undefined;
  void listen<[string, string[]]>("project-portable-files-changed", ({ payload: [root, paths] }) => {
    if (projectInfo?.root === root) handlePortableFilesChanged(paths);
  })
    .then((cleanup) => {
      unlisten = cleanup;
    })
    .catch(() => {});
  let unlistenCheckpointExport: (() => void) | undefined;
  void listen("project-checkpoint-export-status", checkpointStatusChanged)
    .then((cleanup) => {
      unlistenCheckpointExport = cleanup;
    })
    .catch(() => {});
  let unlistenMaps: (() => void) | undefined;
  void listen<{ mapEntityId: string; linkId?: string; pluginId?: string; instanceId?: string | null }>(
    "maps-navigation",
    (event) => {
      const store = event.payload.instanceId == null ? focusedLocation() : focusWebview(event.payload);
      if (store) void mapNavigationDestination(store, event.payload.mapEntityId)?.handleMapsNavigation(event.payload);
    },
  )
    .then((cleanup) => {
      unlistenMaps = cleanup;
    })
    .catch(() => {});
  let unlistenMapsState: (() => void) | undefined;
  void listen<{ mapEntityId: string; status: string; detail: unknown; instanceId?: unknown }>("maps-state", (event) => {
    locations.forWebview(shownWebviews, "daena.maps", event.payload)?.handleMapsState(event.payload);
  })
    .then((cleanup) => {
      unlistenMapsState = cleanup;
    })
    .catch(() => {});
  let unlistenMapsSelection: (() => void) | undefined;
  void listen<{ mapEntityId: string; anchor: unknown; instanceId?: unknown }>("maps-selection", (event) => {
    locations.forWebview(shownWebviews, "daena.maps", event.payload)?.handleMapsSelection(event.payload);
  })
    .then((cleanup) => {
      unlistenMapsSelection = cleanup;
    })
    .catch(() => {});
  type WebviewStatePayload = { instanceId?: string | null };
  let unlistenLanguageState: (() => void) | undefined;
  void listen<WebviewStatePayload>("language-state", (event) => {
    const store = locations.forWebview(shownWebviews, LANGUAGE_PLUGIN_ID, event.payload);
    if (!store) {
      noteHiddenWebviewReady(LANGUAGE_PLUGIN_ID, event.payload);
      return;
    }
    const message = parseLanguageStateEvent(event.payload);
    if (message?.kind === "export-lexicon") void exportSelectedLexicon(store, message.entityId);
    else if (message) store.handleLanguageStateEvent(message, event.payload.instanceId ?? null);
  })
    .then((cleanup) => {
      unlistenLanguageState = cleanup;
    })
    .catch(() => {});
  let unlistenWebviewFocus: (() => void) | undefined;
  void listen<unknown>("plugin-webview-focus", (event) => {
    webviewFocus.handle(event.payload, shellNavigationBusy);
  })
    .then((cleanup) => {
      unlistenWebviewFocus = cleanup;
    })
    .catch(() => {});
  let unlistenWebviewShown: (() => void) | undefined;
  void listen<WebviewInstanceRef>("plugin-webview-shown", (event) => webviewFocus.shown(event.payload))
    .then((cleanup) => {
      unlistenWebviewShown = cleanup;
    })
    .catch(() => {});
  let unlistenGraphEntity: (() => void) | undefined;
  void listen<unknown>("lore-open-entity", (event) => void openGraphEntity(event.payload))
    .then((cleanup) => {
      unlistenGraphEntity = cleanup;
    })
    .catch(() => {});
  let unlistenShellShortcut: (() => void) | undefined;
  void listen<unknown>("shell-shortcut", (event) => {
    if (isTabShortcut(event.payload)) return runShellShortcut(event.payload);
    const { shortcut, instanceId } = (event.payload ?? {}) as { shortcut?: unknown; instanceId?: unknown };
    if (
      (isTabShortcut(shortcut) || isHistoryShortcut(shortcut)) &&
      (instanceId === null || focusWebview(event.payload))
    )
      runShellShortcut(shortcut);
  })
    .then((cleanup) => {
      unlistenShellShortcut = cleanup;
    })
    .catch(() => {});
  let unlistenWritingState: (() => void) | undefined;
  void listen<WebviewStatePayload>("writing-state", (event) => {
    const store = locations.forWebview(shownWebviews, WRITING_PLUGIN_ID, event.payload);
    if (!store) {
      noteHiddenWebviewReady(WRITING_PLUGIN_ID, event.payload);
      return;
    }
    const message = parseWritingStateEvent(event.payload);
    if (!message) return;
    if (message.kind === "request-details" && (!webviewVisibleFor(store) || !focusWebviewOwner(store))) return;
    store.handleWritingStateEvent(message, event.payload.instanceId ?? null);
    if (message.kind === "request-details" && store.openPanel === "inspector") {
      void focusWritingInspector(store, message.token);
    }
  })
    .then((cleanup) => {
      unlistenWritingState = cleanup;
    })
    .catch(() => {});
  return () => {
    stopObservingDialogs();
    appUpdates.cancel();
    themeMedia.removeEventListener("change", handleSystemThemeChange);
    closeListenerDisposed = true;
    unlistenWindowClose?.();
    window.removeEventListener("beforeunload", handleBeforeUnload);
    window.removeEventListener("keydown", handleHistoryKey);
    window.removeEventListener("keydown", handleQuickOpenKey);
    window.removeEventListener("keydown", handleGroupKey, true);
    window.removeEventListener("keydown", handleTabKey);
    window.removeEventListener("keydown", handleWritingFullscreenKey);
    locations.destroy();
    if (aiModelsMessageTimer !== null) window.clearTimeout(aiModelsMessageTimer);
    unlisten?.();
    unlistenCheckpointExport?.();
    unlistenMaps?.();
    unlistenMapsState?.();
    unlistenMapsSelection?.();
    unlistenLanguageState?.();
    window.removeEventListener("pointerdown", handleShellPointer, true);
    webviewFocus.cancelShortcut();
    unlistenWebviewFocus?.();
    unlistenWebviewShown?.();
    unlistenShellShortcut?.();
    unlistenGraphEntity?.();
    unlistenWritingState?.();
  };
});

function cacheCreatedMap(map: Entity) {
  entities = [...entities.filter((entity) => entity.id !== map.id), map];
  savedMapsCache = null;
}

async function reloadCurrentSchema() {
  moduleSchemaSaveRequestId = null;
  if (schemaPluginId) await refreshModuleSchemaEditor(schemaPluginId);
}

async function fetchCurrentSchema() {
  if (!schemaPluginId) throw new Error("No plugin selected.");
  const editor = await project.loadModuleSchemaEditor(schemaPluginId);
  return { overlay: editor.overlay, revision: editor.revision };
}

function adoptSchemaRevision(revision: string) {
  moduleSchemaContentRevision = revision;
  moduleSchemaConflict = false;
  moduleSchemaMessage = $ui("Draft kept on the current revision. Save to reapply.");
}

// Only the shell owns navigation, project-wide settings and the webview pool.
// Keep callbacks stable and pass changing values as reactive props.
function locationActions(loc: LocationStore) {
  function fieldLabel(definition: FieldDefinition) {
    const owner = definition.relationshipType && manifestOwningRelationshipType(definition.relationshipType, modules);
    const moduleId = owner ? owner.id : manifestForWorkspaceSection(loc.section)?.id;
    return moduleId === "daena.lore" && namespaceForField(definition, loc) === "lore"
      ? loreFieldLabel($messages.loreFields, definition.key, definition.label)
      : $manifestText(moduleId, "field", definition.key, definition.label);
  }
  function selectedCalendarId(key: string): string {
    return calendarIdForStoredDate(loc.dateForField(key), loc.dateCalendarByField[key]);
  }
  function definitionForDateField(key: string): CalendarDefinition | null {
    return calendarDefinitionForId(selectedCalendarId(key));
  }

  function suggestionDisplayValue(key: string, suggestion: AiFieldSuggestion) {
    const definition = definitions(loc).find((candidate) => candidate.key === key);
    if (definition?.type !== "relationship" || !Array.isArray(suggestion.value))
      return fieldDisplayValue(suggestion.value);
    const names = new Map(entities.map((entity) => [entity.id, entity.name]));
    return suggestion.value.map((id) => names.get(String(id)) ?? String(id)).join(", ");
  }
  function relationshipRowTitle(relationship: Relationship, definition: FieldDefinition) {
    const otherId = relationshipOtherId(definition, relationship);
    if (relationship.relationship_type === WRITING_FEATURES && loc.writingAppearanceLabels[otherId]) {
      return loc.writingAppearanceLabels[otherId];
    }
    return relationshipTargetName(relationship, definition);
  }

  function relationshipDefinitions() {
    return definitions(loc).filter((candidate) => candidate.type === "relationship");
  }
  function eraRelationshipDefinition() {
    return definitions(loc).find(isEraRelationshipField) ?? null;
  }
  function propertyDefinitions() {
    return definitions(loc).filter(
      (candidate) =>
        candidate.type !== "relationship" && !isChronologyDateKey(candidate.key) && !isMapsProviderField(candidate),
    );
  }
  function otherRelationshipDefinitions() {
    return relationshipDefinitions().filter(
      (candidate) => !isEraRelationshipField(candidate) && candidate.key !== "profileChanges",
    );
  }
  function groupedInspectorRelationships() {
    return groupedRelationshipFields(
      otherRelationshipDefinitions(),
      modules.filter((module) => module.enabled !== false),
      (field) => selectedRelationshipIds(field, loc).length,
      { sortByPopulated: false },
    );
  }
  function relationshipGroupLinkCount(fields: FieldDefinition[]) {
    return fields.reduce((total, definition) => total + selectedRelationshipIds(definition, loc).length, 0);
  }
  function hasChronologySection() {
    return Boolean(eraRelationshipDefinition()) || chronologyDateDefinitions(loc).length > 0;
  }
  function hasCalendarEditorSection() {
    return loc.selected?.entity_type === "daena.timeline:calendar" && Boolean(projectInfo);
  }
  function hasDetailsSection() {
    return propertyDefinitions().length > 0 || hasChronologySection() || hasCalendarEditorSection();
  }
  function relationshipLinkCount() {
    return otherRelationshipDefinitions().reduce(
      (total, definition) => total + selectedRelationshipIds(definition, loc).length,
      0,
    );
  }
  function entityFieldsTabs(): EntityFieldsTab[] {
    const labels = $messages.inspector;
    const tabs: EntityFieldsTab[] = [];
    if (otherRelationshipDefinitions().length) {
      tabs.push({ id: "relationships", label: labels.relationships, count: relationshipLinkCount() });
    }
    if (
      loc.selected &&
      (canEditLoreProfile(loc.selected.entity_type) || isTimelineEventEntity(loc.selected.entity_type))
    ) {
      tabs.push({ id: "profile", label: labels.profile });
    }
    tabs.push({ id: "assets", label: labels.assets, count: loc.assets.length });
    if (mapsEnabled())
      tabs.push({
        id: "maps",
        label: labels.maps,
        count: loc.mapLocations.filter((location) => location.resolution !== "unresolved").length,
      });
    tabs.push({
      id: "backlinks",
      label: labels.backlinks,
      count: loc.documentBacklinks ? backlinkRelationships().length + loc.documentBacklinks.length : undefined,
    });
    return tabs;
  }
  function openFieldsDialog(tab?: EntityFieldsTabId) {
    const tabs = entityFieldsTabs();
    const next = tab && tabs.some((candidate) => candidate.id === tab) ? tab : (tabs[0]?.id ?? "relationships");
    loc.fieldsDialogTab = next;
    loc.fieldsDialogOpen = true;
  }
  function backlinkRelationships() {
    if (!loc.selected) return [];
    const covered = coveredRelationshipIds(loc.selected.id, loc.relationships, otherRelationshipDefinitions());
    return loc.relationships.filter(
      (relationship) => relationship.target_id === loc.selected!.id && !covered.has(relationship.id),
    );
  }
  function relationshipSourceName(relationship: Relationship) {
    return referenceLabel(loc.referenceEntities, relationship.source_id);
  }
  function definitionForRelationship(relationship: Relationship): FieldDefinition | null {
    const manifests = modules.filter((module) => module.enabled).map((module) => module as unknown as ModuleManifest);
    if (manifests.length === 0) {
      const fallback = manifestForWorkspaceSection(loc.section);
      if (fallback) manifests.push(fallback);
    }
    for (const manifest of manifests) {
      for (const schema of manifest.schemas ?? []) {
        const definition = schema.fields.find(
          (field) =>
            field.type === "relationship" &&
            field.relationshipType === relationship.relationship_type &&
            field.metadataFields !== undefined,
        );
        if (definition) return definition;
      }
    }
    return null;
  }
  function relationshipOtherId(definition: FieldDefinition, relationship: Relationship) {
    return counterpartId(loc.selected?.id ?? "", relationship, definition) ?? relationship.target_id;
  }
  function relationshipTargetName(relationship: Relationship, definition?: FieldDefinition) {
    const id = definition && loc.selected ? relationshipOtherId(definition, relationship) : relationship.target_id;
    return referenceLabel(loc.referenceEntities, id);
  }
  function openRelationshipMetadata(relationship: Relationship) {
    loc.metadataDialog = { relationship, definition: definitionForRelationship(relationship) };
  }
  async function confirmRemoveRelationship(definition: FieldDefinition, relationship: Relationship) {
    const target = relationshipTargetName(relationship, definition);
    const owner = loc.selected;
    if (!owner) return;
    if (
      !(await confirmDialog({
        title: $ui("Unlink {0}?", target),
        message: $ui("This removes the link between {0} and {1}. Both entries will remain.", owner.name, target),
        confirmLabel: $ui("Unlink"),
        danger: true,
      }))
    )
      return;
    if (owner.id !== loc.selected?.id) return;
    const otherId = relationshipOtherId(definition, relationship);
    await loc.updateRelationshipField(
      definition,
      selectedRelationshipIds(definition, loc).filter((id) => id !== otherId),
    );
  }

  return {
    navigation: {
      recordShellDeparture: (location: ShellLocation) => recordShellDeparture(location, loc),
      openTreePerson: (id: string) => openTreePerson(id, loc),
      shellLocationAvailable,
      navigateShellHistory: (direction: "back" | "forward") => navigateShellHistory(direction, loc),
      openInNewTab,
      openProjectCenterTab,
      openEntityWithIntent: (entity: Entity, intent: OpenIntent) => openEntityWithIntent(entity, intent, loc),
      openFocusedCreate,
      openNewManuscriptInSelected,
      openNewPerson,
      openNewHouse,
      openContextualCreate,
      toggleCreateForm,
      openHouseTree: (entity: Entity) => openHouseTree(entity, loc),
    },
    webviews: {
      beginPooledWritingMount: beginPooledMount,
      prepareUnpooledMount,
      writingMounted,
      focusWritingDetails: () => void focusActiveGroupPanel("details"),
      languageMountState,
      beginPooledLanguageMount,
      languageMounted,
    },
    inspector: {
      selectedCalendarId,
      definitionForDateField,
      worldCalendars,
      emptyInspectorDefinitions: () => emptyInspectorDefinitions(loc),
      suggestionDisplayValue,
      searchEntitiesPaged,
      resolveSelectedEntities,
      unlinkMapLocation: (location: MapLocation) => unlinkMapLocation(location, loc),
      editMapLocation: (location: MapLocation) => editMapLocation(location, loc),
      rebindMapLocation: (location: MapLocation) => rebindMapLocation(location, loc),
      selectedRelationshipIds: (definition: FieldDefinition) => selectedRelationshipIds(definition, loc),
      eraRelationshipDefinition,
      chronologyDateDefinitions: () => chronologyDateDefinitions(loc),
      propertyDefinitions,
      otherRelationshipDefinitions,
      groupedInspectorRelationships,
      relationshipGroupLinkCount,
      hasChronologySection,
      hasCalendarEditorSection,
      hasDetailsSection,
      entityFieldsTabs,
      openFieldsDialog,
      backlinkRelationships,
      relationshipSourceName,
      definitionForRelationship,
      fieldLabel,
      relationshipOtherId,
      relationshipTargetName,
      relationshipMetadataSummary,
      openRelationshipMetadata,
      confirmRemoveRelationship,
      createRelationshipTarget,
      relationshipRowTitle,
      loreProfileOwnerTypes,
      loreProfileEntityTypeOptions,
      canEditLoreProfile,
      isTimelineEventEntity,
      syncCalendarCacheState,
    },
    schema: {
      schemaOverlayCandidates,
      managedSchemaPlugins,
      schemaReferenceEntityTypes,
      setSchemaEditorDirty,
      schemaEntityCountForType,
      reassignSchemaEntities,
      selectSchemaPlugin,
      previewModuleSchemaOverlay,
      saveModuleSchemaOverlay,
      reloadCurrentSchema,
      fetchCurrentSchema,
      adoptSchemaRevision,
    },
    aiActions: {
      updateAiSetting,
      saveAiPromptTemplates,
      updateAiImageSetting,
      saveConnection,
      selectConnection,
      keyChanged,
      setProjectAiEnabled,
      setRemoteConsent,
      connectAiProvider,
      refreshAiIndexStatus,
      rebuildAiIndex,
      cancelAiIndex,
    },
    extensionActions: {
      catalogRefresh,
      rememberTrigger: (button: HTMLButtonElement) => {
        extensionTrigger = button;
      },
      installFromPicker,
      retryAdmin: reloadExtensionState,
      refreshPluginRegistry,
      installFromCatalog,
      previewUpgrade,
      confirmRollback,
      confirmUninstall,
      retryPlugin,
      openDeleteData,
      togglePluginEnabled,
      reviewPluginCapabilities,
    },
    administration: {
      closeAdministrationTab: () => closeAdministrationTab(loc),
      beforeVisibleSettingsNavigate: (next: SettingsSection | null) => beforeVisibleSettingsNavigate(next, loc),
      beforeVisibleProjectNavigate: (next: ProjectSection | null) => beforeVisibleProjectNavigate(next, loc),
      removeRecentProject,
      themePackChoices,
      updateThemePreference,
      updateProjectThemePack,
      updateThemePack,
      updateUpdateChannelPreference,
      handleArchiveChanged,
      openExternalImport,
      seedExample,
      exploreEldermere,
      rebuildSearchIndex,
      importPortableCheckpoint,
      flushSnapshotDrafts: () => locations.flushDrafts(),
      createPortableBackup,
      exportMarkdownProject,
      createRecoveryBackup,
      restoreRecoveryBackup,
      restoreRecoveryCopy: project.restoreRecoveryCopy,
      openRecoveredProject: openRecentProject,
    },
    entityActions: {
      openEntityEditDialog: (target: Entity | null = loc.selected) => openEntityEditDialog(target, loc),
      archiveEntity: (target: Entity, options?: Parameters<typeof archiveEntity>[1]) =>
        archiveEntity(target, options, loc),
      archiveSelected: () => archiveSelected(loc),
      reloadEntityEditFromServer,
      upsertEntityInCache,
      refreshAfterEntityMutation,
      cacheCreatedMap,
    },
    workspace: {
      activeModuleId: () => workspaceModuleId(loc.section),
      activeManifest: () => manifestForWorkspaceSection(loc.section),
      definitions: () => definitions(loc),
      enabledServices,
      showToast,
      manifestForWorkspaceSection,
      workspaceViewNavItems: () => workspaceViewNavItems(loc),
      enabledWorkspaceSections,
      iconForEntityType,
      workspaceEntityCount,
      recentlyUpdatedEntities,
      homeCreation,
      openEntryLabel,
      contextFor,
      workbenchSupportsInspector: () => workbenchSupportsInspector(loc),
      workspaceGridStyle: () => workspaceGridStyle(loc),
      sectionEntityTypes: () => sectionEntityTypes(loc),
      collectionResult: () => collectionResult(loc),
      manuscriptStructureMode: () => manuscriptStructureMode(loc),
      collectionIsEmpty: () => collectionIsEmpty(loc),
      sectionLabel: () => sectionLabel(loc),
      createLabel: () => createLabel(loc),
      contextualTemplateLabel: () => contextualTemplateLabel(loc),
      contextualNameOnly: () => {
        const option = defaultCreateOption(createOptions(), loc);
        return !!option && !option.template.requiredFields?.length;
      },
      canLinkPersonFromWriting,
      entityTypeLabel,
      isMac,
      activeCollectionTab: () => activeCollectionTab(loc.section, loc),
    },
  };
}
const panels = $derived(shellTabs.groups.map((group) => ({ group, store: locations.get(group.id) })));
let mainWidth = $state(0);
const hasSide = $derived(panels.length === 2);
const splitAt = $derived(hasSide && !writingFullscreenShown ? splitPosition(mainWidth, shellTabs.splitRatio) : null);
const folded = $derived(hasSide && splitAt === null);
watchTabStripLayout(
  () => folded,
  () => activeTab(shellTabs).id,
  () => {
    popoverGroup = null;
  },
);
// Language can ask for confirmation from the folded pane during close or a side open.
// Temporarily reveal it without changing the navigation owner or persisted focus.
const foldedStore = $derived(locations.all().find((store) => store.languageLeavePending) ?? loc);
const otherGroup = $derived(shellTabs.groups.find((group) => group.id !== shellTabs.activeGroupId));
let splitDrop = $state<TabDropTarget>(null);

function observeMain(node: HTMLElement) {
  mainWidth = node.getBoundingClientRect().width;
  let frame = 0;
  const observer = new ResizeObserver(([entry]) => {
    // Folding can also change the main column height. Apply the new width
    // outside the observer delivery cycle so it can settle before measuring again.
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      mainWidth = entry.contentRect.width;
    });
  });
  observer.observe(node);
  return () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
  };
}
function resizeSplit(delta: number) {
  if (splitAt === null || shellNavigationBusy) return;
  const width = splitPosition(mainWidth, (splitAt + delta) / mainWidth);
  if (width !== null) publishTabs(setSplitRatio(shellTabs, width / mainWidth));
}
function focusShellGroup(id: string) {
  if (shellNavigationBusy || shellTabs.activeGroupId === id) return;
  publishTabs(focusGroup(shellTabs, id, Date.now()));
}
async function runGroupShortcut(shortcut: "tab-move-to-side" | "tab-focus-left" | "tab-focus-right") {
  if (shellNavigationBusy) return;
  if (shortcut === "tab-move-to-side") {
    const id = activeTab(shellTabs).id;
    if (!(await moveToSide(id)) || activeTab(shellTabs).id !== id) return;
  } else {
    // A collapse and re-split can put the group named "right" on the left.
    const target = shellTabs.groups[shortcut === "tab-focus-left" ? 0 : 1];
    if (!hasSide || !target) return;
    const pane = document.getElementById(panelId(target));
    if (target.id === shellTabs.activeGroupId && pane && hasPaneControlFocus(pane, document.activeElement)) return;
    dismissTransientMenus();
    focusShellGroup(target.id);
  }
  await focusActiveGroupPanel();
}

// Native Writing and the shell have separate focus chains. Transfer focus to the
// temporary pane only while it still belongs to the load that opened it.
async function focusWritingInspector(store: LocationStore, token: string) {
  const current = () =>
    !modalOverlayOpen &&
    focusedLocation() === store &&
    store.writingLoad?.token === token &&
    store.openPanel === "inspector";
  await tick();
  if (!current()) return;
  try {
    await project.focusTabGroup(undefined, Date.now());
    if (current()) store.inspectorPaneElement?.focus();
  } catch (cause) {
    if (current()) error = friendlyError(cause);
  }
}

async function focusActiveGroupPanel(control?: "details") {
  const group = activeGroup(shellTabs);
  const store = focusedLocation();
  const now = Date.now();
  // Wait for a folded destination to lose inert. Its native child can
  // finish mounting much later, so retain its identity through the reveal.
  await tick();
  const panel = document.getElementById(panelId(group));
  const current = () =>
    !shellNavigationBusy &&
    !modalOverlayOpen &&
    focusedLocation() === store &&
    shellTabs.activeGroupId === group.id &&
    activeTab(shellTabs).id === group.activeTabId;
  if (!panel || !current()) return;
  panel.focus({ preventScroll: true });
  const target = shownWebviewFor(store);
  webviewFocus.groupShortcut(now, {
    target,
    current: () => {
      if (!current() || document.activeElement !== panel) return false;
      const shown = shownWebviewFor(store);
      return target ? !!shown && sameWebviewInstance(target, shown) : !shown;
    },
    apply: (requestedAt) => project.focusTabGroup(webviewVisibleFor(store) ? target : undefined, requestedAt),
    onFocused: () => {
      if (target?.pluginId === WRITING_PLUGIN_ID) {
        void store.postWritingMessage({ type: "writing.focus", target: control }, target.instanceId);
      }
    },
    onError: (cause) => {
      error = friendlyError(cause);
    },
  });
}

function moveToSide(id: string) {
  return applyTabsChange((state) => {
    const source = findTab(state, id)?.group;
    const other = state.groups.find((group) => group !== source);
    return moveTabToGroup(state, id, other?.id ?? "new-right", Date.now());
  });
}
function panelId(group: ShellTabGroup) {
  return "shell-tabpanel-" + group.id;
}
</script>

<svelte:head><title>{$ui("Daena Archive")}</title><link rel="icon" href={logoUrl} /></svelte:head>

<main
  class="studio-shell"
  class:writing-fullscreen={writingFullscreenShown}
  inert={finalizingClose || closingWebviews || entityEditDialog !== null}
  aria-label={$ui("Daena Archive")}>
  {#if projectTransitionBusy}
    <div class="project-transition-backdrop" role="status" aria-live="polite" aria-busy="true">
      <div class="project-transition-card">
        <span class="project-transition-spinner" aria-hidden="true"></span>
        <strong>{projectTransitionMessage}</strong>
        {#if !appUpdates.installing}<small
            >{projectTransitionClosing
              ? $messages.projectSwitcher.returningToLauncher
              : $messages.projectSwitcher.projectWillBeReady}</small
          >{/if}
      </div>
    </div>
  {/if}
  <AppSidebar
    {ready}
    isMac={isMac()}
    collapsed={railCollapsed || compactWindow.current}
    projectMenuOpen={showProjectMenu}
    projectName={projectInfo?.name ?? $messages.workspace.localProject}
    {recentProjects}
    workspaces={workspaceNavigationItems().map((item) => ({
      key: item.key,
      section: item.section,
      title: item.title,
      beta: item.beta,
      active: navigationActive(item),
    }))}
    tools={pluginViews().map((item) => ({
      key: item.key,
      title: pluginViewLabel(item),
      ariaLabel: $ui("Open {0}", pluginViewLabel(item)),
      active: navigationActive(item),
    }))}
    homeActive={loc.projectHomeOpen && !loc.showSettings}
    createOpen={showCreateForm}
    projectCenterActive={loc.showSettings && loc.settingsSurface === "project"}
    settingsActive={loc.showSettings && loc.settingsSurface === "application"}
    updateNotice={appUpdates.notice}
    onOpenUpdates={openAppUpdates}
    onDismissUpdate={() => appUpdates.dismiss()}
    version={displayVersion}
    onCreateProject={createProjectDirectory}
    onOpenProject={openProjectDirectory}
    onOpenRecent={(root) => void openRecentProject(root)}
    onRemoveRecent={removeRecentProject}
    onProjectMenuChange={(open) => (showProjectMenu = open)}
    onOpenProjectCenter={(intent) => void openAdministrationFromRail("project", intent)}
    onCloseProject={closeProject}
    onOpenHome={openHomeWithIntent}
    onCreate={toggleCreateForm}
    onOpenWorkspace={openSidebarNavigationItem}
    onOpenTool={openSidebarNavigationItem}
    onOpenSettings={(intent) => void openAdministrationFromRail("settings", intent)}
    onCollapsedChange={updateRailCollapsed}
    bind:menuOpen={railMenuOpen} />

  <div
    class:sandbox-active={Boolean(loc.sandboxView)}
    class:map-surface-open={loc.mapSurfaceOpen}
    class:language-surface={languagePaneShown}
    class:writing-surface={loc.writingSurface}
    class:split={splitAt !== null}
    {@attach observeMain}
    class="app-main">
    {#snippet tabIcon(icon: TabIcon)}
      {#if icon.kind === "home"}
        <Home size={15} strokeWidth={1.8} aria-hidden="true" />
      {:else if icon.kind === "settings"}
        <Settings size={15} strokeWidth={1.8} aria-hidden="true" />
      {:else if icon.kind === "project"}
        <Boxes size={15} strokeWidth={1.8} aria-hidden="true" />
      {:else if icon.kind === "section"}
        {@const SectionIcon = workspaceIcon(icon.section)}
        <SectionIcon size={15} strokeWidth={1.8} aria-hidden="true" />
      {:else if icon.kind === "plugin"}
        <Puzzle size={15} strokeWidth={1.8} aria-hidden="true" />
      {:else if icon.kind === "entity"}
        {@const presentation = iconForEntityType(icon.entityType)}
        <EntityGlyph
          icon={presentation.icon}
          iconColor={presentation.iconColor}
          pluginId={presentation.pluginId}
          size={15}
          box={16} />
      {/if}
    {/snippet}
    {#snippet groupStrip(group: ShellTabGroup)}
      {@const peer = shellTabs.groups.find((candidate) => candidate.id !== group.id)}
      {@const focused = group.id === shellTabs.activeGroupId}
      {@const presentation = currentTabPresentation(locations.get(group.id))}
      <div class="strip-slot" class:drop={splitDrop === "other" && !focused}>
        <TabStrip
          tabs={group.tabs.map((tab) => {
            if (tab.id === group.activeTabId) return { id: tab.id, ...presentation, active: true, pinned: tab.pinned };
            return { id: tab.id, ...inactiveTabPresentation(tab), active: false, pinned: tab.pinned };
          })}
          panelId={panelId(group)}
          busy={shellNavigationBusy}
          canReopen={locations.canReopen(group)}
          bind:popoverOpen={
            () => popoverGroup === group.id,
            (open) => {
              if (open || popoverGroup === group.id) popoverGroup = open ? group.id : null;
            }
          }
          peerTabCount={peer?.tabs.length ?? 0}
          {focused}
          onFocusGroup={() => focusShellGroup(group.id)}
          onMoveToSide={moveToSide}
          canCloseSide={Boolean(peer?.tabs.some((tab) => !tab.pinned))}
          onCloseSide={() => peer && void closeAllShellTabs(peer.activeTabId)}
          onDragTarget={(target) => (splitDrop = target)}
          onActivate={(id) => void switchToTab(id)}
          onClose={(id) => void closeShellTab(id)}
          onNew={() => {
            focusShellGroup(group.id);
            void openInNewTab(loc.openProjectHome, { position: "end", dedupe: false });
          }}
          canDuplicate={(id) => {
            const location =
              id === group.activeTabId
                ? locations.get(group.id).currentShellLocation()
                : group.tabs.find((tab) => tab.id === id)?.location;
            return !!location && shellLocationAvailable(location) && canDuplicateTab(location, group.tabs.length);
          }}
          onDuplicate={(id) => void duplicateShellTab(id)}
          onPin={(id, pinned) => void pinShellTab(id, pinned)}
          onMove={(id, toIndex) => void moveShellTab(id, toIndex)}
          onCloseOthers={(id) => void closeOtherShellTabs(id)}
          onCloseToRight={(id) => void closeShellTabsToRight(id)}
          onCloseAll={(id) => void closeAllShellTabs(id)}
          onReopen={() => void reopenShellTab()}
          icon={tabIcon} />
      </div>
    {/snippet}
    {#snippet shellTabsStrip()}{@render groupStrip(folded ? activeGroup(shellTabs) : shellTabs.groups[0])}{/snippet}
    {#snippet rightTabsStrip()}{#if shellTabs.groups[1]}{@render groupStrip(shellTabs.groups[1])}{/if}{/snippet}
    {#snippet projectStatusControl()}
      {@const items = statusCenterItems()}
      {@const indicator = statusCenterIndicator(items)}
      <StatusCenter
        bind:open={statusCenterOpen}
        summary={indicator.summary}
        tone={indicator.tone}
        {items}
        onOpenChange={(open) => open && void refreshProjectStatus()}
        onRefresh={refreshProjectStatus} />
    {/snippet}
    <GlobalToolbar
      {ready}
      tabs={shellTabsStrip}
      otherTabs={rightTabsStrip}
      {splitAt}
      foldedCount={folded ? otherGroup?.tabs.length : 0}
      onSwitchGroup={() => otherGroup && focusShellGroup(otherGroup.id)}
      quickOpenShortcut={quickOpenShortcutLabel()}
      navigationBusy={shellNavigationBusy}
      canGoBack={shellNavigationHistory.back.length > 0}
      canGoForward={shellNavigationHistory.forward.length > 0}
      onQuickOpen={openQuickOpen}
      onBack={() => void navigateShellHistory("back")}
      onForward={() => void navigateShellHistory("forward")}
      status={projectStatusControl} />
    {#if quickOpenOpen}<QuickOpen
        query={globalQuery}
        items={quickOpenItems()}
        loading={quickOpenSearchLoading}
        onQueryChange={(query) => (globalQuery = query)}
        isMac={isMac()}
        onSelect={(item, intent) => void selectQuickOpenItem(item, intent)}
        onClose={closeQuickOpen} />{/if}
    {#if showCreateForm}{@const createOption = selectedCreateOption()}
      <div class="modal-backdrop">
        <div
          bind:this={createDialogElement}
          inert={showDiscardPrompt}
          class="dialog create-dialog"
          class:picker={createDialogView === "templates"}
          role="dialog"
          aria-modal="true"
          aria-labelledby="create-dialog-title"
          tabindex="-1"
          onkeydown={(event) => trapModalTab(event, createDialogElement)}>
          {#if projectDiagnostics.length}
            <div class="create-warning" role="alert">
              {$ui("Creation is paused. Review the portable files before creating this entry.")}
              <button
                type="button"
                class="quiet-button"
                disabled={createBusy || projectTransitionBusy}
                onclick={() => void reviewDuringCreation()}>{$ui("Review portable files")}</button>
            </div>
          {/if}
          <div class="create-dialog-heading">
            {#if createDialogView === "templates"}
              <h2 id="create-dialog-title">{$ui("New entry")}</h2>
            {:else}
              <button type="button" class="create-dialog-back" disabled={createBusy} onclick={returnToCreationMenu}>
                <ChevronLeft size={14} strokeWidth={2} aria-hidden="true" />
                {$ui("All templates")}
              </button>
            {/if}
            <button
              type="button"
              class="new-form-close"
              aria-label={$ui("Close create dialog")}
              disabled={createBusy}
              onclick={closeCreateForm}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
          </div>
          {#if createDialogView === "templates"}
            <TemplateGallery
              groups={createGroups()}
              bind:query={templateQuery}
              returnTo={returnToTemplate}
              onChoose={(key) => openFocusedCreate(key)} />
          {:else if createOption}
            {@const label = templateActionName(createOption)}
            {@const optionalFields = optionalCreateFields(createOption)}
            {@const hasNote = createOption.template.document !== undefined}
            {@const invalidName = !!name && !name.trim()}
            {@const fieldProblem =
              populationError(createOption.template.entityType, createFieldValues.population) ||
              chronologyRangeError(createFieldValues, calendarDefinitions)}
            {@const parentId =
              isManuscriptType(createOption.template.entityType) && createRelationshipValues("parent")[0]}
            <form class="create-dialog-form" onsubmit={createEntity}>
              <section class="create-form-panel">
                <h2 id="create-dialog-title">{$messages.workspace.newNamed(label)}</h2>
                {#if parentId}
                  <div class="create-parent">
                    <strong
                      >{$ui(
                        "Inside {0}",
                        entities.find((entry) => entry.id === parentId)?.name ?? $ui("Manuscript"),
                      )}</strong>
                    <button
                      type="button"
                      class="quiet-button"
                      onclick={async () => {
                        createMoreDetailsOpen = true;
                        await tick();
                        document.querySelector<HTMLElement>('.create-dialog [data-field-key="parent"] input')?.focus();
                      }}>{$ui("Change")}</button>
                    <button
                      type="button"
                      class="quiet-button"
                      onclick={() => setCreateRelationshipValues("parent", [])}>
                      {$ui("Remove parent")}
                    </button>
                  </div>
                {/if}
                <label class="create-input-field" for="new-entity">
                  <span>{$ui("Name")}</span>
                  <input
                    id="new-entity"
                    class="control-field"
                    required
                    bind:value={name}
                    aria-invalid={invalidName}
                    aria-describedby={invalidName ? "create-name-error" : undefined}
                    placeholder={createOption.key === "daena.lore:person" ? $ui("e.g. Iona Reed") : undefined}
                    autocomplete="off" />
                </label>
                {#if invalidName}
                  <p id="create-name-error" role="alert">{$ui("Name is required.")}</p>
                {/if}
                {#snippet createFieldControl(item: CreateField)}
                  <SchemaFieldInput
                    field={item.field}
                    pluginId={createOption.module.id}
                    min={createOption.template.entityType === "daena.lore:place" && item.field.key === "population"
                      ? 0
                      : undefined}
                    required={item.required}
                    idPrefix="create"
                    class="create-input-field"
                    value={createFieldValues[item.field.key]}
                    search={searchEntitiesPaged(item.field)}
                    resolveSelected={resolveSelectedEntities}
                    calendars={worldCalendars() as any}
                    calendar={createCalendarDefinition(item.field.key)}
                    selectedCalendarId={calendarIdForStoredDate(
                      createDateForField(item.field.key),
                      createDateCalendarByField[item.field.key],
                    )}
                    onChange={(next) => {
                      if (item.field.type === "relationship") {
                        setCreateRelationshipValues(
                          item.field.key,
                          Array.isArray(next) ? next.filter((id): id is string => typeof id === "string") : [],
                        );
                        return;
                      }
                      setCreateField(item.field.key, next);
                    }}
                    onClearDate={() => clearCreateDateField(item.field.key)}
                    onSelectCalendar={(id) => setCreateDateCalendar(item.field.key, id)} />
                {/snippet}
                {#each chronologyCreateFields(createOption) as item}
                  {@render createFieldControl(item)}
                {/each}
                {#each createChronologyWarnings() as warning}
                  <p class="chronology-warning" role="status">{warning}</p>
                {/each}
                {#each requiredCreateFields(createOption) as item}
                  {@render createFieldControl(item)}
                {/each}
                {#if optionalFields.length || hasNote}
                  <button
                    class="create-more-details-toggle"
                    type="button"
                    aria-expanded={createMoreDetailsOpen}
                    aria-controls={createMoreDetailsOpen ? "create-more-details" : undefined}
                    aria-describedby={optionalFields.length && !createMoreDetailsOpen ? "create-field-hint" : undefined}
                    onclick={() => (createMoreDetailsOpen = !createMoreDetailsOpen)}>
                    <ChevronRight size={16} strokeWidth={1.8} aria-hidden="true" />
                    <strong>{$ui("More details")}</strong>
                    <small>
                      {#if hasNote}
                        {optionalFields.length === 0
                          ? $ui("Opening note")
                          : optionalFields.length === 1
                            ? $ui("Optional field and opening note")
                            : $ui("{0} optional fields and an opening note", optionalFields.length)}
                      {:else}
                        {optionalFields.length === 1
                          ? $ui("{0} optional field", 1)
                          : $ui("{0} optional fields", optionalFields.length)}
                      {/if}
                    </small>
                  </button>
                  {#if createMoreDetailsOpen}
                    <div id="create-more-details">
                      {#each optionalFields as item}
                        {@render createFieldControl(item)}
                      {/each}
                      {#if hasNote}
                        <label class="create-input-field" for="create-document">
                          <span>{$ui("Opening note")}</span>
                          <textarea
                            id="create-document"
                            class="control-field"
                            rows="5"
                            bind:value={createDocumentBody}
                            placeholder={$ui("Add a first note (optional)")}></textarea>
                        </label>
                      {/if}
                    </div>
                  {:else if optionalFields.length}
                    <p id="create-field-hint">{optionalFieldHint(createOption, optionalFields)}</p>
                  {/if}
                {/if}
              </section>
              {#if reversedDateRange(createFieldValues.birth, createFieldValues.death)}
                <p role="alert" class="create-warning">
                  {$ui("Death is earlier than birth. Check these dates unless this is intentional.")}
                </p>
              {/if}
              {#if creationError}<p role="alert" class="create-warning">{creationError}</p>{/if}
              <div class="create-dialog-actions">
                {#if fieldProblem}
                  <p role="alert" class="create-field-warning">{$ui(fieldProblem)}</p>
                {/if}
                <button type="button" class="quiet-button" disabled={createBusy} onclick={closeCreateForm}>
                  {$ui("Cancel")}
                </button>
                <button
                  class="primary-button"
                  type="submit"
                  disabled={createBusy ||
                    !name.trim() ||
                    !createOption ||
                    projectDiagnostics.length > 0 ||
                    missingRequiredValues(createOption) ||
                    !!fieldProblem}>
                  {createBusy ? $ui("Creating…") : $ui("Create {0}", label)}
                </button>
              </div>
            </form>
          {/if}
        </div>
      </div>
    {/if}
    {#if showDiscardPrompt}
      <div class="discard-backdrop">
        <div
          bind:this={discardDialog}
          class="discard-dialog"
          role="alertdialog"
          aria-modal="true"
          aria-labelledby="discard-create-title"
          aria-describedby="discard-create-body"
          tabindex="-1"
          onkeydown={(event) => trapModalTab(event, discardDialog)}>
          <h2 id="discard-create-title">{$ui("Discard this creation?")}</h2>
          <p id="discard-create-body">
            {$ui("Your entered values will be cleared. Cancel to return without losing them.")}
          </p>
          <div class="discard-actions">
            <button type="button" class="quiet-button" onclick={keepCreateEditing}>{$ui("Cancel")}</button>
            <button type="button" class="danger-button" onclick={discardCreateValues}>{$ui("Discard")}</button>
          </div>
        </div>
      </div>
    {/if}
    {#if installReview}
      {@const review = installReview.review}
      <ExtensionDialog
        trigger={extensionTrigger}
        title={$ui(
          "Do you trust the publisher of {0}?",
          $manifestText(review.pluginId, "module", review.pluginId, review.name),
        )}
        intro={$ui("{0} · Version {1}", review.publisher, review.version)}
        busy={!!installing}
        cancel={closeInstallReview}
        confirm={confirmReviewedInstall}
        confirmLabel={review.signed ? $ui("Install extension") : $ui("Install unsigned extension")}>
        <p class="warning">
          <strong>{$ui("Only install extensions from publishers you trust.")}</strong>
          {#if review.trustStatus === "trusted-publisher"}
            {$ui("Daena verified the signature with the publisher’s registered key. This does not guarantee safety.")}
          {:else if review.signed}
            {$ui(
              "The signature is valid, but Daena doesn’t recognize the key and cannot confirm who signed this package.",
            )}
          {:else}
            {$ui("This package is unsigned. Daena cannot verify the publisher.")}
          {/if}
        </p>
        {#if review.hasCode}
          <p>
            {$ui(
              "Daena runs extension code in isolation. It has no direct access to your files, system commands or the internet. Daena checks requests against the permissions you grant for each project.",
            )}
          </p>
        {:else}
          <p>{$ui("This package contains data only. It has no executable extension code.")}</p>
        {/if}
        {#if review.content.length}
          <p>
            {$ui("Enabling it in a project adds {0}.", new Intl.ListFormat($displayLanguage).format(review.content))}
          </p>
        {/if}
        {#if review.themes.length}
          <p>{$ui("Available themes · {0}. Choose a theme in Appearance to apply it.", review.themes.join(", "))}</p>
        {/if}
        {#if review.capabilities.length}
          <h3>{$ui("Requested access if enabled")}</h3>
          <ExtensionPermissions capabilities={review.capabilities} />
          <p>
            {review.capabilities.some((c) => /write|delete/.test(c))
              ? $ui(
                  "A bug or misuse of this access could expose private information on screen or change or erase data.",
                )
              : $ui("A bug or misuse of this access could expose private information on screen.")}
          </p>
        {:else}<p>{$ui("No project permissions requested.")}</p>{/if}
        <p>
          {$ui(
            "Installation adds this version to your profile. You choose separately whether to use it in this project.",
          )}
        </p>
        <details>
          <summary>{$ui("Package identity and digest")}</summary>
          <p>{review.pluginId}</p>
          {#if review.keyId}<p>{$ui("Signing key · {0}", review.keyId)}</p>{/if}
          <code>{review.digest}</code>
        </details>
      </ExtensionDialog>
    {/if}
    {#if upgradePreview}
      {@const preview = upgradePreview}
      {@const plan = preview.plan}
      {@const target = preview.entry.installedVersions.find((v) => v.version === preview.version)}
      {@const listing = registryCatalog.find((e) => matchesRelease(e, preview.entry.id, target))}
      <ExtensionDialog
        trigger={extensionTrigger}
        title={$ui("Update {0}?", $manifestText(preview.entry.id, "module", preview.entry.id, preview.entry.name))}
        intro={$ui(
          "{0} → {1} · {2} · {3}",
          plan.fromVersion,
          plan.toVersion,
          plan.target.publisher,
          plan.target.signed ? $ui("Signed") : $ui("Unsigned"),
        )}
        cancel={() => (upgradePreview = null)}
        confirm={confirmUpgrade}
        busy={upgradeBusy}
        error={extensionDialogError}
        confirmLabel={plan.consent.requiresRenewal ? $ui("Grant permissions and update") : $ui("Update extension")}>
        <h3>{$ui("Release notes")}</h3>
        <p>{listing?.releaseNotes || $ui("No release notes available.")}</p>
        {#if plan.consent.added.length}
          <h3>{$ui("New permissions")}</h3>
          <ExtensionPermissions capabilities={plan.consent.added} />
        {/if}
        {#if plan.consent.removed.length}
          <h3>{$ui("Removed permissions")}</h3>
          <ExtensionPermissions capabilities={plan.consent.removed} />
        {/if}
        {#if !plan.consent.added.length && !plan.consent.removed.length}<p>{$ui("No permission changes.")}</p>{/if}
        <h3>{$ui("Project data and rollback")}</h3>
        {#if plan.migrations.migrationIds.length}
          <p>{$ui("Data format {0} → {1}", plan.migrations.from, plan.migrations.to)}</p>
          <ul>
            {#each plan.migrations.migrationIds as id}<li>{id}</li>{/each}
          </ul>
          <p class="warning">
            {$ui("Daena backs up your data first. After migration, you cannot roll back the code alone.")}
          </p>
        {:else}
          <p>
            {$ui(
              "No migrations required. Keep the previous version installed to allow rollback. Rollback cannot undo edits.",
            )}
          </p>
        {/if}
      </ExtensionDialog>
    {/if}
    {#if confirmAction}
      <ExtensionDialog
        trigger={extensionTrigger}
        title={confirmAction.title}
        intro={confirmAction.message}
        cancel={() => (confirmAction = null)}
        confirm={runConfirm}
        busy={confirmBusy}
        error={extensionDialogError}
        confirmLabel={confirmAction.confirmLabel}
        danger={!!confirmAction.missingProjects}>
        {#if confirmAction.missingProjects?.length}
          <h3>{$ui("Missing project locations")}</h3>
          <p>
            {$ui(
              "These projects used this version. If a drive is disconnected, cancel and reconnect it first. If you moved or deleted the projects, you can forget these locations. You may need to reinstall this version later.",
            )}
          </p>
          <ul>
            {#each confirmAction.missingProjects as path}<li><code>{path}</code></li>{/each}
          </ul>
        {/if}
        {#if confirmAction.capabilities}
          <ExtensionPermissions
            capabilities={confirmAction.capabilities}
            granted={confirmAction.selectedCapabilities}
            busy={confirmBusy}
            toggle={toggleConfirmCapability} />
        {/if}
      </ExtensionDialog>
    {/if}
    {#if deleteTarget}
      <ExtensionDialog
        trigger={extensionTrigger}
        title={$ui("Delete {0} data?", $manifestText(deleteTarget.id, "module", deleteTarget.id, deleteTarget.name))}
        intro={$ui(
          "Daena creates a backup, then deletes this extension’s fields, records, assets and settings in this project. Local drafts are also deleted and are excluded from the backup. The extension stays installed.",
        )}
        cancel={() => (deleteTarget = null)}
        confirm={confirmDeleteData}
        busy={deleteBusy}
        error={extensionDialogError}
        disabled={deleteInput.trim() !== deleteTarget.id}
        danger
        confirmLabel={$ui("Delete project data")}>
        <label for="delete-extension-id">{$ui("Type {0} to confirm.", deleteTarget.id)}</label>
        <input id="delete-extension-id" type="text" bind:value={deleteInput} disabled={deleteBusy} />
      </ExtensionDialog>
    {/if}
    {#if deleteBackupPath}
      <ExtensionDialog
        trigger={extensionTrigger}
        title={$ui("Extension data deleted")}
        intro={$ui(
          "To recover this project as it was before deletion, go to Project → Data & recovery → Extension backups. The backup stays in this project.",
        )}
        cancel={() => (deleteBackupPath = "")}>
        <code>{deleteBackupPath}</code>
      </ExtensionDialog>
    {/if}
    <div
      class="group-content"
      class:split={splitAt !== null}
      class:drop={splitDrop === "new-right"}
      style:--content-width={mainWidth + "px"}
      style:--divider={splitAt !== null ? splitAt + "px" : undefined}>
      {#each panels as { group, store } (store)}
        {@const hidden = folded && store !== foldedStore}
        <div class="group-pane" class:folded={hidden} inert={hidden || store.webviewFrozen}>
          <LocationView
            loc={store}
            panelId={panelId(group)}
            activeTabId={group.activeTabId}
            focused={store === loc}
            onFocusGroup={() => focusShellGroup(group.id)}
            closingWebview={closingWebviews && !!shownWebviewFor(store)}
            webviewVisible={webviewVisibleFor(store)}
            {themePreference}
            {themePack}
            {projectThemePack}
            {appUpdates}
            {ready}
            bind:error
            shellNavigationHistory={groupActiveTab(group).history}
            shellNavigationBusy={shellNavigationBusy || hidden}
            {entities}
            {modules}
            {projectDiagnostics}
            {archivedCount}
            {moduleSchemaOverlay}
            {moduleSchemaPackage}
            {moduleSchemaBusy}
            {moduleSchemaMessage}
            {moduleSchemaMessageIsError}
            {moduleSchemaRevision}
            {moduleSchemaContentRevision}
            {moduleSchemaConflict}
            {schemaPluginId}
            {schemaPluginName}
            {displayVersion}
            {aiSettings}
            {aiPromptTemplates}
            {aiStatus}
            {aiModels}
            {aiStructuredModels}
            {aiModelsBusy}
            {aiModelsMessage}
            {aiIndexStatus}
            {aiIndexBusy}
            {aiIndexMessage}
            {adminPlugins}
            {missingPlugins}
            {adminBusy}
            {adminError}
            {pluginActionId}
            {installing}
            {extensionNotice}
            {catalogSource}
            {catalogSavedAt}
            {registryCatalog}
            {registryBusy}
            {registryError}
            {projectInfo}
            {aiProvider}
            bind:gitStatus
            {recentProjects}
            languagePaneShown={languageShownFor(store)}
            writingWebviewShown={writingShownFor(store)}
            workspaceViewNavShown={workspaceViewNavShown(store)}
            shownWebviewInstance={group.activeTabId}
            {...locationActions(store)} />
        </div>
      {/each}
      {#if splitAt !== null}
        <div class="group-divider">
          <PaneResizeHandle
            divider
            label={$ui("Resize tab groups")}
            value={splitAt}
            min={MIN_PANE_WIDTH}
            max={mainWidth - MIN_PANE_WIDTH}
            onResize={resizeSplit}
            onReset={() => publishTabs(setSplitRatio(shellTabs, 0.5))} />
        </div>
      {/if}
    </div>
    {#if error && !writingWebviewShown}<div
        class="toast"
        class:toast-left={shownWebviews.length > 0}
        role="alert"
        aria-live="assertive">
        {$nativeErrorText(error)}<button aria-label={$ui("Dismiss")} onclick={() => (error = "")}
          ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
      </div>{/if}
    {#if lifecycleToast}<div
        class="toast lifecycle-toast"
        onpointerenter={() => (lifecycleToastHovered = true)}
        onpointerleave={() => (lifecycleToastHovered = false)}
        onfocusin={() => (lifecycleToastFocused = true)}
        onfocusout={() => (lifecycleToastFocused = false)}
        class:toast-left={shownWebviews.length > 0}
        role="status"
        aria-live="polite">
        <span>{lifecycleToast.message}</span>
        {#if lifecycleToast.actionLabel && lifecycleToast.onAction}
          <button type="button" class="toast-action" onclick={() => lifecycleToast?.onAction?.()}
            >{lifecycleToast.actionLabel}</button>
        {/if}
        <button aria-label={$ui("Dismiss")} onclick={dismissLifecycleToast}
          ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
      </div>{/if}
  </div>
  {#if ready}
    <EntityHoverCard {entities} isMac={isMac()} onOpen={openHoveredEntity} />
    {#if !loc.projectHomeOpen && loc.section !== "maps" && (!collectionIsEmpty(loc) || !!loc.selected)}
      <button
        class="mobile-create-button"
        aria-label={$messages.workspace.newNamed(createLabel())}
        aria-expanded={showCreateForm}
        onclick={openContextualCreate}><Plus size={18} strokeWidth={1.8} aria-hidden="true" /></button>
    {/if}
  {/if}
</main>
{#if loc.metadataDialog}
  {@const dialog = loc.metadataDialog}
  <RelationshipMetadataDialog
    relationship={dialog.relationship}
    definition={dialog.definition}
    pluginId={manifestOwningRelationshipType(dialog.relationship.relationship_type, modules)?.id}
    {entities}
    {calendarDefinitions}
    onSave={(metadata) => saveRelationshipMetadata(dialog.relationship, metadata)}
    onClose={() => (loc.metadataDialog = null)} />
{/if}
{#if loc.assetDialog}
  <AssetDialog
    asset={loc.assetDialog}
    editable={canWriteAssets()}
    onSave={loc.handleAssetSave}
    onDelete={loc.handleAssetDelete}
    onReplace={loc.handleAssetReplace}
    onClose={() => (loc.assetDialog = null)} />
{/if}
{#if showExternalImport}
  <ExternalImportDialog
    {modules}
    {entities}
    onCommitted={async () => {
      loc.clearSelection();
      await loadEntities();
      await ensureCalendarCache(true);
    }}
    onClose={() => (showExternalImport = false)} />
{/if}
{#if entityEditDialog}
  <EntityIdentityDialog
    entityName={entityEditDialog.entity.name}
    bind:name={entityEditDialog.name}
    bind:entityType={entityEditDialog.entityType}
    originalType={entityEditDialog.entity.entity_type}
    typeGroups={groupedEditTypes()}
    typeLabel={entityTypeLabel}
    workspaceLabel={(type) => {
      const owner = sectionForEntityType(type);
      if (owner) return workspaceSectionLabel(owner, $messages.sections);
      return type ? "Other" : "Uncategorized";
    }}
    warning={editTypeWarning()}
    busy={entityEditDialog.busy || loc.entityMutation.busy}
    allowUncategorized={entityEditDialog.entity.entity_type == null}
    onSave={() => void saveEntityEditDialog()}
    onClose={closeEntityEditDialog}>
    {#snippet mutation()}
      {#if loc.entityMutation.phase === "conflict" || loc.entityMutation.phase === "failed" || loc.entityMutation.phase === "saving"}
        <MutationStatus
          snapshot={loc.entityMutation.snapshot}
          onRetry={() => void saveEntityEditDialog()}
          onReload={() => void reloadEntityEditFromServer()}
          onReviewDraft={() => loc.entityMutation.reset()} />
      {/if}
    {/snippet}
  </EntityIdentityDialog>
{/if}
{#if ready}
  <HostGuide
    guideId={LORE_GUIDE_ID}
    autoStart={!!loc.selected || (!loc.collectionLoading && loc.collectionPage.total > 0)}
    active={loc.section === "lore" && !loc.showSettings && !loc.projectHomeOpen}
    resumeToken={loc.selected?.id ?? ""}
    hintNonce={loc.loreGuideHint}
    stepsFor={(mode) =>
      loreGuideSteps({
        hasCollection: !collectionIsEmpty(),
        hasSelection: Boolean(loc.selected),
        view: loc.currentWorkspaceLocationView(),
        mode,
      })}
    onPrimary={handleLoreGuidePrimary} />
  <HostGuide
    guideId={TIMELINE_GUIDE_ID}
    autoStart={!!loc.selected || (!loc.collectionLoading && loc.collectionPage.total > 0)}
    active={loc.section === "timeline" && !loc.showSettings && !loc.projectHomeOpen}
    resumeToken={loc.selected?.id ?? ""}
    hintNonce={loc.timelineGuideHint}
    stepsFor={(mode) =>
      timelineGuideSteps({
        hasCollection: !collectionIsEmpty(),
        view: loc.currentWorkspaceLocationView(),
        mode,
      })}
    onPrimary={handleTimelineGuidePrimary} />
{/if}
<DialogHost />
{#if checkpointPrompt}
  <CheckpointReviewDialog review={checkpointPrompt.review} choose={checkpointPrompt.choose} />
{/if}

<style>
:global(*) {
  box-sizing: border-box;
}
:global(:root) {
  --rail-width: 220px;
  --rail-collapsed-width: 56px;
}
:global(body) {
  margin: 0;
  background: var(--canvas);
  color: var(--ink);
  font-family: var(--font-sans);
}
.studio-shell {
  /* The outer shell includes the rail. Each location measures its own available width. */
  container: workbench / inline-size;
  --shell-topbar-height: 44px;
  min-height: 100vh;
  display: flex;
}
.app-main {
  min-width: 0;
  flex: 1;
}
.strip-slot {
  min-width: 0;
  flex: 1;
}
.strip-slot.drop {
  outline: 2px solid var(--accent);
  border-radius: 7px;
}
.group-content,
.group-pane {
  display: contents;
}
.group-pane.folded {
  display: none;
}
.app-main.split {
  display: flex;
  flex-direction: column;
  height: 100vh;
  overflow: hidden;
}
.group-content.split {
  display: grid;
  flex: 1;
  min-height: 0;
  grid-template-columns: var(--divider) minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  position: relative;
}
.split > .group-pane {
  display: flex;
  flex-direction: column;
  min-width: 0;
  overflow: auto;
}
.group-divider {
  position: absolute;
  top: 0;
  bottom: 0;
  left: calc(var(--divider) - 5px);
  display: flex;
  z-index: 3;
  background: linear-gradient(to right, transparent 5px, var(--line-strong) 5px 6px, transparent 6px);
}
.group-content.drop::after {
  content: "";
  position: fixed;
  inset: var(--shell-topbar-height) 0 0 auto;
  width: calc(var(--content-width) / 2);
  z-index: 5;
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  box-shadow: inset 0 0 0 2px var(--accent);
  pointer-events: none;
}
.app-main.sandbox-active {
  display: flex;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
}
/* Language and Writing are native webviews, which the page cannot scroll under: their sections fill the
   viewport, and the collection list and the webview each scroll inside their own column.
   Every column runs flush to the window's bottom edge, with no bottom border or corners, so they read
   like other workspaces mid-scroll instead of stopping above a strip of bottom padding. */
.app-main.language-surface,
.app-main.writing-surface {
  display: flex;
  min-height: 0;
  height: 100vh;
  flex-direction: column;
  overflow: hidden;
}
/* Full screen: the shell's chrome steps aside, and the content column is the only pane left. */
.studio-shell.writing-fullscreen > :global(aside),
.studio-shell.writing-fullscreen :global(.topbar),
.studio-shell.writing-fullscreen :global(.workspace-heading),
.studio-shell.writing-fullscreen :global(.collection-panel),
.studio-shell.writing-fullscreen :global(.inspector-panel),
.studio-shell.writing-fullscreen :global(.pane-resize-handle) {
  display: none;
}
.app-main.map-surface-open {
  display: flex;
  min-height: 0;
  height: 100vh;
  flex-direction: column;
  overflow: hidden;
}
.chronology-warning {
  margin: 8px 0 0;
  color: var(--theme-warning-text, #55351f);
  font: var(--type-control);
}
/* Modal-only treatment: module groups stay flat with simple dividers so the
   dialog itself remains the single box. No nested cards. */
.project-transition-backdrop {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: grid;
  place-items: center;
  background: rgba(37, 37, 31, 0.34);
}
.project-transition-card {
  display: grid;
  justify-items: center;
  gap: 10px;
  min-width: 230px;
  padding: 24px 28px;
  border: 1px solid var(--theme-warning-border, #d8cdbd);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
  color: var(--ink);
  text-align: center;
}
.project-transition-card strong {
  font: 500 20px var(--font-display);
}
.project-transition-card small {
  color: var(--ink-soft);
  font-size: 11px;
}
.project-transition-spinner {
  width: 22px;
  height: 22px;
  border: 3px solid var(--theme-warning-border, #eadfce);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: project-transition-spin 0.8s linear infinite;
}
@keyframes project-transition-spin {
  to {
    transform: rotate(360deg);
  }
}
.toast {
  position: fixed;
  right: 24px;
  bottom: 24px;
  z-index: 60;
  display: flex;
  max-width: 430px;
  align-items: center;
  gap: 8px;
  padding: 13px 14px;
  border: 1px solid var(--theme-warning-border, #e5d4ba);
  border-radius: 9px;
  background: var(--warning-bg);
  box-shadow: var(--shadow-lg);
  color: var(--theme-warning-text, #765a39);
  font-size: 12px;
}
.lifecycle-toast {
  border-color: var(--success-line);
  background: var(--success-bg);
  color: var(--success);
}
/* While a plugin webview is drawn over the content column, toasts move to the rail side of the window. */
.toast.toast-left {
  right: auto;
  left: 24px;
}
.toast button {
  margin-left: 0;
  border: 0;
  background: none;
  color: inherit;
  cursor: pointer;
  font-size: 17px;
}
.toast .toast-action {
  margin-left: auto;
  min-height: 28px;
  padding: 0 10px;
  border: 1px solid currentColor;
  border-radius: 7px;
  font-size: 11px;
  font-weight: 650;
}
@media (max-width: 760px) and (height > 600px) {
  .studio-shell {
    display: block;
  }
  .toast {
    right: 12px;
    bottom: 12px;
    left: 12px;
  }
}
:global(.projection-bar) {
  min-height: 0;
  padding: 0;
  border: 0;
  background: transparent;
  box-shadow: none;
}
:global(.projection-graph),
:global(.timeline-projection) {
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}
:global(.projection-graph svg) {
  display: block;
  width: 100%;
  height: 230px;
  background: linear-gradient(135deg, var(--theme-warning-bg, #fbfaf5), var(--theme-warning-bg, #f5f1e8));
}
:global(.projection-edge) {
  stroke: var(--theme-warning-text, #c9b89f);
  stroke-width: 1.5;
}
:global(.projection-node) {
  fill: var(--surface);
  stroke: var(--accent);
  stroke-width: 2;
}
:global(.projection-node-label) {
  fill: var(--ink);
  font:
    600 11px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
:global(.projection-node-type) {
  fill: var(--ink-muted);
  font:
    9px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.new-form-close {
  border: 0;
  background: transparent;
  color: var(--ink-faint);
  font-size: 20px;
  line-height: 1;
  cursor: pointer;
}
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 20;
  display: grid;
  place-items: center;
  grid-template-columns: minmax(0, 1fr);
  padding: 16px;
  background: rgb(18 22 18 / 28%);
}
.dialog {
  width: min(440px, 100%);
  margin: 0;
  padding: 22px;
  border: 1px solid var(--line-strong);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.dialog .new-form-close {
  display: grid;
  place-items: center;
  flex: none;
  width: var(--control-min-height);
  height: var(--control-min-height);
  border-radius: var(--control-radius);
  background: var(--canvas);
  color: var(--secondary-ink);
}
.dialog .new-form-close:hover {
  background: var(--selection-bg);
  color: var(--ink);
}
:global(html) {
  background: var(--canvas);
}
:global(body) {
  min-width: 320px;
  text-rendering: optimizeLegibility;
}
:global(body.modal-open) {
  overflow: hidden;
}
.new-form-close {
  transition:
    background 0.16s ease,
    color 0.16s ease,
    opacity 0.16s ease,
    transform 0.16s ease;
}
.dialog {
  max-height: min(680px, calc(100vh - 32px));
  overflow-y: auto;
}

@media (max-width: 760px) {
  :global(body) {
    overflow-x: hidden;
  }

  .modal-backdrop {
    padding: 12px;
  }
  .dialog {
    padding: 18px;
    border-radius: 12px;
  }
  .toast {
    right: 12px;
    bottom: 12px;
    left: 12px;
    max-width: none;
  }
  /* Narrow windows have no uncovered column, so a webview-side toast sits under the toolbar instead. */
  .toast.toast-left {
    top: 12px;
    right: 12px;
    bottom: auto;
    left: 12px;
  }
}

.create-dialog {
  --form-inset: 28px;
  display: flex;
  flex-direction: column;
  width: min(492px, 100%);
  max-height: min(780px, calc(100vh - 32px));
  padding: 0;
  overflow: hidden;
}
.create-dialog-form {
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.create-parent {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  font: var(--type-control);
}
.create-parent strong {
  flex: 1 1 160px;
  overflow-wrap: anywhere;
}
.create-dialog-heading {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px var(--form-inset) 12px;
}
.create-dialog h2 {
  margin: 0;
  font: var(--type-subject);
  overflow-wrap: anywhere;
}
.create-dialog-back {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: var(--control-min-height);
  margin-inline-start: -4px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--link-ink);
  cursor: pointer;
  font: var(--type-control);
  font-weight: 600;
}
.create-dialog-back:hover {
  text-decoration: underline;
}
.create-dialog.picker {
  /* Filtering changes the result height. Keep the search field under the pointer. */
  --picker-inset: max(0px, (100vh - 620px) / 2);
  align-self: start;
  margin-top: var(--picker-inset);
  width: min(692px, 100%);
  max-height: min(780px, calc(100vh - 32px - var(--picker-inset)));
}
.picker .create-dialog-heading {
  padding: 24px 32px 18px;
}
.create-form-panel {
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 0 var(--form-inset) 20px;
}
.create-input-field {
  display: block;
  margin-top: 24px;
}
.create-input-field > span {
  display: block;
  margin-bottom: 6px;
  color: var(--ink);
  font: var(--type-row);
  font-weight: 600;
}
.create-input-field .control-field {
  min-height: max(44px, var(--control-min-height));
  padding-inline: 12px;
  background: var(--surface);
  font: var(--type-row);
}
.create-input-field .control-field:focus {
  border-color: var(--link-ink);
  outline: 1px solid var(--link-ink);
  outline-offset: 0;
}
.create-input-field .control-field[aria-invalid="true"] {
  border-color: var(--danger);
  outline-color: var(--danger);
}
.create-warning,
#create-name-error {
  margin: 4px 0 0;
  color: var(--danger);
  font: var(--type-control);
  overflow-wrap: anywhere;
}
.create-warning {
  max-height: 25vh;
  overflow-y: auto;
  padding: 8px var(--form-inset);
}
.create-more-details-toggle {
  display: grid;
  width: 100%;
  grid-template-columns: 16px auto minmax(0, 1fr);
  min-height: var(--control-min-height);
  align-items: center;
  gap: 8px;
  margin-top: 16px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink);
  text-align: start;
  font: var(--type-row);
  cursor: pointer;
}
.create-more-details-toggle:hover strong {
  text-decoration: underline;
}
.create-more-details-toggle[aria-expanded="true"] :global(svg) {
  transform: rotate(90deg);
}
.create-more-details-toggle small,
#create-field-hint {
  color: var(--secondary-ink);
  font: var(--type-control);
  font-weight: 400;
  overflow-wrap: anywhere;
}
.create-more-details-toggle small {
  text-align: end;
}
#create-field-hint {
  margin: 0;
  padding-inline-start: 24px;
  line-height: 1.5;
}
.create-dialog-actions {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 10px;
  margin-inline: var(--form-inset);
  padding: 16px 0 24px;
  border-top: 1px solid var(--line);
}
.create-dialog-form:has(:global(.date-fields :invalid)) .primary-button[type="submit"] {
  opacity: 0.55;
  cursor: not-allowed;
}
.create-field-warning {
  flex: 1 0 100%;
  margin: 0;
  color: var(--danger);
  font: var(--type-control);
  overflow-wrap: anywhere;
}
.create-dialog-actions button {
  min-width: 0;
  max-width: 100%;
}
.discard-backdrop {
  position: fixed;
  inset: 0;
  z-index: 30;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgba(37, 37, 31, 0.28);
}
.discard-dialog {
  width: min(390px, 100%);
  padding: 24px;
  border: 1px solid var(--line-strong);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.discard-dialog h2 {
  margin: 0 0 8px;
  font: var(--type-section);
}
.discard-dialog p {
  margin: 0;
  color: var(--secondary-ink);
  font: var(--type-row);
}
.discard-actions {
  display: flex;
  justify-content: flex-end;
  gap: 7px;
  margin-top: 20px;
}
.mobile-create-button {
  display: none;
}

@media (max-width: 760px) and (height > 600px) {
  .mobile-create-button {
    position: fixed;
    right: 18px;
    bottom: 18px;
    z-index: 15;
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border: 1px solid rgba(213, 171, 108, 0.7);
    border-radius: 50%;
    background: #d5ab6c;
    color: var(--brass-ink);
    box-shadow: 0 10px 24px rgba(37, 37, 31, 0.2);
    font-size: 26px;
    line-height: 1;
    cursor: pointer;
  }
  .mobile-create-button:hover {
    background: #e1bc82;
  }
}
@media (max-width: 760px) {
  .create-dialog {
    --form-inset: 18px;
    max-height: calc(100vh - 24px);
  }
  .picker .create-dialog-heading {
    padding: 18px;
  }
}
</style>
