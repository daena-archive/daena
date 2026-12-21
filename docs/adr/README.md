# Architecture decision records

This directory contains the architectural decisions that still constrain
Daena. Product behavior belongs in the focused project documentation, and
exact schemas, constants, error strings, fixtures, benchmarks, and test
instructions belong with the implementation.

## Current records

| ADR                                                        | Decision                                                       | Primary authority                                                                            |
| ---------------------------------------------------------- | -------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| [0001](./0001-plugin-platform-boundary.md)                 | Plugin isolation, authority, package trust, and data ownership | [`PLUGIN_PLATFORM.md`](../plugins/PLUGIN_PLATFORM.md)                                      |
| [0002](./0002-rust-owned-public-contracts.md)              | Rust-owned public contracts and project schema overlays        | [`PLUGIN_PLATFORM.md`](../plugins/PLUGIN_PLATFORM.md), [`PLUGIN_SDK.md`](../plugins/PLUGIN_SDK.md) |
| [0003](./0003-ai-trust-privacy-and-proposals.md)           | AI trust, privacy, retrieval, and proposal lifecycle           | [`AI_INTEGRATION.md`](../ai/AI_INTEGRATION.md)                                                  |
| [0004](./0004-physical-world-authority-and-determinism.md) | Physical-world authority, derivation, history, and determinism | [`MAPS.md`](../maps/MAPS.md)                                                                      |
| [0005](./0005-atlas-derived-rendering-and-studio.md)       | Atlas-derived geography, Studio, and static export             | [`MAPS.md`](../maps/MAPS.md)                                                                      |
| [0006](./0006-lore-profiles.md)                            | Lore Profiles storage, owners, presets, history, and naming    | [`LORE_PROFILES.md`](../lore/LORE_PROFILES.md)                                                    |
| [0007](./0007-plugin-theme-packs.md)                       | Declarative, install-scoped, host-painted theme packs          | [`PLUGIN_PLATFORM.md`](../plugins/PLUGIN_PLATFORM.md), [`PLUGIN_SDK.md`](../plugins/PLUGIN_SDK.md) |
| [0008](./0008-reviewed-external-imports.md)                | Reviewed imports, source preservation and attachment ownership | [`EXTERNAL_IMPORT_SYSTEM.md`](../import/EXTERNAL_IMPORT_SYSTEM.md) |
| [0009](./0009-map-canvas-ownership.md) | Map identity, live placements and save boundaries | [`MAPS.md`](../maps/MAPS.md#map-canvases) |
| [0010](./0010-snapshot-backup.md) | Independent backup and pull consent, isolated history browsing | [Git integration](../git/GIT_INTEGRATION.md) |

## Maintenance policy

An ADR records a consequential choice, the alternatives it excludes, and the
constraints that future work must preserve. It does not duplicate a feature
specification or serve as an implementation diary.

Update an existing ADR when a decision is clarified without changing its
meaning. Add a new ADR when an accepted change reverses or materially replaces
a current decision. Mark the replaced record as superseded and link both
directions. Do not create an ADR for each delivery phase, algorithm tuning,
fixture hash, or version bump.

The previous set of plugin, AI, Physical World, and Atlas iteration records was
consolidated into 0001–0005 on 2026-08-26. Superseded implementation details
were removed; the dated history sections retain the rationale that is still
useful. 0006 was added later for Lore Profiles. 0007 records plugin theme
packs.
