# Daena Archive Development Guide

Daena uses Rust, Tauri 2, Svelte 5, TypeScript, Vite, and Deno.

For plugin development, please refer to the [definitive plugin guide](./docs/plugins/PLUGIN_SDK.md).

## Prerequisites

* **Deno 2.x** (`deno --version`, tested 2.9.5) — JS/TS runtime, tasks, and `deno task check`
* **Rust 1.85+** (`rustc --version`, tested 1.98) with `cargo`, `clippy`, `rustfmt` — `rustup component add clippy rustfmt` (pin via `rust-toolchain.toml` if present)
* **Node 22+ and npm** — needed for extension authoring, package checks and running Node scripts directly
* **Tauri CLI 2** — `cargo install tauri-cli` for `deno task tauri ...`
* **System deps for Tauri 2** — see [Tauri prerequisites](https://tauri.app/start/prerequisites/)
* **Linux** — install the D-Bus development headers (`libdbus-1-dev` on Debian or Ubuntu) and `pkg-config` for the credential backend. Saving remote API keys requires a running desktop Secret Service.
* **Docker** (optional) — only for Windows cross-compile

## Setup

From the repository root, install the JavaScript dependencies:

```bash
deno install --node-modules-dir=auto
```

The repository uses a root Cargo workspace (`Cargo.toml`). Rust commands can run
across the entire workspace or focus on individual crates using `-p <crate>`.

## Run Daena

Run the frontend in a browser (no native APIs):

```bash
deno task dev
```

Run the full desktop application through Tauri (required for filesystem, Git, maps, plugins):

```bash
deno task tauri dev
```

Build the desktop application for the current platform:

```bash
deno task tauri build
```

Use the Tauri desktop app when testing filesystem access, project storage,
dialogs, Git, maps, plugins, or other native behavior. Browser development does
not reproduce those boundaries.

## Checks

Run all checks (type, contracts, plugins, maps):

```bash
deno task check
deno task test
```

Individual groups:

```bash
deno task check        # svelte-kit sync + svelte-check + plugin contract
deno task format:check # prettier --check
deno task build        # vite build

# JS unit / integration
deno task test         # unit + plugins + maps
deno task test:unit    # shell, theme, ai-stream, external-import, language, markdown, timeline, writing-tabs, git-ui
deno task test:plugins # plugin-contract, manifest-fixtures, isolation, conformance, declarative, cli, transport
deno task test:maps    # native-vector, physical, atlas

# Focused
deno task check:ui-controls
deno task test:markdown
deno task test:split-layout:macos # WebKit layout checks on macOS with Swift
deno task check:writing-tabs
deno task check:timeline-calendar
deno task check:maps:native-vector
deno task check:maps:physical
deno task check:maps:atlas
```

Run `deno task` to list every available task.

### Shared controls

In the main window, use `primary-button`, `quiet-button` or `danger-button` on
buttons, `control-field` on text and number inputs, selects and textareas, and
`choice-input` on checkboxes and radio buttons. The [shell stylesheet](src/lib/shell/controls.css)
provides theme colors, sizing and interaction states. Keep layout adjustments
local to the component. A parent's scoped CSS cannot supply a child dialog's
button styles. Plugin webviews load their own stylesheets.

`deno task check:ui-controls` checks the shared classes in both built-in themes
and mounts representative dialogs, editors and recovery screens. When adding
a new control state, exercise it with the component's compiled CSS and check
the resulting appearance and interaction, including keyboard focus.

### Plugin and SDK checks

```bash
deno task build:plugin-sdk
deno task build:plugin-examples
deno task check:plugin-contract
deno task check:plugin-isolation
deno task check:manifest-fixtures
deno task test:plugin-conformance
deno task test:plugin-declarative
deno task test:plugin-cli
deno task test:plugin-transport
```

## Rust Checks

Run tests across the workspace with the cached dependency set:

```bash
cargo test --workspace --locked --offline
```

To test a specific crate:

```bash
cargo test -p daena-core --locked --offline
cargo test -p daena-ai --locked --offline
cargo test -p daena-atlas --locked --offline
cargo test -p daena-plugin-api --locked --offline
cargo test -p daena-plugin-host --locked --offline
cargo test -p daena-physical --locked --offline
cargo test -p daena --locked --offline
```

### AI providers

Use the focused checks below for provider changes. The transport tests
open temporary loopback listeners. They need no provider account.

```bash
rtk cargo test -p daena --lib --locked --offline ai::
rtk cargo test -p daena --lib --locked --offline settings::
rtk cargo test -p daena --lib --locked --offline broker_ai
rtk deno task test:ai-settings
rtk deno task test:ai-stream
```

The [native credential test](docs/plans/ai.md#ai-6-checks-before-release)
runs separately in a desktop session. Use the [AI-7 and AI-8 release checks](docs/plans/ai.md#saved-providers-and-anthropic-support)
for native prompts, provider switching and live requests.

### Lint and formatting

Run lint and format checks (strict — warnings deny):

```bash
cargo clippy --workspace --locked --offline --all-targets -- -D warnings
cargo check --workspace --locked --offline
cargo fmt -- --check
```

## Extension development

Start with the [author guide](./docs/plugins/PLUGIN_SDK.md#2-install-the-authoring-tools)
to install the released npm packages or test local tarballs outside this
checkout. For changes here, rebuild the SDK, test host, example browser
modules and Wasm fixture together.

```bash
deno task build:plugin-examples
node scripts/plugin-cli.mjs --help
deno task test:plugins
```

If a bundled view imports changed SDK code, run its `build:<name>-ui` task
and repeat the checks. The suite compares generated contracts, exercises
the [examples](examples/plugins/README.md) and tests the npm tarballs in a
temporary author project. Verify installation, consent and updates in
**Project → Extensions** in the desktop app. The
[registry repository](https://github.com/daena-archive/plugin-registry)
owns its compiler and snapshot tests.

## Cross-Compile for Windows

The repository includes a Docker workflow for building the Windows installer
without installing Windows targets on the host:

```bash
docker build -f Dockerfile.windows -t daena-windows-builder .
docker run --rm \
  -v "$PWD:/app" \
  -v daena-deno-modules:/app/node_modules \
  -v daena-deno-cache:/root/.cache/deno \
  -w /app \
  daena-windows-builder \
  deno task --node-modules-dir=auto tauri build \
    --runner cargo-xwin \
    --target x86_64-pc-windows-msvc
```

## Project Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Storage and recovery](./docs/storage/STORAGE.md)
- [AI integration](./docs/ai/AI_INTEGRATION.md)
- [Language module](./docs/language/LANGUAGE_MODULE.md)
- [Plugin SDK](./docs/plugins/PLUGIN_SDK.md)
- [Plugin platform](docs/plugins/PLUGIN_PLATFORM.md)
- [Maps, physical worlds, and Atlas](./docs/maps/MAPS.md)
- [Git integration](./docs/git/GIT_INTEGRATION.md) and [Snapshots and backup plan](./docs/plans/snapshots.md)

## License

Daena Archive is available under the [Apache License 2.0](LICENSE).
