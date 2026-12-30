# Daena Archive development guide

Daena uses Tauri 2 and Rust for the desktop host, with SvelteKit, Svelte 5,
TypeScript, and Vite for the UI. For standalone plugins, start with the
[plugin authoring guide](docs/plugins/PLUGIN_SDK.md#2-install-the-authoring-tools).

## Prerequisites

- Install **Deno 2.x**, **stable Rust** with Cargo, and the [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your platform. The project includes the Tauri CLI.
- Use **Node.js 22 or newer** with npm for checks and plugin tooling. Choose a release that supports `--experimental-strip-types`.
- On Linux, install `pkg-config` and D-Bus development headers (`libdbus-1-dev` on Debian and Ubuntu). Saving AI keys requires a running desktop Secret Service.

## Setup

From the repository root, install dependencies and start the desktop app.

```sh
deno install --node-modules-dir=auto
deno task --node-modules-dir=auto tauri dev
```

Tauri starts Vite automatically. Use the desktop app to test storage, native
dialogs, Git, map exports, and plugin webviews.

| Goal | Command |
| --- | --- |
| Run the UI in a browser without native APIs | `deno task dev` |
| Build the frontend | `deno task build` |
| Build the desktop app for this platform | `deno task --node-modules-dir=auto tauri build` |
| List tasks and optional Make shortcuts | `deno task` or `make help` |

## Desktop release signing

The [release workflow](.github/workflows/release.yml) runs on a `v*` tag
push or a manual dispatch. It publishes five `daena-` archives for
[manual installation](README.md#download). A tag with no `plugins.updater`
configuration uses only those archives. Local builds need no signing credentials.

To enable signed updater files, use a dedicated password-protected
[Tauri signing key](https://v2.tauri.app/plugin/updater/#signing-updates).
Assign a custodian and verify that an offline backup can sign a test file
before distributing the public key. Restrict the GitHub environment
`updater-signing` to protected release tags and require reviewer approval.
Store the private key contents and password there as
`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
Only the public key contents belong in `src-tauri/tauri.conf.json` under
`plugins.updater.pubkey`, with `plugins.updater.requireSignedVersion` set
to `true`. The release job signs the verified native packages separately.
Leave `bundle.createUpdaterArtifacts` off.

Run signed releases from the matching tag, including manual dispatches.
Each adds five updater payloads and a tag-specific `updater.json` with
inline signatures. A missing key, mismatched target or failed verification
blocks publication. Updater signatures do not supply OS publisher signing
or notarization. Key rotation requires a release signed with the previous
key that embeds the next public key. Losing the previous key may require
a manual reinstall.

With Minisign, Deno and Node installed, run
`rtk node scripts/updater-release.test.mjs` to check both release modes
using temporary credentials.

## Packaged update test

The [Packaged update workflow](.github/workflows/packaged-update.yml) runs
only on manual dispatch. Start it in GitHub Actions to test all five native
release targets in one run. On Apple Silicon
or a supported Linux desktop with the build dependencies and OpenSSL,
run `rtk deno task test:packaged-update` locally. Allow the test windows
to open and restart. Windows runs only on disposable GitHub-hosted runners
because the NSIS installer changes the registry.

The test builds two prerelease versions in a temporary workspace, skipping
one beta. It uses a separate app identifier, a temporary signing key and
a local HTTPS feed. The test opens a disposable project, checks rejection
of altered bytes, chooses **Later**, then installs the verified package
from **Settings → General → Updates**. A new process must confirm the expected
version, reopen the project and retain its last edit, attachment, release
channel and automatic-check consent.

The test uses release builds with compiler optimizations disabled and a
separate Cargo cache in `target/packaged-update`. It needs no release
credentials and publishes nothing. On macOS it also checks that a launch
through a symbolic link or from a read-only disk image offers manual
downloads without fetching an installer. On Windows it starts another
copy of the installed executable, checks that installation is blocked
with the project still open, then closes the second copy and retries.
Distribution through GitHub, OS publisher checks and installation
permission prompts need separate verification.

## Where to work

Read the [architecture](docs/ARCHITECTURE.md) for shared boundaries,
[ADRs](docs/adr/README.md) for decisions, and [plans](docs/plans/) for open work.

| Area | Source | Guide |
| --- | --- | --- |
| Desktop host and app shell | `src-tauri/`, `src/routes/`, `src/lib/` | [UI](docs/ui/UI_UX.md) · [Tabs](docs/ui/TABS.md) |
| Project data and Git | `crates/daena-core/` | [Storage](docs/storage/STORAGE.md) · [Snapshots](docs/git/GIT_INTEGRATION.md) · [Import](docs/import/EXTERNAL_IMPORT_SYSTEM.md) |
| Maps and Atlas | `src/lib/maps/`, `crates/daena-worldgen/`, `crates/daena-physical/`, `crates/daena-atlas/` | [Maps](docs/maps/MAPS.md) |
| AI services | `crates/daena-ai/` | [Providers](docs/ai/AI_INTEGRATION.md) · [Images](docs/ai/AI_IMAGE_GENERATION.md) |
| Bundled modules | `packages/modules/` | [Profiles](docs/lore/LORE_PROFILES.md) · [Houses](docs/houses/HOUSES.md) · [Language](docs/language/LANGUAGE_MODULE.md) |
| Extensions | `crates/daena-plugin-api/`, `crates/daena-plugin-host/`, `packages/plugin-*/`, `schemas/` | [Platform](docs/plugins/PLUGIN_PLATFORM.md) · [SDK](docs/plugins/PLUGIN_SDK.md) |

## Checks

Start with the affected feature. [package.json](package.json) defines the
frontend tasks. Run Rust commands from the [workspace root](Cargo.toml).
Use `--offline` with cached dependencies or omit it on the first run.

```sh
deno task check                 # SvelteKit sync, type checks, plugin contract
deno task format:check          # Prettier
deno task test:markdown         # Editor and Markdown round trips
deno task check:maps:atlas      # Atlas only
cargo test -p daena-core --locked --offline checkpoint
```

For broader coverage, `deno task test` runs `test:unit`, `test:plugins`, and
`test:maps`. Run `deno task test:app-update` separately for update handling.
For a workspace-wide Rust pass, install Clippy and rustfmt with
`rustup component add clippy rustfmt`, then run the following checks.

```sh
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo clippy --workspace --locked --offline --all-targets -- -D warnings
cargo test --workspace --locked --offline
```

### UI translation checks

Write and test the English UI as usual. Plain Svelte text and attributes are
fine. You can change the English text in an existing lookup or edit a shared
field in `src/lib/i18n/en.ts` without updating any other language. Keep author
content separate from application labels. The normal checks cover English
behavior, fallback and preservation of author text during a language switch.
Write complete English count labels, such as `1 entry` and `2 entries`. Use
the supplied singular and plural names for collections. A custom name such
as `Atlas` must keep its final letter.

Translation maintainers own the follow-up. Run `rtk deno task check:translations`
to find inline English, missing lookups and obsolete typed fields. Add lookups
such as `$ui("Close {0}", name)` or `$pluginText("Open {name}", { name })` where
needed. Translate whole count phrases so a missing translation still reads
correctly in English. Preserve the English wording and pass author text as a value. Review
changes to existing English fields and computed messages in context. The count
only covers recognized lookups and bundled manifest labels.

This separate task validates catalog values, placeholders, selected rendered
translations and plugin catalog coverage. Rebuild affected bundled views
after catalog edits. See [display language behavior](docs/ui/UI_UX.md#display-language).

### Storage and recovery

`.daena/index.sqlite` and `.daena/assets/` hold live project data. Markdown,
JSON, and asset files form a portable checkpoint that can lag behind autosave.
For storage changes, save and reopen a disposable project. Validate a clean
checkpoint, then remove `.daena/` **only from a disposable copy**. Reopen the
copy and compare records and attachments. Test external edits and malformed
paths where relevant. See the [recovery rules](docs/storage/STORAGE.md).

### Shared controls

Use [shell controls](src/lib/shell/controls.css) in the main window.
Apply `primary-button`, `quiet-button`, or `danger-button` to buttons,
`control-field` to fields and selects, and `choice-input` to checkboxes
and radios. Keep layout local. Plugin webviews load their own stylesheets.

Run `deno task check:ui-controls` and verify rendered states and keyboard
focus in both themes. For split panes, `deno task test:split-layout:macos`
uses Swift and WebKit on macOS.

### AI providers

Transport tests use temporary loopback listeners and need no provider account.

```sh
cargo test -p daena --lib --locked --offline ai::
cargo test -p daena --lib --locked --offline settings::
cargo test -p daena --lib --locked --offline broker_ai
deno task test:ai-settings
deno task test:ai-stream
```

Run the [AI-6 credential check](docs/plans/ai.md#ai-6-checks-before-release)
in a desktop session. [AI-7 and AI-8](docs/plans/ai.md#saved-providers-and-anthropic-support)
cover native prompts, provider switching, and live requests before release.

## Extension development

Rebuild the SDK, test host, browser examples, and Wasm fixture together.
If a bundled view uses changed SDK code, rebuild it before testing with
its UI task, such as `deno task build:writing-ui`.

```sh
deno task build:plugin-examples
node scripts/plugin-cli.mjs --help
deno task test:plugins
```

The suite checks generated contracts, isolation, [examples](examples/plugins/README.md),
and npm packages in a temporary author project. Verify installation, consent,
and updates in **Project → Extensions** on desktop. The [registry repository](https://github.com/daena-archive/plugin-registry)
owns the catalog compiler and its tests.

## Cross-compile for Windows

For an x86_64 Windows installer, the optional [Docker image](Dockerfile.windows)
includes the Rust target and `cargo-xwin`.

```sh
docker build -f Dockerfile.windows -t daena-windows-builder .
docker run --rm \
  -v "$PWD:/app" \
  -v daena-deno-modules:/app/node_modules \
  -v daena-deno-cache:/root/.cache/deno \
  -w /app \
  daena-windows-builder \
  deno task --node-modules-dir=auto tauri build \
    --runner cargo-xwin \
    --target x86_64-pc-windows-msvc --bundles nsis
```
