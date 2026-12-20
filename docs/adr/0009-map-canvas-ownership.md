# ADR 0009 — Map canvas ownership

**Accepted · 2026-12-20**

## Context

An author can place a saved map on several canvases, edit it directly and
reach its features through Lore. Copying geometry into each layout would
give the same link multiple possible targets and make recovery ambiguous.

## Decision

Each [map canvas](../maps/MAPS.md#map-canvases) owns placement and stacking
order. Each authored map owns its geometry, assets, layers and identity.
A frame refers to one map by stable ID. Moving, resizing or removing a
frame preserves the map. A second placement on another canvas refers to
the same map. Independent copies would require an explicit operation and
a policy for remapping links.

Publish a layout and its newly created maps together. Edits to an existing
map keep their own revision checks and save independently. Keep navigation
and rendered previews disposable.

## Consequences

[Checkpoint recovery](../storage/STORAGE.md) must preserve references to
archived maps and validate their content. Block new placements of archived
maps. Permanent deletion and incompatible type changes require removing
all saved references first, including those in archived layouts.
