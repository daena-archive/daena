# Custom keyboard shortcuts

**Proposal.** Let an author change Daena commands in **Settings → Keyboard
Shortcuts** and review shortcuts suggested by extensions. Personal bindings
follow the author across projects. Extension suggestions apply only in
their approved project and workspace. Start with
[existing tab and history commands](../ui/TABS.md#keyboard-shortcuts) and
the [current plugin boundary](../plugins/PLUGIN_SDK.md#5-the-manifest).
The phases below describe proposed changes. They do not grant extensions
any new permissions today.

## Scope and sequencing

| Phase | Outcome | Estimate |
| --- | --- | --- |
| K1 | Personalize the 21 application commands across desktop workspaces. | 8–12 days |
| K2 | Bind commands contributed by enabled extensions. | 5–8 days |
| K3 | Review scoped shortcuts and extension proposals to change Daena defaults. | 3–6 days |

Allow **16–26 development days** for one developer familiar with Daena,
including verification on macOS, Windows and Linux. This assumes a small
set of contexts and command types. Revisit the estimate after testing native
menu capture and agreeing on the extension command contract. Each phase
should work independently once its prerequisites ship.

## K1. Application commands

Start by tracing one remap of **New tab** from Settings through the macOS
File menu and each bundled workspace. Verify that recording the existing
shortcut leaves the tab count unchanged and that the new shortcut runs
exactly once. Resolve native menu interception before expanding the list.

- Define one set of stable command IDs, localized titles, groups, platform
  defaults, alternate bindings, allowed contexts and repeat behavior.
  Cover Quick Open, New entry, Back and Forward, the five tab lifecycle
  and cycling commands, moving a tab, focusing either group, tabs 1–8
  and the last tab. Keep all existing defaults for an untouched profile.
- Add a searchable Settings section. Show the shortcut, source, scope
  and modified state. Support search by key or name, recording, clear,
  per-command reset and confirmed reset of all personal changes. Distinguish
  a deliberately unbound command from one that inherits the default.
- During recording, suspend normal command handling, including native menu
  shortcuts. Escape cancels. Reject modifier-only input and protected or
  unsupported combinations with a reason. Preserve typing, composition,
  word navigation, standard editing, Undo and Redo, Quit and Close Window.
  Keep normal focus traversal and dialog controls usable.
- Check collisions across overlapping contexts, including secondary keys.
  Show both commands before reassignment. Apply both changes together or
  leave both untouched. Clearing or restoring a default must never silently
  evict another personal choice.
- Save only personal changes in the application profile on this device.
  Keep project files, snapshots and portable backups independent. On save
  failure, preserve the last working settings and allow retry. Ignore
  invalid entries safely and offer reset.
- Apply changes immediately to hints, menus, the main window and open,
  hidden and newly mounted Writing, Language, World Graph and Chronology
  views. Preserve focused-group routing, modal guards and key-repeat rules.
  A display-language change must keep the active bindings.

**Acceptance.** Verify the unchanged defaults and alternate cycling keys,
then remap, clear, cancel a collision, reassign, reset and restart. Check
that old bindings stop firing, one press runs once and no inactive pane
acts. Exercise English and Japanese, narrow panes, keyboard-only navigation,
non-US layouts, input methods and held keys. Use the [desktop checks](workspace-ux.md#desktop-checks)
with real menus and embedded editors. Confirm that denied commands and
dialog actions cannot be triggered while recording.

## K2. Extension commands

Depends on K1 and a reviewed extension contract. Agree on the smallest
useful command with a reference extension before exposing the feature.
Existing view and broker commands require explicit eligibility for keyboard
use. Decide how a command obtains a valid selection or input, and disable
it with a reason when that context is missing.

- Propose a compatible manifest contribution for namespaced command IDs,
  localized titles, optional per-platform defaults and a declared scope.
  Existing packages must keep working unchanged. Specify behavior on older
  hosts and follow [Rust contract ownership](../adr/0002-rust-owned-public-contracts.md)
  for schema, SDK, CLI and test-host agreement.
- List eligible commands from enabled extensions in Settings. Filter by
  extension, workspace, modified bindings and conflicts. Show the publisher
  and extension responsible for each suggestion. Leave conflicting
  suggestions inactive until the author chooses.
- Let Daena match keys and route the command. Extensions receive only a
  permitted invocation. Keep the [broker checks](../plugins/PLUGIN_PLATFORM.md#3-authority-and-backend-boundary)
  for identity, active project, session, scope, input and grants. A binding
  cannot grant access, capture arbitrary keystrokes or run an undeclared action.

**Acceptance.** Use a disposable extension to bind and invoke a command in
one project. Repeat in another where it is disabled. Reject malformed IDs,
unsupported keys, unknown commands, missing grants and stale sessions.
Disable, revoke, upgrade, roll back and uninstall while views are open.
Verify immediate removal of unavailable bindings and no invocation from
a hidden view. Check old manifests and consistent validation across tools.

## K3. Extension suggestions for Daena shortcuts

Depends on K2. Allow extensions to suggest a different key for an eligible
Daena command. The command remains owned and executed by Daena. Treat
assigning an extension's own command to an occupied key as a separate,
explicit reassignment.

For example, a writing extension might propose Cmd+P for Quick Open in
Writing on macOS. Show the current and proposed keys, affected workspace,
publisher and any displaced command. Let the author accept or decline
without disabling the extension. If accepted, apply the suggestion only
in that project and context. Leaving Writing restores the usual mapping.

Resolve competing bindings in this order.

1. Reserve protected system, window and editor commands.
2. Honor explicit personal assignments and explicit unbindings.
3. Apply approved extension overrides in their authorized scope.
4. Keep Daena defaults for remaining commands.
5. Offer extension defaults on unused combinations. Ask the author to
   resolve ties instead of relying on installation order.

Limit contexts to a reviewed list such as the active workspace and focused
editor. Do not evaluate arbitrary extension expressions. Bind approval to
the extension identity, project, command, keys and scope. A changed proposal
requires fresh review. Allow revocation from Settings. Recompute the effective
keys on focus changes, disablement, removal, rollback and project switching
without rewriting personal preferences. Store approvals on the device,
outside portable project data. Restoring a project on another machine
must never activate an extension override without local approval.

**Acceptance.** Test two competing extensions in a split view. Decline one,
approve the other, change a personal binding and verify precedence. Repeat
with a shortcut already owned by a native menu. Check scope changes on
upgrade, revocation mid-session and restart with a missing extension.
When an override stops applying, restore the highest-priority remaining
binding. Verify a backup restored on another device contains no approvals.

## Decisions and later work

- Before K1, decide whether a binding follows the printed character or the
  physical key. Compare punctuation, shifted digits, AltGr and Japanese
  input on all three platforms. Confirm how alternate shortcuts are edited.
- Before K2, define eligible actions and the command input contract. Record
  any change to plugin authority or interaction semantics in an ADR with
  compatibility tests before adoption.
- Before K3, decide which host commands accept suggestions and whether
  removing an extension also forgets its approvals. Test reinstall and
  publisher changes without reviving stale consent.
- Defer shared presets, import/export and multi-step sequences until
  conflicts and portability are defined. Evaluate formatting, map drawing
  and other editor-specific commands separately with the owning workspace.
  System-wide hotkeys outside Daena are out of scope.
