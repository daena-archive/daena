/**
 * Everything the shell keeps per location: which entry is open, its document, field drafts, revisions, dirty
 * tracking, the autosave timer and the save queue, and the conflict state; and the collection beside it: its query,
 * fetched page, open groups, manuscript outline, scroll positions and pane layout, with the effects that reload and
 * fetch them, and which surface the location shows (section, views, wiki, projection or plugin surface, home,
 * settings) with the functions that switch, capture and restore it, the Writing and Language webview bridges, the map
 * editor session, and the selection AI dialogs. The effects run in the store's own
 * `$effect.root` and key off `section`.
 *
 * Each tab group owns a store, including when folded. The store never
 * imports the page. Shell-global state (the project, the entity cache, modules, dialogs, toasts) and page functions
 * that have not moved yet reach it through the `LocationContext` the page passes in.
 */
import { NativeVectorSession } from "$lib/maps/native-vector/session";
import { tick, untrack } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { populationError } from "$lib/lore/place";
import { localizeUi } from "$lib/i18n/ui";
import type {
  AiEvidence,
  AiStreamEvent,
  Asset,
  Entity,
  EntityPage,
  MapLocation,
  PluginAdminEntry,
  ProjectInfo,
  Relationship,
  SavedEntry,
  project,
} from "$lib/project/client";
import { aiActionRequest, instructionFor, type PromptTemplate } from "$lib/ai/promptTemplates";
import { providerError } from "$lib/ai/remote";
import { validateAiProposal } from "$lib/ai/proposal";
import { reduceTextGenerationEvent } from "$lib/ai/stream";
import { aiJsonValueSchema, coerceAiFieldValue } from "$lib/fields/values";
import type { FieldDefinition, ModuleContext, ModuleManifest, UUID } from "../../../packages/module-api/src/index";
import type { CalendarDefinition } from "../../../packages/modules/timeline/src/calendar";
import type { confirmDialog, saveDiscardDialog } from "$lib/dialogs.svelte";
import type { EntityFieldsTabId } from "$lib/shell/entityFields";
import { archivedLabels } from "$lib/entity-lifecycle/referenceLabels";
import { entityIdsInMarkdown } from "../../../packages/modules/writing/src/document-source.ts";
import type { EraContext } from "$lib/modules/chronology";
import {
  sameShellLocation,
  type ShellLocation,
  type WorkspaceCollectionLocation,
  type WorkspaceLocationView,
  type WorkspacePaneDimensions,
} from "$lib/navigation/history";
import {
  collectionEntityTypes,
  collectionTabForEntityType,
  DEFAULT_COLLECTION_QUERY,
  type CollectionQuery,
  type CollectionResult,
  type LanguagePane,
  type ProjectSection,
  type SettingsSection,
  type SortDirection,
  type SortField,
  type TimelineView,
  type WorkspaceCollectionTab,
  type WorkspaceSection,
  type WritingView,
} from "$lib/modules/workspace";
import type { NavigationRenderer } from "$lib/modules/workspace-presentation";
import {
  LANGUAGE_PLUGIN_ID,
  LanguageLeaveTracker,
  isLanguagePane,
  openableLinkHref,
  type LanguageStateEvent,
} from "$lib/modules/language-bridge";
import {
  WRITING_PLUGIN_ID,
  createWritingFlushBroker,
  writingAiStateMessage,
  writingConflictMessage,
  writingFullscreenMessage,
  writingLoadMessage,
  writingMessageCurrent,
  writingTitleMessage,
  writingWebviewHandles,
  type WritingAiStateSource,
  type WritingBridgeDraft,
  type WritingBridgeShortcut,
  type WritingLoad,
  type WritingStateEvent,
} from "$lib/modules/writing-bridge";
import type { TabShortcut } from "$lib/navigation/tab-shortcuts";
import { PROJECTION_SANDBOXES, type ProjectionSandboxKey } from "$lib/location/projection-sandboxes";
import {
  collectionPaneDefault,
  collectionPaneMax,
  collectionPaneMin,
  inspectorPaneDefault,
  inspectorPaneMax,
  inspectorPaneMin,
  loadCollectionQuery,
  loadWorkbenchLayout,
  saveWorkbenchLayout,
  type WorkbenchPane,
} from "$lib/shell/workbench-persistence";
import {
  appearanceLabel,
  buildManuscriptOutline,
  collectOutlineIds,
  collectPartOfEdges,
  containmentNames,
  defaultExpandedOutlineIds,
  MANUSCRIPT_OUTLINE_CAP,
  outlinePathIds,
  parentByChild,
  partOfEdgesFromRelationships,
  WRITING_FEATURES,
  WRITING_PART_OF,
  type OutlineNode,
} from "$lib/writing/outline";
import { houseMemberSummaries } from "$lib/houses/fetch.ts";
import { HOUSE_TYPE, type HouseMemberSummary, type TreeSession } from "$lib/houses/model.ts";
import { GREGORIAN_CALENDAR_ID, isGregorianCalendarId, parseCalendarDate, serializeCalendarDate } from "$lib/date";
import {
  hasMeaningfulDateValue,
  isEmptyFieldValue,
  isSentinelDateValue,
  isStructuredFieldValue,
  restoreStructuredFieldValue,
  shouldPersistFieldValue,
} from "$lib/fields/persistence";
import { fieldDisplayValue, fieldRevisionKey, fieldValueForSave } from "$lib/fields/values";
import { mimeTypeFor } from "$lib/assets/mime";
import { normalizeDocument } from "$lib/markdown/normalize";
import { friendlyError } from "$lib/shell/errors";
import {
  chronologyRangeError,
  chronologyWarnings,
  firstEraCalendarId,
  isEraRelationshipField,
} from "$lib/modules/chronology";
import * as eraContextCache from "$lib/chronology/eraContextCache";
import {
  counterpartId,
  defaultRelationshipMetadata,
  endpointsForCreate,
  relationshipsForField,
} from "$lib/modules/contributed-fields";
import { toHostRelationship } from "$lib/modules/host-relationship";
import { schemaEntityTypeIds } from "$lib/modules/workspace-presentation";
import { primarySchemaNamespace } from "$lib/schema-workbench/model";
import { classifyMutationError } from "$lib/houses/mutations";
import { isKinshipRelationshipType } from "$lib/houses/model";
import { createMutationController } from "$lib/entity-lifecycle/mutationState";
import type { MutationSnapshot } from "$lib/entity-lifecycle/mutationState";
import { tabIdentity } from "$lib/navigation/tabs";

/** A plugin view the sidebar offers: a host surface, a sandboxed webview or the maps editor. */
export type PluginNavigationItem = {
  kind: "plugin";
  plugin: PluginAdminEntry;
  view: PluginAdminEntry["views"][number];
  key: string;
  renderer: Exclude<NavigationRenderer, "workspace">;
};

type ProjectClient = typeof project;
type ConfirmOptions = Parameters<typeof confirmDialog>[0];

type MapPickPending =
  | { kind: "link"; entityId: string; role: string; mapEntityId: string }
  | { kind: "rebind"; entityId: string; location: MapLocation; mapEntityId: string };

type AiFieldSuggestion = { value: unknown; rationale: string; confidence: string };

/**
 * What the store needs from the page. Reads are getters, so the store always sees the page's current value;
 * callbacks reach page functions that have not moved into the store yet.
 */
export interface LocationContext {
  /** The project client. Given here, not imported, so the store can run outside Tauri. */
  readonly project: ProjectClient;
  /** The shell's entity cache. */
  readonly entities: Entity[];
  /** Non-empty while the project has diagnostics; blocks saving and edits. */
  readonly projectDiagnostics: string[];
  readonly calendarDefinitions: Record<string, CalendarDefinition>;
  /** True once a project has finished opening. */
  readonly ready: boolean;
  readonly projectInfo: ProjectInfo | null;
  /** The installed plugins the admin view lists, or null before they are loaded. */
  readonly adminPlugins: PluginAdminEntry[] | null;
  /** How many modules are installed. The Writing and Timeline tab clamp waits until there are some. */
  readonly moduleCount: number;
  /** Every workspace section, in navigation order. */
  readonly workspaceSectionOrder: WorkspaceSection[];

  saveDiscardDialog: typeof saveDiscardDialog;
  confirmDialog(options: ConfirmOptions): Promise<boolean>;
  /** The shell's single error line. */
  setError(message: string): void;
  /** Clears the shell-global state that follows the selection (create dialog era contexts and form). */
  resetSelectionShellState(): void;

  // Shell navigation around a leave. The Language and Writing leave guards live on the store.
  recordShellDeparture(location: ShellLocation): void;
  redirectEntry(entityId: string): boolean;
  entrySaved(entityId: string): void;
  mapLocationSaved(entityId: string): void;
  closePluginWebview(pluginId: string, instanceId: string): Promise<void>;
  /** Closes the settings or project surface; false if the administration view refuses to leave. */
  dismissSettings(): Promise<boolean>;
  openSettings(section: SettingsSection): Promise<void>;
  openProjectCenter(section: ProjectSection): Promise<void>;
  /** Clears the shell's global search box. */
  clearGlobalQuery(): void;
  refreshAdmin(): Promise<void>;
  pluginNavigationItemByKey(key: string): PluginNavigationItem | null;
  /** Adds an entity the shell has not cached yet. */
  appendEntityToCache(entity: Entity): void;

  // Module and schema lookups for the location's section.
  contextFor(section?: WorkspaceSection): ModuleContext;
  contextOwningRelationshipType(relationshipType: string): ModuleContext;
  activeManifest(): ModuleManifest | null;
  activeModuleId(): string;
  definitions(): FieldDefinition[];
  chronologyDateDefinitions(): FieldDefinition[];
  namespaceForField(definition: FieldDefinition): string;
  sectionEnabled(): boolean;
  mapsEnabled(): boolean;
  /** Entity types the section lists, and the active tab's own types where the section has tabs. */
  sectionEntityTypes(): string[];
  activeTabEntityTypes(): string[] | undefined;
  /** The module manifest the section is installed from, if the module is installed. */
  manifestForWorkspaceSection(section: WorkspaceSection): ModuleManifest | null;
  /** The collection tabs the section shows (Writing and Timeline have several). */
  collectionTabsFor(section: WorkspaceSection): WorkspaceCollectionTab[];
  /** The workspace sections whose modules are enabled. */
  enabledWorkspaceSections(): WorkspaceSection[];
  /** Every entity type the section's schemas declare. */
  allEntityTypesForSection(section: WorkspaceSection): Set<string>;
  /** The section whose module owns an entity type. */
  sectionForEntityType(entityType: string | null): WorkspaceSection | null;
  /** The visible collection page as the list shows it. */
  collectionResult(): CollectionResult;
  /** The module context the Houses collection summaries read through. */
  housesModuleContext(): ModuleContext;

  // Shell refreshes.
  upsertEntityInCache(entity: Entity): void;
  refreshAfterEntityMutation(options?: { entityId?: string; removed?: boolean }): Promise<void>;
  loadEraContexts(eraIds: string[]): Promise<EraContext[]>;
  notifyProfileTimelineChanged(eventId: string): void;
  loadProjectStatus(includeGit: boolean): Promise<void>;

  // What the Writing and Language bridges read from the shell. The values mix location and shell state, so they
  // stay on the page; the store reads them at call time.
  /** Tab id of the webview on screen. Message defaults read this when the call runs, not when the method was built. */
  readonly shownWebviewInstance: string;
  /** The Writing webview is the content column's editor. */
  readonly writingWebviewShown: boolean;
  /** The AI provider. The Writing bridge reads `name`; the selection dialog also reads `endpoint` and `model`. */
  readonly aiProvider: { readonly name: string; readonly endpoint: string; readonly model: string };
  /** The editor prompt templates the Writing webview is told about. */
  readonly aiPromptTemplates: WritingAiStateSource["templates"];

  /** Marks the shown instance ready in the shell-global webview pool. */
  markShownWebviewReady(pluginId: string): void;
  /** Opens a link a Writing or Language webview named. */
  openExternal(href: string): void;
  /** Opens an entity a Writing or Language webview named, in this tab or a new one. */
  openEntityFromWebview(entityId: string, newTab: boolean, instanceId: string | null): void;
  /** Runs a shell shortcut a Writing or Language webview forwarded. */
  runShellShortcut(shortcut: WritingBridgeShortcut | TabShortcut): void;
  /** Opens the rename dialog for the entry the Writing webview named. */
  openEntityEditDialog(entity: Entity): void;
  /** Confirms and archives the entry the Writing webview named. */
  confirmWritingArchive(entityId: string): void;

  /** The Maps plugin view, for opening the editor. */
  mapsNavigationItem(): PluginNavigationItem | null;
  /** Empty inspector fields the selection AI may fill. The template reads this too, so it stays on the page. */
  emptyInspectorDefinitions(): FieldDefinition[];
  /** Relationship targets already chosen for a definition. */
  selectedRelationshipIds(definition: FieldDefinition): string[];
  /**
   * Subscribes to `ai-stream:<requestId>`. The page unwraps the Tauri event and passes the payload.
   * Resolves to the unlisten function.
   */
  listenAiStream(requestId: string, handler: (payload: AiStreamEvent) => void): Promise<() => void>;
}

export function isRevisionConflict(cause: unknown) {
  return friendlyError(cause).toLowerCase().includes("revision conflict");
}

export const emptyEntityPage = (): EntityPage => ({
  items: [],
  total: 0,
  offset: 0,
  limit: DEFAULT_COLLECTION_QUERY.pageSize,
  has_more: false,
  type_counts: [],
});

function measuredPaneWidth(element: HTMLElement | null, fallback: number) {
  const width = element?.getBoundingClientRect().width ?? 0;
  return width > 0 ? Math.round(width) : fallback;
}

/** The scroll-restore key a stored location points at, or null when its view has no full surface. */
export function specializedSurfaceKeyForLocation(location: ShellLocation): string | null {
  if (location.kind === "plugin") return `plugin:${location.key}`;
  if (location.kind !== "workspace") return null;
  if (
    location.view === "wiki" ||
    location.view === "graph" ||
    location.view === "timeline" ||
    location.view === "tree"
  ) {
    return `workspace:${location.section}:${location.view}`;
  }
  return null;
}

type SectionWorkbench = {
  query: CollectionQuery;
  expandedGroups: Set<string>;
  collapsedGroups: Set<string>;
  visibility: Record<WorkbenchPane, boolean>;
  widths: { collection: number; inspector: number };
  restoredPanes: WorkspacePaneDimensions | null;
};

export class LocationStore {
  readonly ctx: LocationContext;
  readonly vectorSession = new NativeVectorSession();
  physicalDraft: (() => { preview: string | null; creating: boolean }) | null = null;
  restoring = false;
  private readonly stopEffects: () => void;

  // Which surface is open: the workspace section and its views, the home page, settings, or a plugin surface.
  projectHomeOpen = $state(true);
  section = $state<WorkspaceSection>("lore");
  writingView = $state<WritingView>("manuscripts");
  timelineView = $state<TimelineView>("events");
  private lastTimelineEventId: string | null = null;
  loreGuideHint = $state(0);
  timelineGuideHint = $state(0);
  languagePane = $state<LanguagePane>("overview");
  housesView = $state<WorkspaceLocationView>("houses");
  showSettings = $state(false);
  settingsSurface = $state<"application" | "project">("application");
  settingsSection = $state<SettingsSection>("general");
  projectSection = $state<ProjectSection>("overview");
  hostView = $state<{ plugin: PluginAdminEntry; view: PluginAdminEntry["views"][number] } | null>(null);
  sandboxView = $state<{
    plugin: PluginAdminEntry;
    view: PluginAdminEntry["views"][number] | null;
    renderer: "maps" | "webview";
  } | null>(null);
  treeRootId = $state<string | null>(null);
  treeSession = $state<TreeSession | null>(null);
  treeRestoreNonce = $state(0);
  loreWikiOpen = $state(false);
  loreWikiEntityId = $state<string | null>(null);
  /** Plain: set once the Language section has refreshed its list, so the effect does it once per visit. */
  languageListRefreshed = false;
  private selectFirstLanguage = false;

  // Selection and load.
  selected = $state<Entity | null>(null);
  selectedLoading = $state(false);
  selectedLoadError = $state("");
  /** Stale-load token: a load whose token is no longer current does nothing. Plain on purpose. */
  selectedLoadToken = 0;

  // Document.
  documentBody = $state("");
  // Editing ordinary prose should not trigger an Archive search or a webview update.
  // Keep the same array while ordinary typing leaves the set of references unchanged.
  private readonly referenceKey = $derived(JSON.stringify(entityIdsInMarkdown(this.documentBody)));
  private readonly referenceIds = $derived(JSON.parse(this.referenceKey) as string[]);
  archivedReferences = $state.raw<Entity[]>([]);
  readonly referenceEntities = $derived.by(() => [...this.ctx.entities, ...this.archivedReferences]);
  documentMode = $state<"read" | "edit">("edit");
  fields = $state<Record<string, unknown>>({});
  relationships = $state<Relationship[]>([]);
  documentBacklinks = $state<Pick<Entity, "id" | "name" | "entity_type">[] | null>(null);
  documentBacklinksError = $state("");
  eraContexts = $state<EraContext[]>([]);
  assets = $state<Asset[]>([]);
  assetBusyId = $state<string | null>(null);
  mapLocations = $state<MapLocation[]>([]);
  dateEditorOpen = $state<Record<string, boolean>>({});
  dateCalendarByField = $state<Record<string, string>>({});

  // Dialogs tied to the selection.
  metadataDialog = $state<{ relationship: Relationship; definition: FieldDefinition | null } | null>(null);
  assetDialog = $state<Asset | null>(null);
  profileEditorOpen = $state(false);
  fieldsDialogOpen = $state(false);
  fieldsDialogTab = $state<EntityFieldsTabId>("relationships");

  // Editor.
  editorFullscreen = $state(false);
  calendarEditor?: { requestClose(): Promise<boolean> };
  homeEditor?: { requestClose(): Promise<boolean> };

  async closeDraftEditors() {
    if (this.calendarEditor && !(await this.calendarEditor.requestClose())) return false;
    if (this.homeEditor && !(await this.homeEditor.requestClose())) return false;
    return true;
  }

  editorRef = $state<{
    focusEditor: () => void;
    insertAiTextAtRequest: (value: string) => string | null;
    replaceAiTextWithMarkdown: (value: string) => string | null;
    flushPendingChanges: () => void;
  } | null>(null);

  // Saving.
  isSaving = $state(false);
  savedAt = $state("");
  saveError = $state("");
  hasUnsavedChanges = $state(false);
  private dirtyDocument = $state(false);
  autoSaveTimer: number | null = null;
  private autoSaveDeadline: number | null = null;
  private pendingSave: {
    requestId: string;
    revision: number;
    fields: Parameters<typeof project.saveEntry>[0]["fields"];
  } | null = null;
  dateFieldDirtyTimers = $state<Record<string, number>>({});
  saveInFlight: Promise<boolean> | null = null;
  saveQueued = false;
  autoSaveFailureCount = 0;
  /** Local edit generation, bumped on every edit. Not the stored revision. */
  documentRevision = 0;
  /**
   * Inspector definition keys with unsaved edits; persistDocumentSnapshot saves only these (plus the document).
   * Keys match definition.key, unique per selected entity's field set.
   */
  readonly dirtyFieldKeys = new SvelteSet<string>();
  loadedDocumentRevision = "";
  loadedFieldRevisions: Record<string, string> = {};
  loadedStructuredFieldKeys = new Set<string>();
  documentConflict = $state<{ paths: string[]; diagnostics: string[] } | null>(null);
  conflictPreview = $state.raw<Awaited<ReturnType<LocationStore["readConflictPreview"]>> | null>(null);
  conflictChanged = $state(false);
  get conflictDiskBody() {
    return this.conflictPreview?.body ?? "";
  }

  // Entity mutations (rename, archive) and their "Saved" chrome.
  entityMutationSnapshot = $state<MutationSnapshot>({ phase: "idle", message: "", detail: "" });
  readonly entityMutation = createMutationController({
    get: () => this.entityMutationSnapshot,
    set: (next) => {
      this.entityMutationSnapshot = next;
    },
  });
  savedMutationTimer: ReturnType<typeof setTimeout> | null = null;

  // Collection: the query, the page it fetched, and the groups the list shows.
  collectionQuery = $state<CollectionQuery>(loadCollectionQuery("lore"));
  collectionPage = $state<EntityPage>(emptyEntityPage());
  collectionLoading = $state(false);
  collectionError = $state("");
  /** Stale-response token for the collection fetch. Plain on purpose. */
  collectionRequest = 0;
  /** Bumped to re-query the visible collection page without reloading every entity. */
  collectionRefreshEpoch = $state(0);
  filterOpen = $state(false);
  expandedGroups = $state<Set<string>>(new Set());
  collapsedGroups = $state<Set<string>>(new Set());
  /** Plain: set while a stored query is being applied, so the scope effect does not reset the page. */
  collectionQueryRestoring = false;
  /** Plain: the last scope the scope effect saw. */
  collectionScopeKey = "";
  // Effects run after render. A cleared search or changed tab must not briefly
  // display the previous query's empty result as a fresh collection.
  private confirmedScope = $state<string | null>(null);
  private readonly outlineMode = $derived(
    this.section === "writing" &&
      this.writingView === "manuscripts" &&
      this.collectionQuery.viewMode === "grouped" &&
      !this.collectionQuery.textSearch.trim(),
  );
  private readonly currentCollectionScope = $derived.by(() => {
    const entityTypes = collectionEntityTypes({
      entityTypes: new Set(this.ctx.sectionEntityTypes()),
      tabEntityTypes: this.ctx.activeTabEntityTypes(),
    });
    return JSON.stringify([
      this.ctx.projectInfo?.root,
      this.section,
      entityTypes,
      this.collectionQuery.textSearch.trim(),
      this.collectionQuery.sortField,
      this.collectionQuery.sortDir,
      this.collectionQuery.pageSize,
      this.collectionQuery.excludedTypes,
    ]);
  });
  private readonly resultScope = $derived((this.outlineMode ? "outline" : "page") + this.currentCollectionScope);
  readonly collectionConfirmed = $derived(this.confirmedScope === this.resultScope);

  // A workbench keeps the same query while visiting other sections. History
  // restores a new query with its own explicit scroll and page instead.
  private beforeSearch = new WeakMap<CollectionQuery, { scope: string; page: number; scrollTop: number }>();
  searchIndex = $state(0);
  private revealRowId = $state<string | null>(null);

  // Houses collection.
  /** Bumped when kinship relationships or tree-relevant entities change outside TreeSurface. */
  kinshipRefreshEpoch = $state(0);
  houseCollectionSummaries = $state(new Map<string, HouseMemberSummary>());
  houseSummaryRequest = 0;
  houseSummariesPending = $state(false);

  // Manuscript outline (Writing collection).
  manuscriptOutline = $state<OutlineNode[]>([]);
  manuscriptOutlineEntities = $state<Entity[]>([]);
  manuscriptOutlineRequest = 0;
  manuscriptOutlineLoading = $state(false);
  manuscriptOutlineTruncated = $state(false);
  manuscriptOutlineLibraryKey = "";
  manuscriptExpanded = $state(new Set<string>());
  manuscriptPathLabels = $state<Record<string, string>>({});
  pendingManuscriptParentId = $state<string | null>(null);
  writingAppearanceLabels = $state<Record<string, string>>({});

