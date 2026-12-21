# `@daena-archive/plugin-test-host`

```sh
npm install --save-dev @daena-archive/plugin-test-host@0.3.0
```

Use `new FakePluginHost({ manifest, grants }).client()` for broker tests.
Clients from one host share in-memory state, including project records.
Use `FakePluginLifecycleHost` for version selection and removal checks.
Verify persistence, backups and webview behavior in Daena.

See the [Daena extension author guide](https://github.com/daena-archive/daena/blob/main/docs/plugins/PLUGIN_SDK.md#10-test-with-the-fake-host).
