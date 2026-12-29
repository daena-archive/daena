# Open work

Use the next step in each row to pick up a topic. The rows are grouped
by area. Each plan keeps its own dependencies, acceptance checks and
deferred decisions. For current behavior, start with the
[architecture guide](../ARCHITECTURE.md) and [ADRs](../adr/README.md).

## Product and research

| Plan | Next step |
| --- | --- |
| [Keyboard shortcuts](keyboard-shortcuts.md) | Prototype and test New tab remapping across native menus and bundled editors before adding extension commands and reviewed overrides. |
| [Snapshots](snapshots.md#b3--recover-on-a-new-device) | Prove B3 recovery from a remote alone before adding incoming updates. |
| [External import](external-import.md) | Identify the attachment that changed after validation and explain how to restart review. |
| [Extensions](extensions.md#e7-operations) | Verify E7 registry rollout and finish E8 packaged release checks. |
| [Localization](localization.md) | Prepare locale registration and translation checks before a third language. Keep Japanese in Alpha pending fluent review. |
| [Atlas and Studio](atlas-redesign.md) | Investigate slow stream tiles and memory use. Verify older maps before retiring compatibility. |
| [World engine](world-engine.md) | Check epoch response and memory across two live panes before adding hazards. |
| [World realism](world-engine-realism.md) | Investigate freeze and thaw timing and start C1 weathering and soil independently. |
| [Physical world](PHYSICAL_WORLD_ROADMAP.md) | Use a recorded earthquake for L5 and D7. Decide L3 road validity separately. |

## Desktop and release verification

| Plan | Next check |
| --- | --- |
| [Desktop QA](desktop-qa.md) | Reproduce the development reload and physical keyboard cases, then [retest Timeline and AI](desktop-qa.md#desktop-retest-scenarios). |
| [Save reliability](save-reliability.md) | Run the Phase 5 failure and recovery matrix across platforms and filesystems. |
| [Workspace and tabs](workspace-ux.md) | Retest paste and undo on a physical Mac keyboard, then verify split views and focus. |
| [Writing Studio](writing-isolation.md) | Check editing, navigation, AI and shutdown together in packaged webviews. |
| [AI](ai.md) | Verify native credential stores, saved providers and live Anthropic connections. |
| [Lore Profiles](lore-profiles.md) | Run LP1–LP5 with dated changes, presets and upgrades before expanding the catalog. |
| [Mapper](mapper.md) | Verify preview, review and creation on desktop without premature project writes. |
| [Maps usability](maps-ux.md) | Test editing, navigation and Studio layout together in real projects. |
| [Map Canvas](map-canvas.md) | Compare in-place and full-pane editing, then check recovery, imports and printing. |
| [Circulation](world-engine-circulation.md) | Verify transport, regional climate, streamlines and resource limits. Keep new solvers deferred. |

## Deferred work

[Language features](language.md) have no scheduled phase. Other proposals
stay with the plan that explains when to revisit them, including
[tab layouts](workspace-ux.md#deferred-tab-work), [collaboration](snapshots.md#b7--collaboration)
and [circulation research](world-engine-circulation.md#deferred-research).