  // Panes and scroll.
  private readonly inactiveWorkbenches = new Map<WorkspaceSection, SectionWorkbench>();
  private lastVisiblePanes: WorkspacePaneDimensions | null = null;
  private panelFolded = false;
  // Use the legacy viewport width only until the panel mounts.
  private panelWidth = $state(typeof window === "undefined" ? 0 : window.innerWidth);
  collectionListElement = $state<HTMLDivElement | null>(null);
  collectionPaneElement = $state<HTMLElement | null>(null);
  contentPaneElement = $state<HTMLElement | null>(null);
  inspectorPaneElement = $state<HTMLElement | null>(null);
  collectionScrollBySection = $state<Partial<Record<WorkspaceSection, number>>>({});
  pendingCollectionScroll = $state<{ section: WorkspaceSection; scrollTop: number } | null>(null);
  restoredWorkspacePaneDimensions = $state<WorkspacePaneDimensions | null>(null);
  private readonly initialWorkbenchLayout = loadWorkbenchLayout("lore");
  workbenchPaneVisibility = $state<Record<WorkbenchPane, boolean>>(this.initialWorkbenchLayout.visibility);
  workbenchPaneWidths = $state({
    collection: this.initialWorkbenchLayout.collectionWidth,
    inspector: this.initialWorkbenchLayout.inspectorWidth,
  });
  // Transient views never change saved columns or release a mounted document.
  layoutMenuOpen = $state(false);
  layoutMode = $state<"focus" | "browse" | null>(null);
  openPanel = $state<"collection" | "inspector" | null>(null);
  private readonly groupSize = $derived(
    this.panelWidth <= 760 ? "compact" : this.panelWidth <= 1180 ? "medium" : "wide",
  );
  readonly layout = $derived.by(() => {
    const prefs = this.workbenchPaneVisibility;
    const wide = this.groupSize === "wide";
    const compact = this.groupSize === "compact";
    // A native Language confirmation can wait indefinitely for its answer.
    if (this.languageLeavePending) {
      return { collection: false, inspector: false, covered: false, wide, compact, resizable: false };
    }
    const panel = this.openPanel;
    const browsing = this.layoutMode === "browse" || !prefs.content;
    const recoverList =
      !prefs.collection &&
      Boolean(
        this.collectionError || this.collectionQuery.textSearch.trim() || this.collectionQuery.excludedTypes.length,
      );
    const needsList =
      !this.selected && (compact || recoverList || (this.section !== "maps" && this.section !== "language"));
    const listOnly = !panel && (browsing || needsList);
    const covered = panel ? compact || browsing : listOnly;
    const normal = !panel && !listOnly && !this.layoutMode;
    const collection = panel === "collection" || listOnly || (normal && !compact && prefs.collection);
    const inspector = !!this.selected && (panel === "inspector" || (normal && wide && prefs.inspector));
    return { collection, inspector, covered, wide, compact, resizable: wide && !covered };
  });

  specializedSurfaceElement = $state<HTMLElement | null>(null);
  specializedSurfaceScrollByKey = $state<Record<string, number>>({});
  pendingSpecializedSurfaceScroll = $state<{ key: string; scrollTop: number } | null>(null);

  private readonly rangeProblem = $derived.by(() => chronologyRangeError(this.fields, this.ctx.calendarDefinitions));
  // Include drafts still in the date editor's debounce window. An untouched legacy range
  // can warn in Details without blocking unrelated changes.
  readonly dateRangeValidationError = $derived(
    this.dirtyFieldKeys.has("startsAt") ||
      this.dirtyFieldKeys.has("endsAt") ||
      this.dateFieldDirtyTimers.startsAt !== undefined ||
      this.dateFieldDirtyTimers.endsAt !== undefined
      ? this.rangeProblem
      : "",
  );

  readonly populationProblem = $derived(populationError(this.selected?.entity_type, this.fields.population));
  readonly saveValidation = $derived.by(() => {
    if (this.dateRangeValidationError)
      return { label: "Correct dates to save", message: this.dateRangeValidationError };
    if (this.dirtyFieldKeys.has("population") && this.populationProblem)
      return { label: "Correct population to save", message: this.populationProblem };
    return null;
  });

  readonly inspectorChronologyWarnings = $derived.by(() =>
    [
      ...chronologyWarnings(
        this.ctx.chronologyDateDefinitions().map((definition) => ({
          label: definition.label,
          value: this.fields[definition.key],
        })),
        this.eraContexts,
        this.ctx.calendarDefinitions,
      ),
      this.rangeProblem,
    ].filter(Boolean),
  );

  readonly writingSurface = $derived.by(
    () =>
      this.section === "writing" &&
      this.ctx.ready &&
      !this.projectHomeOpen &&
      !this.showSettings &&
      !this.hostView &&
      !this.sandboxView &&
      !this.loreWikiOpen,
  );

  /**
   * A manuscript or reference page is selected in the Writing section. The Writing webview is the only editor for it:
   * the shell editor never renders for such an entry, even in states where the webview is not shown (see
   * `writingWebviewShown` on the page), so a second editor can never take typing next to the webview's drafts.
   */
  readonly writingEntrySelected = $derived(
    this.section === "writing" && writingWebviewHandles(this.selected?.entity_type),
  );
  readonly mapSurfaceOpen = $derived(
    this.section === "maps" && this.sandboxView?.renderer === "maps" && Boolean(this.sandboxView?.view),
  );

  // Writing and Language bridges. The shell-global pool stays on the page; this is the per-location half.
  /** Mount state of the Language webview: `mounted` while its content pane element exists, `ready` after it reports ready. */
  languageWebview = $state({ mounted: false, ready: false });
  /** Can-leave requests to the Language webview, resolved by its leave-pending/leave-reply/ready messages. */
  readonly languageLeave = new LanguageLeaveTracker();
  // A leave dialog in a folded native pane must remain reachable until the user answers.
  languageLeavePending = $state(false);
  /** The outgoing child stays attached while the shell confirms its last edits. */
  webviewFrozen = $state(false);
  /** Block new input until archive either changes the tab or returns its editor. */
  archivingEntityId = $state<string | null>(null);
  /** A pane the shell asked the mounted Language webview to show and has not yet seen confirmed. */
  languagePaneRequest: LanguagePane | null = null;
  /** Mount state of the Writing webview: `mounted` while its content pane element exists, `ready` after it reports ready. */
  writingWebview = $state({ mounted: false, ready: false });
  /** Counts the webview's `ready` reports, so the AI state is posted again to a webview that restarted. */
  writingReadyCount = $state(0);
  /**
   * The Writing webview's full screen, as the webview reports it. Kept apart from `editorFullscreen`: that one hides
   * every embedded webview, and this one needs the webview visible so it can fill the window.
   */
  writingFullscreen = $state(false);
  /** The instance that reported `writingFullscreen`, so ending it reaches that instance even after the tab changed. */
  writingFullscreenInstance: string | null = null;
  /**
   * `{#key}` creates the next attachment before it destroys the previous one
   * (`BranchManager.ensure` mounts the new branch, then `#commit` destroys the
   * old). A stale cleanup must not clear state the new instance just set.
   */
  languageMountGeneration = 0;
  /** See `languageMountGeneration`. Same `{#key}` setup-before-cleanup order. */
  writingMountGeneration = 0;
  /**
   * What the last `writing.load` was for (entity id and the shell's load counter), so an unchanged selection is
   * not reposted. Saving does not change it; a new entity or a reload from disk does.
   */
  writingLoadKey: string | null = null;
  /** A ready pooled child can still hold its previous token until the host accepts the new load. */
  writingLoadStatus = $state<"idle" | "posting" | "retry" | "sent">("idle");
  /** The `writing.load` the shell last posted. Only its entity and token are accepted on drafts and conflict actions. */
  writingLoad: (WritingLoad & { revision: string }) | null = null;
  /** Asks the mounted Writing webview for text it has not published yet. */
  readonly writingFlush = createWritingFlushBroker({
    post: (message) => this.postWritingMessage(message),
    newRequestId: () => crypto.randomUUID(),
    onTimeout: (requestId) => console.warn(`The Writing webview did not answer flush ${requestId}.`),
  });
  /** Drafts are applied one at a time, in arrival order, so a slow chunked draft cannot land after a newer one. */
  writingDraftQueue: Promise<unknown> = Promise.resolve();
  /** Publishing removes the text from the child's queue. Keep a rejected current
   * draft here until it can be applied or a newer draft supersedes it. */
  private pendingWritingDraft = $state.raw<WritingBridgeDraft | null>(null);
  private recoveredWritingDraft: Extract<WritingBridgeDraft, { text: string }> | null = null;
  private get recoverableWritingDraft() {
    const pending = this.pendingWritingDraft;
    if (pending) return "text" in pending ? pending : null;
    if (!this.dirtyDocument || !this.writingLoad || this.writingLoad.entityId !== this.selected?.id) return null;
    return { ...this.writingLoad, text: this.documentBody };
  }
  get canRecoverWritingDraft() {
    return this.recoverableWritingDraft !== null;
  }
  get hasPendingWritingDraft() {
    return this.pendingWritingDraft !== null;
  }
  /** The last `writing.editable` value the webview was told, so only changes are posted. */
  writingEditablePosted: boolean | null = null;

  // Map editor session. The project-wide saved-map list stays on the page.
  mapsEditorMode = $state<"vector" | "physical" | "canvas">("vector");
  mapsVectorStart = $state<"import" | "geojson">("geojson");
  mapProviderMenuOpen = $state<"header" | null>(null);
  mapsEditorKey = $state("welcome");
  mapReloadCounter = $state(0);
  mapSaveStates = $state<Record<string, { status: string; detail: unknown }>>({});
  mapRecoveryBusy = $state(false);
  mapFocusLinkId = $state<string | null>(null);
  mapFocusFeatureId = $state<string | null>(null);
  mapSelection = $state<unknown | null>(null);
  mapPickPending = $state<MapPickPending | null>(null);
  private keepMapAfterPick = false;
  mapPickNotice = $state("");
  mapReconcileNotice = $state("");

  // Selection AI. Settings AI (provider, models, index) stays on the page.
  aiEvidence = $state<AiEvidence | undefined>();
  aiPartial = $state(false);
  aiFieldEvidence = $state<AiEvidence | undefined>();
  aiRewriteOpen = $state(false);
  aiBusy = $state(false);
  aiCancelPending = $state(false);
  aiMode = $state<"rewrite" | "generate">("rewrite");
  aiRequestId = $state<string | null>(null);
  aiInstruction = $state("Rewrite this to be more vivid while preserving the meaning.");
  aiStreamText = $state("");
  aiPreviewOutput = $state("");
  private aiGeneratedOutput = "";
  aiReviewError = $state("");
  aiFieldError = $state("");
  aiReviewing = $state(false);
  aiProgressMessage = $state("Preparing model…");
  aiSourceSelection = $state("");
  aiSourceSelectionPlain = $state("");
  aiGenerationContext = $state("");
  aiSourceBody = $state("");
  aiSourceRevision = $state("");
  aiLastSequence = $state(-1);
  /** Plain: the unlisten for `ai-stream:<requestId>`. Not reactive on purpose. */
  aiUnlisten: (() => void) | null = null;
  aiStartCancelled = $state(false);
  aiSourceEntityId = $state<string | null>(null);
  private aiRunUsage: typeof this.aiUsage = null;
  aiUsage = $state<{ inputTokens: number; outputTokens: number; totalTokens: number } | null>(null);
  aiFieldFillBusy = $state(false);
  aiFieldFillOpen = $state(false);
  aiFieldFillRequestId = $state<string | null>(null);
  aiFieldFillStream = $state("");
  aiFieldSuggestions = $state<Record<string, AiFieldSuggestion>>({});
  /** Plain: the unlisten for the field-fill stream. Not reactive on purpose. */
  aiFieldUnlisten: (() => void) | null = null;
  aiFieldAccepting = $state(false);
  private aiFieldRun = 0;
  private aiTextRun = 0;
  private aiSourceProject = "";
  aiTextAccepting = $state(false);
  private aiFieldBaseline = new Map<string, { definition: string; namespace: string; revision: string }>();
  private aiAllowedEntities = new Set<string>();
  private aiDestinationRevision = "";
  private aiDestinationProject = "";
  aiFieldFillEntityId = $state<string | null>(null);
  aiFieldFillLastSequence = $state(-1);

  /**
   * Whether the Writing webview may edit: not while an entry loads or fails to load, diagnostics block saving,
   * AI works or a conflict waits.
   */
  readonly writingEditable = $derived.by(
    () =>
      !this.selectedLoading &&
      !this.selectedLoadError &&
      this.ctx.projectDiagnostics.length === 0 &&
      !this.aiBusy &&
      !this.aiRewriteOpen &&
      !this.documentConflict,
  );

  constructor(ctx: LocationContext) {
    this.ctx = ctx;
    // Effects belong in here, not in the page's init scope: step 5.4 creates and destroys stores at runtime.
    // They key off the location's own `section`.
    this.stopEffects = $effect.root(() => {
      // Persists the collection query under its section's key.
      $effect(() => {
        const q = this.collectionQuery;
        try {
          const serializable = { ...q, excludedTypes: [...q.excludedTypes] };
          localStorage.setItem(`daena:collection-query:${q.section}`, JSON.stringify(serializable));
        } catch {}
      });

      // Only section changes swap workbenches. Editing a filter or resizing a column must not re-seed it.
      $effect(() => {
        const section = this.section;
        untrack(() => this.activateWorkbench(section));
      });

      // Resets the page when the collection's scope (section, types, search, sort, size) changes.
      $effect(() => {
        const scopeKey = this.currentCollectionScope;
        if (this.collectionScopeKey && this.collectionScopeKey !== scopeKey && !this.collectionQueryRestoring) {
          this.collectionPage = emptyEntityPage();
          const previous = this.beforeSearch.get(this.collectionQuery);
          if (previous?.scope === scopeKey) {
            this.collectionQuery.page = previous.page;
            this.queueCollectionScroll(this.section, previous.scrollTop);
          } else {
            this.collectionQuery.page = 0;
          }
          if (!this.collectionQuery.textSearch.trim()) this.beforeSearch.delete(this.collectionQuery);
        }
        this.collectionScopeKey = scopeKey;
      });

      // Fetches the visible collection page.
      $effect(() => {
        void this.collectionRefreshEpoch;
        const active = this.ctx.ready && Boolean(this.ctx.projectInfo);
        const page = this.collectionQuery.page;
        const limit = this.collectionQuery.pageSize;
        const entityTypes = collectionEntityTypes({
          entityTypes: new Set(this.ctx.sectionEntityTypes()),
          tabEntityTypes: this.ctx.activeTabEntityTypes(),
        });
        const query = this.collectionQuery.textSearch.trim();
        const excludedEntityTypes = [...this.collectionQuery.excludedTypes];
        const sortField = this.collectionQuery.sortField;
        const sortDirection = this.collectionQuery.sortDir;
        const scope = this.resultScope;
        const request = ++this.collectionRequest;
        // A background refresh of the same collection must not unmount a
        // dialog's return target. Only invalidate a different or failed result.
        if (!active || !untrack(() => this.collectionConfirmed)) this.confirmedScope = null;
        this.searchIndex = 0;
        this.collectionError = "";
        if (!active) {
          this.collectionPage = emptyEntityPage();
          this.collectionLoading = false;
          return;
        }
        if (this.outlineMode) {
          this.collectionLoading = false;
          return;
        }
        this.collectionLoading = true;
        const timer = window.setTimeout(
          () => {
            void this.ctx.project
              .queryEntities({
                query: query || undefined,
                entityTypes,
                excludedEntityTypes,
                sortField,
                sortDirection,
                offset: page * limit,
                limit,
              })
              .then((result) => {
                if (request !== this.collectionRequest) return;
                if (page > 0 && result.items.length === 0) {
                  this.collectionQuery.page = Math.max(0, Math.ceil(result.total / limit) - 1);
                  return;
                }
                this.collectionPage = result;
                this.confirmedScope = scope;
                for (const entity of result.items) this.ctx.upsertEntityInCache(entity);
                // Only the first confirmed Language page may supply an initial selection.
                if (this.section === "language" && this.selectFirstLanguage) {
                  this.selectFirstLanguage = false;
                  const first = result.items[0];
                  if (first && !this.selected && !this.openingSearchResult && !this.restoring && !this.projectHomeOpen)
                    void this.selectEntity(first, false, false);
                }
              })
              .catch((cause) => {
                if (request !== this.collectionRequest) return;
                this.confirmedScope = null;
                this.collectionPage = emptyEntityPage();
                this.collectionError = friendlyError(cause);
              })
              .finally(() => {
                if (request === this.collectionRequest) this.collectionLoading = false;
              });
          },
          query ? 180 : 0,
        );
        return () => window.clearTimeout(timer);
      });

      // Refreshes the Language list once per visit and opens its first entry when nothing is selected.
      $effect(() => {
        if (!this.ctx.ready || this.section !== "language") {
          this.languageListRefreshed = false;
          return;
        }
        if (this.languageListRefreshed) return;
        this.languageListRefreshed = true;
        this.selectFirstLanguage = !this.openingSearchResult && !this.restoring && !this.selected;
        this.bumpCollectionRefresh();
      });

      // Keeps the Timeline and Writing tabs on a tab that exists.
      $effect(() => {
        if (!this.ctx.moduleCount) return;
        const timelineTabs = this.ctx.collectionTabsFor("timeline");
        if (timelineTabs.length > 0 && !timelineTabs.some((tab) => tab.id === this.timelineView)) {
          this.timelineView = timelineTabs[0].id;
        }
        const writingTabs = this.ctx.collectionTabsFor("writing");
        if (writingTabs.length > 0 && !writingTabs.some((tab) => tab.id === this.writingView)) {
          this.writingView = writingTabs[0].id;
        }
      });

      // Loads the member summaries of the Houses collection page.
      $effect(() => {
        const housesSection = this.ctx.ready && this.section === "houses" && this.housesView === "houses";
        const ids = this.collectionPage.items
          .filter((entity) => {
            const type = entity.entity_type ?? "";
            return type === HOUSE_TYPE || type.endsWith(":house");
          })
          .map((entity) => entity.id);
        void this.collectionRefreshEpoch;
        if (!housesSection || ids.length === 0) {
          if (!housesSection) this.houseCollectionSummaries = new Map();
          this.houseSummariesPending = false;
          return;
        }
        const request = ++this.houseSummaryRequest;
        this.houseSummariesPending = true;
        const context = this.ctx.housesModuleContext();
        void houseMemberSummaries(context, ids)
          .then((summaries) => {
            if (request !== this.houseSummaryRequest) return;
            this.houseCollectionSummaries = summaries;
          })
          .catch(() => {
            if (request !== this.houseSummaryRequest) return;
            this.houseCollectionSummaries = new Map();
          })
          .finally(() => {
            if (request === this.houseSummaryRequest) this.houseSummariesPending = false;
          });
      });

      // Loads the Writing manuscript outline, or the containment labels of search results.
      $effect(() => {
        const onManuscripts =
          this.ctx.ready &&
          Boolean(this.ctx.projectInfo) &&
          this.section === "writing" &&
          this.writingView === "manuscripts";
        const search = this.collectionQuery.textSearch.trim();
        const grouped = this.collectionQuery.viewMode === "grouped";
        const entityTypes = collectionEntityTypes({
          entityTypes: new Set(this.ctx.sectionEntityTypes()),
          tabEntityTypes: this.ctx.activeTabEntityTypes(),
        });
        const excludedEntityTypes = [...this.collectionQuery.excludedTypes];
        const sortField = this.collectionQuery.sortField;
        const sortDirection = this.collectionQuery.sortDir;
        const pageItems = this.collectionPage.items;
        void this.collectionRefreshEpoch;
        const request = ++this.manuscriptOutlineRequest;
        if (!onManuscripts) {
          if (this.section !== "writing" || this.writingView !== "manuscripts") {
            this.manuscriptOutline = [];
            this.manuscriptOutlineEntities = [];
            this.manuscriptOutlineTruncated = false;
            this.manuscriptOutlineLibraryKey = "";
            this.manuscriptPathLabels = {};
            this.manuscriptOutlineLoading = false;
          }
          return;
        }
        if (search) {
          this.manuscriptOutline = [];
          this.manuscriptOutlineTruncated = false;
          this.manuscriptOutlineLoading = false;
          const seed = pageItems.map((entity) => entity.id);
          if (seed.length === 0) {
            this.manuscriptPathLabels = {};
            return;
          }
          void (async () => {
            try {
              const labels = await this.manuscriptContainmentLabels(seed);
              if (request !== this.manuscriptOutlineRequest) return;
              this.manuscriptPathLabels = labels;
            } catch {
              if (request !== this.manuscriptOutlineRequest) return;
              this.manuscriptPathLabels = {};
            }
          })();
          return;
        }
        this.manuscriptPathLabels = {};
        if (!grouped) {
          this.manuscriptOutline = [];
          this.manuscriptOutlineEntities = [];
          this.manuscriptOutlineTruncated = false;
          this.manuscriptOutlineLoading = false;
          return;
        }
        const scope = this.resultScope;
        if (entityTypes.length === 0) {
          this.confirmedScope = scope;
          this.manuscriptOutline = [];
          this.manuscriptOutlineEntities = [];
          this.manuscriptOutlineTruncated = false;
          this.manuscriptOutlineLoading = false;
          return;
        }
        this.manuscriptOutlineLoading = true;
        void (async () => {
          try {
            const { items, truncated } = await this.listManuscriptOutlineSummaries(
              entityTypes,
              excludedEntityTypes,
              sortField,
              sortDirection,
            );
            if (request !== this.manuscriptOutlineRequest) return;
            const edges = await collectPartOfEdges(
              items.map((entity) => entity.id),
              this.queryWritingPartOf,
            );
            if (request !== this.manuscriptOutlineRequest) return;
            const roots = buildManuscriptOutline(items, [], edges);
            const libraryKey = roots.map((node) => node.id).join("\0");
            if (libraryKey !== this.manuscriptOutlineLibraryKey) {
              this.manuscriptOutlineLibraryKey = libraryKey;
              this.manuscriptExpanded = defaultExpandedOutlineIds(roots);
            } else {
              const allowed = collectOutlineIds(roots);
              this.manuscriptExpanded = new Set([...this.manuscriptExpanded].filter((id) => allowed.has(id)));
            }
            const lastPage = Math.max(0, Math.ceil(roots.length / Math.max(1, this.collectionQuery.pageSize)) - 1);
            if (this.collectionQuery.page > lastPage) this.collectionQuery.page = lastPage;
            this.manuscriptOutlineEntities = items;
            this.manuscriptOutlineTruncated = truncated;
            this.manuscriptOutline = roots;
            this.confirmedScope = scope;
            for (const entity of items) this.ctx.upsertEntityInCache(entity);
          } catch (cause) {
            if (request !== this.manuscriptOutlineRequest) return;
            this.confirmedScope = null;
            this.collectionError = friendlyError(cause);
            this.manuscriptOutline = [];
            this.manuscriptOutlineEntities = [];
            this.manuscriptOutlineTruncated = false;
          } finally {
            if (request === this.manuscriptOutlineRequest) this.manuscriptOutlineLoading = false;
          }
        })();
      });

      // Opens the ancestors of the selected entry in the manuscript outline.
      $effect(() => {
        const id = this.selected?.id;
        if (!id || this.manuscriptOutline.length === 0) return;
        const path = outlinePathIds(this.manuscriptOutline, id);
        if (!path || path.length < 2) return;
        const next = new Set(this.manuscriptExpanded);
        let changed = false;
        for (const ancestor of path.slice(0, -1)) {
          if (!next.has(ancestor)) {
            next.add(ancestor);
            changed = true;
          }
        }
        if (changed) this.manuscriptExpanded = next;
      });

      // Applies a queued collection scroll once the list it belongs to is on screen.
      $effect(() => {
        const pending = this.pendingCollectionScroll;
        void this.collectionPage.items;
        void this.manuscriptOutline;
        if (
          !pending ||
          this.collectionLoading ||
          this.manuscriptOutlineLoading ||
          this.collectionQuery.section !== pending.section ||
          this.section !== pending.section ||
          this.projectHomeOpen ||
          this.showSettings ||
          this.hostView ||
          this.sandboxView ||
          this.loreWikiOpen
        )
          return;
        this.pendingCollectionScroll = null;
        void tick().then(() => {
          if (!this.collectionListElement || this.section !== pending.section) return;
          this.collectionListElement.scrollTop = pending.scrollTop;
          this.collectionScrollBySection[pending.section] = this.collectionListElement.scrollTop;
        });
      });

      // After a creation refresh restores the previous scroll, bring just
      // the selected row into view. Never chase a selection across pages.
      $effect(() => {
        const id = this.revealRowId;
        if (!id || this.collectionLoading || this.manuscriptOutlineLoading) return;
        this.revealRowId = null;
        void tick().then(() => {
          if (this.selected?.id !== id || this.restoring) return;
          this.collectionListElement?.querySelector(".collection-item.selected")?.scrollIntoView({ block: "nearest" });
        });
      });

      // The wiki belongs to Lore: leaving the section closes it.
      $effect(() => {
        void this.section;
        if (this.section !== "lore" && this.loreWikiOpen) {
          this.loreWikiOpen = false;
          this.loreWikiEntityId = null;
        }
      });

      $effect(() => {
        // The webview stays mounted across entities, so the shell tells it which one to show: once it is ready, and
        // again whenever the selection or a reload from disk replaces what the shell holds.
        void this.writingReadyCount;
        if (!this.ctx.writingWebviewShown || !this.writingWebview.ready) return;
        const entityId = this.selected?.id;
        if (!entityId || this.selectedLoading) return;
        const key = `${entityId}:${this.selectedLoadToken}`;
        if (key === this.writingLoadKey) return;
        this.writingLoadKey = key;
        // Only the selection and the load counter decide when to post; what the message reads is not tracked.
        void untrack(() => this.postWritingLoad(entityId, key));
      });

      // Archive rows are deliberately absent from entity.get. Resolve only references
      // missing from the live list, and never add archived entries to search results.
      $effect(() => {
        const ids = this.referenceIds;
        const missing = new Set(ids);
        for (const link of this.relationships) {
          missing.add(link.source_id);
          missing.add(link.target_id);
        }
        if (missing.size) for (const entity of this.ctx.entities) missing.delete(entity.id);
        // Keep known labels while a cache refresh looks up the same archived IDs again.
        const previous = untrack(() => this.archivedReferences);
        const retained = previous.filter((entry) => missing.has(entry.id));
        if (retained.length !== previous.length) this.archivedReferences = retained;
        if (!missing.size) return;
        let cancelled = false;
        const read = async () => {
          const found = await archivedLabels(this.ctx.project, missing, () => cancelled);
          if (!cancelled) this.archivedReferences = found;
        };
        void read().catch(() => {});
        return () => {
          cancelled = true;
        };
      });

      // Only scan saved documents while a backlink count or list is visible.
      $effect(() => {
        const id = this.selected?.id;
        const visible = this.fieldsDialogOpen || this.layout.inspector;
        void this.collectionRefreshEpoch;
        this.documentBacklinks = null;
        this.documentBacklinksError = "";
        if (!id || !visible || !this.ctx.ready || this.projectHomeOpen) return;
        let cancelled = false;
        void this.ctx.project.documentBacklinks(id).then(
          (sources) => {
            if (!cancelled) this.documentBacklinks = sources;
          },
          (cause) => {
            if (!cancelled) this.documentBacklinksError = friendlyError(cause);
          },
        );
        return () => {
          cancelled = true;
        };
      });

      // The shell owns pane visibility, including layout changes while the editor stays mounted.
      $effect(() => {
        if (this.writingLoadStatus !== "sent" || !this.writingLoad || !this.writingWebview.ready) return;
        const { token } = this.writingLoad;
        const open = this.layout.inspector;
        void untrack(() => this.postWritingMessage({ type: "writing.details", token, open }));
      });

      let lastLabels = new Map<string, string>();
      $effect(() => {
        if (this.writingLoadStatus !== "sent" || !this.writingLoad || !this.writingWebview.ready) {
          lastLabels.clear();
          return;
        }
        const ids = new Set(this.referenceIds);
        if (!ids.size) {
          lastLabels.clear();
          return;
        }
        const { token } = this.writingLoad;
        const labels = new Map<string, string>();
        for (const { id, name, deleted } of this.referenceEntities) {
          if (!ids.has(id)) continue;
          const key = JSON.stringify([token, name, deleted]);
          labels.set(id, key);
          if (lastLabels.get(id) !== key) {
            void untrack(() => this.postWritingMessage({ type: "writing.reference", token, id, name, deleted }));
          }
        }
        lastLabels = labels;
      });

      // Retries belong to this attachment and selection. Tearing down the
      // effect cancels its timer before another editor can adopt the label.
      $effect(() => {
        if (this.writingLoadStatus !== "retry" || !this.writingWebview.ready || !this.ctx.writingWebviewShown) return;
        const entityId = this.selected?.id;
        const key = this.writingLoadKey;
        if (!entityId || !key || this.selectedLoading) return;
        const retry = window.setTimeout(() => {
          if (this.writingLoadStatus === "retry" && this.writingLoadKey === key)
            void this.postWritingLoad(entityId, key);
        }, 500);
        return () => window.clearTimeout(retry);
      });

      $effect(() => {
        // The webview runs the AI rewrite flow itself, so it is told whether AI is on, the provider's name and the
        // editor prompt templates: after it reports ready, and again whenever any of them changes. It asks the broker
        // for nothing of this. The shell's own AI dialog stays off for it: the shell editor is not rendered here.
        void this.writingReadyCount;
        if (!this.writingWebview.mounted || !this.writingWebview.ready) return;
        const message = writingAiStateMessage({
          enabled: this.ctx.projectInfo?.aiEnabled ?? false,
          providerName: this.ctx.aiProvider.name,
          templates: this.ctx.aiPromptTemplates,
        });
        void untrack(() => this.postWritingMessage(message));
      });

      $effect(() => {
        // Editability follows the shell's state (loading, conflict, AI). The load message carries the value at its
        // posting time; this posts the changes after it.
        const editable = this.writingEditable;
        if (!this.writingWebview.ready || this.writingLoad === null || this.writingLoad.entityId !== this.selected?.id)
          return;
        if (editable === this.writingEditablePosted) return;
        this.writingEditablePosted = editable;
        void this.postWritingMessage({ type: "writing.editable", editable });
      });

      $effect(() => {
        // A revision conflict found by the shell's own save path is shown in the webview's banner.
        const conflict = this.documentConflict;
        if (
          !conflict ||
          !this.writingWebview.ready ||
          this.writingLoad === null ||
          this.writingLoad.entityId !== this.selected?.id
        )
          return;
        const message = writingConflictMessage(this.writingLoad.entityId, conflict);
        if (this.conflictChanged && message.canOverwrite)
          message.message = "The saved entry changed again. Review the latest changes before overwriting.";
        void this.postWritingMessage(message);
      });

      $effect(() => {
        // The status area that showed save errors is hidden while the webview is shown, so the webview reports them.
        const message = this.saveError;
        if (
          !message ||
          !this.writingWebview.ready ||
          this.writingLoad === null ||
          this.writingLoad.entityId !== this.selected?.id
        )
          return;
        void this.postWritingMessage({ type: "writing.save-error", entityId: this.writingLoad.entityId, message });
      });

      // The full screen belongs to the entry on screen: choosing another entry, or leaving the Writing pane, ends it.
      $effect(() => {
        void this.selected?.id;
        void this.ctx.writingWebviewShown;
        untrack(() => this.exitWritingFullscreen());
      });
    });
  }

