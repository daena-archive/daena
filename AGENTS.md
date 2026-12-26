# Daena Archive contributor guidance

## Working agreement

- Inspect existing guidance and the current worktree before changing code. Preserve unrelated user-authored changes.
- Plan the intended vertical slice before editing and keep changes scoped to the requested phase.
- Do not stage, commit, or push unless the user explicitly asks.
- Use `rtk` to run shell commands, including `rtk git status`, `rtk cargo test` with a focused filter and `rtk deno task build`.

## Project layout

- The root `Cargo.toml` defines the Rust workspace. `crates/daena-core` owns durable project data, validation, recovery and Git operations. `src-tauri/` is the trusted desktop host for commands, native dialogs and platform services.
- `crates/daena-worldgen` models physical worlds. `crates/daena-physical` validates accepted worlds and supplies physical data to the product. `crates/daena-atlas` derives cartography and exports. The Maps and Studio interfaces live in `src/lib/maps/`.
- `crates/daena-ai` provides AI services. `crates/daena-plugin-api` defines plugin contracts and `crates/daena-plugin-host` hosts plugins. `schemas/` holds schemas and fixtures.
- `src/routes/` and `src/lib/` contain the Svelte application and shared UI. `packages/modules/` contains bundled modules. The other workspaces under `packages/` include the module API, plugin SDK, CLI and test host.
- See `README.DEV.md` for setup. Frontend tasks are defined in `package.json` and run with `rtk deno task <name>`. Focused checks and test scripts live in `scripts/`.

## Architecture authorities

- `docs/ARCHITECTURE.md` defines the product and current architecture.
- For changes to the shell or bundled UI, follow the [design language](docs/ui/DESIGN_LANGUAGE.md) and use the [UI contract](docs/ui/UI_UX.md) for current behavior and vocabulary. Update the relevant contract when behavior changes.
- `docs/maps/MAPS.md` defines Maps, physical-world and Atlas behavior. See `docs/plans/` for remaining Atlas, world-engine and physical-world work.
- `docs/plugins/PLUGIN_PLATFORM.md` defines plugin-platform acceptance criteria.
- `docs/storage/STORAGE.md` defines canonical project-storage behavior.
- `.daena/index.sqlite` and `.daena/assets/` are the live runtime authority. Portable project files are deterministic checkpoints and must be sufficient to rebuild runtime state when the checkpoint is clean and validated. See `docs/storage/STORAGE.md`.

## Code discovery

This project uses codebase-memory-mcp to maintain a knowledge graph of the codebase.

Always prefer MCP graph tools over grep, glob, or file search for code discovery:

1. `search_graph` — find functions, classes, routes, and variables by pattern.
2. `trace_path` — trace callers and callees.
3. `get_code_snippet` — read a specific function or class.
4. `query_graph` — run Cypher queries for complex patterns.
5. `get_architecture` — obtain a high-level project summary.

Run `index_repository` first if the project is not indexed. Fall back to `rg` only for string literals, error messages, configuration values, non-code files, or when graph results are insufficient.

## Documentation

- Document observable product behavior and decisions, or record work to do now or later. Keep the current contract in the relevant domain document under `docs/`, durable architectural decisions in `docs/adr/` and unfinished work in `docs/plans/`. Link related sections so each topic has one authority.
- Explain what an author can expect, why a decision matters and which limits, exceptions or compatibility rules apply. Use a concrete example when it clarifies an edge case. Omit implementation walkthroughs, commit histories, benchmark logs and one-line completion notices. Keep decision-relevant constraints and measurable acceptance targets.
- Separate current priorities from deferred work and open questions. For each task, capture the intended outcome, dependencies or reason for deferral, and how to verify it. Keep proposals clearly distinct from accepted decisions.
- Before shortening or reorganizing docs, inventory the existing roadmap, TODOs, open questions, dependencies and acceptance checks. Account for each in the revised docs. Preserve phase IDs and references, and repair links when moving items. Keep deferred work visible even when a related feature ships.
- When a task is complete, record the resulting behavior or decision and carry forward any outstanding checks or follow-ups. If completion is uncertain, keep the item open. Review the diff against the previous plan and verify links and anchors before finishing.

## Verification

- For UI changes, apply the [design review checklist](docs/ui/DESIGN_LANGUAGE.md#review-checklist) to the affected views and states.
- Run tests for the changed behavior and directly affected integrations, plus relevant build and type checks. Start with the smallest meaningful selection. The Maps and application suites are expensive. Run a full suite only when the user requests it or the scope, risk or focused results justify it. Explain why before expanding to a full suite.
- For Rust, use `rtk cargo test -p <crate> --locked --offline <filter>` when dependencies are cached. For frontend changes, use the affected script or task, such as `rtk deno task check:maps:atlas` for Atlas. For documentation-only edits, check the diff, references and affected contracts.
- For storage work, verify canonical round trips and recovery after deleting `.daena/` in a disposable project. Account for external edits and malformed paths where applicable.
- Exercise affected boundaries directly. Use Tauri-native or rendered checks for desktop UI and plugin-webview behavior. Browser automation cannot interact with the native app. Unit tests alone cannot establish persistence or recovery.
