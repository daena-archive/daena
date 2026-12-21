# Extension examples

Follow the [author guide](../../docs/plugins/PLUGIN_SDK.md) for installation,
signing and updates. From the Daena repository root, build the SDK and test
host, copy the browser modules and compile the Wasm fixture.

```sh
deno task build:plugin-examples
node scripts/plugin-cli.mjs package examples/plugins/ui --output ink-tools.daenaplugin
node scripts/plugin-cli.mjs validate ink-tools.daenaplugin
deno task test:plugin-cli
```

Use **Project → Extensions → Install from file** in a disposable project.
Review the unsigned local package before consenting, then enable its views
and review the requested permissions. Substitute another example directory
and archive name to try the other packages.

| Package                         | What to try                                                                                                                                                                          |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [Field Notes](declarative/)     | Open the host-rendered sidebar view and try a declared command.                                                                                                                      |
| [Ink Tools](ui/)                | Inspect nearby entries, save a scratch note and reopen it. Deny write access and retry without losing the input. Notes are project entries with fields in the `ink-tools` namespace. |
| [Date Lens](timeline-consumer/) | Resolve a date through `daena.timeline.resolve-date@1`. Try again without the optional provider.                                                                                     |
| [Wasm service](wasm-service/)   | Validate the binary entrypoint. The minimal `run` export returns zero for every call.                                                                                                |
| [Parchment](theme/)             | Install the declarative theme pack and select it in Settings. Theme packs are available without project enablement.                                                                  |

The sandboxed examples use local ES modules, the broker and host-provided
appearance tokens. Rebuild after SDK changes. Keep the `sandboxed` renderer
on each UI view and match the HTML body's `data-plugin` to the manifest.

Date Lens and Field Notes include Japanese catalogs in `locales/ja.json`. Run
`npm run build:plugin-examples` at the repository root before packaging Date Lens to
copy the compiled SDK into its UI. In Daena, switch the display language while the
plugin is open to see both the sidebar and the view update.

For a longer workflow, follow the [Continuity Tracker scenario](../../docs/plans/extensions.md#reference-extension--continuity-tracker).
The separate reference extension keeps stable IDs in project-owned issues.
The [record example](../../docs/plugins/PLUGIN_SDK.md#project-records-for-continuity-issues)
shows how to keep an issue when a linked entry disappears.
