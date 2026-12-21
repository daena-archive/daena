# `@daena-archive/plugin-sdk`

```sh
npm install @daena-archive/plugin-sdk@0.3.0
```

Create a client with `createPluginRpcClient(createBrowserPluginRpcTransport())`
inside a Daena plugin webview. Use `queryEntities` for paged entry reads and
`listRecords`, `createRecord`, `updateRecord` and `deleteRecord` for declared
collections. Updates and deletes require the last saved revision. The SDK
ships ES modules, TypeScript declarations and generated contract types.

### Display language

Use `createPluginI18n()` to translate plugin UI with `t(source, values?)` and observe live language changes with `subscribe(listener)`. Put the plugin's dictionaries in `locales/<language>.json` at the package root. For example, `{"Date Lens":"日付レンズ"}` in `locales/ja.json` also translates the matching manifest name in Daena's menus. [Authoring guide and example](../../docs/plugins/PLUGIN_SDK.md#localizing-a-plugin).

See the [Daena extension author guide](https://github.com/daena-archive/daena/blob/main/docs/plugins/PLUGIN_SDK.md#7-build-a-sandboxed-plugin).
