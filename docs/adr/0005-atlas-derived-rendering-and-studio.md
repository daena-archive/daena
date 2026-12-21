# ADR 0005: Atlas-derived rendering and Studio

- Status: Accepted
- Decided: 2026-08-15
- Consolidated: 2026-08-26

## Context

Authors need to recognize the same place in an interactive map, a close
regional view and a printed world. They also need to recover their names,
overlays and constraints independently of any detail Atlas generates.

## Decision

The accepted physical world owns geography. Atlas derives a reproducible
view from a validated world, epoch and set of presentation choices.
Structure stays independent of climate and epoch. The selected epoch
determines water, ice and other changing conditions. Styles may emphasize
features without changing physical measurements or authorship.

Studio and static exports share terrain, geographic anchors and layer
ordering. A change of projection, scale, format, processing order or cache
state cannot relocate a feature. A print uses one captured project
generation throughout. Authors can continue editing while it renders.

Studio uses the shared Maps authoring model. Physical features remain
read-only. A compatible refresh can update saved overlays and names together.
Changes to physical identity or epoch require a new capture. The map’s
calendar binding governs the relationship between authored dates and
physical time.

Saving an external file and adding an asset to a project are separate
author decisions. Styles and rendering work offline. Temporary views and
exports are disposable. Rebuilding them must preserve geographic identity
and leave durable project content intact.

## Rejected alternatives

- Making generated terrain or Studio tiles a second source of map data.
- Generating unrelated geography for each view or output resolution.
- Using a screenshot as the printable map.
- Consulting changing project data during a print.
- Dropping an authored constraint when a selected style cannot honor it.

## Consequences

- Printed maps retain their captured choices and provenance without exposing
  local paths or secrets. See the [Maps contract](../maps/MAPS.md#atlas) for
  formats, layers, inspection and preset behavior.
- Existing recipes and constraints keep a compatible rendering option.
  Retirement depends on preserving their meaning, appearance, identities
  and links. The [Atlas roadmap](../plans/atlas-redesign.md#atlas-and-studio-priorities)
  records the outstanding decisions and verification.

## How to evaluate a change

A style change can reveal a river hidden by another style. It cannot
reroute that river or reassign a linked name. A seasonal change can move
the sea ice edge while the coast stays fixed. An epoch change can move
the coast itself. If a linked physical feature disappears at that epoch,
keep the link unresolved until the original feature can be identified.

If an author moves a boundary during export, the existing print keeps
the captured boundary and the next print can use the saved edit. The same
rule applies when a cache is missing or corrupt. A project must recover
the author’s work without retaining a generated image.
