import { listenForPluginLanguage } from "../../plugin-i18n.ts";
import "./plugin.css";
import { historyShortcutForKey } from "../../history-shortcuts";
import { flushSync, mount } from "svelte";
import manifestJson from "../manifest.json";
import {
  createBrowserPluginRpcTransport,
  createPluginRpcClient,
  onHostMessage,
  uploadAssetChunks,
} from "../../../plugin-sdk/src/index";
import { applyPluginAppearance } from "../../../plugin-sdk/src/theme";
import {
  createBrokerModuleContext,
  type EntrySaveResult,
  type ModuleContext,
  type ModuleManifest,
  type UUID,
} from "../../../module-api/src/index";
import { setDefaultEditorHost } from "../../../../src/lib/editor/host";
import LanguageWorkspace from "./LanguageWorkspace.svelte";
import { createBrokerEditorHost } from "../../../../src/lib/editor/broker-host.ts";
import {
  createLanguageStatePublisher,
  paneStatePayload,
  parseLanguageHostMessage,
  parseLanguageMountParams,
  pickLanguageManifest,
  captureTabGroupShortcut,
  tabShortcutForKey,
  LANGUAGE_RPC_MAX_RESPONSE_BYTES,
  type LanguageWorkspaceBridge,
} from "./plugin-protocol.ts";

/** Only used when schema.list does not list Language; see pickLanguageManifest. */
const bundledManifest = manifestJson as unknown as ModuleManifest;
const root = document.querySelector<HTMLElement>("#language-root");

listenForPluginLanguage("Language");

async function start(target: HTMLElement): Promise<void> {
  // Large lexicons and long documents arrive in one answer, past the SDK's 256 KiB default.
  const transport = createBrowserPluginRpcTransport({ maxResponseBytes: LANGUAGE_RPC_MAX_RESPONSE_BYTES });
  const client = createPluginRpcClient(transport);
  const bootstrap = await client.bootstrap();
  applyPluginAppearance(bootstrap.appearance, document.documentElement);

  // The effective manifest carries qualified entity type ids (`daena.language:language`)
  // and the project's schema overlay, which is what stored entities match against.
  const manifests = await client.call<ModuleManifest[]>("schema.list", {});
  const manifest = pickLanguageManifest(manifests, bundledManifest);

  const launch = parseLanguageMountParams(location.search);
  const entityId = launch.entityId;
  const publish = createLanguageStatePublisher(client, (cause) => {
    console.warn("Language state could not be published", cause);
  });
  // Key events in this webview never reach the shell.
  const mac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
  window.addEventListener(
    "keydown",
    (event) => {
      const shortcut = captureTabGroupShortcut(event, mac);
      if (!shortcut) return;
      void publish({ kind: "shortcut", shortcut });
    },
    true,
  );
  window.addEventListener("keydown", (event) => {
    const shortcut = tabShortcutForKey(event, mac) ?? historyShortcutForKey(event);
    if (shortcut === null) return;
    event.preventDefault();
    void publish({ kind: "shortcut", shortcut });
  });

  setDefaultEditorHost(
    createBrokerEditorHost({
      rpc: client,
      fetch: (url) => window.fetch(url),
      openLink: (href) => void publish({ kind: "open-link", href }),
      openEntity: (entityId, options) =>
        void publish(
          options?.newTab ? { kind: "open-entity", entityId, newTab: true } : { kind: "open-entity", entityId },
        ),
      namespace: "language",
      launchEntityId: entityId,
      uploadChunks: (transfer, bytes) => uploadAssetChunks(transfer, bytes),
      onEntityChanged: (entityId) => {
        void publish({ kind: "entity-changed", entityId, deleted: false });
      },
      document,
      crypto,
    }),
  );

  const bridge: LanguageWorkspaceBridge = {
    onPaneRequest: (handler) =>
      onHostMessage((message) => {
        const parsed = parseLanguageHostMessage(message);
        if (parsed?.type === "language.pane") handler(parsed.pane);
      }),
    onLeaveRequest: (handler) =>
      onHostMessage((message) => {
        const parsed = parseLanguageHostMessage(message);
        if (parsed?.type === "language.can-leave") handler(parsed.requestId, parsed.finalCheck === true);
      }),
    onResume: (handler) =>
      onHostMessage((message) => {
        const parsed = parseLanguageHostMessage(message);
        if (parsed?.type === "language.resume") handler(parsed.entityId, parsed.pane);
      }),
    exportLexicon: (entityId) => publish({ kind: "export-lexicon", entityId }),
    reportLeave: (message) => void publish(message),
  };

  const base = createBrokerModuleContext(manifest, transport, {
    focusEntityId: entityId ? (entityId as UUID) : undefined,
    moduleState: launch.moduleState,
    onModuleStateChange: (state) => {
      const payload = paneStatePayload(state);
      if (payload) void publish(payload);
    },
    onEntityDeleted: () => {
      // The broker reports a delete without its id; Language only ever deletes the entity it was launched for.
      if (entityId) void publish({ kind: "entity-changed", entityId, deleted: true });
    },
  });
  const context: ModuleContext = {
    ...base,
    entities: {
      ...base.entities,
      saveEntry: async (input, requestId) => {
        const result = await client.call<EntrySaveResult>("entry.save", input, requestId);
        void publish({ kind: "entity-changed", entityId: input.id, deleted: false });
        return result;
      },
      update: async (id, patch, options) => {
        const record = await base.entities.update(id, patch, options);
        void publish({ kind: "entity-changed", entityId: id, deleted: false });
        return record;
      },
    },
  };

  mount(LanguageWorkspace, { target, props: { context, bridge } });
  flushSync();
  void publish({ kind: "ready", pane: launch.pane, entityId });
}

if (root) {
  start(root).catch((cause) => {
    const message = cause instanceof Error ? cause.message : String(cause);
    console.error("Language failed to start", cause);
    root.textContent = message;
  });
} else {
  console.error("Language root is missing");
}
