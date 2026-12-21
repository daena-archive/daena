import type { EntityRecord, Event, Migration, MigrationAuthoringOptions, MigrationOperation, PluginManifest, PluginRpcError, PluginAppearance, PluginBootstrap, Service, MutationOptions, AiRequestStartPayload, AiRequestIdPayload, AssetMetadataUpdatePayload, AssetDeletePayload, AssetUploadBeginPayload, EntityPageRecord, EntityQueryPayload, DraftChangePayload, RecordCreatePayload, RecordDeletePayload, RecordListPayload, RecordUpdatePayload, RelationshipRecord } from "./generated.js";
export * from "./generated.js";
export type { MetadataFieldDefinition } from "./generated.js";
export * from "./maps.js";
export * from "./i18n.js";
export { applyPluginAppearance, hostHasFeature, mergeThemeTokens, parseThemeColor, resolveThemeTokens, validateThemeContrast, validateThemePack, } from "./theme.js";
export declare const APPEARANCE_FEATURE = "appearance@1";
export interface PluginRpcTransport {
    call(method: string, payload: unknown, requestId?: string): Promise<unknown>;
}
export interface BrowserPluginRpcTransportOptions {
    /** Host-assigned package identity. Defaults to `body[data-plugin]`. */
    pluginId?: string;
    /** Current project identity. Defaults to the `project` URL parameter. */
    projectId?: string;
    /** Same-origin broker endpoint. Defaults to `/__rpc`. */
    endpoint?: string;
    /** Injectable for browser tests; defaults to the global fetch function. */
    fetch?: typeof globalThis.fetch;
    /** Matches the host bridge limit and prevents oversized requests client-side. */
    maxRequestBytes?: number;
    /** Matches the host bridge limit and bounds responses before JSON parsing. */
    maxResponseBytes?: number;
}
/** The host supplies metadata. The collection schema defines the value. */
export interface PluginRecord<T = unknown> {
    moduleId: string;
    collection: string;
    id: string;
    ownerEntityId?: string;
    value: T;
    createdAt: string;
    updatedAt: string;
    revision: string;
}
type RequestOptions = Pick<MutationOptions, "requestId">;
export interface PluginDraft<T = unknown> {
    id: string;
    revision: string;
    value: T;
}
export interface PluginRpcClient {
    call<T>(method: string, payload: unknown, requestId?: string): Promise<T>;
    bootstrap(): Promise<PluginBootstrap>;
    listEntities(entityType?: string): Promise<EntityRecord[]>;
    queryEntities(query?: EntityQueryPayload): Promise<EntityPageRecord>;
    getEntity(id: string): Promise<EntityRecord | null>;
    getEntities(ids: string[]): Promise<EntityRecord[]>;
    createEntity(name: string, entityType?: string, options?: MutationOptions): Promise<EntityRecord>;
    updateEntity(id: string, name?: string, entityType?: string | null, options?: MutationOptions): Promise<EntityRecord>;
    deleteEntity(id: string, options?: MutationOptions): Promise<void>;
    /** Requires the drafts@1 bootstrap feature. Recovery copies are local to this project and package. */
    listDrafts<T = unknown>(): Promise<PluginDraft<T>[]>;
    /** Use an empty revision to create, the returned revision to replace and null to discard. */
    changeDraft<T>(input: DraftChangePayload & {
        value: T | null;
    }): Promise<PluginDraft<T> | null>;
    listRecords<T = unknown>(input: RecordListPayload): Promise<PluginRecord<T>[]>;
    createRecord<T>(input: RecordCreatePayload & {
        value: T;
    }, options?: RequestOptions): Promise<PluginRecord<T>>;
    updateRecord<T>(input: RecordUpdatePayload & {
        value: T;
    }, options?: RequestOptions): Promise<PluginRecord<T>>;
    deleteRecord(input: RecordDeletePayload, options?: RequestOptions): Promise<void>;
    listRelationships(entityId: string): Promise<RelationshipRecord[]>;
    publishEvent(name: string, version: number, payload: unknown): Promise<void>;
    subscribeEvent(name: string, version: number): Promise<void>;
    pollEvents<T = unknown>(name: string, version: number): Promise<T[]>;
    callService<T = unknown>(name: string, major: number, payload: unknown, deadlineMs?: number): Promise<T>;
    getAppVersion(): Promise<{
        version: string;
    }>;
    getAppearance(): Promise<PluginAppearance>;
    beginAssetRead(assetId: string, namespace: string): Promise<AssetReadHandle>;
    beginSharedAssetRead(path: string): Promise<AssetReadHandle>;
    updateAssetMetadata(input: AssetMetadataUpdatePayload, options?: MutationOptions): Promise<unknown>;
    deleteAsset(input: AssetDeletePayload, options?: MutationOptions): Promise<void>;
    beginAssetReplace(input: AssetReplaceRequest, options?: MutationOptions): Promise<AssetReplaceHandle>;
    commitAssetReplace(handle: string, contentHash: string, options?: MutationOptions): Promise<unknown>;
    cancelAssetTransfer(handle: string): Promise<void>;
    /** Begins a plugin-supplied file upload into the caller's own namespace. Send the bytes with `uploadAssetChunks`, then call `commitAssetUpload`. */
    beginAssetUpload(input: AssetUploadBeginPayload, options?: MutationOptions): Promise<AssetReplaceHandle>;
    commitAssetUpload(handle: string, contentHash: string, options?: MutationOptions): Promise<unknown>;
    /** Project-scoped assets from every namespace, as `asset.list` records. */
    listSharedAssets(): Promise<unknown[]>;
    /** Begins a chunked hand-off of `size` UTF-8 bytes. Prefer `transferText`, which runs the whole sequence. */
    beginTextTransfer(size: number): Promise<TextTransferHandle>;
    commitTextTransfer(transferId: string): Promise<{
        transferId: string;
        size: number;
    }>;
    startAiRequest(request: AiRequestStartPayload): Promise<AiRequestIdPayload>;
    pollAiRequest(requestId: string): Promise<unknown[]>;
    cancelAiRequest(requestId: string): Promise<void>;
    getAiResult(requestId: string): Promise<unknown>;
    getAiCitations(requestId: string): Promise<unknown[]>;
}
export interface AssetReadHandle {
    handle: string;
    url: string;
    size: number;
    contentHash: string;
    mimeType: string;
    revision: string;
}
export interface AssetReplaceRequest {
    assetId: string;
    namespace: string;
    expectedRevision: string;
    size: number;
    mimeType: string;
}
export interface AssetReplaceHandle {
    handle: string;
    url: string;
    maxChunkBytes: number;
    expiresInMs: number;
}
export interface TextTransferHandle {
    transferId: string;
    url: string;
    maxChunkBytes: number;
    expiresInMs: number;
}
/** The part of a begun transfer that `uploadAssetChunks` needs. */
export type ChunkUploadTarget = Pick<AssetReplaceHandle, "url" | "maxChunkBytes">;
export declare class PluginRpcException extends Error {
    readonly code: string;
    readonly retryable: boolean;
    readonly details: unknown;
    constructor(error: PluginRpcError);
}
/**
 * Subscribe to messages the shell posts into this plugin webview. The shell
 * dispatches each message as a `daena:host-message` CustomEvent on `window`.
 * Returns an unsubscribe function.
 */