  /** Stops the store's effects. The page calls it on teardown. */
  destroy() {
    this.selectedLoadToken++;
    this.cancelAutoSave();
    this.cancelDateFieldDirty();
    this.clearSavedMutationTimer();
    this.closeAiFieldFill();
    this.closeAiRewrite();
    this.languageLeave.releaseAll();
    this.stopEffects();
  }

  // ---- Date field drafts -------------------------------------------------------------------------------------

  dateForField(key: string) {
    return parseCalendarDate(this.fields[key]);
  }
  dateFieldRevisionKey(key: string): string | null {
    const definition = this.ctx.definitions().find((candidate) => candidate.key === key);
    if (!definition) return null;
    return fieldRevisionKey(this.ctx.namespaceForField(definition), key);
  }
  dateFieldHadPersistedValue(key: string): boolean {
    const revisionKey = this.dateFieldRevisionKey(key);
    return revisionKey ? Object.prototype.hasOwnProperty.call(this.loadedFieldRevisions, revisionKey) : false;
  }
  updateInspectorDateField(key: string, next: unknown) {
    this.fields = { ...this.fields, [key]: next };
    this.scheduleDateFieldDirty(key);
  }
  setDateCalendar(key: string, calendarId: string) {
    this.dateCalendarByField = { ...this.dateCalendarByField, [key]: calendarId };
    const previous = this.dateForField(key);
    if (!previous) {
      this.dateEditorOpen = { ...this.dateEditorOpen, [key]: true };
      return;
    }
    this.updateInspectorDateField(key, serializeCalendarDate({ ...previous, calendar: calendarId }));
  }
  openDateEditor(key: string) {
    this.dateEditorOpen = { ...this.dateEditorOpen, [key]: true };
    this.dateCalendarByField = {
      ...this.dateCalendarByField,
      [key]: this.dateCalendarByField[key] ?? GREGORIAN_CALENDAR_ID,
    };
  }
  clearDateField(key: string) {
    this.cancelDateFieldDirty(key);
    this.fields = { ...this.fields, [key]: "" };
    this.dateEditorOpen = { ...this.dateEditorOpen, [key]: false };
    const next = { ...this.dateCalendarByField };
    delete next[key];
    this.dateCalendarByField = next;
    if (this.dirtyFieldKeys.has(key) || this.dateFieldHadPersistedValue(key)) this.markEntryDirty({ fieldKey: key });
  }

  cancelDateFieldDirty(key?: string) {
    if (key) {
      const timer = this.dateFieldDirtyTimers[key];
      if (timer) {
        window.clearTimeout(timer);
        delete this.dateFieldDirtyTimers[key];
      }
      return;
    }
    for (const timerKey of Object.keys(this.dateFieldDirtyTimers)) {
      window.clearTimeout(this.dateFieldDirtyTimers[timerKey]);
      delete this.dateFieldDirtyTimers[timerKey];
    }
  }
  dateFieldDirtyApplies(key: string): boolean {
    const value = this.fields[key];
    return (
      hasMeaningfulDateValue(value) ||
      ((this.dirtyFieldKeys.has(key) || this.dateFieldHadPersistedValue(key)) && isEmptyFieldValue(value))
    );
  }
  scheduleDateFieldDirty(key: string, delay = 500) {
    if (this.dateFieldDirtyTimers[key] !== undefined) return;
    this.dateFieldDirtyTimers[key] = window.setTimeout(() => {
      delete this.dateFieldDirtyTimers[key];
      if (this.dateFieldDirtyApplies(key)) this.markEntryDirty({ fieldKey: key });
    }, delay);
  }
  /** Apply pending debounced date edits immediately so navigation and manual saves cannot drop them. */
  flushDateFieldDirty() {
    const keys = Object.keys(this.dateFieldDirtyTimers);
    if (keys.length === 0) return;
    this.cancelDateFieldDirty();
    for (const key of keys) {
      if (this.dateFieldDirtyApplies(key)) this.markEntryDirty({ fieldKey: key });
    }
  }
  hintDateCalendarsFromEras(contexts: EraContext[], persistDates = false) {
    const calendarId = firstEraCalendarId(contexts);
    if (!calendarId) return;
    for (const definition of this.ctx.chronologyDateDefinitions()) {
      const current = this.dateForField(definition.key);
      if (current && !isGregorianCalendarId(current.calendar)) continue;
      this.dateCalendarByField = { ...this.dateCalendarByField, [definition.key]: calendarId };
      if (persistDates && current) {
        this.fields = {
          ...this.fields,
          [definition.key]: serializeCalendarDate({ ...current, calendar: calendarId }),
        };
        this.markEntryDirty({ fieldKey: definition.key });
      }
    }
  }

  // ---- Dirty tracking and autosave ---------------------------------------------------------------------------

  cancelAutoSave() {
    this.autoSaveDeadline = null;
    if (this.autoSaveTimer !== null) {
      window.clearTimeout(this.autoSaveTimer);
      this.autoSaveTimer = null;
    }
  }
  scheduleAutoSave(retryDelay?: number) {
    const deadline = this.autoSaveDeadline;
    this.cancelAutoSave();
    if (this.saveValidation) return;
    if (!this.selected || !this.ctx.sectionEnabled() || this.documentConflict || this.ctx.projectDiagnostics.length > 0)
      return;
    // Five seconds total including up to 500 ms in the editor and 1 s in Writing.
    // A failed attempt uses its own backoff instead of the input deadline.
    const now = performance.now();
    const due = deadline ?? now + 3500;
    if (retryDelay === undefined) this.autoSaveDeadline = due;
    const delay = retryDelay ?? Math.min(900, Math.max(0, due - now));
    this.autoSaveTimer = window.setTimeout(() => {
      this.autoSaveTimer = null;
      void this.saveDocument();
    }, delay);
  }
  clearDirtyTracking() {
    this.pendingSave = null;
    this.dirtyDocument = false;
    this.dirtyFieldKeys.clear();
  }
  markEntryDirty(opts?: { fieldKey?: string; document?: boolean }) {
    this.documentRevision += 1;
    this.hasUnsavedChanges = true;
    this.savedAt = "";
    this.autoSaveFailureCount = 0;
    if (opts?.document) this.dirtyDocument = true;
    if (opts?.fieldKey) this.dirtyFieldKeys.add(opts.fieldKey);
    this.scheduleAutoSave();
  }
  updateDocumentBody = (value: string) => {
    // A watcher can disable editing before the editor delivers its last
    // debounced callback. Diagnostics block persistence, never draft capture.
    if (this.selectedLoading || this.selectedLoadError) return;
    this.documentBody = value;
    this.markEntryDirty({ document: true });
  };
  setEditorFullscreen = (value: boolean) => {
    this.editorFullscreen = value;
  };
  async setDocumentMode(mode: "read" | "edit") {
    if (mode === this.documentMode) return;
    if (this.documentMode === "edit" && !(await this.flushAutoSave())) return;
    this.documentMode = mode;
  }
  updateField(definition: FieldDefinition, event: Event) {
    if (this.selectedLoading || this.selectedLoadError || this.ctx.projectDiagnostics.length > 0) return;
    const target = event.currentTarget as HTMLInputElement | HTMLSelectElement;
    let value: unknown;
    if (definition.type === "boolean") {
      value = (target as HTMLInputElement).checked;
    } else if (definition.type === "number") {
      const raw = target.value;
      value = raw === "" ? "" : Number(raw);
    } else if (target instanceof HTMLSelectElement && target.multiple) {
      value = Array.from(target.selectedOptions, (option) => option.value);
    } else {
      value = target.value;
    }
    this.fields = { ...this.fields, [definition.key]: value };
    this.markEntryDirty({ fieldKey: definition.key });
  }

  flushAutoSave = async () => {
    // The Writing webview holds the editor while it is shown, so its unsent text comes first.
    if ((await this.flushWritingWebview()) === undefined) return false;
    return this.savePendingEdits(true);
  };

  private async savePendingEdits(recheckWriting = false) {
    if (this.hasPendingWritingDraft || this.writingLoadStatus === "posting" || this.writingLoadStatus === "retry")
      return false;
    this.editorRef?.flushPendingChanges();
    this.flushDateFieldDirty();
    this.cancelAutoSave();
    if (!this.hasUnsavedChanges) return true;
    const token = this.selectedLoadToken;
    if (!(await this.saveDocument()) || token !== this.selectedLoadToken) return false;
    if (recheckWriting && this.writingLoad && (await this.flushWritingWebview()) === undefined) return false;
    // Input can arrive while persistence is outstanding, even before the
    // editor's debounce fires. Retain the draft and its new timer on refusal.
    return token === this.selectedLoadToken && this.editorClean();
  }

  private editorClean() {
    this.editorRef?.flushPendingChanges();
    this.flushDateFieldDirty();
    return !this.hasUnsavedChanges && !this.hasPendingWritingDraft;
  }

  // ---- Saving ------------------------------------------------------------------------------------------------

  private applySavedRevisions(saved: SavedEntry, fields: Parameters<typeof project.saveEntry>[0]["fields"]) {
    // Only advance baselines covered by this transaction. A later read may
    // already contain another writer's revisions for text we never loaded.
    this.loadedDocumentRevision = saved.document_revision;
    if (this.writingLoad && this.writingLoad.entityId === this.selected?.id)
      this.writingLoad.revision = saved.document_revision;
    fields.forEach((field, index) => {
      const key = fieldRevisionKey(field.namespace, field.key);
      this.loadedFieldRevisions[key] = saved.field_revisions[index];
      if (isStructuredFieldValue(field.value)) this.loadedStructuredFieldKeys.add(key);
      else this.loadedStructuredFieldKeys.delete(key);
    });
  }

  async persistDocumentSnapshot(): Promise<boolean> {
    const { project } = this.ctx;
    if (
      !this.selected ||
      this.selectedLoading ||
      this.selectedLoadError ||
      !this.ctx.sectionEnabled() ||
      this.documentConflict ||
      this.ctx.projectDiagnostics.length > 0
    )
      return false;
    const entityId = this.selected.id;
    const selection = this.selectedLoadToken;
    const stillSelected = () => this.selected?.id === entityId && this.selectedLoadToken === selection;
    let acknowledged = false;
    try {
      const pending = this.pendingSave;
      if (pending && pending.revision !== this.documentRevision) {
        // A failed IPC reply is ambiguous. Never replay obsolete text or
        // use a fresh read of somebody else's edit as our own baseline.
        const saved = await project.entrySaveReceipt(pending.requestId);
        if (!stillSelected() || this.pendingSave !== pending || this.documentConflict) return false;
        if (saved) this.applySavedRevisions(saved, pending.fields);
        this.pendingSave = null;
      }
      const body = this.documentBody;
      const revision = this.documentRevision;
      const fieldsSnapshot = { ...this.fields };
      const definitionsForSave = this.ctx.definitions().filter((definition) => {
        if (definition.type === "relationship") return false;
        if (!this.dirtyFieldKeys.has(definition.key)) return false;
        const namespace = this.ctx.namespaceForField(definition);
        const key = fieldRevisionKey(namespace, definition.key);
        return shouldPersistFieldValue(
          fieldsSnapshot[definition.key],
          Object.prototype.hasOwnProperty.call(this.loadedFieldRevisions, key),
        );
      });
      const fields = definitionsForSave.map((definition) => {
        const namespace = this.ctx.namespaceForField(definition);
        const value = fieldValueForSave(definition, fieldsSnapshot[definition.key] ?? "");
        const persistedValue =
          definition.type === "date"
            ? value
              ? (parseCalendarDate(value) ?? value)
              : value
            : restoreStructuredFieldValue(
                value,
                this.loadedStructuredFieldKeys.has(fieldRevisionKey(namespace, definition.key)),
                definition.label,
              );
        return {
          entity_id: entityId,
          namespace,
          key: definition.key,
          value: persistedValue,
          revision: this.loadedFieldRevisions[fieldRevisionKey(namespace, definition.key)] ?? "",
        };
      });
      const requestId = this.pendingSave?.requestId ?? crypto.randomUUID();
      this.pendingSave = { requestId, revision, fields };
      const saved = await project.saveEntry(
        { document: { entity_id: entityId, body, format: "markdown" }, fields },
        { expectedRevision: this.loadedDocumentRevision, requestId },
      );
      if (!stillSelected()) return true;
      this.applySavedRevisions(saved, fields);
      this.pendingSave = null;
      acknowledged = true;
      // Keep saveInFlight for queue ordering, but don't show cache refreshes as writes.
      this.isSaving = false;
      this.ctx.entrySaved(entityId);
      if (this.documentRevision === revision) {
        this.hasUnsavedChanges = false;
        this.clearDirtyTracking();
        this.autoSaveFailureCount = 0;
        this.saveError = "";
        this.savedAt = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
        this.notifyWritingSaved(entityId);
        void this.ctx.loadProjectStatus(false);
        try {
          const loaded = await project.getEntity(entityId);
          if (loaded && !loaded.deleted) this.ctx.upsertEntityInCache(loaded);
        } catch {
          // Relationship OCC still refetches the source revision at create time.
        }
        if (!stillSelected()) return true;
        if (this.selected?.entity_type === "daena.timeline:era") {
          eraContextCache.invalidate(entityId);
        }
        if (definitionsForSave.some((definition) => definition.key === "startsAt")) {
          this.ctx.notifyProfileTimelineChanged(entityId);
        }
        const loadToken = this.selectedLoadToken;
        const linkedEraIds = this.relationships
          .filter((relationship) => relationship.relationship_type === "during" && relationship.source_id === entityId)
          .map((relationship) => relationship.target_id);
        if (linkedEraIds.length > 0) {
          const nextEraContexts = await this.ctx.loadEraContexts(linkedEraIds);
          if (loadToken === this.selectedLoadToken && this.selected?.id === entityId)
            this.eraContexts = nextEraContexts;
        }
      }
      return true;
    } catch (cause) {
      if (acknowledged) {
        // Failure to refresh derived state must not retry a committed mutation.
        if (stillSelected()) this.ctx.setError(friendlyError(cause));
        return true;
      }
      if (!stillSelected()) return false;
      if (isRevisionConflict(cause)) {
        this.pendingSave = null;
        try {
          const preview = await this.readConflictPreview(entityId);
          if (!stillSelected()) return false;
          this.conflictPreview = preview;
          this.conflictChanged = false;
          this.documentConflict = { paths: [], diagnostics: [] };
        } catch (error) {
          if (!stillSelected()) return false;
          this.conflictPreview = null;
          this.documentConflict = { paths: [], diagnostics: [friendlyError(error)] };
        }
        this.savedAt = "";
        this.saveError = "";
      } else {
        this.saveError = friendlyError(cause);
        this.autoSaveFailureCount += 1;
        const retryDelay = Math.min(30_000, 2_000 * 2 ** Math.min(this.autoSaveFailureCount - 1, 4));
        this.scheduleAutoSave(retryDelay);
      }
      return false;
    }
  }

  async saveDocument(): Promise<boolean> {
    this.flushDateFieldDirty();
    this.cancelAutoSave();
    if (this.saveInFlight) {
      this.saveQueued = true;
      const currentResult = await this.saveInFlight;
      if (!currentResult || !this.hasUnsavedChanges) return currentResult;
      return this.saveDocument();
    }
    if (!this.hasUnsavedChanges) return true;
    if (this.saveValidation) return false;
    this.isSaving = true;
    this.saveQueued = false;
    const operation = this.persistDocumentSnapshot();
    this.saveInFlight = operation;
    const result = await operation;
    if (this.saveInFlight === operation) this.saveInFlight = null;
    this.isSaving = false;
    const shouldSaveQueuedChanges = result && this.saveQueued && this.hasUnsavedChanges;
    this.saveQueued = false;
    return shouldSaveQueuedChanges ? this.saveDocument() : result;
  }

  // ---- Selection and load ------------------------------------------------------------------------------------

