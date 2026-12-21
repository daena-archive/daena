# ADR 0010 — Snapshot backup consent and read-only history

**Accepted · Read-only history and opt-in uploads available · Automatic pull pending**

## Context

An author may want local history without a remote, a second copy without
incoming changes, or updates on a second device without publishing from it.
A repository can also predate Daena. Its configuration alone says nothing
about the author's permission to send writing or replace local content.

## Decision

Keep local Snapshots optional. Treat automatic push and automatic pull as
two independent, revocable opt-ins, both off by default. Explicit setup in
the trusted shell grants permission for one direction on this device for
the selected project, repository, destination and branch. Keep consent out
of portable files and remote history. A new device or changed target must
obtain its own permission. Manual use grants no continuing permission.

An upload grant covers eligible committed history. It cannot create a
snapshot from an autosave. A pull grant permits checking for incoming work
and applying a verified, clean fast-forward. Either grant can be used
alone. Neither grants permission to overwrite drafts, resolve a conflict,
rewrite history, install plugins or change grants.

A historical project view reads an immutable version independently of the
live session. Enforce that separation at the host and core boundaries.
Opening a version cannot move the live branch, change the checkout or
activate code from history. Restoring and publishing remain distinct actions.

## Consequences

A single sync switch would couple two different permissions. Reusing the
live checkout for browsing would expose drafts and background writers to
historical files. Instead, the host must support isolated reads and track
the last confirmed remote state separately from current local saves.
A failed transfer must leave the author able to work offline.

The [Git contract](../git/GIT_INTEGRATION.md) describes available actions.
The [delivery plan](../plans/snapshots.md) covers rollout and verification.
The [storage contract](../storage/STORAGE.md) continues to govern runtime
authority, validation and rollback.