export declare function onHostMessage(handler: (message: unknown) => void): () => void;
/**
 * Create the production browser transport for an isolated plugin webview.
 *
 * The transport owns the session handshake and request envelope. Plugin code
 * only supplies method names and payloads; it cannot choose the session or
 * host identity used for an RPC request.
 */
export declare function createBrowserPluginRpcTransport(options?: BrowserPluginRpcTransportOptions): PluginRpcTransport;
/** Framework-neutral SDK boundary. The host owns identity and authorization. */
export declare function createPluginRpcClient(transport: PluginRpcTransport): PluginRpcClient;
export declare function uploadAssetChunks(transfer: ChunkUploadTarget, bytes: Uint8Array, fetcher?: typeof globalThis.fetch): Promise<void>;
/** Largest text `transferText` sends; the host enforces the same cap. */
export declare const MAX_TEXT_TRANSFER_BYTES: number;
/**
 * Hands UTF-8 text that is too large for one event to the host: begin, PUT the chunks, commit. Resolves to
 * the transfer id to name in an event; the shell claims the text once. A failed transfer is cancelled before
 * the error is rethrown. Needs the `text.transfer` capability.
 */
export declare function transferText(client: Pick<PluginRpcClient, "beginTextTransfer" | "commitTextTransfer" | "cancelAssetTransfer">, text: string, fetcher?: typeof globalThis.fetch): Promise<string>;
export declare function isPluginIdentifier(value: string): boolean;
export declare function isHostSurfaceId(value: string): boolean;
export declare function isSemanticVersion(value: string): boolean;
export declare function isHostApiRange(value: string): boolean;
export declare function isPackagePath(value: string): boolean;
export declare function validatePluginManifest(manifest: PluginManifest): string[];
export declare function assertValidPluginManifest(manifest: PluginManifest): asserts manifest is PluginManifest;
/** Stable JSON representation for reproducible package digests and review. */
export declare function canonicalize(value: unknown): string;
export declare function canonicalManifestJson(manifest: PluginManifest): string;
export declare function migration(options: {
    id: string;
    from: number;
    to: number;
    operations: MigrationOperation[];
} & MigrationAuthoringOptions): Migration;
export declare function validateMigrationChain(migrations: Migration[], namespaces?: string[]): string[];
export declare function createMigrationOperation(kind: MigrationOperation["kind"], namespace: string, value?: Omit<MigrationOperation, "kind" | "namespace">): MigrationOperation;
export declare function service(name: string, major: number): Service;
export declare function event(name: string, version: number): Event;
//# sourceMappingURL=index.d.ts.map