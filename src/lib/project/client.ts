import { localizeUi } from "../i18n/ui.ts";
import type { RemoteTarget } from "../ai/remote";
import { invoke } from "@tauri-apps/api/core";
import type {
  AcceptedPhysicalMap,
  AiHybridMatch,
  AiIndexRebuildResult,
  AiIndexStatus,
  AiProviderStatus,
  AiStreamEvent,
  AppSettings,
  AppSettingsUpdate,
  Asset,
  AtlasJobStatus,
  AtlasRenderCapabilities,
  AtlasRenderRequest,
  AtlasRegionProposal,
  AtlasStudioInspectResult,
  AtlasStudioSessionRequest,
  AtlasStudioSessionStatus,
  DialogSelection,
  Document,
  Entity,
  EntityListQuery,
  EntityPage,
  ExternalChangeReport,
  ExternalImportAnalysisStatus,
  ExternalImportCommitReport,
  ExternalImportLimits,
  ExternalImportPage,
  ExternalImportSourceHandle,
  ExternalImportValidationSummary,
  ExternalImporterDescriptor,
  FieldValue,
  GitBackupStatus,
  GitChange,
  GitConflictReview,
  GitLogEntry,
  GitPreflight,
  GitDestination,
  GitDestinationState,
  GitRemote,
  GitResetResult,
  GitSnapshot,
  GitStatus,
  GitToolInfo,
  HostViewData,
  ImageGenerationRequest,
  ImageGenerationStatus,
  ImageProviderDiscovery,
  ImageProviderStatus,
  ImportCandidatePlan,
  ImportMappingOverrides,
  ImportObjectDecision,
  InstalledPluginVersion,
  PluginPackageReview,
  PluginRegistryView,
  PreparedCatalogPackage,
  MapEditApply,
  MapFeatureSearchResult,
  MapLinkMutation,
  MapLocation,
  MapPin,
  MapRecoveryCopy,
  ModuleSchemaEditorState,
  ModuleSchemaOverlay,
  ModuleSchemaOverlayMutationResult,
  MutationOptions,
  FindPlaceQuery,
  FindPlaceResult,
  RouteSuggestQuery,
  RouteSuggestResult,
  PhysicalClimateProducts,
  PhysicalEventMaterializationRequest,
  PhysicalEventMaterializationResult,
  PhysicalGenerationInput,
  PhysicalHazardProducts,
  PhysicalHistoricalProducts,
  PhysicalHydrologyProducts,
  PhysicalJobStatus,
  PluginAdminView,
  PluginUpgradePlan,
  PluginBackup,
  ProjectInfo,
  ProjectThemePack,
  ProjectModuleManifest,
  RasterLayerChange,
  Relationship,
  AiConnection,
  AiSettings,
  KeyAction,
  SchemaOverlayPreviewResult,
  VectorLayerDelete,
  VectorSourceReplace,
  WikiPageExportFormat,
} from "./types";

export type * from "./types";
export {
  PHYSICAL_HISTORICAL_PROGRESS_EVENT,
  ATLAS_PROGRESS_EVENT,
  ATLAS_STUDIO_PROGRESS_EVENT,
  EXTERNAL_IMPORT_PROGRESS_EVENT,
} from "./types";

export interface CheckpointReview {
  token: string;
  differences: { path: string; local: string | null; external: string | null }[];
  localError: string | null;
  externalError: string | null;
}
export type CheckpointChoice = "local" | "external";

export type SavedEntry = { document_revision: string; field_revisions: string[] };

const requestId = (options?: MutationOptions) => options?.requestId ?? crypto.randomUUID();

