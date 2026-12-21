# `@daena-archive/plugin-sdk`

```sh
npm install @daena-archive/plugin-sdk@0.2.0
```

Create a client with `createPluginRpcClient(createBrowserPluginRpcTransport())`
inside a Daena plugin webview. Use `queryEntities` for paged entry reads and
`listRecords`, `createRecord`, `updateRecord` and `deleteRecord` for declared
collections. Updates and deletes require the last saved revision. The SDK
ships ES modules, TypeScript declarations and generated contract types.

See the [Daena extension author guide](https://github.com/daena-archive/daena/blob/main/docs/plugins/PLUGIN_SDK.md#7-build-a-sandboxed-plugin).