  async selectEntity(entity: Entity, recordHistory = true, reveal = true, destination?: WorkspaceSection) {
    const restoring = this.restoring;
    const instance = this.ctx.shownWebviewInstance;
    const lostTarget = () =>
      instance !== this.ctx.shownWebviewInstance ||
      (!restoring && (this.restoring || this.ctx.redirectEntry(entity.id)));
    // Home or Tree can cover this selection while another group saves the entry.
    // Restoring a tab must reload its content and revisions even when the id matches.
    if (lostTarget()) return;
    if ((this.calendarEditor || this.homeEditor) && !(await this.closeDraftEditors())) return;
    if (!restoring && this.selected?.id === entity.id) {
      if (destination) this.showEntryWorkspace(destination);
      if (reveal) this.revealEntry(entity);
      return;
    }
    if (!(await this.flushAutoSave())) return;
    if (
      this.section === "language" &&
      (!destination || destination === "language") &&
      !(await this.canLeaveLanguageSection())
    )
      return;
    // A save or Language prompt may have let another group open this entry.
    if (lostTarget()) return;
    const departure = this.currentShellLocation();
    if (this.section === "maps" && this.sandboxView?.renderer === "maps") {
      if (!(await this.leavePluginView()) || lostTarget()) return;
    }
    if (!this.editorClean()) return;
    if (recordHistory) this.ctx.recordShellDeparture(departure);
    this.editorFullscreen = false;
    // Mount the destination with the new ID in the same render. The previous
    // webview keeps its selection while the final save and leave guards run.
    if (destination) this.showEntryWorkspace(destination);
    this.selected = entity;
    this.applyCollectionTabForEntityType(entity.entity_type);
    if (this.section === "timeline") {
      this.lastTimelineEventId = entity.entity_type === "daena.timeline:event" ? entity.id : null;
    }
    if (!restoring && reveal) this.revealEntry(entity);
    this.hasUnsavedChanges = false;
    this.documentConflict = null;
    this.documentRevision = 0;
    this.clearDirtyTracking();
    this.saveError = "";
    this.ctx.setError("");
    try {
      await this.loadSelectedState(entity);
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  }

  async loadSelectedState(entity: Entity) {
    const { project } = this.ctx;
    const token = ++this.selectedLoadToken;
    const entityId = entity.id;
    const isCurrent = () => token === this.selectedLoadToken && this.selected?.id === entityId;
    this.selectedLoading = true;
    this.selectedLoadError = "";
    try {
      this.closeAiFieldFill();
      this.closeAiRewrite();
      this.documentBody = "";
      this.fields = {};
      this.relationships = [];
      this.eraContexts = [];
      this.metadataDialog = null;
      this.assets = [];
      this.mapLocations = [];
      this.loadedDocumentRevision = "";
      this.loadedFieldRevisions = {};
      this.loadedStructuredFieldKeys = new Set();
      this.clearDirtyTracking();
      const context = this.ctx.contextFor();
      const documents = await project.listDocuments(entityId);
      if (!isCurrent()) return;
      const document = documents[0];
      this.documentBody = normalizeDocument(document?.body ?? "", document?.format);
      this.loadedDocumentRevision = document?.revision ?? "";
      const storedFields = await project.listFields(entityId);
      if (!isCurrent()) return;
      const activeNamespaces = new Set(
        this.ctx
          .activeManifest()
          ?.schemas.filter((schema) => !entity.entity_type || schemaEntityTypeIds(schema).includes(entity.entity_type))
          .map((schema) => schema.namespace) ?? [],
      );
      const relevantFields = storedFields.filter(
        (field) => activeNamespaces.size === 0 || activeNamespaces.has(field.namespace),
      );
      const values = Object.fromEntries(relevantFields.map((field) => [field.key, field.value]));
      this.loadedFieldRevisions = Object.fromEntries(
        relevantFields.map((field) => [fieldRevisionKey(field.namespace, field.key), field.revision]),
      );
      this.loadedStructuredFieldKeys = new Set(
        relevantFields
          .filter((field) => isStructuredFieldValue(field.value))
          .map((field) => fieldRevisionKey(field.namespace, field.key)),
      );
      this.dateEditorOpen = {};
      this.cancelDateFieldDirty();
      const nextDateCalendars: Record<string, string> = {};
      this.fields = Object.fromEntries(
        Object.entries(values).map(([key, value]) => {
          const definition = this.ctx.definitions().find((candidate) => candidate.key === key);
          if (definition?.type === "date") {
            const date = parseCalendarDate(value);
            if (date && !isGregorianCalendarId(date.calendar)) nextDateCalendars[key] = date.calendar;
            const serialized = date ? serializeCalendarDate(date) : "";
            if (isSentinelDateValue(value)) return [key, ""];
            return [key, serialized === "" ? String(value ?? "") : serialized];
          }
          if (definition && (definition.type === "number" || definition.type === "boolean" || definition.multiple))
            return [key, value];
          return [key, fieldDisplayValue(value)];
        }),
      );
      this.dateCalendarByField = nextDateCalendars;
      this.relationships = context.module.capabilities.includes("relationship.read")
        ? (await context.relationships.list(entityId as UUID)).map((relationship) => ({
            id: relationship.id,
            source_id: relationship.sourceId,
            target_id: relationship.targetId,
            relationship_type: relationship.type,
            metadata: JSON.stringify(relationship.metadata),
            revision: relationship.revision,
          }))
        : [];
      if (!isCurrent()) return;
      this.eraContexts = await this.ctx.loadEraContexts(
        this.relationships
          .filter((relationship) => relationship.relationship_type === "during" && relationship.source_id === entityId)
          .map((relationship) => relationship.target_id),
      );
      if (!isCurrent()) return;
      this.hintDateCalendarsFromEras(this.eraContexts, false);
      const assets = await this.inspectorAssets(entityId);
      if (!isCurrent()) return;
      this.assets = assets;
      const nextMapLocations = entityId && this.ctx.mapsEnabled() ? await project.listMapLocations(entityId) : [];
      if (!isCurrent()) return;
      this.mapLocations = nextMapLocations;
      this.savedAt = "";
      void this.refreshWritingAppearanceLabels();
    } catch (cause) {
      if (isCurrent()) this.selectedLoadError = friendlyError(cause);
      throw cause;
    } finally {
      if (isCurrent()) this.selectedLoading = false;
    }
  }

  async refreshSelectedMapLocations(entityId = this.selected?.id) {
    const locations = entityId && this.ctx.mapsEnabled() ? await this.ctx.project.listMapLocations(entityId) : [];
    if (this.selected?.id === entityId) this.mapLocations = locations;
  }

  clearSelection() {
    this.clearDirtyTracking();
    this.cancelAutoSave();
    this.cancelDateFieldDirty();
    this.editorFullscreen = false;
    this.hasUnsavedChanges = false;
    this.selected = null;
    this.selectedLoading = false;
    this.selectedLoadError = "";
    this.documentBody = "";
    this.fields = {};
    this.relationships = [];
    this.eraContexts = [];
    this.metadataDialog = null;
    this.assets = [];
    this.savedAt = "";
    this.saveError = "";
    this.loadedDocumentRevision = "";
    this.loadedFieldRevisions = {};
    this.loadedStructuredFieldKeys = new Set();
    this.documentConflict = null;
    this.conflictPreview = null;
    this.ctx.resetSelectionShellState();
  }

  // ---- Conflicts ---------------------------------------------------------------------------------------------

  async reloadSelectedFromDisk() {
    if (!this.selected) return;
    const current = this.ctx.entities.find((entity) => entity.id === this.selected?.id) ?? this.selected;
    this.selected = current;
    await this.loadSelectedState(current);
    this.hasUnsavedChanges = false;
    this.documentRevision = 0;
    this.clearDirtyTracking();
    this.documentConflict = null;
    this.conflictPreview = null;
    this.savedAt = "";
    this.saveError = "";
  }

  reloadConflict = async () => {
    try {
      await this.reloadSelectedFromDisk();
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  };

  private async readConflictPreview(entityId: string) {
    const { project } = this.ctx;
    const [documents, storedFields] = await Promise.all([
      project.listDocuments(entityId),
      project.listFields(entityId),
    ]);
    const fields = this.ctx
      .definitions()
      .filter((definition) => this.dirtyFieldKeys.has(definition.key))
      .map((definition) => {
        const namespace = this.ctx.namespaceForField(definition);
        const stored = storedFields.find((field) => field.namespace === namespace && field.key === definition.key);
        return {
          key: fieldRevisionKey(namespace, definition.key),
          label: definition.label,
          revision: stored?.revision ?? "",
          value: stored ? JSON.stringify(stored.value) : "(absent)",
          structured: isStructuredFieldValue(stored?.value),
        };
      });
    return {
      body: normalizeDocument(documents[0]?.body ?? "", documents[0]?.format),
      revision: documents[0]?.revision ?? "",
      fields,
    };
  }

  overwriteConflict = async () => {
    const reviewed = this.conflictPreview;
    if (!this.selected || !reviewed || !this.documentConflict || this.documentConflict.diagnostics.length) return;
    const entityId = this.selected.id;
    const selection = this.selectedLoadToken;
    const revision = this.documentRevision;
    const current = () =>
      selection === this.selectedLoadToken && this.selected?.id === entityId && this.conflictPreview === reviewed;
    try {
      const latest = await this.readConflictPreview(entityId);
      if (!current() || revision !== this.documentRevision || this.saveValidation) return;
      if (
        latest.revision !== reviewed.revision ||
        latest.body !== reviewed.body ||
        JSON.stringify(latest.fields) !== JSON.stringify(reviewed.fields)
      ) {
        this.conflictPreview = latest;
        this.conflictChanged = true;
        return;
      }
      this.loadedDocumentRevision = reviewed.revision;
      // Untouched controls retain their original baselines.
      for (const { key, revision, structured } of reviewed.fields) {
        if (revision) this.loadedFieldRevisions[key] = revision;
        else delete this.loadedFieldRevisions[key];
        if (structured) this.loadedStructuredFieldKeys.add(key);
        else this.loadedStructuredFieldKeys.delete(key);
      }
      this.documentConflict = null;
      this.conflictPreview = null;
      if (!(await this.saveDocument()) && !this.documentConflict && !this.saveError)
        this.documentConflict = { paths: [], diagnostics: ["The draft could not be written as a new revision."] };
    } catch (cause) {
      if (!current()) return;
      this.documentConflict = { paths: [], diagnostics: [friendlyError(cause)] };
    }
  };

  /** Import also runs the leave guards. Let the user preserve a blocked
   * draft outside the checkpoint before retrying that import. */
  savePendingWritingCopy = async () => {
    const draft = this.recoverableWritingDraft;
    if (!draft || !writingMessageCurrent(draft, this.selected?.id, this.writingLoad)) return;
    const pending = this.pendingWritingDraft;
    const revision = this.documentRevision;
    try {
      const path = await this.ctx.project.saveRecoveryCopy(draft.entityId, draft.text);
      if (
        this.pendingWritingDraft === pending &&
        this.documentRevision === revision &&
        writingMessageCurrent(draft, this.selected?.id, this.writingLoad)
      ) {
        this.recoveredWritingDraft = draft;
        this.pendingWritingDraft = null;
        // The native snapshot includes the older body waiting for autosave.
        // A Markdown copy does not cover independently edited fields.
        if (this.dirtyDocument) {
          this.cancelAutoSave();
          this.documentBody = draft.text;
          this.dirtyDocument = false;
          this.hasUnsavedChanges = this.dirtyFieldKeys.size > 0;
        }
      }
      this.ctx.setError(`Draft saved as ${path}`);
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  };

  saveConflictRecoveryCopy = async () => {
    if (!this.selected) return;
    try {
      const path = await this.ctx.project.saveRecoveryCopy(this.selected.id, this.documentBody);
      this.ctx.setError(`Draft saved as ${path}`);
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  };

  // ---- Relationships -----------------------------------------------------------------------------------------

  relationshipsForDefinition(definition: FieldDefinition) {
    if (!this.selected) return [];
    return relationshipsForField(this.selected.id, this.relationships, definition);
  }

  async updateRelationshipField(
    definition: FieldDefinition,
    targetIds: string[],
    review?: { revision: string; current: () => boolean },
  ) {
    if (this.ctx.projectDiagnostics.length > 0) return;
    if (!this.selected || !definition.relationshipType) return;
    const { project } = this.ctx;
    const entityId = this.selected.id;
    const desired = new Set(targetIds);
    const current = this.relationshipsForDefinition(definition);
    const currentIds = new Set(
      current
        .map((relationship) => counterpartId(this.selected!.id, relationship, definition))
        .filter((id): id is string => Boolean(id)),
    );
    const toRemove = current.filter((relationship) => {
      const otherId = counterpartId(this.selected!.id, relationship, definition);
      return !otherId || !desired.has(otherId);
    });
    if (review && (current.length || !review.current())) return false;
    const toAdd = [...desired].filter((targetId) => !currentIds.has(targetId));
    if (toRemove.length === 0 && toAdd.length === 0) return;
    try {
      const context = this.ctx.contextOwningRelationshipType(definition.relationshipType);
      const removedIds = new Set<string>();
      for (const relationship of toRemove) {
        try {
          await context.relationships.delete(relationship.id as UUID, relationship.relationship_type, {
            expectedRevision: relationship.revision,
          });
          removedIds.add(relationship.id);
        } catch (cause) {
          if (classifyMutationError(cause).code === "relationship.missing") {
            removedIds.add(relationship.id);
            continue;
          }
          throw cause;
        }
      }
      const created: Relationship[] = [];
      for (const otherId of toAdd) {
        if (review && created.length) {
          const links = relationshipsForField(entityId, await project.listRelationships(entityId), definition);
          if (
            !review.current() ||
            links.length !== created.length ||
            links.some((link) => !created.some((saved) => saved.id === link.id && saved.revision === link.revision))
          )
            return false;
          const target = await project.getEntity(otherId);
          if (
            !target ||
            target.deleted ||
            (definition.targetEntityTypes?.length && !definition.targetEntityTypes.includes(target.entity_type ?? ""))
          )
            return false;
        }
        const endpoints = endpointsForCreate(entityId, otherId, definition);
        const source = await project.getEntity(endpoints.sourceId);
        if (review) {
          const destination = endpoints.sourceId === entityId ? source : await project.getEntity(entityId);
          if (
            !review.current() ||
            !destination?.revision ||
            destination.deleted ||
            (!created.length && destination.revision !== review.revision)
          )
            return false;
        }
        const sourceRevision = source?.revision ?? "";
        if (!sourceRevision) throw new Error("The entity revision is unavailable. Reload the project and try again.");
        if (source) this.ctx.upsertEntityInCache(source);
        const createdRelationship = await context.relationships.create(
          {
            sourceId: endpoints.sourceId as UUID,
            targetId: endpoints.targetId as UUID,
            type: definition.relationshipType,
            metadata: defaultRelationshipMetadata(definition),
          },
          { expectedRevision: sourceRevision, requestId: crypto.randomUUID() },
        );
        if (review && !review.current()) return false;
        const saved = toHostRelationship(createdRelationship);
        created.push(saved);
        // Each link is a separate committed mutation. Keep successful writes
        // visible even when a later target changes or a write fails.
        if (review) this.relationships = [...this.relationships.filter((link) => link.id !== saved.id), saved];
      }
      if (!review && this.selected?.id === entityId)
        this.relationships = [
          ...this.relationships.filter((relationship) => !removedIds.has(relationship.id)),
          ...created,
        ];
      await this.ctx.refreshAfterEntityMutation({ entityId });
      if (this.selected?.id !== entityId) return true;
      if (definition.relationshipType && isKinshipRelationshipType(definition.relationshipType)) {
        this.bumpKinshipRefresh();
      }
      if (isEraRelationshipField(definition)) {
        eraContextCache.invalidateMany(targetIds);
        this.eraContexts = await this.ctx.loadEraContexts(targetIds);
        this.hintDateCalendarsFromEras(this.eraContexts, true);
      }
      void this.refreshWritingAppearanceLabels();
      return true;
    } catch (cause) {
      if (review) throw cause;
      this.ctx.setError(friendlyError(cause));
      return false;
    }
  }

  // ---- Assets ------------------------------------------------------------------------------------------------

  // The trusted shell can also display core-owned import attachments on
  // this entry. Keep module RPC and access to other namespaces unchanged.
  private async inspectorAssets(entityId: string): Promise<Asset[]> {
    if (!this.ctx.contextFor().module.capabilities.includes("asset.read:self")) return [];
    const namespaces = new Set(this.ctx.activeManifest()?.schemas.map((schema) => schema.namespace) ?? []);
    return (await this.ctx.project.listAssets(entityId)).filter(
      (asset) =>
        asset.entity_id === entityId &&
        (namespaces.has(asset.namespace) || (asset.namespace === "daena.core" && asset.role === "attachment")),
    );
  }

  async refreshSelectedAssets() {
    const entityId = this.selected?.id;
    const token = this.selectedLoadToken;
    const assets = entityId ? await this.inspectorAssets(entityId) : [];
    if (token === this.selectedLoadToken && entityId === this.selected?.id) this.assets = assets;
  }

  attachAsset = async () => {
    if (this.ctx.projectDiagnostics.length > 0) return;
    if (!this.selected) return;
    const { project } = this.ctx;
    try {
      const selection = await project.pickFile();
      const source = typeof selection === "string" ? selection : null;
      if (!source) return;
      const filename = source.split(/[\\/]/).pop() ?? "asset";
      const asset = await project.registerAssetFile({
        entity_id: this.selected.id,
        namespace: primarySchemaNamespace(this.ctx.activeManifest()?.schemas, {
          entityType: this.selected.entity_type,
          fallback: this.ctx.activeModuleId(),
        }),
        source_path: source,
        filename,
        mime_type: mimeTypeFor(filename),
      });
      this.assets = [...this.assets, asset];
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  };

  openAssetDialog(asset: Asset) {
    if (this.ctx.projectDiagnostics.length > 0) return;
    this.assetDialog = asset;
  }

  handleAssetSave = async (update: {
    filename?: string;
    role?: "attachment" | "profile";
    referenceScope?: "entity" | "project";
  }) => {
    const current = this.assetDialog;
    if (!current) return;
    this.assetBusyId = current.id;
    try {
      await this.ctx.project.updateAssetMetadata(current.id, update, current.revision);
      await this.refreshSelectedAssets();
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
      throw cause;
    } finally {
      this.assetBusyId = null;
    }
  };

  handleAssetDelete = async () => {
    const current = this.assetDialog;
    if (!current) return;
    if (
      !(await this.ctx.confirmDialog({
        title: `Delete ${current.filename}?`,
        message: "This file will be permanently removed from the project and the checkpoint. This cannot be undone.",
        confirmLabel: "Delete",
        danger: true,
      }))
    )
      return;
    this.assetBusyId = current.id;
    try {
      await this.ctx.project.deleteAsset(current.id, current.revision);
      await this.refreshSelectedAssets();
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
      throw cause;
    } finally {
      this.assetBusyId = null;
    }
  };

  handleAssetReplace = async () => {
    const current = this.assetDialog;
    if (!current) return;
    const { project } = this.ctx;
    const selection = await project.pickFile();
    const source = typeof selection === "string" ? selection : null;
    if (!source) return;
    const replacementName = source.split(/[\\/]/).pop() ?? "replacement";
    if (
      !(await this.ctx.confirmDialog({
        title: `Replace ${current.filename}?`,
        message: `Use ${replacementName} as the new content? The attachment name and metadata will stay unchanged.`,
        confirmLabel: "Replace",
      }))
    )
      return;
    this.assetBusyId = current.id;
    try {
      await project.replaceAssetFile(current.id, source, mimeTypeFor(replacementName), current.revision);
      await this.refreshSelectedAssets();
      // refresh dialog with new revision
      const refreshed = this.assets.find((a) => a.id === current.id) ?? null;
      if (refreshed) this.assetDialog = refreshed;
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
      throw cause;
    } finally {
      this.assetBusyId = null;
    }
  };

  // ---- Collection, scroll and panes --------------------------------------------------------------------------

  bumpCollectionRefresh() {
    if (this.collectionListElement) this.queueCollectionScroll(this.section, this.collectionListElement.scrollTop);
    this.collectionRefreshEpoch += 1;
  }

  bumpKinshipRefresh() {
    this.kinshipRefreshEpoch += 1;
    void this.refreshSelectedKinship();
  }

  async refreshSelectedKinship() {
    if (!this.selected || this.ctx.projectDiagnostics.length > 0) return;
    const entityId = this.selected.id;
    const context = this.ctx.contextFor();
    if (!context.module.capabilities.includes("relationship.read")) return;
    try {
      const listed = await context.relationships.list(entityId as UUID);
      if (this.selected?.id !== entityId) return;
      this.relationships = listed.map((relationship) => toHostRelationship(relationship));
    } catch {
      // Keep the prior inspector relationships if the refresh fails.
    }
  }

  private activateWorkbench(section: WorkspaceSection) {
    const previous = this.collectionQuery.section;
    if (section === previous) return;
    this.resetLayoutView();
    this.lastVisiblePanes = null;
    this.inactiveWorkbenches.set(previous, {
      query: this.collectionQuery,
      expandedGroups: this.expandedGroups,
      collapsedGroups: this.collapsedGroups,
      visibility: this.workbenchPaneVisibility,
      widths: this.workbenchPaneWidths,
      restoredPanes: this.restoredWorkspacePaneDimensions,
    });

    this.collectionQueryRestoring = true;
    const saved = this.inactiveWorkbenches.get(section);
    this.inactiveWorkbenches.delete(section);
    this.collectionQuery = saved?.query ?? loadCollectionQuery(section);
    this.collapsedGroups = saved?.collapsedGroups ?? new Set();
    this.expandedGroups = saved?.expandedGroups ?? new Set();
    this.restoredWorkspacePaneDimensions = saved?.restoredPanes ?? null;
    if (saved) {
      this.workbenchPaneVisibility = saved.visibility;
      this.workbenchPaneWidths = saved.widths;
    } else {
      const layout = loadWorkbenchLayout(section);
      this.workbenchPaneVisibility = layout.visibility;
      this.workbenchPaneWidths = { collection: layout.collectionWidth, inspector: layout.inspectorWidth };
    }
    void tick().then(() => {
      this.collectionQueryRestoring = false;
    });
  }

  resetProjectWorkbench() {
    this.lastTimelineEventId = null;
    this.resetLayoutView();
    this.beforeSearch.delete(this.collectionQuery);
    this.inactiveWorkbenches.clear();
    this.lastVisiblePanes = null;
    this.collectionScrollBySection = {};
    this.pendingCollectionScroll = null;
    this.specializedSurfaceScrollByKey = {};
    this.pendingSpecializedSurfaceScroll = null;
    this.expandedGroups = new Set();
    this.collapsedGroups = new Set();
    this.collectionQueryRestoring = false;
    this.collectionQuery.textSearch = "";
    this.restoredWorkspacePaneDimensions = null;
  }

  setCollectionSearch(text: string) {
    const query = this.collectionQuery;
    if (!query.textSearch.trim() && text.trim()) {
      this.beforeSearch.set(query, {
        scope: this.collectionScopeKey,
        page: query.page,
        scrollTop: this.currentWorkspaceCollectionLocation().scrollTop,
      });
    }
    query.textSearch = text;
  }

  get searchMatch() {
    if (!this.collectionQuery.textSearch.trim() || this.collectionLoading || this.collectionError) return null;
    return this.collectionPage.items[this.searchIndex] ?? null;
  }

  clearCollectionFilters() {
    this.collectionQuery.excludedTypes = [];
    this.setCollectionSearch("");
    this.filterOpen = false;
    if (this.selected) this.revealCollectionRow(this.selected);
  }

  groupExpanded(type: string, count: number, onlyGroup: boolean) {
    if (this.collapsedGroups.has(type)) return false;
    return this.expandedGroups.has(type) || (onlyGroup && count <= 12);
  }

  toggleGroup(type: string, expanded = this.expandedGroups.has(type)) {
    const open = new Set(this.expandedGroups);
    const closed = new Set(this.collapsedGroups);
    (expanded ? open : closed).delete(type);
    (expanded ? closed : open).add(type);
    this.expandedGroups = open;
    this.collapsedGroups = closed;
  }

  currentWorkspaceCollectionLocation(): WorkspaceCollectionLocation {
    const section = this.section;
    const pendingScrollTop =
      this.pendingCollectionScroll?.section === section ? this.pendingCollectionScroll.scrollTop : null;
    return {
      query: {
        textSearch: this.collectionQuery.textSearch,
        sortField: this.collectionQuery.sortField,
        sortDir: this.collectionQuery.sortDir,
        pageSize: this.collectionQuery.pageSize,
        page: this.collectionQuery.page,
        excludedTypes: [...this.collectionQuery.excludedTypes].sort(),
        viewMode: this.collectionQuery.viewMode,
      },
      expandedGroups: [...this.expandedGroups].sort(),
      ...(this.collapsedGroups.size ? { collapsedGroups: [...this.collapsedGroups].sort() } : {}),
      scrollTop:
        pendingScrollTop ?? this.collectionListElement?.scrollTop ?? this.collectionScrollBySection[section] ?? 0,
    };
  }

  async applyWorkspaceCollectionLocation(location: WorkspaceCollectionLocation) {
    this.collectionQueryRestoring = true;
    this.collectionQuery = {
      section: this.section,
      ...location.query,
      excludedTypes: [...location.query.excludedTypes],
    };
    this.expandedGroups = new Set(location.expandedGroups);
    this.collapsedGroups = new Set(location.collapsedGroups);
    this.queueCollectionScroll(this.section, location.scrollTop);
    await tick();
    this.collectionQueryRestoring = false;
  }

  rememberCollectionScroll = () => {
    if (!this.collectionListElement) return;
    this.collectionScrollBySection[this.section] = this.collectionListElement.scrollTop;
  };

  queueCollectionScroll(target: WorkspaceSection, scrollTop: number) {
    this.collectionScrollBySection[target] = scrollTop;
    this.pendingCollectionScroll = { section: target, scrollTop };
  }

  setPanelWidth(width: number) {
    const next = Math.round(width);
    if (!Number.isFinite(next) || next < 0) return;
    // Folding zeros every child rect. Keep the last visible tracks for history without changing preferences.
    this.panelFolded = next === 0;
    if (this.panelFolded) return;
    const previous = this.groupSize;
    this.panelWidth = next;
    if (previous !== this.groupSize) this.openPanel = null;
    if (this.restoredWorkspacePaneDimensions) this.restoredWorkspacePaneDimensions.viewportWidth = next;
    this.lastVisiblePanes = this.currentWorkspacePaneDimensions();
  }

  currentWorkspacePaneDimensions(): WorkspacePaneDimensions {
    if (this.panelFolded && this.lastVisiblePanes) return { ...this.lastVisiblePanes };
    // History keeps the preferred desktop widths even while a panel covers the editor.
    return {
      ...this.activePaneDimensions(),
      contentWidth: measuredPaneWidth(this.contentPaneElement, this.restoredWorkspacePaneDimensions?.contentWidth ?? 0),
    };
  }

  async restoreWorkspacePaneDimensions(panes: WorkspacePaneDimensions) {
    this.lastVisiblePanes = null;
    const viewportWidth = this.panelWidth || panes.viewportWidth;
    // Older snapshots can contain the width of a stacked row instead of a resizable track.
    const { collectionWidth, inspectorWidth } = panes;
    this.restoredWorkspacePaneDimensions =
      panes.viewportWidth > 0 && Math.abs(panes.viewportWidth - viewportWidth) <= 2
        ? {
            ...panes,
            collectionWidth:
              collectionWidth >= collectionPaneMin && collectionWidth <= collectionPaneMax
                ? collectionWidth
                : this.workbenchPaneWidths.collection,
            inspectorWidth:
              inspectorWidth >= inspectorPaneMin && inspectorWidth <= inspectorPaneMax
                ? inspectorWidth
                : this.workbenchPaneWidths.inspector,
          }
        : null;
    await tick();
  }

  persistWorkbenchLayout() {
    saveWorkbenchLayout(this.section, {
      visibility: this.workbenchPaneVisibility,
      collectionWidth: this.workbenchPaneWidths.collection,
      inspectorWidth: this.workbenchPaneWidths.inspector,
    });
  }

  activePaneDimensions(): WorkspacePaneDimensions {
    return {
      collectionWidth: this.restoredWorkspacePaneDimensions?.collectionWidth || this.workbenchPaneWidths.collection,
      contentWidth: this.restoredWorkspacePaneDimensions?.contentWidth || 640,
      inspectorWidth: this.restoredWorkspacePaneDimensions?.inspectorWidth || this.workbenchPaneWidths.inspector,
      viewportWidth: this.panelWidth,
    };
  }

  resizeWorkbenchPane(pane: "collection" | "inspector", delta: number) {
    const panes = this.activePaneDimensions();
    if (pane === "collection")
      panes.collectionWidth = Math.max(collectionPaneMin, Math.min(collectionPaneMax, panes.collectionWidth + delta));
    else panes.inspectorWidth = Math.max(inspectorPaneMin, Math.min(inspectorPaneMax, panes.inspectorWidth + delta));
    this.workbenchPaneWidths = {
      collection: panes.collectionWidth,
      inspector: panes.inspectorWidth,
    };
    this.restoredWorkspacePaneDimensions = panes;
    this.persistWorkbenchLayout();
  }

  resetWorkbenchPane(pane: "collection" | "inspector") {
    const panes = this.activePaneDimensions();
    if (pane === "collection") panes.collectionWidth = collectionPaneDefault;
    else panes.inspectorWidth = inspectorPaneDefault;
    this.workbenchPaneWidths = {
      collection: panes.collectionWidth,
      inspector: panes.inspectorWidth,
    };
    this.restoredWorkspacePaneDimensions = panes;
    this.persistWorkbenchLayout();
  }

  canToggleWorkbenchPane(pane: WorkbenchPane) {
    const visible = this.workbenchPaneVisibility;
    return (
      !visible[pane] ||
      (pane !== "content" && visible.content) ||
      (pane !== "collection" && visible.collection) ||
      (pane !== "inspector" && this.section !== "language" && visible.inspector)
    );
  }

  resetLayoutView() {
    this.layoutMenuOpen = false;
    this.openPanel = null;
    this.layoutMode = null;
  }

  togglePanel(pane: "collection" | "inspector") {
    if (this.openPanel === pane) {
      this.openPanel = null;
    } else if (this.layout.wide && !this.layoutMode && this.workbenchPaneVisibility.content) {
      void this.toggleWorkbenchPane(pane);
    } else if (
      pane === "collection" &&
      this.openPanel &&
      !this.layout.compact &&
      !this.layoutMode &&
      this.workbenchPaneVisibility.collection
    ) {
      this.openPanel = null;
    } else if (this.layout[pane]) {
      this.layoutMode = "focus";
    } else {
      this.openPanel = pane;
    }
  }

  revealEntry(entity: Entity) {
    this.openPanel = null;
    if (this.layoutMode === "browse") this.layoutMode = null;
    if (!this.workbenchPaneVisibility.content) {
      this.workbenchPaneVisibility = { ...this.workbenchPaneVisibility, content: true };
      this.persistWorkbenchLayout();
    }
    this.revealCollectionRow(entity);
  }

  private revealCollectionRow(entity: Entity) {
    const type = entity.entity_type ?? "__uncategorized";
    this.revealRowId = entity.id;
    if (
      this.collectionQuery.viewMode === "grouped" &&
      !this.collectionQuery.textSearch.trim() &&
      !this.expandedGroups.has(type)
    ) {
      this.toggleGroup(type);
    }
  }

  async toggleWorkbenchPane(pane: WorkbenchPane) {
    if (!this.canToggleWorkbenchPane(pane)) return;
    // Hiding the content column tears down the Language and Writing webviews, so save and ask them first.
    if (pane === "content" && this.workbenchPaneVisibility.content) {
      if (!(await this.flushAutoSave())) return;
      if (!(await this.canLeaveLanguageSection())) return;
      if (!this.canToggleWorkbenchPane(pane)) return;
    }
    const visible = !this.workbenchPaneVisibility[pane];
    this.workbenchPaneVisibility = { ...this.workbenchPaneVisibility, [pane]: visible };
    this.persistWorkbenchLayout();
    if (pane === "content" && !visible) this.editorFullscreen = false;
  }

  currentSpecializedSurfaceScrollTop() {
    const key = this.specializedSurfaceKey();
    if (!key) return 0;
    return this.pendingSpecializedSurfaceScroll?.key === key
      ? this.pendingSpecializedSurfaceScroll.scrollTop
      : (this.specializedSurfaceElement?.scrollTop ?? this.specializedSurfaceScrollByKey[key] ?? 0);
  }

  rememberSpecializedSurfaceScroll = (scrollTop: number) => {
    const key = this.specializedSurfaceKey();
    if (!key) return;
    this.specializedSurfaceScrollByKey[key] = scrollTop;
    if (this.pendingSpecializedSurfaceScroll?.key === key) this.pendingSpecializedSurfaceScroll = null;
  };

  async restoreSpecializedSurfaceScroll(location: ShellLocation) {
    if (location.kind === "home" || location.kind === "settings" || location.kind === "project") return;
    const key = specializedSurfaceKeyForLocation(location);
    if (!key) return;
    this.pendingSpecializedSurfaceScroll = { key, scrollTop: location.surfaceScrollTop };
    this.specializedSurfaceScrollByKey[key] = location.surfaceScrollTop;
    const pending = this.pendingSpecializedSurfaceScroll;
    await tick();
    // Painting this surface must not hold navigation (and the other group's
    // native editor) open while the window is hidden.
    window.requestAnimationFrame(() => {
      if (this.pendingSpecializedSurfaceScroll !== pending || this.specializedSurfaceKey() !== key) return;
      const element = this.specializedSurfaceElement;
      if (!element) return;
      element.scrollTop = pending.scrollTop;
      this.specializedSurfaceScrollByKey[key] = element.scrollTop;
      this.pendingSpecializedSurfaceScroll = null;
    });
  }

  // ---- Manuscript outline and Writing appearance labels ------------------------------------------------------

  queryWritingPartOf = async (entityIds: string[]) => {
    if (entityIds.length === 0 || !this.ctx.projectInfo?.root) return [];
    const context = this.ctx.contextFor("writing");
    const items: Array<{
      id: string;
      sourceId: string;
      targetId: string;
      type: string;
      metadata?: unknown;
    }> = [];
    let offset = 0;
    while (true) {
      const page = await context.relationships.query({
        entityIds: entityIds as UUID[],
        relationshipTypes: [WRITING_PART_OF],
        direction: "any",
        offset,
        limit: 200,
      });
      items.push(...page.items);
      if (!page.hasMore || page.items.length === 0) break;
      offset += page.items.length;
    }
    return partOfEdgesFromRelationships(
      items.map((relationship) => ({
        id: relationship.id,
        source_id: relationship.sourceId,
        target_id: relationship.targetId,
        relationship_type: relationship.type,
        metadata: relationship.metadata,
      })),
    );
  };

  async listManuscriptOutlineSummaries(
    entityTypes: string[],
    excludedEntityTypes: string[],
    sortField: SortField,
    sortDirection: SortDirection,
  ): Promise<{ items: Entity[]; truncated: boolean }> {
    const items: Entity[] = [];
    let offset = 0;
    while (items.length < MANUSCRIPT_OUTLINE_CAP) {
      const limit = Math.min(200, MANUSCRIPT_OUTLINE_CAP - items.length);
      const page = await this.ctx.project.queryEntities({
        entityTypes,
        excludedEntityTypes,
        sortField,
        sortDirection,
        offset,
        limit,
      });
      items.push(...page.items);
      if (!page.has_more || page.items.length === 0) return { items, truncated: false };
      offset += page.items.length;
    }
    return { items, truncated: true };
  }

  async manuscriptContainmentLabels(seed: string[]): Promise<Record<string, string>> {
    const edges = await collectPartOfEdges(seed, this.queryWritingPartOf);
    const ids = new Set(seed);
    for (const edge of edges) {
      ids.add(edge.sourceId);
      ids.add(edge.targetId);
    }
    const names = new Map<string, string>();
    for (const entity of [...this.manuscriptOutlineEntities, ...this.ctx.entities, ...this.collectionPage.items]) {
      if (ids.has(entity.id)) names.set(entity.id, entity.name);
    }
    const missing = [...ids].filter((id) => !names.has(id));
    for (let index = 0; index < missing.length; index += 500) {
      const loaded = await this.ctx.contextFor("writing").entities.getMany(missing.slice(index, index + 500) as UUID[]);
      for (const entity of loaded) names.set(entity.id, entity.name);
    }
    const parents = parentByChild(edges);
    const labels: Record<string, string> = {};
    for (const id of seed) labels[id] = appearanceLabel(containmentNames(id, parents, names));
    return labels;
  }

  async refreshWritingAppearanceLabels() {
    if (!this.selected) {
      this.writingAppearanceLabels = {};
      return;
    }
    const sources = [
      ...new Set(
        this.relationships
          .filter(
            (relationship) =>
              relationship.relationship_type === WRITING_FEATURES && relationship.target_id === this.selected!.id,
          )
          .map((relationship) => relationship.source_id),
      ),
    ];
    if (sources.length === 0) {
      this.writingAppearanceLabels = {};
      return;
    }
    try {
      const edges = await collectPartOfEdges(sources, this.queryWritingPartOf);
      const ids = new Set(sources);
      for (const edge of edges) {
        ids.add(edge.sourceId);
        ids.add(edge.targetId);
      }
      const names = new Map<string, string>();
      for (const entity of this.ctx.entities) {
        if (ids.has(entity.id)) names.set(entity.id, entity.name);
      }
      const missing = [...ids].filter((id) => !names.has(id));
      if (missing.length > 0) {
        const loaded = await this.ctx.contextFor("writing").entities.getMany(missing as UUID[]);
        for (const entity of loaded) names.set(entity.id, entity.name);
      }
      const parents = parentByChild(edges);
      const labels: Record<string, string> = {};
      for (const id of sources) labels[id] = appearanceLabel(containmentNames(id, parents, names));
      this.writingAppearanceLabels = labels;
    } catch {
      this.writingAppearanceLabels = {};
    }
  }

  toggleManuscriptOutlineNode(id: string) {
    const next = new Set(this.manuscriptExpanded);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    this.manuscriptExpanded = next;
  }

  // ---- Which surface is open ---------------------------------------------------------------------------------

  async leavePluginView(): Promise<boolean> {
    if (!(await this.resolveDirtyMapSession())) return false;
    if (!this.editorClean()) return false;
    await this.releasePluginView();
    return this.editorClean();
  }

  /** Only called after every affected editor agrees. Pooled content panes own their own mounts. */
  async releasePluginView() {
    const pluginId = this.sandboxView?.renderer === "webview" ? this.sandboxView.plugin.id : null;
    const instanceId = this.ctx.shownWebviewInstance;
    // Only release the dirty marker once all departure guards have agreed.
    const mapId = this.currentMapId();
    if (this.sandboxView?.renderer === "maps" && mapId) delete this.mapSaveStates[mapId];
    this.editorFullscreen = false;
    this.hostView = null;
    this.sandboxView = null;
    this.clearMapFocus();
    this.cancelMapPick();
    this.mapReconcileNotice = "";
    if (pluginId) await this.ctx.closePluginWebview(pluginId, instanceId);
  }

  /** The projection whose sandbox webview is the open full surface, if any. */
  projectionSandboxKey(): ProjectionSandboxKey | null {
    if (!this.sandboxView || this.sandboxView.renderer !== "webview" || !this.sandboxView.view) return null;
    const pluginId = this.sandboxView.plugin.id;
    const viewId = this.sandboxView.view.id;
    const keys = Object.keys(PROJECTION_SANDBOXES) as ProjectionSandboxKey[];
    return (
      keys.find(
        (key) => PROJECTION_SANDBOXES[key].pluginId === pluginId && PROJECTION_SANDBOXES[key].viewId === viewId,
      ) ?? null
    );
  }

  /** True while the given projection is open, or any projection when `key` is omitted. */
  projectionSandboxOpen(key?: ProjectionSandboxKey): boolean {
    const open = this.projectionSandboxKey();
    return open !== null && (key === undefined || open === key);
  }

  applyCollectionTabForEntityType(entityType: string | null) {
    const owner = this.ctx.sectionForEntityType(entityType) ?? this.section;
    const tab = collectionTabForEntityType(this.ctx.collectionTabsFor(owner), entityType);
    if (!tab) return;
    if (owner === "writing") this.writingView = tab.id;
    if (owner === "timeline") this.timelineView = tab.id;
  }

  currentWorkspaceLocationView(): WorkspaceLocationView {
    if (this.section === "lore") {
      if (this.loreWikiOpen) return "wiki";
      if (this.projectionSandboxOpen("lore")) return "graph";
      return "library";
    }
    if (this.section === "timeline") {
      if (this.projectionSandboxOpen("timeline")) return "timeline";
      return this.timelineView;
    }
    if (this.section === "writing") return this.writingView;
    if (this.section === "houses") return this.housesView;
    return "default";
  }

  currentModuleState(): Record<string, unknown> | null {
    if (this.section === "language") return { pane: this.languagePane };
    if (this.section === "houses" && this.housesView === "tree")
      return (this.treeSession as Record<string, unknown> | null) ?? null;
    return null;
  }

  restoreModuleState(section: WorkspaceSection, state: Record<string, unknown> | null | undefined) {
    if (section === "language") {
      this.requestLanguagePane(state && isLanguagePane(state.pane) ? state.pane : "overview");
      return;
    }
    if (section === "houses") {
      this.treeSession = (state as TreeSession | null) ?? null;
    }
  }

  specializedSurfaceKey(): string | null {
    if (this.hostView) return `plugin:${this.hostView.plugin.id}:${this.hostView.view.id}`;
    const projection = this.projectionSandboxKey();
    if (projection) return PROJECTION_SANDBOXES[projection].surfaceKey;
    if (this.sandboxView?.view && this.sandboxView.renderer !== "maps") {
      return `plugin:${this.sandboxView.plugin.id}:${this.sandboxView.view.id}`;
    }
    if (this.loreWikiOpen) return "workspace:lore:wiki";
    if (this.section === "houses" && this.housesView === "tree") return "workspace:houses:tree";
    return null;
  }

  currentShellLocation(): ShellLocation {
    if (this.showSettings && this.settingsSurface === "project")
      return { kind: "project", section: this.projectSection };
    if (this.showSettings) return { kind: "settings", section: this.settingsSection };
    if (this.projectHomeOpen) return { kind: "home" };
    if (this.hostView) {
      return {
        kind: "plugin",
        key: `${this.hostView.plugin.id}:${this.hostView.view.id}`,
        section: this.section,
        entityId: this.selected?.id ?? null,
        surfaceScrollTop: this.currentSpecializedSurfaceScrollTop(),
      };
    }
    if (this.sandboxView?.view && !this.projectionSandboxOpen()) {
      return {
        kind: "plugin",
        key: `${this.sandboxView.plugin.id}:${this.sandboxView.view.id}`,
        section: this.section,
        entityId: this.selected?.id ?? null,
        surfaceScrollTop: this.currentSpecializedSurfaceScrollTop(),
        moduleState: null,
      };
    }
    return {
      kind: "workspace",
      section: this.section,
      view: this.currentWorkspaceLocationView(),
      entityId: this.section === "houses" && this.housesView === "tree" ? this.treeRootId : (this.selected?.id ?? null),
      writingView: this.writingView,
      timelineView: this.timelineView,
      collection: this.currentWorkspaceCollectionLocation(),
      panes: this.currentWorkspacePaneDimensions(),
      surfaceScrollTop: this.currentSpecializedSurfaceScrollTop(),
      moduleState: this.currentModuleState(),
    };
  }

  async openHostView(
    plugin: PluginAdminEntry,
    view: PluginAdminEntry["views"][number],
    departure = this.currentShellLocation(),
  ) {
    if (!(await this.ctx.dismissSettings())) return;
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.hostView = { plugin, view };
  }

  async openPluginView(item: PluginNavigationItem, departure = this.currentShellLocation()) {
    if (!this.restoring && this.selected && this.ctx.redirectEntry(this.selected.id)) return;
    if (!(await this.flushAutoSave())) return;
    if (this.section === "language" && !(await this.canLeaveLanguageSection())) return;
    if (item.renderer === "maps") {
      if (!(await this.ctx.dismissSettings())) return;
      const canvas = this.selected?.entity_type === "daena.maps:canvas" ? this.selected : null;
      const mapId = canvas?.id ?? this.currentMapId();
      if (this.sandboxView?.renderer === "maps") {
        const mapsWelcome = this.sandboxView.view === null;
        if ((mapId === null && mapsWelcome) || (mapId !== null && !mapsWelcome)) return;
      }
      if (!(await this.leavePluginView())) return;
      if (mapId) this.mapsEditorMode = canvas ? "canvas" : "vector";
      this.clearMapFocus();
      this.ctx.recordShellDeparture(departure);
      this.projectHomeOpen = false;
      this.loreWikiOpen = false;
      this.section = "maps";
      this.sandboxView = mapId
        ? { plugin: item.plugin, view: item.view, renderer: "maps" }
        : { plugin: item.plugin, view: null, renderer: "maps" };
      if (mapId) this.mapsEditorKey = mapId;
      else if (!this.sandboxView.view) this.mapsEditorKey = "welcome";
      return;
    }
    if (item.renderer === "host") {
      await this.openHostView(item.plugin, item.view, departure);
      return;
    }
    if (!(await this.ctx.dismissSettings())) return;
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.sandboxView = { plugin: item.plugin, view: item.view, renderer: "webview" };
  }

  /** Reveal an entry without reviving a covered Wiki article or tree root. */
  showEntryWorkspace(section: WorkspaceSection) {
    this.loreWikiOpen = false;
    this.loreWikiEntityId = null;
    if (section === "houses") this.housesView = "houses";
    this.section = section;
    this.projectHomeOpen = false;
  }

  searchResultSection(entity: Entity): WorkspaceSection {
    const owner = this.ctx.workspaceSectionOrder.find((target) =>
      this.ctx
        .manifestForWorkspaceSection(target)
        ?.schemas.some((schema) => schemaEntityTypeIds(schema).includes(entity.entity_type ?? "")),
    );
    return owner ?? "lore";
  }

  /** Resolve the same view as selectEntity or selectSearchResult without
   * mounting a temporary editor in a full group. */
  entryTabIdentity(entityId: string, search: boolean) {
    const entity = this.ctx.entities.find((entry) => entry.id === entityId);
    const section = search && entity ? this.searchResultSection(entity) : this.section;
    let view = "default";
    if (section === "lore") view = !search && this.loreWikiOpen ? "wiki" : "library";
    if (section === "houses") view = search ? "houses" : this.housesView;
    if (section === "writing" || section === "timeline") {
      const tab = entity && collectionTabForEntityType(this.ctx.collectionTabsFor(section), entity.entity_type);
      view = tab?.id ?? (section === "writing" ? this.writingView : this.timelineView);
    }
    return tabIdentity({ kind: "workspace", section, view, entityId });
  }

  private openingSearchResult = false;

  async selectSearchResult(entity: Entity) {
    if (this.ctx.redirectEntry(entity.id)) return;
    if (!(await this.flushAutoSave())) return;
    const nextSection = this.searchResultSection(entity);
    if (!this.ctx.enabledWorkspaceSections().includes(nextSection)) {
      this.ctx.setError(
        `Enable ${this.ctx.manifestForWorkspaceSection(nextSection)?.name ?? nextSection} in Project → Extensions to open ${entity.name}.`,
      );
      return;
    }
    if (this.section === "language" && nextSection !== "language" && !(await this.canLeaveLanguageSection())) return;
    const departure = this.currentShellLocation();
    if (this.showSettings && !(await this.ctx.dismissSettings())) return;
    if (!(await this.leavePluginView()) || this.ctx.redirectEntry(entity.id)) return;
    this.ctx.recordShellDeparture(departure);
    if (this.section === nextSection) this.collectionQuery.textSearch = "";
    this.openingSearchResult = true;
    try {
      this.ctx.clearGlobalQuery();
      await this.selectEntity(entity, false, true, nextSection);
    } finally {
      this.openingSearchResult = false;
    }
  }

  async switchSection(next: WorkspaceSection, fromSidebar = false) {
    // History and new tabs supply their own destination. Only a sidebar
    // return to Events should resume the event this pane was reading.
    const resume =
      fromSidebar &&
      !this.restoring &&
      next === "timeline" &&
      this.section !== next &&
      this.timelineView === "events" &&
      this.lastTimelineEventId;
    const event = resume ? await this.resolveShellEntity(resume) : null;
    const resumeEvent = event?.entity_type === "daena.timeline:event" ? event : null;
    // A tree keeps its root even across sections. Home and settings can also
    // cover a selection that has since become live in the other group.
    const redirectsRetainedEntry = () => {
      if (this.restoring) return false;
      if (resumeEvent) return this.ctx.redirectEntry(resumeEvent.id);
      const target =
        next === "houses" && this.housesView === "tree"
          ? this.treeRootId
          : this.section === next && (this.projectHomeOpen || this.showSettings)
            ? this.selected?.id
            : null;
      return !!target && this.ctx.redirectEntry(target);
    };
    if (redirectsRetainedEntry()) return;
    if (!(await this.flushAutoSave())) return;
    if (
      this.section === next &&
      !this.projectHomeOpen &&
      (next !== "maps" || this.sandboxView?.renderer === "maps") &&
      !this.showSettings
    )
      return;
    if (this.section === "language" && next !== "language" && !(await this.canLeaveLanguageSection())) return;
    const departure = this.currentShellLocation();
    if (!(await this.ctx.dismissSettings())) return;
    if (!(await this.leavePluginView()) || redirectsRetainedEntry()) return;
    this.ctx.recordShellDeparture(departure);
    const sectionChanged = this.section !== next;
    this.section = next;
    this.queueCollectionScroll(next, this.collectionScrollBySection[next] ?? 0);
    this.projectHomeOpen = false;
    if (sectionChanged) this.clearSelection();
    if (resumeEvent) await this.selectEntity(resumeEvent, false);
  }

  openProjectHome = async () => {
    if (!this.ctx.ready || (this.projectHomeOpen && !this.showSettings && !this.hostView && !this.sandboxView)) return;
    if (!(await this.flushAutoSave())) return;
    if (this.section === "language" && !(await this.canLeaveLanguageSection())) return;
    const departure = this.currentShellLocation();
    if (!(await this.ctx.dismissSettings())) return;
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = true;
    this.ctx.clearGlobalQuery();
  };

  async reconcileWorkspaceSection() {
    if (this.ctx.enabledWorkspaceSections().includes(this.section)) return;
    if (!(await this.flushAutoSave())) return;
    if (!(await this.leavePluginView())) return;
    this.section = this.ctx.enabledWorkspaceSections()[0] ?? "lore";
    this.clearSelection();
    this.editorFullscreen = false;
  }

  async switchWritingView(next: WritingView) {
    const tabs = this.ctx.collectionTabsFor("writing");
    const resolved = tabs.some((tab) => tab.id === next) ? next : (tabs[0]?.id ?? next);
    if (!(await this.flushAutoSave())) return;
    if (this.writingView === resolved && !this.projectHomeOpen) return;
    const departure = this.currentShellLocation();
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.writingView = resolved;
    this.clearSelection();
    this.collectionQuery.textSearch = "";
  }

  async switchTimelineView(next: TimelineView) {
    const tabs = this.ctx.collectionTabsFor("timeline");
    const resolved = tabs.some((tab) => tab.id === next) ? next : (tabs[0]?.id ?? next);
    if (!(await this.flushAutoSave())) return;
    if (this.timelineView === resolved && !this.projectHomeOpen && !this.projectionSandboxOpen()) return;
    const departure = this.currentShellLocation();
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.timelineView = resolved;
    this.lastTimelineEventId = null;
    this.clearSelection();
    this.collectionQuery.textSearch = "";
  }

  async switchHousesView(next: WorkspaceLocationView) {
    const allowed: WorkspaceLocationView[] = ["houses", "tree"];
    const resolved = allowed.includes(next) ? next : "houses";
    if (!(await this.flushAutoSave())) return;
    if (this.section === "houses" && this.housesView === resolved && !this.projectHomeOpen) {
      if (!this.restoring && resolved === "tree" && this.treeRootId) {
        this.ctx.recordShellDeparture(this.currentShellLocation());
        this.treeRootId = null;
        this.treeSession = null;
      }
      return;
    }
    // Tree and Houses retain separate targets. The other group can have
    // acquired the covered entry since this group last displayed it.
    const redirected = () => {
      const id = resolved === "tree" ? this.treeRootId : this.selected?.id;
      return !this.restoring && !!id && this.ctx.redirectEntry(id);
    };
    if (redirected()) return;
    const departure = this.currentShellLocation();
    if (!(await this.leavePluginView()) || redirected()) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    if (this.section !== "houses") this.section = "houses";
    this.housesView = resolved;
  }

  async switchLanguagePane(next: LanguagePane) {
    if (!(await this.flushAutoSave())) return;
    if (this.languagePane === next && !this.projectHomeOpen && this.section === "language") return;
    const departure = this.currentShellLocation();
    // The Language pane stays mounted across pane switches, so only a full-surface view needs closing here.
    if (this.hostView || this.sandboxView) {
      if (!(await this.leavePluginView())) return;
    }
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.requestLanguagePane(next);
  }

  /** Opens the projection for the current section: Chronology in Timeline, otherwise the Lore World graph. */
  async openProjection() {
    if (!(await this.flushAutoSave())) return;
    const key: ProjectionSandboxKey = this.section === "timeline" ? "timeline" : "lore";
    const surface = PROJECTION_SANDBOXES[key];
    if (!this.projectHomeOpen && !this.showSettings && this.projectionSandboxOpen(key)) return;
    const departure = this.currentShellLocation();
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.loreWikiOpen = false;
    this.loreWikiEntityId = null;
    if (!this.ctx.adminPlugins) await this.ctx.refreshAdmin();
    const plugin = this.ctx.adminPlugins?.find((entry) => entry.id === surface.pluginId && entry.enabled) ?? null;
    if (!plugin) {
      this.ctx.setError(localizeUi("{0} is disabled, so {1} cannot open.", surface.moduleName, surface.title));
      return;
    }
    this.sandboxView = {
      plugin,
      // Shell-only id. The webview mounts the package entrypoint with no view
      // id: validate_plugin_view rejects ids that manifest.views does not list.
      view: { id: surface.viewId, title: surface.title, renderer: { type: "sandboxed" } },
      renderer: "webview",
    };
  }

  async openLoreLibrary() {
    if (!(await this.flushAutoSave())) return;
    if (!this.projectHomeOpen && !this.showSettings && !this.loreWikiOpen && !this.hostView && !this.sandboxView)
      return;
    const departure = this.currentShellLocation();
    if (!(await this.ctx.dismissSettings())) return;
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    this.loreWikiOpen = false;
    this.loreWikiEntityId = null;
  }

  async openLoreWiki(entityId?: string) {
    if (entityId && !this.restoring && this.ctx.redirectEntry(entityId)) return;
    if (!(await this.flushAutoSave())) return;
    const showingWiki =
      !this.projectHomeOpen && !this.showSettings && this.loreWikiOpen && !this.hostView && !this.sandboxView;
    if (showingWiki && entityId === undefined) return;
    const departure = this.currentShellLocation();
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
    this.projectHomeOpen = false;
    if (entityId === undefined) {
      this.loreWikiEntityId =
        this.selected?.entity_type && this.ctx.allEntityTypesForSection("lore").has(this.selected.entity_type)
          ? this.selected.id
          : null;
    } else {
      const entity = await this.restoreShellEntity(entityId);
      this.loreWikiEntityId = entity ? entityId : null;
    }
    // Remount so an already-open wiki takes the entry this call names.
    if (this.loreWikiOpen) {
      this.loreWikiOpen = false;
      await tick();
    }
    this.loreWikiOpen = true;
  }

  async showLoreWikiHome() {
    const instance = this.ctx.shownWebviewInstance;
    const article = this.selected?.id;
    if (!(await this.flushAutoSave())) return false;
    const departure = this.currentShellLocation();
    if (
      this.restoring ||
      instance !== this.ctx.shownWebviewInstance ||
      departure.kind !== "workspace" ||
      departure.view !== "wiki" ||
      this.selected?.id !== article
    )
      return false;

    // The homepage owns no entry. Keep the article reachable through Back.
    if (article) this.ctx.recordShellDeparture(departure);
    this.loreWikiEntityId = null;
    this.clearSelection();
    return true;
  }

  async closeLoreWiki() {
    if (!(await this.flushAutoSave())) return;
    const departure = this.currentShellLocation();
    this.ctx.recordShellDeparture(departure);
    this.loreWikiOpen = false;
    this.loreWikiEntityId = null;
  }

  async closeProjectionView() {
    if (!(await this.flushAutoSave())) return;
    const departure = this.currentShellLocation();
    this.ctx.recordShellDeparture(departure);
    if (this.projectionSandboxOpen()) this.sandboxView = null;
  }

  async closePluginView() {
    if (!(await this.flushAutoSave())) return;
    const departure = this.currentShellLocation();
    if (!(await this.leavePluginView())) return;
    this.ctx.recordShellDeparture(departure);
  }

  async openWorkspaceView(view: WorkspaceLocationView) {
    if (view === "library") return this.openLoreLibrary();
    if (view === "wiki") return this.openLoreWiki();
    if (view === "graph" || view === "timeline") return this.openProjection();
    if (view === "houses" || view === "tree") return this.switchHousesView(view);
    if (this.section === "timeline" && this.ctx.collectionTabsFor("timeline").some((tab) => tab.id === view)) {
      return this.switchTimelineView(view);
    }
    if (this.section === "writing" && this.ctx.collectionTabsFor("writing").some((tab) => tab.id === view)) {
      return this.switchWritingView(view);
    }
    if (this.section === "houses") return this.switchHousesView(view);
  }

  private async resolveShellEntity(entityId: string) {
    let entity = this.ctx.entities.find((candidate) => candidate.id === entityId) ?? null;
    if (!entity) {
      try {
        const loaded = await this.ctx.project.getEntity(entityId);
        entity = loaded;
        if (loaded && !loaded.deleted && !this.ctx.entities.some((candidate) => candidate.id === loaded.id))
          this.ctx.appendEntityToCache(loaded);
      } catch {
        entity = null;
      }
    }
    return entity && !entity.deleted ? entity : null;
  }

  async restoreShellEntity(entityId: string | null) {
    const entity = entityId && (await this.resolveShellEntity(entityId));
    if (!entity) {
      if (this.selected) this.clearSelection();
      return null;
    }
    await this.selectEntity(entity, false);
    return entity;
  }

  async restoreShellLocation(target: ShellLocation): Promise<boolean> {
    const pluginItem = target.kind === "plugin" ? this.ctx.pluginNavigationItemByKey(target.key) : null;
    if (target.kind === "plugin" && !pluginItem) return false;
    this.resetLayoutView();
    this.restoring = true;
    try {
      if (target.kind === "home") {
        await this.openProjectHome();
      } else if (target.kind === "settings") {
        await this.ctx.openSettings(target.section);
      } else if (target.kind === "project") {
        await this.ctx.openProjectCenter(target.section);
      } else if (target.kind === "plugin") {
        await this.switchSection(target.section);
        await this.restoreShellEntity(target.entityId);
        await this.openPluginView(pluginItem!);
        await this.restoreSpecializedSurfaceScroll(target);
      } else {
        await this.switchSection(target.section);
        if (target.section === "lore") {
          await this.openLoreLibrary();
        } else if (target.section === "timeline") {
          await this.switchTimelineView(target.timelineView);
        } else if (target.section === "writing") {
          await this.switchWritingView(target.writingView);
        } else if (target.section === "houses") {
          if (target.view === "tree") {
            // A tree root is not the editor selection, but it can also have
            // been archived while this tab was on the closed stack.
            if (target.entityId && !(await this.resolveShellEntity(target.entityId)))
              target = { ...target, entityId: null, moduleState: null };
            this.treeRootId = target.entityId;
            this.treeRestoreNonce += 1;
          }
          this.restoreModuleState(target.section, target.moduleState);
          await this.switchHousesView(target.view);
        } else if (target.section === "language") {
          this.restoreModuleState(target.section, target.moduleState);
        }
        await tick();
        await this.applyWorkspaceCollectionLocation(target.collection);
        const restoredEntity =
          target.section === "houses" && target.view === "tree" ? null : await this.restoreShellEntity(target.entityId);
        if (target.view === "wiki" || target.view === "graph" || target.view === "timeline") {
          await this.openWorkspaceView(target.view);
        }
        await this.restoreWorkspacePaneDimensions(target.panes);
        await this.restoreSpecializedSurfaceScroll(target);
        const expected =
          (target.section === "houses" && target.view === "tree") || restoredEntity || !target.entityId
            ? target
            : { ...target, entityId: null };
        return sameShellLocation(this.currentShellLocation(), expected);
      }
      return sameShellLocation(this.currentShellLocation(), target);
    } finally {
      this.restoring = false;
    }
  }

  // ---- Entity mutation chrome --------------------------------------------------------------------------------

  clearSavedMutationTimer() {
    if (this.savedMutationTimer) {
      clearTimeout(this.savedMutationTimer);
      this.savedMutationTimer = null;
    }
  }
  scheduleClearSavedMutation() {
    this.clearSavedMutationTimer();
    this.savedMutationTimer = setTimeout(() => {
      this.savedMutationTimer = null;
      if (this.entityMutation.phase === "saved") this.entityMutation.reset();
    }, 1800);
  }

  // ---- Language webview --------------------------------------------------------------------------------------

  /**
   * Attachment for the Language content pane: tracks whether the pane element is in the document.
   * Passed bare to `{@attach}`, so it is an arrow: Svelte calls it without the store as `this`.
   */
  trackLanguageMount = () => {
    const generation = ++this.languageMountGeneration;
    this.languageWebview.mounted = true;
    this.languageWebview.ready = false;
    this.languagePaneRequest = null;
    this.languageLeave.releaseAll();
    return () => {
      if (generation !== this.languageMountGeneration) return;
      this.languageWebview.mounted = false;
      this.languageWebview.ready = false;
      this.languagePaneRequest = null;
      this.languageLeave.releaseAll();
    };
  };

  async postLanguageMessage(message: unknown, instanceId = this.ctx.shownWebviewInstance): Promise<boolean> {
    try {
      await this.ctx.project.postPluginWebviewMessage(LANGUAGE_PLUGIN_ID, instanceId, message);
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Moves the Language workspace to a pane. A mounted, ready webview is told through the host so
   * its leave guards run; the webview may answer with a different pane. Otherwise the next mount
   * reads `languagePane`.
   */
  requestLanguagePane(next: LanguagePane) {
    if (this.languagePane === next) return;
    this.languagePane = next;
    if (!this.languageWebview.mounted || !this.languageWebview.ready) {
      this.languagePaneRequest = null;
      return;
    }
    this.languagePaneRequest = next;
    void this.postLanguageMessage({ type: "language.pane", pane: next }).then((sent) => {
      if (!sent && this.languagePaneRequest === next) this.languagePaneRequest = null;
    });
  }

  /** Asks the Language webview whether it may be torn down. Resolves true when it is not mounted or ready. */
  async canLeaveLanguageSection(finalCheck = false): Promise<boolean> {
    if (this.section !== "language" || !this.languageWebview.mounted || !this.languageWebview.ready) return true;
    // Captured before the await. `switchToTab` and `applyTabsChange` call this
    // before they change `shellTabs`, so this is the outgoing tab.
    const instanceId = this.ctx.shownWebviewInstance;
    const requestId = crypto.randomUUID();
    const decision = this.languageLeave.begin(requestId, finalCheck);
    const sent = await this.postLanguageMessage({ type: "language.can-leave", requestId, finalCheck }, instanceId);
    if (!sent) {
      this.languageLeave.reply(requestId, false);
      this.ctx.setError("Language did not confirm its changes. Try again before leaving.");
    }
    try {
      return await decision;
    } finally {
      if (!this.languageLeave.outstanding) this.languageLeavePending = false;
    }
  }

  handleLanguageStateEvent(event: LanguageStateEvent, instanceId: string | null = this.ctx.shownWebviewInstance) {
    switch (event.kind) {
      case "ready": {
        if (!this.languageWebview.mounted) return;
        this.languageWebview.ready = true;
        this.ctx.markShownWebviewReady(LANGUAGE_PLUGIN_ID);
        this.languagePaneRequest = null;
        this.languageLeave.releaseAll();
        // The webview mounted with the pane it was given; if the shell moved on meanwhile, the shell wins.
        if (event.pane !== null && event.pane !== this.languagePane)
          void this.postLanguageMessage({ type: "language.pane", pane: this.languagePane });
        return;
      }
      case "pane": {
        if (!this.languageWebview.mounted) return;
        if (event.pane === this.languagePane) {
          this.languagePaneRequest = null;
          return;
        }
        if (this.languagePaneRequest !== null) {
          // Answer to a shell request that the webview refused: revert without a history entry.
          this.languagePaneRequest = null;
          this.languagePane = event.pane;
          return;
        }
        this.ctx.recordShellDeparture(this.currentShellLocation());
        this.languagePane = event.pane;
        return;
      }
      case "leave-pending":
        this.languageLeave.pending(event.requestId);
        this.languageLeavePending = this.languageLeave.outstanding > 0;
        return;
      case "leave-reply":
        this.languageLeave.reply(event.requestId, event.allowed);
        return;
      case "entity-changed":
        if (event.deleted) {
          void this.ctx.refreshAfterEntityMutation({ entityId: event.entityId, removed: true });
        } else {
          void this.ctx.refreshAfterEntityMutation({ entityId: event.entityId });
        }
        return;
      case "open-link": {
        const href = openableLinkHref(event.href);
        if (href) void this.ctx.openExternal(href);
        return;
      }
      case "open-entity":
        this.ctx.openEntityFromWebview(event.entityId, !!event.newTab, instanceId);
        return;
      case "shortcut":
        if (this.languageWebview.mounted) this.ctx.runShellShortcut(event.shortcut);
        return;
    }
  }

  // ---- Writing webview ---------------------------------------------------------------------------------------

  /**
   * Attachment for the Writing content pane: tracks whether the pane element is in the document.
   * Passed bare to `{@attach}`, so it is an arrow: Svelte calls it without the store as `this`.
   */
  trackWritingMount = () => {
    const generation = ++this.writingMountGeneration;
    // The outgoing instance may be fullscreen inside its own webview: end that before the state resets.
    this.endWritingFullscreen();
    this.writingWebview.mounted = true;
    this.writingWebview.ready = false;
    this.writingLoadStatus = "idle";
    this.writingLoadKey = null;
    this.writingLoad = null;
    this.writingEditablePosted = null;
    this.writingFlush.releaseAll();
    return () => {
      if (generation !== this.writingMountGeneration) return;
      this.endWritingFullscreen();
      this.writingWebview.mounted = false;
      this.writingWebview.ready = false;
      this.recoveredWritingDraft = null;
      this.writingLoadStatus = "idle";
      this.writingLoadKey = null;
      this.writingLoad = null;
      this.writingEditablePosted = null;
      this.writingFlush.releaseAll();
    };
  };

  async postWritingMessage(message: unknown, instanceId = this.ctx.shownWebviewInstance): Promise<boolean> {
    try {
      await this.ctx.project.postPluginWebviewMessage(WRITING_PLUGIN_ID, instanceId, message);
      return true;
    } catch {
      return false;
    }
  }

  writingPlaceholder() {
    return this.selected?.entity_type === "daena.writing:reference-page"
      ? "Write this reference page…"
      : "Write your manuscript…";
  }

  /**
   * Applies a draft the way typing in the shell editor would: `updateDocumentBody` marks the entry dirty, the
   * autosave timer saves the document and field edits in one `saveEntry`, and conflicts stay in the shell. The
   * webview cannot write anything itself. Resolves true when the text was taken.
   */
  async applyWritingDraft(draft: WritingBridgeDraft, acceptUnchanged = false): Promise<boolean> {
    const current = () => writingMessageCurrent(draft, this.selected?.id, this.writingLoad);
    // Keep the transfer id on failure, and the actual text once the single-use transfer is claimed.
    if (current()) this.pendingWritingDraft = draft;
    const text =
      "text" in draft ? draft.text : await this.ctx.project.takePluginTextTransfer(WRITING_PLUGIN_ID, draft.transfer);
    if (!current()) {
      if (this.pendingWritingDraft === draft) this.pendingWritingDraft = null;
      return false;
    }
    // Toggling editability can publish the same text again. Only the exact
    // text already copied for this load can pass without another recovery.
    const copied = this.recoveredWritingDraft;
    const unchanged = !this.selectedLoading && !this.selectedLoadError && text === this.documentBody;
    if (
      unchanged ||
      (copied && copied.entityId === draft.entityId && copied.token === draft.token && copied.text === text)
    ) {
      this.pendingWritingDraft = null;
      return acceptUnchanged;
    }
    this.recoveredWritingDraft = null;
    if (this.selectedLoading || this.selectedLoadError || this.ctx.projectDiagnostics.length > 0) {
      this.pendingWritingDraft = { entityId: draft.entityId, token: draft.token, text };
      return false;
    }
    this.pendingWritingDraft = null;
    // A same-entry refresh can read a newer revision while the original
    // webview still has unsent text. Save against the version it edited.
    if (this.writingLoad) this.loadedDocumentRevision = this.writingLoad.revision;
    this.updateDocumentBody(text);
    return true;
  }

  /** A clean reply describes the child's queue. Retry any rejected draft
   * inside the same queue, so it can never overtake a newer edit. */
  enqueueWritingDraft(draft: WritingBridgeDraft | null, acceptUnchanged = false): Promise<boolean> {
    const applied = this.writingDraftQueue
      .then(() => {
        if (draft) return this.applyWritingDraft(draft, acceptUnchanged);
        const pending = this.pendingWritingDraft;
        if (!pending || !writingMessageCurrent(pending, this.selected?.id, this.writingLoad)) return false;
        return this.applyWritingDraft(pending, acceptUnchanged);
      })
      .catch((cause) => {
        console.warn("A Writing draft could not be applied", cause);
        return false;
      });
    this.writingDraftQueue = applied;
    return applied;
  }

  /**
   * Collects the Writing webview's unsent text before the shell saves, leaves or reloads: asks for it, waits
   * (a little) for the answer and applies it. Anything published before the answer is applied first. Resolves
   * true for changed text, false for no change and undefined for an unconfirmed handoff.
   */
  async flushWritingWebview(): Promise<boolean | undefined> {
    if (!this.writingWebview.mounted || !this.writingWebview.ready || this.writingLoad === null) return false;
    // The flush post runs before this function awaits. Callers (`flushAutoSave`
    // via `switchToTab` / `applyTabsChange`) run that before `shellTabs` changes,
    // so the post addresses the outgoing tab. The default instance is read then.
    const load = this.writingLoad;
    const draft = await this.writingFlush.requestConfirmed();
    if (
      draft === undefined ||
      load !== this.writingLoad ||
      (draft && !writingMessageCurrent(draft, this.selected?.id, load))
    ) {
      this.ctx.setError("Writing could not confirm the last edit. Keep this entry open and try again.");
      return undefined;
    }
    const applied = await this.enqueueWritingDraft(draft);
    await this.writingDraftQueue;
    return load === this.writingLoad ? applied : undefined;
  }

  /** After input stops, require a reply from the same document before destroying the child. */
  async confirmWritingEdits(): Promise<boolean> {
    const load = this.writingLoad;
    if (!this.writingWebview.mounted || !this.writingWebview.ready) return !this.hasPendingWritingDraft;
    if (!load || this.writingLoadStatus === "posting") return false;
    const draft = await this.writingFlush.requestConfirmed();
    if (draft === undefined) return false;
    const accepted = await this.enqueueWritingDraft(draft, true);
    if (draft && !accepted) return false;
    await this.writingDraftQueue;
    if (this.writingLoad !== load) return false;
    return this.savePendingEdits();
  }

  async postWritingLoad(entityId: string, key: string) {
    const instanceId = this.ctx.shownWebviewInstance;
    const previous = this.writingLoad;
    // Reloading the entry the webview already shows: its unsent text reaches the shell before the editor is
    // replaced, and if there was any it wins, so the webview keeps its editor and the shell saves that text.
    if (previous?.entityId === entityId) {
      this.writingLoadStatus = "posting";
      const changed = await this.flushWritingWebview();
      if (this.writingLoad !== previous || this.writingLoadKey !== key) return;
      if (changed === undefined) {
        this.writingLoadStatus = "retry";
        return;
      }
      if (changed || this.hasUnsavedChanges || this.hasPendingWritingDraft) {
        this.writingLoadStatus = "sent";
        if (this.selected?.id === entityId)
          void this.postWritingMessage(writingTitleMessage(entityId, this.selected.name), instanceId);
        return;
      }
    }
    // A replacement attachment can select the same key while the old flush is in flight.
    if (this.writingLoad !== previous || this.writingLoadKey !== key || this.hasPendingWritingDraft) return;
    const load = { entityId, token: crypto.randomUUID(), revision: this.loadedDocumentRevision };
    this.writingLoadStatus = "posting";
    this.writingLoad = load;
    this.writingEditablePosted = this.writingEditable;
    const sent = await this.postWritingMessage(
      writingLoadMessage(entityId, load.token, this.loadedDocumentRevision, {
        editable: this.writingEditable,
        placeholder: this.writingPlaceholder(),
        mode: this.documentMode,
      }),
      instanceId,
    );
    if (this.writingLoad !== load || this.writingLoadKey !== key) return;
    if (!sent) this.writingLoad = null;
    this.writingLoadStatus = sent ? "sent" : "retry";
  }

  /** Tells the webview its entry was saved; the revision is informational and does not change its token. */
  notifyWritingSaved(entityId: string) {
    if (!this.writingWebview.ready || this.writingLoad?.entityId !== entityId) return;
    void this.postWritingMessage({ type: "writing.saved", entityId, revision: this.loadedDocumentRevision });
  }

  /** Runs the shell's own conflict action the user picked in the webview banner. */
  handleWritingConflictAction(event: Extract<WritingStateEvent, { kind: "conflict-action" }>) {
    if (!writingMessageCurrent(event, this.selected?.id, this.writingLoad) || !this.documentConflict) return;
    switch (event.action) {
      case "reload":
        void this.reloadConflict();
        return;
      case "overwrite":
        // The shell's own button is disabled while the canonical source needs attention.
        if (this.documentConflict.diagnostics.length === 0) void this.overwriteConflict();
        return;
      case "recovery":
        void this.saveConflictRecoveryCopy();
        return;
    }
  }

  /** Ends the Writing webview's full screen from the shell's side, and tells the webview to leave its own. */
  exitWritingFullscreen() {
    if (!this.writingFullscreen) return;
    this.endWritingFullscreen();
  }

  /**
   * Ends the full screen and tells the instance that reported it, which is not always the one on screen: the effect
   * below runs after a tab switch has already changed `shownWebviewInstance`.
   */
  endWritingFullscreen() {
    const instance = this.writingFullscreenInstance;
    this.writingFullscreen = false;
    this.writingFullscreenInstance = null;
    if (instance) void this.postWritingMessage(writingFullscreenMessage(false), instance);
  }

  /**
   * Writing state from the webview. Each entry-scoped message is checked against the selection, the way the shell's
   * own actions are; drafts and conflict actions also carry the load token (see writingMessageCurrent).
   */
  handleWritingStateEvent(event: WritingStateEvent, instanceId: string | null = this.ctx.shownWebviewInstance) {
    switch (event.kind) {
      case "ready":
        if (!this.writingWebview.mounted) return;
        // A webview that (re)started has shown nothing yet, so the effect above posts the selection again.
        this.writingLoadStatus = "idle";
        this.writingLoadKey = null;
        this.writingLoad = null;
        this.writingEditablePosted = null;
        this.writingFullscreen = false;
        this.writingFullscreenInstance = null;
        this.writingFlush.releaseAll();
        this.writingWebview.ready = true;
        this.ctx.markShownWebviewReady(WRITING_PLUGIN_ID);
        this.writingReadyCount += 1;
        return;
      case "draft":
        if (this.writingWebview.mounted) void this.enqueueWritingDraft(event.draft);
        return;
      case "flush-reply":
        // A reply nobody waits for any more (it came after the timeout) still carries text, which goes
        // through the same checks as any other draft.
        if (!this.writingFlush.reply(event.requestId, event.draft) && event.draft && this.writingWebview.mounted)
          void this.enqueueWritingDraft(event.draft);
        return;
      case "conflict-action":
        if (this.writingWebview.mounted) this.handleWritingConflictAction(event);
        return;
      case "open-link": {
        const href = openableLinkHref(event.href);
        if (href) void this.ctx.openExternal(href);
        return;
      }
      case "open-entity":
        this.ctx.openEntityFromWebview(event.entityId, !!event.newTab, instanceId);
        return;
      case "fullscreen":
        // Only the entry on screen can change the full screen; a message for any other entry is stale.
        if (this.writingWebview.mounted && event.entityId === this.selected?.id) {
          this.writingFullscreen = event.on;
          this.writingFullscreenInstance = event.on ? this.ctx.shownWebviewInstance : null;
        }
        return;
      case "shortcut":
        if (this.writingWebview.mounted) this.ctx.runShellShortcut(event.shortcut);
        return;
      case "request-details":
        if (
          this.writingWebview.mounted &&
          this.ctx.writingWebviewShown &&
          !this.writingFullscreen &&
          !this.layout.covered &&
          writingMessageCurrent(event, this.selected?.id, this.writingLoad)
        ) {
          if (event.source === "escape") {
            if (this.openPanel !== "inspector") return;
            this.openPanel = null;
            void this.postWritingMessage({ type: "writing.focus", target: "details" });
          } else this.togglePanel("inspector");
        }
        return;
      case "request-rename":
        if (this.writingWebview.mounted && this.selected && event.entityId === this.selected.id)
          void this.ctx.openEntityEditDialog(this.selected);
        return;
      case "request-archive":
        if (this.writingWebview.mounted) void this.ctx.confirmWritingArchive(event.entityId);
        return;
      default:
        return;
    }
  }

  // ---- Map editor session ------------------------------------------------------------------------------------

  private mapSessionKey() {
    return this.mapsEditorMode === "canvas" ? this.mapsEditorKey : this.currentMapId();
  }

  hasDirtyMap() {
    const draft = this.physicalDraft?.();
    if (draft?.preview || draft?.creating) return true;
    const id = this.mapSessionKey();
    return Boolean(
      id &&
      this.sandboxView?.renderer === "maps" &&
      this.mapsEditorMode !== "physical" &&
      (this.mapPickPending ||
        this.mapSaveStates[id]?.status === "dirty" ||
        this.vectorSession.current?.isDirty() ||
        this.vectorSession.current?.pendingTask?.()),
    );
  }

  /** Discard keeps the draft alive until teardown. A later edit needs
   * its own decision, even if the map was already dirty. */
  captureMapClose() {
    if (!this.hasDirtyMap()) return () => !this.hasDirtyMap();
    const snapshot = () => {
      const session = this.vectorSession.current;
      const draft = this.physicalDraft?.();
      const id = this.mapSessionKey();
      return [
        id,
        session,
        this.physicalDraft,
        draft?.preview,
        draft?.creating,
        this.mapPickPending,
        id && this.mapSaveStates[id],
        session?.isDirty(),
        session?.saving?.(),
        session?.pendingTask?.(),
        ...(session?.closeState?.() ?? []),
      ];
    };
    const reviewed = snapshot();
    return () => {
      if (!this.hasDirtyMap()) return true;
      const current = snapshot();
      return current.length === reviewed.length && current.every((value, i) => value === reviewed[i]);
    };
  }

  /** Physical drafts have no entity to save. Creation only happens in review. */
  async resolveDirtyMapSession(): Promise<boolean> {
    const read = this.physicalDraft;
    if (read) {
      const { creating, preview } = read();
      if (creating) return false;
      if (!preview) return true;
      const discard = await this.ctx.confirmDialog({
        title: "Discard this world preview?",
        message: "Leaving will discard the temporary world. Cancel to keep reviewing it.",
        confirmLabel: "Discard preview",
        danger: true,
      });
      const current = read();
      return discard && this.physicalDraft === read && !current.creating && current.preview === preview;
    }
    const mapId = this.mapSessionKey();
    if (!mapId || !this.hasDirtyMap()) return true;
    const session = this.vectorSession.current;
    if (session?.saving?.()) return false;
    const pending = this.mapPickPending ? "location pick" : session?.pendingTask?.();
    const unchanged = () => this.vectorSession.current === session && this.mapSessionKey() === mapId;
    if (pending && !session?.isDirty() && this.mapSaveStates[mapId]?.status !== "dirty") {
      const discard = await this.ctx.confirmDialog({
        title: "Leave the map?",
        message: `Leaving discards the ${pending}.`,
        confirmLabel: "Discard and leave",
        cancelLabel: "Continue editing",
        danger: true,
      });
      return discard && unchanged() && !session?.isDirty();
    }
    const choice = await this.ctx.saveDiscardDialog(
      this.mapsEditorMode === "canvas"
        ? "Save changes before leaving the canvas?"
        : "Save changes to this map before leaving?",
      session?.changes?.() ??
        (pending
          ? `Only completed edits can be saved. Leaving discards the ${pending}. Cancel to finish it first.`
          : "Discard removes all unsaved map edits. Cancel to keep editing."),
    );
    if (!unchanged()) return false;
    if (choice !== "save") return choice === "discard";
    if (!session) return false;
    try {
      await session.save();
      return unchanged() && !session.isDirty() && this.mapSaveStates[mapId]?.status !== "dirty";
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
      return false;
    }
  }

  currentMapId() {
    return this.selected?.entity_type === "daena.maps:world-map" ? this.selected.id : null;
  }

  private mapFocusRequest = 0;
  private mapOpenRequest = 0;

  private async discardMapPick() {
    const pending = this.mapPickPending;
    if (!pending) return true;
    const discard = await this.ctx.confirmDialog({
      title: "Discard the location pick?",
      message: "The saved location will stay unchanged.",
      cancelLabel: "Continue editing",
      confirmLabel: "Discard",
      danger: true,
    });
    if (!discard || pending !== this.mapPickPending) return false;
    this.cancelMapPick();
    return true;
  }

  async focusMapTarget(mapId: string, target: { linkId?: string; featureId?: string }, refresh = false) {
    if (!this.isEditingMap(mapId)) return;
    this.mapOpenRequest++;
    if (this.mapPickPending && !(await this.discardMapPick())) return;
    this.clearMapFocus();
    const request = this.mapFocusRequest;
    if (refresh && target.linkId) await this.vectorSession.current?.refreshPins?.();
    await tick();
    if (request !== this.mapFocusRequest || !this.isEditingMap(mapId)) return;
    this.mapFocusLinkId = target.linkId ?? null;
    this.mapFocusFeatureId = target.featureId ?? null;
  }

  clearMapFocus() {
    this.mapFocusRequest++;
    this.mapFocusLinkId = null;
    this.mapFocusFeatureId = null;
  }

  /** Clears the map session. `resetProjectSessionState` on the page calls this. Modes and the provider menu stay. */
  resetMapEditorSession() {
    this.mapOpenRequest++;
    this.physicalDraft = null;
    this.mapSaveStates = {};
    this.mapsEditorKey = "welcome";
    this.mapReloadCounter = 0;
    this.mapRecoveryBusy = false;
    this.clearMapFocus();
    this.mapSelection = null;
    this.cancelMapPick();
    this.mapReconcileNotice = "";
  }

  async createMap(provider: "image" | "vector" | "physical" | "canvas" = "physical") {
    if (this.ctx.projectDiagnostics.length > 0) return;
    try {
      if (!(await this.flushAutoSave())) return;
      const departure = this.currentShellLocation();
      this.mapProviderMenuOpen = null;
      const mapView = this.ctx.mapsNavigationItem();
      if (!mapView) throw new Error("The Maps plugin view is not available");
      if (!(await this.ctx.dismissSettings())) return;
      if (!(await this.leavePluginView())) return;
      this.ctx.recordShellDeparture(departure);
      // A file picker is provisional. Keep the current map and its details
      // until oncreated replaces them, including across a canceled import.
      if (provider === "physical" || provider === "canvas" || !this.currentMapId()) {
        this.selected = null;
        this.fields = {};
        this.relationships = [];
        this.assets = [];
        this.mapLocations = [];
      }
      this.mapFocusLinkId = null;
      this.mapFocusFeatureId = null;
      this.projectHomeOpen = false;
      this.loreWikiOpen = false;
      this.section = "maps";
      // Draft editor: no map entity until the native editor accepts/creates one.
      this.mapsEditorMode = provider === "physical" || provider === "canvas" ? provider : "vector";
      this.mapsVectorStart = provider === "image" ? "import" : "geojson";
      this.mapsEditorKey = `draft-${Date.now()}`;
      this.sandboxView = { plugin: mapView.plugin, view: mapView.view, renderer: "maps" };
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  }

  /** Passed bare to the conflict banner's click handler. */
  reloadMapOriginal = () => {
    if (!this.currentMapId()) return;
    this.mapReloadCounter += 1;
  };

  /** Passed bare to the conflict banner's click handler. */
  restoreMapDraft = async () => {
    const mapId = this.currentMapId();
    if (!mapId || this.mapRecoveryBusy) return;
    this.mapRecoveryBusy = true;
    try {
      const copies = await this.ctx.project.mapsRecoveryList(mapId);
      if (copies.length === 0) throw new Error("No recovery copy was found for this map.");
      await this.ctx.project.mapsRecoveryRestore(mapId, copies[0].fileName);
      this.mapSaveStates[mapId] = { status: "restoring", detail: null };
      this.mapReloadCounter += 1;
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    } finally {
      this.mapRecoveryBusy = false;
    }
  };

  async openMapLocation(location: MapLocation) {
    try {
      const mapEntityId = location.mapEntityId;
      if (!mapEntityId) throw new Error("map-unavailable: this location is missing its map id");
      await this.ctx.project.mapsNavigation("openMap", { mapEntityId, linkId: location.id });
    } catch (cause) {
      const message = friendlyError(cause);
      if (message.includes("link-unresolved")) {
        this.mapReconcileNotice = `This link is unresolved — the map feature it pointed to was removed or renumbered.`;
        return;
      }
      this.ctx.setError(message);
    }
  }

  isEditingMap(mapId: string) {
    return (
      this.sandboxView?.renderer === "maps" &&
      this.mapsEditorMode === "vector" &&
      this.mapsEditorKey === mapId &&
      this.currentMapId() === mapId
    );
  }

  async ensureMapEditorOpen(mapEntityId: string): Promise<boolean> {
    if (this.ctx.redirectEntry(mapEntityId)) return false;
    const request = ++this.mapOpenRequest;
    if (this.isEditingMap(mapEntityId)) return true;
    const departure = this.currentShellLocation();
    const selection = this.selectedLoadToken;
    const current = () => request === this.mapOpenRequest && selection === this.selectedLoadToken;
    let map = this.ctx.entities.find((entity) => entity.id === mapEntityId && !entity.deleted);
    if (!map) {
      const loaded = await this.ctx.project.getEntity(mapEntityId);
      if (!current()) return false;
      if (!loaded || loaded.deleted || loaded.entity_type !== "daena.maps:world-map")
        throw new Error("map-unavailable: choose a saved map first");
      this.ctx.upsertEntityInCache(loaded);
      map = loaded;
    }
    const mapsView = this.ctx.mapsNavigationItem();
    if (!mapsView || map.entity_type !== "daena.maps:world-map")
      throw new Error("map-unavailable: enable the Maps module to open this location");
    if (!(await this.flushAutoSave())) throw new Error("Save the current draft before opening the map editor.");
    if (!current() || this.ctx.redirectEntry(mapEntityId)) return false;
    if (!(await this.canLeaveLanguageSection()) || !current()) return false;
    // Changing the selection or key can unmount the draft before openPluginView runs.
    if (this.physicalDraft || (this.sandboxView?.renderer === "maps" && this.currentMapId() !== mapEntityId)) {
      if (!(await this.resolveDirtyMapSession()) || !current()) return false;
      await this.releasePluginView();
      if (!current() || this.ctx.redirectEntry(mapEntityId)) return false;
    }
    if (!this.editorClean()) return false;
    this.selected = map;
    this.mapsEditorKey = map.id;
    await this.loadSelectedState(map);
    if (request !== this.mapOpenRequest || this.currentMapId() !== map.id) return false;
    await this.openPluginView(mapsView, departure);
    return request === this.mapOpenRequest && this.isEditingMap(mapEntityId);
  }

  cancelMapPick() {
    this.mapPickPending = null;
    this.mapPickNotice = "";
    this.keepMapAfterPick = false;
  }

  async repairMapLink(linkId: string, mapId = this.currentMapId()) {
    if (!mapId) return;
    const request = ++this.mapFocusRequest;
    try {
      const pin = (await this.ctx.project.listMapPins(mapId)).find((item) => item.id === linkId);
      const location =
        pin &&
        (await this.ctx.project.listMapLocations(pin.entityId)).find(
          (item) => item.id === linkId && item.mapEntityId === mapId,
        );
      if (request !== this.mapFocusRequest || !(this.isEditingMap(mapId) || this.hasMapFrame(mapId))) return;
      if (!pin || !location)
        throw new Error("The original link no longer exists. Create a new location from the entity.");
      await this.beginMapPick({ kind: "rebind", entityId: pin.entityId, location, mapEntityId: mapId });
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  }

  async beginMapPick(pending: MapPickPending) {
    const existing = this.isEditingMap(pending.mapEntityId);
    if (!(await this.ensureMapEditorOpen(pending.mapEntityId))) return;
    if (this.mapPickPending && !(await this.discardMapPick())) return;
    const request = ++this.mapFocusRequest;
    const editor = this.vectorSession.current;
    if (editor?.preparePick && !(await editor.preparePick())) return;
    if (
      request !== this.mapFocusRequest ||
      !this.isEditingMap(pending.mapEntityId) ||
      (editor && editor !== this.vectorSession.current)
    )
      return;
    this.clearMapFocus();
    this.keepMapAfterPick = existing;
    this.mapPickPending = pending;
    this.mapReconcileNotice = "";
    this.mapPickNotice =
      pending.kind === "rebind"
        ? "Rebind location · Click a point or feature to replace the saved target."
        : "Link location · Click a point or feature to save the link.";
  }

  async applyMapPick(anchor: unknown) {
    const pending = this.mapPickPending;
    if (!pending || !anchor || !this.isEditingMap(pending.mapEntityId)) return;
    const keepMap = this.keepMapAfterPick;
    const request = this.mapFocusRequest;
    const current = () => request === this.mapFocusRequest && this.isEditingMap(pending.mapEntityId);
    if (this.savingPick === pending) return;
    this.savingPick = pending;
    try {
      const session = this.vectorSession.current;
      if (typeof anchor === "object" && "kind" in anchor && anchor.kind === "provider-feature" && session?.isDirty()) {
        const save = await this.ctx.confirmDialog({
          title: "Save the map before linking this feature?",
          message: "A feature link needs saved geometry. This will save all completed map edits.",
          confirmLabel: "Save and link",
        });
        if (!save || !current() || pending !== this.mapPickPending || session !== this.vectorSession.current) return;
        await session.save();
        if (session.isDirty() || !current() || pending !== this.mapPickPending) return;
      }
      const entity =
        this.ctx.entities.find((candidate) => candidate.id === pending.entityId) ??
        (await this.ctx.project.getEntity(pending.entityId));
      if (!current() || pending !== this.mapPickPending) return;
      if (!entity) throw new Error("Choose an entity to link.");
      // The entity can still be edited in another pane while the map is picking.
      let location: MapLocation;
      if (pending.kind === "rebind") {
        const original = (await this.ctx.project.listMapLocations(entity.id)).find(
          (item) => item.id === pending.location.id && item.mapEntityId === pending.mapEntityId,
        );
        if (!current() || pending !== this.mapPickPending) return;
        if (!original) {
          this.cancelMapPick();
          throw new Error("The original link was removed. Create a new location from the entity.");
        }
        location = { ...original, anchor };
      } else {
        location = {
          id: crypto.randomUUID(),
          mapEntityId: pending.mapEntityId,
          role: pending.role,
          label: entity.name,
          anchor,
          validity: { from: null, to: null },
        };
      }
      this.cancelMapPick();
      await this.ctx.project.upsertMapLocation(entity.id, location);
      this.ctx.mapLocationSaved(entity.id);
      if (!current()) return;
      if (keepMap) {
        this.mapReconcileNotice = "Location saved.";
        await this.vectorSession.current?.refreshPins?.();
        return;
      }
      const departure = this.currentShellLocation();
      if (!(await this.leavePluginView())) return;
      this.ctx.recordShellDeparture(departure);
      this.section = entity.entity_type?.startsWith("daena.timeline:") ? "timeline" : "lore";
      await this.selectEntity(entity, false);
      const locations = await this.ctx.project.listMapLocations(entity.id);
      if (this.selected?.id === entity.id) this.mapLocations = locations;
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    } finally {
      if (this.savingPick === pending) this.savingPick = null;
    }
  }

  private savingPick: MapPickPending | null = null;

  async openMapEntityFromLink(entityId: string) {
    if (this.ctx.redirectEntry(entityId)) return;
    try {
      const entity = await this.ctx.project.getEntity(entityId);
      if (!entity) throw new Error("Linked entity was not found.");
      if (!this.ctx.entities.some((candidate) => candidate.id === entity.id)) this.ctx.appendEntityToCache(entity);
      const target =
        entity.entity_type === "daena.lore:person" ||
        entity.entity_type === "daena.lore:place" ||
        entity.entity_type === "daena.lore:faction" ||
        entity.entity_type === "daena.lore:artifact" ||
        entity.entity_type === "daena.lore:culture"
          ? "lore"
          : entity.entity_type?.startsWith("timeline") ||
              entity.entity_type === "daena.timeline:event" ||
              entity.entity_type === "daena.timeline:encounter" ||
              entity.entity_type === "daena.timeline:era" ||
              entity.entity_type === "daena.timeline:calendar"
            ? "timeline"
            : "lore";
      const departure = this.currentShellLocation();
      if (!(await this.leavePluginView())) return;
      this.ctx.recordShellDeparture(departure);
      this.section = target;
      await this.selectEntity(entity, false);
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  }

  async openSelectedMapEditor() {
    if (!this.selected || (!this.currentMapId() && this.selected.entity_type !== "daena.maps:canvas")) return;
    const mapsView = this.ctx.mapsNavigationItem();
    if (!mapsView) {
      this.ctx.setError("The Maps integration is not available.");
      return;
    }
    try {
      this.mapsEditorKey = this.selected.id;
      this.mapFocusLinkId = null;
      this.mapFocusFeatureId = null;
      await this.openPluginView(mapsView);
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  }

  hasMapFrame(mapId: string) {
    return (
      this.sandboxView?.renderer === "maps" &&
      this.mapsEditorMode === "canvas" &&
      !!this.vectorSession.current?.hasFrame?.(mapId)
    );
  }

  /** Body of the page's `maps-navigation` listener. The listener itself stays on the page. */
  async handleMapsNavigation(payload: { mapEntityId: string; linkId?: string; featureId?: string }) {
    try {
      if (this.hasMapFrame(payload.mapEntityId)) {
        await this.vectorSession.current?.focusFrame?.(payload);
        return;
      }
      if (this.isEditingMap(payload.mapEntityId)) {
        if (payload.linkId || payload.featureId) await this.focusMapTarget(payload.mapEntityId, payload, true);
        return;
      }
      if (!(await this.ensureMapEditorOpen(payload.mapEntityId))) return;
      if (payload.linkId || payload.featureId) await this.focusMapTarget(payload.mapEntityId, payload);
    } catch (cause) {
      this.ctx.setError(friendlyError(cause));
    }
  }

  /** Body of the page's `maps-state` listener, after the foreign-instance check. */
  handleMapsState(payload: { mapEntityId: string; status: string; detail: unknown; instanceId?: unknown }) {
    const { mapEntityId, status, detail } = payload;
    if (status === "fullscreen") {
      const enabled = typeof detail === "object" && detail !== null && "enabled" in detail && detail.enabled === true;
      this.editorFullscreen = enabled;
      return;
    }
    if (status === "back") {
      this.editorFullscreen = false;
      void this.closePluginView();
      return;
    }
    if (mapEntityId) this.mapSaveStates[mapEntityId] = { status, detail };
    if (status === "saved" && mapEntityId) {
      void this.ctx.refreshAfterEntityMutation({ entityId: mapEntityId }).then(() => {
        if (this.currentMapId() !== mapEntityId) return;
        const map = this.ctx.entities.find((entity) => entity.id === mapEntityId && !entity.deleted);
        if (map) {
          this.selected = map;
          void this.loadSelectedState(map).catch(() => {});
        }
      });
    }
    if (status === "reconcile") {
      const reconcileDetail = detail as { unresolved?: unknown } | null;
      const unresolved = Array.isArray(reconcileDetail?.unresolved) ? reconcileDetail.unresolved.length : 0;
      this.mapReconcileNotice =
        unresolved > 0
          ? localizeUi(
              unresolved === 1
                ? "{0} link on this map is unresolved — the feature it pointed to was removed or renumbered."
                : "{0} links on this map are unresolved — the features they pointed to were removed or renumbered.",
              unresolved,
            )
          : "";
      if (this.selected && this.mapLocations.length > 0)
        void this.ctx.project
          .listMapLocations(this.selected.id)
          .then((locations) => {
            this.mapLocations = locations;
          })
          .catch(() => {});
    }
    if (status === "pick-complete") {
      const pickDetail = detail as { anchor?: unknown } | null;
      void this.applyMapPick(pickDetail?.anchor ?? null);
    }
    if (status === "pick-cancelled") this.cancelMapPick();
    if (status === "open-entity") {
      const openDetail = detail as { entityId?: string } | null;
      if (openDetail?.entityId) void this.openMapEntityFromLink(openDetail.entityId);
    }
    if (status === "linked") {
      void this.ctx.refreshAfterEntityMutation(mapEntityId ? { entityId: mapEntityId } : undefined);
      if (this.selected)
        void this.ctx.project
          .listMapLocations(this.selected.id)
          .then((locations) => {
            this.mapLocations = locations;
          })
          .catch(() => {});
    }
  }

  /** Body of the page's `maps-selection` listener, after the foreign-instance check. */
  handleMapsSelection(payload: { mapEntityId: string; anchor: unknown; instanceId?: unknown }) {
    if (payload.mapEntityId === this.currentMapId()) this.mapSelection = payload.anchor;
  }

  // ---- Selection AI ------------------------------------------------------------------------------------------

  /** Passed bare to the shell editor's selection callback. */
  setAiSelection = (markdown: string, plainText: string) => {
    if (this.aiRewriteOpen || this.aiBusy || this.aiPreviewOutput) return;
    this.aiSourceSelection = markdown;
    this.aiSourceSelectionPlain = plainText;
  };

  /** Passed bare to the shell editor's AI menu callback. */
  openAiAction = (action: string, markdown: string, plainText: string, context: string) => {
    if (!this.ctx.projectInfo?.aiEnabled) return;
    const request = aiActionRequest(this.ctx.aiPromptTemplates, action, markdown, plainText, context);
    if (!request) return;
    this.aiSourceSelection = request.selectionMarkdown;
    this.aiSourceSelectionPlain = request.selectionPlain;
    this.aiGenerationContext = request.generationContext;
    this.aiMode = request.mode;
    this.aiInstruction = instructionFor(this.ctx.aiPromptTemplates as PromptTemplate[], action);
    this.aiRewriteOpen = true;
  };

  clearAiFieldListener() {
    this.aiFieldUnlisten?.();
    this.aiFieldUnlisten = null;
  }

  /** Passed bare to the field-fill panel's close button. */
  closeAiFieldFill = () => {
    if (this.aiFieldFillRequestId) void this.ctx.project.aiCancelText(this.aiFieldFillRequestId).catch(() => {});
    this.aiFieldRun++;
    this.aiFieldBaseline.clear();
    this.aiAllowedEntities.clear();
    this.aiFieldAccepting = false;
    this.clearAiFieldListener();
    this.aiFieldFillOpen = false;
    this.aiFieldFillBusy = false;
    this.aiFieldFillRequestId = null;
    this.aiFieldFillEntityId = null;
    this.aiFieldFillLastSequence = -1;
    this.aiFieldEvidence = undefined;
    this.aiFieldError = "";
    this.aiFieldFillStream = "";
    this.aiFieldSuggestions = {};
  };

  handleAiFieldFillEvent(payload: AiStreamEvent) {
    if (this.aiFieldFillEntityId !== null && this.selected?.id !== this.aiFieldFillEntityId) return;
    if (payload.sequence <= this.aiFieldFillLastSequence) return;
    this.aiFieldFillLastSequence = payload.sequence;
    if (payload.phase === "delta" && payload.delta) this.aiFieldFillStream += payload.delta;
    if (payload.phase === "failed") {
      this.clearAiFieldListener();
      this.aiFieldFillBusy = false;
      this.aiFieldFillRequestId = null;
      this.aiFieldError = providerError(payload.error || "AI field suggestions failed.");
    } else if (payload.phase === "cancelled" || payload.phase === "deadline_exceeded") {
      this.clearAiFieldListener();
      this.aiFieldFillBusy = false;
      this.aiFieldFillRequestId = null;
      this.aiFieldError =
        payload.phase === "deadline_exceeded"
          ? "AI field generation reached its time limit before returning complete suggestions."
          : "Field generation was cancelled.";
    } else if (payload.phase === "completed") {
      this.clearAiFieldListener();
      this.aiFieldEvidence = payload.evidence;
      this.aiFieldFillBusy = false;
      this.aiFieldFillRequestId = null;
      try {
        const parsed = JSON.parse(payload.output ?? this.aiFieldFillStream) as {
          suggestions?: Record<
            string,
            { value?: unknown; values?: unknown; rationale?: unknown; confidence?: unknown }
          >;
        };
        if (!parsed.suggestions || typeof parsed.suggestions !== "object" || Array.isArray(parsed.suggestions))
          throw new Error("Missing field suggestions");
        const allowed = new Set(this.ctx.emptyInspectorDefinitions().map((definition) => definition.key));
        const suggestions: Record<string, AiFieldSuggestion> = {};
        for (const [key, value] of Object.entries(parsed.suggestions ?? {})) {
          const definition = this.ctx.definitions().find((candidate) => candidate.key === key);
          if (!definition || !allowed.has(key)) continue;
          const rawValue = definition.multiple || definition.type === "relationship" ? value?.values : value?.value;
          const normalizedValue = coerceAiFieldValue(definition, rawValue);
          if (normalizedValue === null) continue;
          if (definition?.type === "relationship") {
            const allowedIds = new Set(
              this.ctx.entities
                .filter(
                  (entity) =>
                    this.aiAllowedEntities.has(entity.id) &&
                    !entity.deleted &&
                    (!definition.targetEntityTypes?.length ||
                      definition.targetEntityTypes.includes(entity.entity_type ?? "")),
                )
                .map((entity) => entity.id),
            );
            if (!(normalizedValue as string[]).every((id) => allowedIds.has(id))) continue;
          }
          suggestions[key] = {
            value: normalizedValue,
            rationale: typeof value.rationale === "string" ? value.rationale.trim() : "",
            confidence: String(value.confidence ?? "unknown"),
          };
        }
        this.aiFieldSuggestions = suggestions;
      } catch {
        this.aiFieldError = "AI returned invalid field suggestions. Check the model and retry.";
      }
    }
  }

  async fillAiFields() {
    if (!this.selected || this.aiFieldFillBusy || this.aiFieldAccepting || this.ctx.projectDiagnostics.length) return;
    if (!this.ctx.projectInfo?.aiEnabled) return;
    const empty = this.ctx.emptyInspectorDefinitions();
    if (empty.length === 0) return;
    const endpoint = this.ctx.aiProvider.endpoint.trim();
    const model = this.ctx.aiProvider.model.trim();
    if (!endpoint || !model) {
      this.ctx.setError("Configure the active provider endpoint and model before filling fields.");
      return;
    }
    this.aiFieldFillOpen = true;
    this.aiFieldFillBusy = true;
    this.aiFieldEvidence = undefined;
    this.aiFieldError = "";
    this.aiFieldFillStream = "";
    this.aiFieldSuggestions = {};
    this.aiFieldFillLastSequence = -1;
    const run = ++this.aiFieldRun;
    const entityId = this.selected.id;
    this.aiFieldFillEntityId = entityId;
    this.aiDestinationProject = this.ctx.projectInfo.root;
    const current = () =>
      run === this.aiFieldRun &&
      this.selected?.id === entityId &&
      this.ctx.projectInfo?.root === this.aiDestinationProject;
    this.aiAllowedEntities = new Set(this.ctx.entities.filter((e) => !e.deleted && e.id !== entityId).map((e) => e.id));
    this.aiFieldBaseline.clear();
    for (const definition of empty) {
      const namespace = this.ctx.namespaceForField(definition);
      this.aiFieldBaseline.set(definition.key, {
        definition: JSON.stringify(definition),
        namespace,
        revision: this.loadedFieldRevisions[fieldRevisionKey(namespace, definition.key)] ?? "",
      });
    }
    const fieldKeys = empty.map((definition) => definition.key);
    const context = JSON.stringify({
      entity: { name: this.selected.name, type: this.selected.entity_type },
      document: this.documentBody,
      populatedFields: Object.fromEntries(Object.entries(this.fields).filter(([, value]) => !isEmptyFieldValue(value))),
      emptyFields: empty.map((definition) => ({
        key: definition.key,
        label: definition.label,
        type: definition.type,
        multiple: definition.multiple ?? definition.type === "relationship",
        options: definition.options ?? [],
        allowedEntities:
          definition.type === "relationship"
            ? this.ctx.entities
                .filter(
                  (entity) =>
                    this.aiAllowedEntities.has(entity.id) &&
                    !entity.deleted &&
                    (!definition.targetEntityTypes?.length ||
                      definition.targetEntityTypes.includes(entity.entity_type ?? "")),
                )
                .map((entity) => ({ id: entity.id, name: entity.name, type: entity.entity_type }))
            : [],
      })),
    });
    const suggestionProperties = Object.fromEntries(
      empty.map((definition) => [
        definition.key,
        {
          type: "object",
          properties: {
            ...(definition.multiple || definition.type === "relationship"
              ? { values: aiJsonValueSchema(definition) }
              : { value: aiJsonValueSchema(definition) }),
            rationale: { type: "string", maxLength: 1000 },
            confidence: { type: "string", maxLength: 32 },
          },
          required: [definition.multiple || definition.type === "relationship" ? "values" : "value"],
          additionalProperties: false,
        },
      ]),
    );
    const outputContract = {
      type: "object",
      properties: {
        suggestions: {
          type: "object",
          properties: suggestionProperties,
          additionalProperties: false,
        },
      },
      required: ["suggestions"],
      additionalProperties: false,
    };
    const retrievalQuery =
      `${this.selected.name} ${this.selected.entity_type ?? ""} ${empty.map((definition) => definition.label).join(" ")}`.slice(
        0,
        4000,
      );
    let startedRequestId: string | null = null;
    try {
      const destination = await this.ctx.project.getEntity(entityId);
      if (!current()) return;
      if (!destination?.revision || destination.deleted)
        throw new Error("Reload the entry before requesting field suggestions.");
      this.aiDestinationRevision = destination.revision;
      const requestId = await this.ctx.project.aiGenerateStructured(
        this.ctx.projectInfo!.root,
        `Fill only these empty fields: ${fieldKeys.join(", ")}. For multi-select and relationship fields, return up to five distinct values in the values array. For relationship fields, use only allowed entity IDs from the context. Use only configured options when options are provided. Return evidence-backed suggestions. Do not invent facts.`,
        context,
        outputContract,
        this.aiFieldFillEntityId!,
        retrievalQuery,
        2,
      );
      startedRequestId = requestId;
      if (!current()) {
        void this.ctx.project.aiCancelText(requestId).catch(() => {});
        return;
      }
      this.aiFieldFillRequestId = requestId;
      const handle = (event: AiStreamEvent) => {
        if (current() && this.aiFieldFillRequestId === requestId && event.requestId === requestId)
          this.handleAiFieldFillEvent(event);
      };
      const unlisten = await this.ctx.listenAiStream(requestId, handle);
      if (!current() || this.aiFieldFillRequestId !== requestId) {
        unlisten();
        return;
      }
      this.aiFieldUnlisten = unlisten;
      for (const event of await this.ctx.project.aiPollText(requestId)) handle(event);
    } catch (cause) {
      if (startedRequestId) void this.ctx.project.aiCancelText(startedRequestId).catch(() => {});
      if (!current() || !this.aiFieldFillBusy) return;
      this.clearAiFieldListener();
      this.aiFieldFillBusy = false;
      this.aiFieldFillRequestId = null;
      this.aiFieldError = providerError(friendlyError(cause));
    }
  }

  private async applyAiSuggestion(key: string, run: number) {
    const id = this.aiFieldFillEntityId;
    const suggestion = this.aiFieldSuggestions[key];
    const baseline = this.aiFieldBaseline.get(key);
    const definition = this.ctx.definitions().find((d) => d.key === key);
    const stale = () =>
      new Error("The entry, field or allowed values changed. Reload the entry and request new suggestions.");
    if (!id || !suggestion || !baseline || !definition) throw stale();
    const current = () =>
      run === this.aiFieldRun &&
      this.selected?.id === id &&
      this.ctx.projectInfo?.root === this.aiDestinationProject &&
      this.ctx.projectInfo.aiEnabled &&
      !this.ctx.projectDiagnostics.length &&
      !this.documentConflict &&
      this.aiFieldSuggestions[key] === suggestion;
    const validate = () => {
      const latest = this.ctx.emptyInspectorDefinitions().find((d) => d.key === key);
      if (
        !current() ||
        !latest ||
        JSON.stringify(latest) !== baseline.definition ||
        this.ctx.namespaceForField(latest) !== baseline.namespace
      )
        throw stale();
      const value = coerceAiFieldValue(latest, suggestion.value);
      if (value === null || (Array.isArray(value) && new Set(value).size !== value.length)) throw stale();
      return value;
    };
    const value = validate();
    const { project } = this.ctx;
    if (definition.type === "relationship") {
      if (!Array.isArray(value) || !definition.relationshipType || this.ctx.selectedRelationshipIds(definition).length)
        throw stale();
      const [links, targets] = await Promise.all([
        project.listRelationships(id),
        Promise.all(value.map((other) => project.getEntity(other))),
      ]);
      if (
        relationshipsForField(id, links, definition).length ||
        targets.some(
          (entity, i) =>
            !entity ||
            entity.deleted ||
            !this.aiAllowedEntities.has(value[i]) ||
            (definition.targetEntityTypes?.length && !definition.targetEntityTypes.includes(entity.entity_type ?? "")),
        )
      )
        throw stale();
      validate();
      if (!(await this.updateRelationshipField(definition, value, { revision: this.aiDestinationRevision, current })))
        throw stale();
    } else {
      const fields = await project.listFields(id);
      const stored = fields.find((f) => f.key === key && f.namespace === baseline.namespace);
      if (
        (stored?.revision ?? "") !== baseline.revision ||
        (this.loadedFieldRevisions[fieldRevisionKey(baseline.namespace, key)] ?? "") !== baseline.revision ||
        !isEmptyFieldValue(stored?.value) ||
        !isEmptyFieldValue(this.fields[key])
      )
        throw stale();
      const destination = await project.getEntity(id);
      if (!destination || destination.deleted || destination.revision !== this.aiDestinationRevision) throw stale();
      this.fields = { ...this.fields, [key]: validate() };
      this.markEntryDirty({ fieldKey: key });
      // Use the normal revision-checked queue, including its conflict handling.
      if (!(await this.saveDocument())) return false;
    }
    if (!current()) return false;
    this.discardAiFieldSuggestion(key);
    if (Object.keys(this.aiFieldSuggestions).length) {
      const updated = await project.getEntity(id);
      if (run !== this.aiFieldRun || !updated?.revision) return false;
      this.aiDestinationRevision = updated.revision;
    }
    return true;
  }

  async acceptAiFieldSuggestion(key: string) {
    await this.acceptSuggestions([key]);
  }

  async acceptAllAiFieldSuggestions() {
    await this.acceptSuggestions(Object.keys(this.aiFieldSuggestions));
  }

  private async acceptSuggestions(keys: string[]) {
    if (this.aiFieldAccepting || this.aiFieldFillBusy) return;
    const run = this.aiFieldRun;
    this.aiFieldAccepting = true;
    try {
      for (const key of keys) if (!(await this.applyAiSuggestion(key, run))) return;
      if (run === this.aiFieldRun && !Object.keys(this.aiFieldSuggestions).length) this.closeAiFieldFill();
    } catch (cause) {
      if (run === this.aiFieldRun) this.ctx.setError(friendlyError(cause));
    } finally {
      if (run === this.aiFieldRun) this.aiFieldAccepting = false;
    }
  }

  discardAiFieldSuggestion(key: string) {
    const remaining = { ...this.aiFieldSuggestions };
    delete remaining[key];
    this.aiFieldSuggestions = remaining;
  }

  clearAiStreamListener() {
    this.aiUnlisten?.();
    this.aiUnlisten = null;
  }

  /** Passed bare to the rewrite dialog's discard and cancel buttons. */
  dismissAiRewrite() {
    if (this.aiBusy || this.aiTextAccepting) return;
    if (this.aiReviewing && this.aiPreviewOutput !== this.aiGeneratedOutput) {
      this.aiReviewError = "Your proposal has edits. Choose Discard to close without applying them.";
      return;
    }
    this.closeAiRewrite();
  }

  closeAiRewrite = () => {
    if (this.aiRequestId) void this.ctx.project.aiCancelText(this.aiRequestId).catch(() => {});
    this.aiTextRun++;
    this.aiStartCancelled = true;
    this.clearAiStreamListener();
    this.aiRewriteOpen = false;
    this.aiBusy = false;
    this.aiCancelPending = false;
    this.aiRequestId = null;
    this.aiSourceEntityId = null;
    this.aiSourceProject = "";
    this.aiSourceBody = "";
    this.aiSourceRevision = "";
    this.aiTextAccepting = false;
    this.aiStreamText = "";
    this.aiEvidence = undefined;
    this.aiPartial = false;
    this.aiReviewError = "";
    this.aiGeneratedOutput = "";
    this.aiPreviewOutput = "";
    this.aiReviewing = false;
    this.aiProgressMessage = "Preparing model…";
    this.aiRunUsage = this.aiUsage = null;
    this.aiSourceSelection = "";
    this.aiSourceSelectionPlain = "";
    this.aiGenerationContext = "";
    this.aiLastSequence = -1;
    this.aiMode = "rewrite";
  };

  async cancelAiRewrite() {
    if (!this.aiBusy || this.aiCancelPending) return;
    if (!this.aiRequestId) {
      this.aiTextRun++;
      this.aiStartCancelled = true;
      this.aiBusy = false;
      return;
    }
    this.aiCancelPending = true;
    try {
      await this.ctx.project.aiCancelText(this.aiRequestId);
    } catch (cause) {
      this.aiCancelPending = false;
      this.ctx.setError(friendlyError(cause));
    }
  }

  handleAiEvent(payload: AiStreamEvent) {
    if (this.aiSourceEntityId !== null && this.selected?.id !== this.aiSourceEntityId) return;
    if (payload.sequence <= this.aiLastSequence) return;
    this.aiLastSequence = payload.sequence;
    const nextStreamState = reduceTextGenerationEvent(
      {
        streamText: this.aiStreamText,
        proposal: "",
        progressMessage: this.aiProgressMessage,
      },
      payload,
    );
    this.aiStreamText = nextStreamState.streamText;
    // Only a new result may replace a reviewed draft and its sources.
    if (nextStreamState.proposal.trim()) {
      this.aiUsage = this.aiRunUsage;
      this.aiPreviewOutput = this.aiGeneratedOutput = nextStreamState.proposal;
      this.aiReviewing = true;
      this.aiEvidence = payload.evidence;
      this.aiPartial = payload.phase === "deadline_exceeded";
    } else if (payload.phase === "completed") {
      this.aiReviewError = "The provider returned an empty proposal. Try again.";
    }
    this.aiProgressMessage = nextStreamState.progressMessage;
    if (payload.phase === "usage" && payload.output) {
      try {
        this.aiRunUsage = JSON.parse(payload.output);
      } catch (_) {
        this.aiRunUsage = null;
      }
    }
    if (payload.phase === "completed") {
      this.aiBusy = false;
      this.aiCancelPending = false;
      this.aiRequestId = null;
      this.clearAiStreamListener();
    } else if (payload.phase === "cancelled" || payload.phase === "deadline_exceeded") {
      this.aiBusy = false;
      this.aiCancelPending = false;
      this.aiRequestId = null;
      this.clearAiStreamListener();
      if (payload.phase === "deadline_exceeded") {
        if (!nextStreamState.proposal.trim())
          this.aiReviewError = "AI generation reached its time limit before producing a proposal.";
      }
    } else if (payload.phase === "failed") {
      this.aiBusy = false;
      this.aiCancelPending = false;
      this.aiRequestId = null;
      this.clearAiStreamListener();
      this.aiReviewError = providerError(payload.error || "The AI provider could not generate a proposal.");
    }
  }

  async startAiRewrite() {
    if (
      !this.selected ||
      (this.aiMode === "rewrite" && !this.aiSourceSelection.trim()) ||
      !this.aiInstruction.trim() ||
      this.aiTextAccepting ||
      this.aiBusy
    )
      return;
    const run = ++this.aiTextRun;
    const entityId = this.selected.id;
    const root = this.ctx.projectInfo?.root;
    const current = () =>
      run === this.aiTextRun && this.selected?.id === entityId && this.ctx.projectInfo?.root === root;
    const sourceSelection = this.aiSourceSelection;
    const sourcePlain = this.aiSourceSelectionPlain;
    const generationContext = this.aiGenerationContext;
    if (!(await this.flushAutoSave()) || !current()) return;
    if (this.aiMode === "rewrite" && !sourceSelection.trim()) return;
    if (
      this.aiReviewing &&
      (this.aiSourceBody !== this.documentBody ||
        this.aiSourceRevision !== this.loadedDocumentRevision ||
        this.aiSourceEntityId !== entityId ||
        this.aiSourceProject !== root)
    ) {
      this.aiReviewError = "The entry changed. Discard this proposal and try again.";
      return;
    }
    this.aiReviewError = "";
    this.aiSourceEntityId = this.selected.id;
    this.aiSourceProject = root ?? "";
    this.aiRunUsage = null;
    this.aiSourceBody = this.documentBody;
    this.aiSourceRevision = this.loadedDocumentRevision;
    this.aiStreamText = "";
    this.aiProgressMessage = "Preparing model…";
    this.aiLastSequence = -1;
    this.aiStartCancelled = false;
    this.aiBusy = true;
    this.aiCancelPending = false;
    let startedRequestId: string | null = null;
    try {
      const sourceText =
        this.aiMode === "generate"
          ? generationContext.trim() || this.documentBody.trim() || "[CURSOR]"
          : sourceSelection;
      const retrievalQuery = [this.selected?.name, this.aiInstruction, sourcePlain]
        .filter(Boolean)
        .join(" ")
        .slice(0, 4000);
      const requestId = await this.ctx.project.aiGenerateText(
        this.ctx.projectInfo!.root,
        this.aiInstruction,
        sourceText,
        this.aiSourceEntityId,
        retrievalQuery,
        2,
      );
      startedRequestId = requestId;
      if (!current()) {
        void this.ctx.project.aiCancelText(requestId).catch(() => {});
        return;
      }
      this.aiRequestId = requestId;
      const handle = (event: AiStreamEvent) => {
        if (current() && this.aiRequestId === requestId && event.requestId === requestId) this.handleAiEvent(event);
      };
      const unlisten = await this.ctx.listenAiStream(requestId, handle);
      if (!current() || this.aiRequestId !== requestId) {
        unlisten();
        return;
      }
      this.aiUnlisten = unlisten;
      for (const event of await this.ctx.project.aiPollText(requestId)) handle(event);
    } catch (cause) {
      if (startedRequestId) void this.ctx.project.aiCancelText(startedRequestId).catch(() => {});
      if (!current() || !this.aiBusy) return;
      this.clearAiStreamListener();
      this.aiBusy = false;
      this.aiCancelPending = false;
      this.aiRequestId = null;
      this.aiReviewError = providerError(friendlyError(cause));
    }
  }

  async acceptAiRewrite() {
    const proposal = this.aiPreviewOutput;
    const id = this.aiSourceEntityId;
    if (!id || !proposal || this.aiBusy || this.aiTextAccepting) return;
    const run = this.aiTextRun;
    const current = () =>
      this.selected?.id === id &&
      this.ctx.projectInfo?.root === this.aiSourceProject &&
      this.ctx.projectInfo.aiEnabled &&
      !this.documentConflict &&
      !this.ctx.projectDiagnostics.length &&
      this.documentBody === this.aiSourceBody &&
      this.loadedDocumentRevision === this.aiSourceRevision;
    const stale = () => {
      this.aiReviewError =
        "The entry or project changed while the proposal was being prepared. Discard it and try again.";
    };
    if (!current()) return stale();
    const validationError = validateAiProposal(proposal);
    if (validationError) {
      this.aiReviewError = validationError;
      return;
    }

    // A second pane can save a new revision while the preview is open.
    // Check before consuming the editor's captured selection. The save
    // queue still checks the revision atomically when writing.
    this.aiTextAccepting = true;
    try {
      const documents = await this.ctx.project.listDocuments(id);
      if (run !== this.aiTextRun || proposal !== this.aiPreviewOutput) return;
      if (!current() || (documents[0]?.revision ?? "") !== this.aiSourceRevision) return stale();
      const generate = this.aiMode === "generate";
      const nextMarkdown = generate
        ? this.editorRef?.insertAiTextAtRequest(proposal)
        : this.editorRef?.replaceAiTextWithMarkdown(proposal);
      if (nextMarkdown == null) {
        this.aiReviewError = generate
          ? "The editor position is no longer available. Discard it and try again."
          : "The selected text is no longer at the original position. Discard it and try again.";
        return;
      }
      // Insertion already changed the editor. Preserve its dirty draft and
      // any subsequent edits through save retries or conflict resolution.
      this.documentBody = nextMarkdown;
      this.markEntryDirty({ document: true });
      this.closeAiRewrite();
      await this.saveDocument();
    } catch (cause) {
      if (run === this.aiTextRun) this.aiReviewError = providerError(friendlyError(cause));
    } finally {
      if (run === this.aiTextRun) this.aiTextAccepting = false;
    }
  }
}