export const project = {
  openMemory: () => invoke<void>("project_open_memory"),
  openDefault: () => invoke<void>("project_open_default"),
  open: (path: string) => invoke<void>("project_open", { path }),
  inspectDirectory: (path: string, create: boolean) =>
    invoke<string | null>("project_inspect_directory", { path, create }),
  openDirectory: (path: string, expectedProjectId?: string) =>
    invoke<ProjectInfo>("project_open_directory", { path, expectedProjectId }),
  createExampleCopy: (parent: string) => invoke<string>("project_create_example_copy", { parent }),
  pickDirectory: (title?: string) =>
    invoke<DialogSelection>("plugin:dialog|open", {
      options: { directory: true, multiple: false, ...(title ? { title } : {}) },
    }),
  pickFile: () => invoke<DialogSelection>("plugin:dialog|open", { options: { directory: false, multiple: false } }),
  canvasMaps: () => invoke<import("../maps/canvas/model").CanvasMap[]>("project_canvas_maps"),
  pickCanvasFile: () =>
    invoke<DialogSelection>("plugin:dialog|open", {
      options: {
        directory: false,
        multiple: false,
        filters: [
          { name: localizeUi("Map images and GeoJSON"), extensions: ["png", "jpg", "jpeg", "svg", "geojson", "json"] },
        ],
      },
    }),
  previewCanvasFile: (sourcePath: string) =>
    invoke<import("../maps/canvas/imports").ImportFile>("project_preview_canvas_file", { sourcePath }),
  validateCanvasVectors: (descriptor: unknown, layers: unknown, collection: unknown) =>
    invoke<import("../maps/native-vector/types").VectorFeatureCollection>("project_validate_canvas_vectors", {
      descriptor,
      layers,
      collection,
    }),
  pickImageMapFile: () =>
    invoke<DialogSelection>("plugin:dialog|open", {
      options: {
        directory: false,
        multiple: false,
        filters: [{ name: localizeUi("Map image"), extensions: ["png", "jpg", "jpeg", "svg"] }],
      },
    }),
  pickVectorMapFile: () =>
    invoke<DialogSelection>("plugin:dialog|open", {
      options: {
        directory: false,
        multiple: false,
        filters: [{ name: localizeUi("GeoJSON"), extensions: ["geojson", "json"] }],
      },
    }),
  create: (path: string) => invoke<ProjectInfo>("project_new", { path }),
  close: () => invoke<void>("project_close"),
  // Answers the main window's held close request (src-tauri/src/app_close.rs).
  appCloseAck: () => invoke<void>("app_close_ack"),
  appCloseConfirm: () => invoke<void>("app_close_confirm"),
  appCloseAfterFailedSave: (failedSaveRoot: string) => invoke<void>("app_close_confirm", { failedSaveRoot }),
  appCloseCancel: () => invoke<void>("app_close_cancel"),
  info: () => invoke<ProjectInfo | null>("project_info"),
  setAiEnabled: (enabled: boolean) => invoke<ProjectInfo>("project_set_ai_enabled", { enabled }),
  setThemePack: (themePack: ProjectThemePack) => invoke<ProjectInfo>("project_set_theme_pack", { themePack }),
  aiPromptsGet: () => invoke<{ templates?: Array<Record<string, unknown>> }>("project_ai_prompts_get"),
  aiPromptsSet: (overlay: { templates?: Array<Record<string, unknown>> }) =>
    invoke<{ templates?: Array<Record<string, unknown>> }>("project_ai_prompts_set", { overlay }),
  importCheckpoint: () => invoke<ExternalChangeReport>("project_import_checkpoint"),
  reviewCheckpoint: () => invoke<CheckpointReview>("project_review_checkpoint"),
  resolveCheckpoint: (token: string, choice: CheckpointChoice) =>
    invoke<[string, string | null]>("project_resolve_checkpoint", { token, choice }),
  recoverPortableCopy: (path: string) => invoke<string>("project_recover_portable_copy", { path }),
  externalImporters: () => invoke<ExternalImporterDescriptor[]>("project_external_importers"),
  externalImportSelectSource: (sourceKind: "file" | "folder", extensions?: string[]) =>
    invoke<ExternalImportSourceHandle | null>("project_external_import_select_source", {
      sourceKind,
      extensions: extensions ?? null,
    }),
  externalImportAnalyzeBegin: (
    sourceHandle: string,
    importerId: string,
    limits?: ExternalImportLimits,
    pluginId?: string,
  ) =>
    invoke<ExternalImportAnalysisStatus>("project_external_import_analyze_begin", {
      input: { sourceHandle, importerId, pluginId: pluginId ?? null, limits: limits ?? null },
    }),
  externalImportAnalysisStatus: (sessionId: string) =>
    invoke<ExternalImportAnalysisStatus>("project_external_import_analysis_status", { sessionId }),
  externalImportAnalysisCancel: (sessionId: string) =>
    invoke<ExternalImportAnalysisStatus>("project_external_import_analysis_cancel", { sessionId }),
  externalImportAnalysisPage: (sessionId: string, offset: number, limit: number) =>
    invoke<ExternalImportPage>("project_external_import_analysis_page", { sessionId, offset, limit }),
  externalImportCandidatePlan: (
    sessionId: string,
    manifestFingerprint: string,
    mappings: ImportMappingOverrides,
    includeReview = false,
  ) =>
    invoke<ImportCandidatePlan>("project_external_import_candidate_plan", {
      input: { sessionId, manifestFingerprint, mappings, includeReview },
    }),
  externalImportValidate: (
    sessionId: string,
    mappings: ImportMappingOverrides,
    decisions: Record<string, ImportObjectDecision>,
  ) =>
    invoke<ExternalImportValidationSummary>("project_external_import_validate", {
      input: { sessionId, mappings, decisions },
    }),
  externalImportCommit: (
    sessionId: string,
    validationId: string,
    acknowledgeWarnings: boolean,
    commitRequestId: string = crypto.randomUUID(),
  ) =>
    invoke<ExternalImportCommitReport>("project_external_import_commit", {
      input: { sessionId, validationId, requestId: commitRequestId, acknowledgeWarnings },
    }),
  saveRecoveryCopy: (entityId: string, body: string) =>
    invoke<string>("project_save_recovery_copy", { entityId, body }),
  gitStatus: (reprobe = false) => invoke<GitStatus>("project_git_status", { reprobe }),
  gitPreflight: () => invoke<GitPreflight>("project_git_preflight"),
  gitReviewConflict: (path: string) => invoke<GitConflictReview>("project_git_review_conflict", { path }),
  gitResolveConflict: (path: string, token: string, choice: "current" | "incoming" | "working") =>
    invoke<void>("project_git_resolve_conflict", { path, token, choice }),
  gitFinishMerge: (token: string, message: string) => invoke<GitStatus>("project_git_finish_merge", { token, message }),
  gitStagingPreview: () => invoke<GitPreflight>("project_git_staging_preview"),
  gitInit: () => invoke<GitStatus>("project_git_init"),
  gitLog: (anchor?: string, offset = 0) => invoke<GitLogEntry[]>("project_git_log", { anchor: anchor ?? null, offset }),
  gitOpenSnapshot: (hash: string, projectId: string, requestId: string) =>
    invoke<GitSnapshot>("project_git_open_snapshot", { hash, projectId, requestId }),
  gitSnapshotMapAsset: (hash: string, projectId: string, requestId: string, mapId: string, assetId: string) =>
    invoke<string>("project_git_snapshot_map_asset", { hash, projectId, requestId, mapId, assetId }),
  gitInspectSnapshot: (projectId: string, requestId: string, hash: string | null, paths: string[]) =>
    invoke<string[]>("project_git_inspect_snapshot", { projectId, requestId, hash, paths }),
  gitCancelSnapshot: (requestId: string) => invoke<void>("project_git_cancel_snapshot", { requestId }),
  gitCommit: (message: string, paths: string[], reviewToken: string) =>
    invoke<GitStatus>("project_git_commit", { message, paths, reviewToken }),
  gitSuperSquash: (message: string) => invoke<GitResetResult>("project_git_super_squash", { message }),
  gitToolInfo: () => invoke<GitToolInfo>("git_tool_info"),
  gitShowTree: (hash: string) => invoke<string[]>("project_git_show_tree", { hash }),
  gitShowMessage: (hash: string) => invoke<string>("project_git_show_message", { hash }),
  gitShowChanges: (hash: string) => invoke<GitChange[]>("project_git_show_changes", { hash }),
  gitShowDiff: (hash: string, path: string) => invoke<string>("project_git_show_diff", { hash, path }),
  gitWorktreeDiff: (paths: string[]) => invoke<string>("project_git_worktree_diff", { paths }),
  gitShowFile: (hash: string, path: string) => invoke<string>("project_git_show_file", { hash, path }),
  gitResetHard: (hash: string) => invoke<GitResetResult>("project_git_reset_hard", { hash }),
  gitRemoteList: () => invoke<GitRemote[]>("project_git_remote_list"),
  gitRemoteAdd: (name: string, url: string) => invoke<GitRemote[]>("project_git_remote_add", { name, url }),
  gitRemoteSetUrl: (name: string, url: string) => invoke<GitRemote[]>("project_git_remote_set_url", { name, url }),
  gitRemoteRemove: (name: string) => invoke<GitRemote[]>("project_git_remote_remove", { name }),
  gitCheckDestination: (destination: GitDestination, requestId: string) =>
    invoke<GitDestinationState>("project_git_check_destination", { destination, requestId }),
  gitBackupStatus: (projectId: string) => invoke<GitBackupStatus>("project_git_backup_status", { projectId }),
  gitSetAutomaticBackup: (projectId: string, destination: GitDestination | null) =>
    invoke<GitBackupStatus>("project_git_set_automatic_backup", { projectId, destination }),
  gitRunPendingBackup: (projectId: string, requestId: string) =>
    invoke<GitBackupStatus>("project_git_run_pending_backup", { projectId, requestId }),
  gitBackupNow: (destination: GitDestination, requestId: string) =>
    invoke<string>("project_git_backup_now", { destination, requestId }),
  gitPush: (destination: GitDestination, forceWithLease = false) =>
    invoke<GitStatus>("project_git_push", { destination, forceWithLease }),
  gitRestoreFromUpstream: (destination: GitDestination) =>
    invoke<GitResetResult>("project_git_restore_from_upstream", { destination }),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
  listEntities: () => invoke<Entity[]>("project_list_entities"),
  replaceRecordStringField: (
    moduleId: string,
    collection: string,
    field: string,
    replacements: readonly (readonly [string, string])[],
  ) =>
    invoke<number>("project_replace_record_string_field", {
      moduleId,
      collection,
      field,
      replacements,
    }),
  saveLexiconJson: (json: string) => invoke<boolean>("project_save_lexicon_json", { json }),
  getEntity: (id: string) => invoke<Entity | null>("project_get_entity", { id }),
  queryEntities: (query: EntityListQuery = {}) =>
    invoke<EntityPage>("project_query_entities", {
      query: {
        query: query.query ?? null,
        entity_types: query.entityTypes ?? [],
        excluded_entity_types: query.excludedEntityTypes ?? [],
        sort_field: query.sortField ?? null,
        sort_direction: query.sortDirection ?? null,
        offset: query.offset ?? null,
        limit: query.limit ?? null,
        archived: query.archived ?? null,
        wiki: query.wiki ?? false,
      },
    }),
  search: (query: string) => invoke<Entity[]>("project_search", { query }),
  searchMapFeatures: (query: string, limit = 50) =>
    invoke<MapFeatureSearchResult[]>("project_search_map_features", { query, limit }),
  deleteEntity: (id: string, options?: MutationOptions) =>
    invoke<void>("project_delete_entity", {
      id,
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  restoreEntity: (id: string, options?: MutationOptions) =>
    invoke<void>("project_restore_entity", {
      id,
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  purgeEntity: (id: string, options?: MutationOptions) =>
    invoke<void>("project_purge_entity", {
      id,
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  createEntity: (name: string, entityType?: string, options?: MutationOptions) =>
    invoke<Entity>("project_create_entity", {
      input: { name, entity_type: entityType || null },
      request_id: requestId(options),
    }),
  updateEntity: (id: string, name?: string | null, entityType?: string | null, options?: MutationOptions) =>
    invoke<Entity>("project_update_entity", {
      id,
      name: name ?? null,
      entity_type: entityType ?? null,
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  documentBacklinks: (entityId: string) =>
    invoke<Pick<Entity, "id" | "name" | "entity_type">[]>("project_document_backlinks", { entityId }),
  listDocuments: (entityId: string) => invoke<Document[]>("project_list_documents", { entityId }),
  saveDocument: (
    entityId: string,
    body: string,
    format: "markdown" | "plain-text" | "rich-text" = "markdown",
    options?: MutationOptions,
  ) =>
    invoke<void>("project_save_document", {
      input: { entity_id: entityId, body, format },
      expectedRevision: options?.expectedRevision ?? "",
      requestId: requestId(options),
    }),
  entrySaveReceipt: (requestId: string) => invoke<SavedEntry | null>("project_entry_save_receipt", { requestId }),
  saveEntry: (
    input: {
      document: { entity_id: string; body: string; format?: "markdown" | "plain-text" | "rich-text" };
      fields: FieldValue[];
    },
    options?: MutationOptions,
  ) =>
    invoke<SavedEntry>("project_save_entry", {
      input,
      expectedRevision: options?.expectedRevision ?? "",
      requestId: requestId(options),
    }),
  listFields: (entityId: string) => invoke<FieldValue[]>("project_list_fields", { entityId }),
  setField: (field: FieldValue, options?: MutationOptions) =>
    invoke<void>("project_set_field", { field, request_id: requestId(options) }),
  createRelationship: (
    sourceId: string,
    targetId: string,
    type: string,
    metadata?: Record<string, unknown>,
    options?: MutationOptions,
  ) =>
    invoke<Relationship>("project_create_relationship", {
      input: {
        source_id: sourceId,
        target_id: targetId,
        relationship_type: type,
        metadata: metadata ? JSON.stringify(metadata) : null,
      },
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  updateRelationship: (id: string, metadata?: Record<string, unknown>, options?: MutationOptions) =>
    invoke<Relationship>("project_update_relationship", {
      input: {
        id,
        metadata: metadata ? JSON.stringify(metadata) : null,
        target_id: null,
      },
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  listRelationships: (entityId: string) => invoke<Relationship[]>("project_list_relationships", { entityId }),
  listMapLocations: (entityId: string) => invoke<MapLocation[]>("project_list_map_locations", { entityId }),
  upsertMapLocation: (entityId: string, location: MapLocation, options?: MutationOptions) =>
    invoke<void>("project_upsert_map_location", {
      entityId,
      location: {
        id: location.id,
        mapEntityId: location.mapEntityId,
        role: location.role,
        label: location.label,
        anchor: location.anchor,
        validity: location.validity,
      },
      requestId: requestId(options),
    }),
  unlinkMapLocation: (entityId: string, locationId: string, options?: MutationOptions) =>
    invoke<void>("project_unlink_map_location", { entityId, locationId, requestId: requestId(options) }),
  mapsNavigation: (
    operation: string,
    input: { mapEntityId?: string; entityId?: string; linkId?: string; date?: unknown; entityIds?: string[] } = {},
  ) =>
    invoke<unknown>("maps_navigation", {
      operation,
      mapEntityId: input.mapEntityId ?? null,
      entityId: input.entityId ?? null,
      linkId: input.linkId ?? null,
      date: input.date ?? null,
      entityIds: input.entityIds ?? null,
    }),
  mapsRecoveryList: (entityId: string) => invoke<MapRecoveryCopy[]>("maps_recovery_list", { entityId }),
  mapsRecoveryRestore: (entityId: string, fileName: string) =>
    invoke<MapEditApply>("maps_recovery_restore", { entityId, fileName }),
  registerAsset: (
    input: {
      entity_id: string;
      namespace: string;
      filename: string;
      content_hash: string;
      size: number;
      mime_type: string;
      path: string;
    },
    options?: MutationOptions,
  ) =>
    invoke<Asset>("project_register_asset", {
      input,
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  registerAssetFile: (
    input: { entity_id: string; namespace: string; source_path: string; filename: string; mime_type: string },
    options?: MutationOptions,
  ) =>
    invoke<Asset>("project_register_asset_file", {
      input,
      expected_revision: options?.expectedRevision ?? null,
      request_id: requestId(options),
    }),
  listAssets: (entityId: string) => invoke<Asset[]>("project_list_assets", { entityId }),
  listSharedAssets: () => invoke<Asset[]>("project_list_shared_assets"),
  exportMapCanvas: (image: ImageData, format: "png" | "pdf") =>
    invoke<boolean>("project_export_map_canvas", new Uint8Array(image.data.buffer), {
      headers: {
        "x-canvas-format": format,
        "x-canvas-orientation": image.width > image.height ? "landscape" : "portrait",
      },
    }),
  saveMapCanvas: (input: import("../maps/canvas/model").CanvasSave, requestId: string) =>
    invoke<FieldValue>("project_save_map_canvas", { input, requestId }),
  importImageMapFile: (sourcePath: string) =>
    invoke<{ entity: Entity; source: Asset; preview: Asset }>("project_import_image_map_file", { sourcePath }),
  attachMapRasterAsset: (mapEntityId: string, sourcePath: string) =>
    invoke<{ asset: Asset; width: number; height: number }>("project_attach_map_raster_asset", {
      mapEntityId,
      sourcePath,
    }),
  duplicateMapRasterAsset: (mapEntityId: string, assetId: string) =>
    invoke<{ asset: Asset; width: number; height: number }>("project_duplicate_map_raster_asset", {
      mapEntityId,
      assetId,
    }),
  importVectorMapFile: (sourcePath: string) =>
    invoke<{ entity: Entity; source: Asset }>("project_import_vector_map_file", { sourcePath }),
  generatePhysicalMap: (input: PhysicalGenerationInput, requestId = crypto.randomUUID()) =>
    invoke<PhysicalJobStatus>("project_physical_generate", { input, requestId }),
  physicalMapStatus: (jobId: string) => invoke<PhysicalJobStatus>("project_physical_status", { jobId }),
  physicalMapPreview: (jobId: string) => invoke<string>("project_physical_preview", { jobId }),
  physicalMapPreviewLoaded: (jobId: string) => invoke<number>("project_physical_preview_loaded", { jobId }),
  physicalMapClimate: (jobId: string) => invoke<PhysicalClimateProducts>("project_physical_climate", { jobId }),
  physicalMapHydrology: (jobId: string) => invoke<PhysicalHydrologyProducts>("project_physical_hydrology", { jobId }),
  physicalMapHazards: (jobId: string) => invoke<PhysicalHazardProducts>("project_physical_hazards", { jobId }),
  cancelPhysicalMap: (jobId: string, discard = false) =>
    invoke<PhysicalJobStatus>("project_physical_cancel", { jobId, discard }),
  physicalMapReceipt: (requestId: string) =>
    invoke<AcceptedPhysicalMap | null>("project_physical_receipt", { requestId }),
  acceptPhysicalMap: (jobId: string, name: string, options?: MutationOptions) =>
    invoke<AcceptedPhysicalMap>("project_physical_accept", {
      jobId,
      name,
      requestId: requestId(options),
    }),
  replaceVectorSource: (
    assetId: string,
    bytes: Uint8Array,
    uploadContentHash: string,
    expectedRevision: string,
    options?: MutationOptions,
  ) =>
    invoke<VectorSourceReplace>("project_replace_vector_source", {
      assetId,
      bytes: Array.from(bytes),
      uploadContentHash,
      expectedRevision,
      requestId: requestId(options),
    }),
  applyMapEdit: (input: {
    mapEntityId: string;
    descriptor: unknown;
    layers: unknown;
    bytes: Uint8Array;
    uploadContentHash: string;
    expectedMapRevision: string;
    expectedLayersRevision: string;
    expectedSourceRevision: string;
    linkMutations?: MapLinkMutation[];
    images?: import("../maps/canvas/imports").CanvasImage[];
    requestId?: string;
  }) =>
    invoke<MapEditApply>("project_apply_map_edit", {
      ...input,
      bytes: Array.from(input.bytes),
      linkMutations: input.linkMutations ?? [],
      requestId: input.requestId ?? crypto.randomUUID(),
    }),
  createVectorLayer: (
    mapEntityId: string,
    name: string,
    expectedRevision: string,
    options?: MutationOptions & { style?: unknown },
  ) =>
    invoke<RasterLayerChange>("project_create_vector_layer", {
      mapEntityId,
      name,
      expectedRevision,
      style: options?.style ?? null,
      requestId: requestId(options),
    }),
  deleteVectorLayer: (
    mapEntityId: string,
    layerId: string,
    expectedRevision: string,
    expectedSourceRevision: string,
    expectedFeatureCount: number,
    options?: MutationOptions,
  ) =>
    invoke<VectorLayerDelete>("project_delete_vector_layer", {
      mapEntityId,
      layerId,
      expectedRevision,
      expectedSourceRevision,
      expectedFeatureCount,
      requestId: requestId(options),
    }),
  mapsRecoveryExport: (entityId: string, bytes: Uint8Array) =>
    invoke<string>("maps_recovery_export", { entityId, bytes: Array.from(bytes) }),
  physicalMapDerivedGeoJson: (mapEntityId: string) =>
    invoke<string>("project_physical_derived_geojson", { mapEntityId }),
  physicalMapDerivedClimate: (mapEntityId: string) =>
    invoke<PhysicalClimateProducts>("project_physical_derived_climate", { mapEntityId }),
  physicalMapDerivedHydrology: (mapEntityId: string) =>
    invoke<PhysicalHydrologyProducts>("project_physical_derived_hydrology", { mapEntityId }),
  physicalMapDerivedHazards: (mapEntityId: string) =>
    invoke<PhysicalHazardProducts>("project_physical_derived_hazards", { mapEntityId }),
  physicalMapDerivedEpoch: (mapEntityId: string, epochOffsetYears: number, requestId = crypto.randomUUID()) =>
    invoke<PhysicalHistoricalProducts>("project_physical_derived_epoch", {
      mapEntityId,
      epochOffsetYears,
      requestId,
    }),
  physicalFindPlace: (mapEntityId: string, epochOffsetYears: number, query: FindPlaceQuery) =>
    invoke<FindPlaceResult>("project_physical_find_place", {
      mapEntityId,
      epochOffsetYears,
      query,
    }),
  physicalSuggestRoutes: (mapEntityId: string, epochOffsetYears: number, query: RouteSuggestQuery) =>
    invoke<RouteSuggestResult>("project_physical_suggest_routes", {
      mapEntityId,
      epochOffsetYears,
      query,
    }),
  physicalProposeRegion: (
    mapEntityId: string,
    epochOffsetYears: number,
    lonMicro: number,
    latMicro: number,
    detector: "landmass" | "watershed" | "land",
  ) =>
    invoke<AtlasRegionProposal>("project_physical_propose_region", {
      mapEntityId,
      epochOffsetYears,
      lonMicro,
      latMicro,
      detector,
    }),
  physicalMaterializeEvents: (
    mapEntityId: string,
    input: PhysicalEventMaterializationRequest,
    options?: MutationOptions,
  ) =>
    invoke<PhysicalEventMaterializationResult>("project_physical_materialize_events", {
      mapEntityId,
      request: input,
      requestId: requestId(options),
    }),
  physicalMapClearEpochCache: () => invoke<void>("project_physical_clear_epoch_cache"),
  atlasCapabilities: (mapEntityId: string) =>
    invoke<AtlasRenderCapabilities>("project_atlas_capabilities", { mapEntityId }),
  atlasPreviewBegin: (mapEntityId: string, request: AtlasRenderRequest, requestId = crypto.randomUUID()) =>
    invoke<AtlasJobStatus>("project_atlas_preview_begin", {
      input: { mapEntityId, request, requestId },
    }),
  atlasRenderBegin: (mapEntityId: string, request: AtlasRenderRequest, requestId = crypto.randomUUID()) =>
    invoke<AtlasJobStatus>("project_atlas_render_begin", {
      input: { mapEntityId, request, requestId },
    }),
  atlasJobStatus: (jobId: string) => invoke<AtlasJobStatus>("project_atlas_job_status", { jobId }),
  atlasJobCancel: (jobId: string) => invoke<AtlasJobStatus>("project_atlas_job_cancel", { jobId }),
  atlasArtifactSave: (jobId: string) => invoke<AtlasJobStatus>("project_atlas_artifact_save", { jobId }),
  atlasArtifactDiscard: (jobId: string) => invoke<AtlasJobStatus>("project_atlas_artifact_discard", { jobId }),
  atlasStudioOpen: (request: AtlasStudioSessionRequest, deviceScale = 1) =>
    invoke<AtlasStudioSessionStatus>("project_atlas_studio_open", {
      input: { request, deviceScale },
    }),
  atlasStudioClose: (sessionToken: string) => invoke<void>("project_atlas_studio_close", { sessionToken }),
  atlasStudioStatus: (sessionToken: string) =>
    invoke<AtlasStudioSessionStatus>("project_atlas_studio_status", { sessionToken }),
  atlasStudioRegenerateCache: (scope?: "world" | "epoch" | "visible" | "feature") =>
    invoke<{ deletedEntries: number }>("project_atlas_studio_regenerate_cache", { scope }),
  atlasStudioInspect: (sessionToken: string, lonMicro: number, latMicro: number, zoom: number) =>
    invoke<AtlasStudioInspectResult>("project_atlas_studio_inspect", {
      input: { sessionToken, lonMicro, latMicro, zoom },
    }),
  atlasStudioProposeRegion: (
    sessionToken: string,
    lonMicro: number,
    latMicro: number,
    detector: "landmass" | "watershed" | "land",
  ) =>
    invoke<AtlasRegionProposal>("project_atlas_studio_propose_region", {
      input: { sessionToken, lonMicro, latMicro, detector },
    }),
  readAssetBytes: (assetId: string) => invoke<number[]>("project_read_asset_bytes", { assetId }),
  readAssetBytesByPath: (path: string) => invoke<number[]>("project_read_asset_bytes_by_path", { path }),
  getAssetByPath: (path: string) => invoke<Asset>("project_get_asset_by_path", { path }),
  createRasterLayer: (mapEntityId: string, name: string, expectedRevision: string, options?: MutationOptions) =>
    invoke<RasterLayerChange>("project_create_raster_layer", {
      mapEntityId,
      name,
      expectedRevision,
      requestId: requestId(options),
    }),
  updateMapLayer: (
    mapEntityId: string,
    layerId: string,
    expectedRevision: string,
    update: {
      name?: string;
      order?: number;
      defaultVisible?: boolean;
      opacity?: number;
      locked?: boolean;
      style?: unknown;
      selector?: unknown;
    },
    options?: MutationOptions,
  ) =>
    invoke<RasterLayerChange>("project_update_map_layer", {
      mapEntityId,
      layerId,
      expectedRevision,
      name: update.name ?? null,
      order: update.order ?? null,
      defaultVisible: update.defaultVisible ?? null,
      opacity: update.opacity ?? null,
      locked: update.locked ?? null,
      style: update.style ?? null,
      selector: update.selector ?? null,
      requestId: requestId(options),
    }),
  createSemanticLayer: (
    mapEntityId: string,
    name: string,
    expectedRevision: string,
    options?: MutationOptions & { style?: unknown; selector?: unknown },
  ) =>
    invoke<RasterLayerChange>("project_create_semantic_layer", {
      mapEntityId,
      name,
      expectedRevision,
      style: options?.style ?? null,
      selector: options?.selector ?? null,
      requestId: requestId(options),
    }),
  deleteSemanticLayer: (mapEntityId: string, layerId: string, expectedRevision: string, options?: MutationOptions) =>
    invoke<RasterLayerChange>("project_delete_semantic_layer", {
      mapEntityId,
      layerId,
      expectedRevision,
      requestId: requestId(options),
    }),
  deleteRasterLayer: (mapEntityId: string, layerId: string, expectedRevision: string, options?: MutationOptions) =>
    invoke<RasterLayerChange>("project_delete_raster_layer", {
      mapEntityId,
      layerId,
      expectedRevision,
      requestId: requestId(options),
    }),
  replaceAssetBytes: (
    assetId: string,
    bytes: Uint8Array,
    contentHash: string,
    mimeType: string,
    expectedRevision: string,
    options?: MutationOptions,
  ) =>
    invoke<Asset>("project_replace_asset_bytes", {
      assetId,
      bytes: Array.from(bytes),
      contentHash,
      mimeType,
      expectedRevision,
      requestId: requestId(options),
    }),
  replaceAssetFile: (
    assetId: string,
    sourcePath: string,
    mimeType: string,
    expectedRevision: string,
    options?: MutationOptions,
  ) =>
    invoke<Asset>("project_replace_asset_file", {
      assetId,
      sourcePath,
      mimeType,
      expectedRevision,
      requestId: requestId(options),
    }),
  updateAssetMetadata: (
    assetId: string,
    update: {
      filename?: string;
      role?: "attachment" | "profile";
      referenceScope?: "entity" | "project";
    },
    expectedRevision: string,
    options?: MutationOptions,
  ) =>
    invoke<Asset>("project_update_asset_metadata", {
      assetId,
      filename: update.filename ?? null,
      role: update.role ?? null,
      referenceScope: update.referenceScope ?? null,
      expectedRevision,
      requestId: requestId(options),
    }),
  deleteAsset: (assetId: string, expectedRevision: string, options?: MutationOptions) =>
    invoke<void>("project_delete_asset", {
      assetId,
      expectedRevision,
      requestId: requestId(options),
    }),
  listMapPins: (mapEntityId: string) => invoke<MapPin[]>("project_map_location_projection", { mapEntityId }),
  queryMapLocations: (mapEntityId: string, minX: number, minY: number, maxX: number, maxY: number) =>
    invoke<MapPin[]>("project_query_map_locations", { mapEntityId, minX, minY, maxX, maxY }),
  backup: () => invoke<string>("project_backup"),
  exportMarkdown: (destination: string) => invoke<string>("project_export_markdown", { destination }),
  exportWikiPage: (entityId: string, destination: string, format: WikiPageExportFormat, manifestId: string) =>
    invoke<string>("project_export_wiki_page", { entityId, destination, format, manifestId }),
  pluginBackups: () => invoke<PluginBackup[]>("project_plugin_backups"),
  restorePluginBackupCopy: (backupId: string) => invoke<string>("project_restore_plugin_backup_copy", { backupId }),
  recoveryBackup: () => invoke<string>("project_recovery_backup"),
  restoreRecoveryCopy: (path: string) => invoke<string>("project_restore_recovery_copy", { path }),
  restoreRecoveryBackup: (path: string) => invoke<string | null>("project_restore_recovery_backup", { path }),
  restore: (path: string) => invoke<void>("project_restore", { path }),
  restorePayload: (payload: string, options?: MutationOptions) =>
    invoke<void>("project_restore_payload", { payload, request_id: requestId(options) }),
  rebuildSearch: () => invoke<void>("project_rebuild_search"),
  seedExample: () => invoke<number>("project_seed_example"),
  listModuleManifests: () => invoke<ProjectModuleManifest[]>("module_list_manifests"),
  getModuleSchemaOverlay: (moduleId: string) => invoke<ModuleSchemaOverlay>("module_schema_overlay_get", { moduleId }),
  loadModuleSchemaEditor: (moduleId: string) =>
    invoke<ModuleSchemaEditorState>("module_schema_editor_load", { moduleId }),
  previewModuleSchemaOverlay: (moduleId: string, overlay: ModuleSchemaOverlay) =>
    invoke<SchemaOverlayPreviewResult>("module_schema_overlay_preview", { moduleId, overlay }),
  setModuleSchemaOverlay: (moduleId: string, overlay: ModuleSchemaOverlay, options?: MutationOptions) =>
    invoke<ModuleSchemaOverlayMutationResult>("module_schema_overlay_set", {
      moduleId,
      overlay,
      expectedRevision: options?.expectedRevision ?? null,
      requestId: requestId(options),
      acknowledgeImpact: options?.acknowledgeImpact ?? null,
    }),
  enableModule: (id: string, grantedCapabilities?: string[]) =>
    invoke<void>("module_enable", { id, grantedCapabilities }),
  disableModule: (id: string) => invoke<void>("module_disable", { id }),
  adminView: () => invoke<PluginAdminView>("plugin_admin_view"),
  openPluginWebview: (pluginId: string, viewId?: string) => invoke<void>("plugin_open_webview", { pluginId, viewId }),
  mountPluginWebview: (
    pluginId: string,
    instanceId: string,
    viewId: string | undefined,
    bounds: { x: number; y: number; width: number; height: number; viewportWidth: number; viewportHeight: number },
    mapEntityId?: string,
    linkId?: string,
    entityId?: string,
    moduleState?: string,
    /** Adopt the live webview when it was loaded with the same mount params; otherwise it is recreated. */
    reuse = false,
    /** Embedded webviews that survive this mount. Every other one closes. */
    retain: Array<{ pluginId: string; instanceId: string }> = [],
  ) =>
    invoke<"reused" | "created">("plugin_mount_webview", {
      pluginId,
      instanceId,
      viewId,
      mapEntityId,
      linkId,
      entityId,
      moduleState,
      bounds,
      reuse,
      retain,
    }),
  /** Delivers one shell message to the mounted plugin webview as a `daena:host-message` event. */
  postPluginWebviewMessage: (pluginId: string, instanceId: string, message: unknown) =>
    invoke<void>("plugin_webview_post", { pluginId, instanceId, message }),
  /** Claims text a plugin committed with `text.transfer.commit`. Works once per transfer, for the plugin that made it. */
  takePluginTextTransfer: (pluginId: string, transferId: string) =>
    invoke<string>("plugin_take_text_transfer", { pluginId, transferId }),
  /** Returns true if a visible child took focus, false when the shell received it. */
  focusTabGroup: (target: { pluginId: string; instanceId: string } | undefined, requestedAt: number) =>
    invoke<boolean>("focus_tab_group", { target: target ?? null, requestedAt }),
  /** Hides or shows the mounted plugin webview, e.g. under a shell overlay. */
  setPluginWebviewVisible: (pluginId: string, instanceId: string, visible: boolean) =>
    invoke<void>("plugin_set_webview_visible", { pluginId, instanceId, visible }),
  /** Hides the instance and keeps it alive. Writing keeps active AI requests. The shell does this when a pooled view leaves the screen. */
  suspendPluginWebview: (pluginId: string, instanceId: string) =>
    invoke<void>("plugin_suspend_webview", { pluginId, instanceId }),
  resizePluginWebview: (
    pluginId: string,
    instanceId: string,
    bounds: { x: number; y: number; width: number; height: number; viewportWidth: number; viewportHeight: number },
  ) => invoke<void>("plugin_resize_webview", { pluginId, instanceId, bounds }),
  unmountPluginWebview: (pluginId: string, instanceId: string) =>
    invoke<void>("plugin_unmount_webview", { pluginId, instanceId }),
  closeAllPluginWebviews: (includeDetached = true) => invoke<void>("plugin_close_all_webviews", { includeDetached }),
  hostViewData: (pluginId: string, viewId: string, selectedEntityId?: string) =>
    invoke<HostViewData>("plugin_host_view_data", { pluginId, viewId, selectedEntityId: selectedEntityId ?? null }),
  hostViewSetField: (
    pluginId: string,
    viewId: string,
    componentId: string,
    entityId: string,
    key: string,
    value: unknown,
  ) => invoke<void>("plugin_host_view_set_field", { pluginId, viewId, componentId, entityId, key, value }),
  hostViewInvokeCommand: (pluginId: string, viewId: string, commandId: string, payload?: Record<string, unknown>) =>
    invoke<string>("plugin_host_invoke_command", { pluginId, viewId, commandId, payload: payload ?? {} }),
  closePluginWebview: (pluginId: string) => invoke<void>("plugin_close_webview", { pluginId }),
  installPlugin: (archive: string, review: PluginPackageReview) =>
    invoke<InstalledPluginVersion>("plugin_install_package", { archive, review }),
  reviewPlugin: (archive: string) => invoke<PluginPackageReview>("plugin_review_package", { archive }),
  refreshPluginRegistry: () => invoke<PluginRegistryView>("plugin_refresh_registry"),
  pluginRegistryCatalog: () => invoke<PluginRegistryView>("plugin_registry_catalog"),
  prepareCatalogPlugin: (artifactUrl: string) =>
    invoke<PreparedCatalogPackage>("plugin_prepare_catalog_package", { artifactUrl }),
  discardPreparedPlugin: (archive: string) => invoke<void>("plugin_discard_prepared_package", { archive }),
  upgradePlugin: (pluginId: string, version: string, consent: boolean) =>
    invoke<void>("plugin_upgrade", { pluginId, version, consent }),
  pluginUpgradePlan: (pluginId: string, version: string) =>
    invoke<PluginUpgradePlan>("plugin_upgrade_plan", { pluginId, version }),
  rollbackPlugin: (pluginId: string, version: string) => invoke<void>("plugin_rollback", { pluginId, version }),
  reviewUninstall: (pluginId: string, version: string) =>
    invoke<string[]>("plugin_review_uninstall", { pluginId, version }),
  uninstallPluginCode: (pluginId: string, version: string, missingProjects: string[]) =>
    invoke<void>("plugin_uninstall_code", { pluginId, version, missingProjects }),
  deletePluginData: (pluginId: string, confirmation: string) =>
    invoke<string>("plugin_delete_data", { pluginId, confirmation }),
  retryPlugin: (pluginId: string) => invoke<void>("plugin_retry", { pluginId }),
  pickPluginPackage: () =>
    invoke<DialogSelection>("plugin:dialog|open", {
      options: {
        directory: false,
        multiple: false,
        filters: [{ name: localizeUi("Daena Archive plugin"), extensions: ["daenaplugin"] }],
      },
    }),
  settingsGet: () => invoke<AppSettings>("settings_get"),
  settingsUpdate: (update: AppSettingsUpdate) => invoke<AppSettings>("settings_update", { update }),
  pluginLanguageSync: (
    language: string,
    menu: Record<string, string>,
    windowTitles: Record<string, { source: string; title: string }>,
  ) => invoke<void>("plugin_language_sync", { language, menu, windowTitles }),
  pluginAppearanceSync: (appearance: {
    preference: "light" | "dark" | "system";
    resolved: "light" | "dark";
    pack: { pluginId: string; themeId: string } | null;
    tokens: Record<string, string>;
  }) => invoke<void>("plugin_appearance_sync", { appearance }),
  aiProviderStatus: (projectId: string) => invoke<AiProviderStatus>("ai_provider_status", { projectId }),
  aiProviderModels: (projectId: string) => invoke<string[]>("ai_provider_models", { projectId }),
  aiProviderConnect: (projectId: string) =>
    invoke<import("./types").AiProviderConnectResult>("ai_provider_connect", { projectId }),
  aiSaveConnection: (connection: AiConnection) => invoke<AiSettings>("ai_save_connection", { connection }),
  aiSelectConnection: (projectId: string, connection: AiConnection, expected: RemoteTarget) =>
    invoke<AiSettings>("ai_select_connection", { projectId, connection, expected }),
  aiTestConnection: (connection: AiConnection) =>
    invoke<import("./types").AiProviderConnectResult>("ai_test_connection", { connection }),
  aiConnectionKey: (connection: AiConnection, action: KeyAction) =>
    invoke<boolean | null>("ai_connection_key", { connection, action }),
  imageProviderStatus: () => invoke<ImageProviderStatus>("image_provider_status"),
  imageProviderDiscover: () => invoke<ImageProviderDiscovery>("image_provider_discover"),
  imageGenerateStart: (request: ImageGenerationRequest) =>
    invoke<ImageGenerationStatus>("image_generate_start", { request }),
  imageGenerationStatus: (jobId: string, projectId: string) =>
    invoke<ImageGenerationStatus>("image_generation_status", { jobId, projectId }),
  imageGenerationCancel: (jobId: string, projectId: string) =>
    invoke<ImageGenerationStatus>("image_generation_cancel", { jobId, projectId }),
  imageCandidateBytes: (jobId: string, candidateId: string, projectId: string) =>
    invoke<number[]>("image_candidate_bytes", { jobId, candidateId, projectId }),
  imageCandidateAccept: (
    jobId: string,
    candidateId: string,
    projectId: string,
    entityId: string,
    namespace: string,
    filename: string,
    requestId = crypto.randomUUID(),
  ) =>
    invoke<Asset>("image_candidate_accept", {
      jobId,
      candidateId,
      projectId,
      entityId,
      namespace,
      filename,
      requestId,
    }),
  imageCandidateDiscard: (jobId: string, candidateId: string, projectId: string) =>
    invoke<ImageGenerationStatus>("image_candidate_discard", { jobId, candidateId, projectId }),
  imageGenerationDiscard: (jobId: string, projectId: string) =>
    invoke<void>("image_generation_discard", { jobId, projectId }),
  aiRemoteSetConsent: (projectId: string, allowed: boolean, expected: RemoteTarget) =>
    invoke<AiSettings["consents"]>("ai_remote_set_consent", { projectId, expected, allowed }),
  aiIndexStatus: (projectId: string) => invoke<AiIndexStatus>("ai_index_status", { projectId }),
  aiIndexRebuild: (projectId: string) => invoke<AiIndexRebuildResult>("ai_index_rebuild", { projectId }),
  aiIndexCancel: (projectId: string) => invoke<void>("ai_index_cancel", { projectId }),
  aiIndexSearch: (projectId: string, query: string, limit = 8) =>
    invoke<AiHybridMatch[]>("ai_index_search", { projectId, query, limit }),
  aiGenerateText: (
    projectId: string,
    instruction: string,
    selection: string,
    entityId?: string,
    retrievalQuery?: string,
    retrievalDepth = 2,
    includeRetrieval = true,
  ) =>
    invoke<string>("ai_generate_text", {
      projectId,
      instruction,
      selection,
      entityId,
      retrievalQuery,
      retrievalDepth,
      includeRetrieval,
    }),
  aiGenerateStructured: (
    projectId: string,
    instruction: string,
    context: string,
    outputContract: Record<string, unknown>,
    entityId?: string,
    retrievalQuery?: string,
    retrievalDepth = 2,
  ) =>
    invoke<string>("ai_generate_structured", {
      projectId,
      instruction,
      context,
      outputContract,
      entityId,
      retrievalQuery,
      retrievalDepth,
      includeRetrieval: true,
    }),
  aiCancelText: (requestId: string) => invoke<void>("ai_cancel_text", { requestId }),
  aiPollText: (requestId: string) => invoke<AiStreamEvent[]>("ai_poll_text", { requestId }),
};
