# World engine

Prioritize [physical realism](world-engine-realism.md) before adding hazards
or resuming Atlas and Studio. The next planetary diversity work is
[weathering and soil](world-engine-realism.md#c1-weathering-and-soil).
The next climate question is [when water freezes and ice melts](world-engine-realism.md#improving-freeze-and-thaw-integration).

## Decisions

### World identity and ownership

- [ADR 0004](../adr/0004-physical-world-authority-and-determinism.md) governs
  authority and determinism. Accept a complete, validated world atomically.
  Cancellation or failure leaves no new map.
- One immutable `DAENAPW2` source owns the resolved causes, tectonic record,
  reference water inventory, canonical elevations and generation hashes.
  Reject unsupported or inconsistent sources. Do not reinterpret
  `DAENAPW1` or migrate old feature identifiers by proximity.
- The same settings, seed and contract versions must reproduce the same
  world across worker counts, reloads and cache states. Rebuilding from
  accepted elevation must reproduce the original physical fields without
  a second erosion history.
- During the pre-release V2 realism pass, keep versions unchanged. There
  are no existing V2 worlds to migrate. Revisit compatibility before
  distributing worlds that authors need to retain.
- The [portable checkpoint](../storage/STORAGE.md) must suffice to recover
  a clean project. Derived views, Atlas detail and caches are disposable.
  Authored overlays, detached geometry, links and materialized events
  survive a rebuild. Detaching geometry makes an independent authored copy.

### Geography and product boundaries

- The equiangular cube sphere defines physical geography. Use actual
  surface areas and ground distances across seams, at the poles and on
  planets of different sizes. Product resolutions are 512 cells per face
  edge by default and 1024 for high detail.
- `daena-worldgen` owns physical causes and outcomes. `daena-physical`
  is the product boundary. Publish only quantities the model supports.
  Keep physical inputs separate from artistic offsets and display choices.
- Find Place, routes, claims, regions and event locations use canonical
  cells. Raster resolution and zoom cannot change feature identity. A
  missing feature stays unresolved at an epoch where it no longer exists.
  A selection saved as authored geometry keeps its original extent.
- Point queries report the containing cell's routed discharge. Only the
  display raster interpolates it. A river cell must have an outgoing
  channel. Neither a receiving ocean cell nor a lake counts as a river.
- Hazard fields describe rates or potential. Event sampling and the
  product's selection of notable storms are separate from the physical
  census. Only explicit acceptance creates history. Never regenerate an
  accepted event to match a newer model or alter a road because of a hazard.

### Epochs

Physical time is a signed offset from the reference world. Epoch zero
must reproduce the accepted present exactly. A direct seek and playback
from either direction must agree at the same offset.

Keep bedrock, tectonics and reference elevations fixed. Temperature
forcing, lagged land ice and thermal expansion can change sea level,
coastlines, climate, rivers, lakes, biomes and climate-dependent hazards.
Floating ice and stored land ice have different effects on sea level.
An imposed temperature offset is distinct from the resulting global
temperature change.

### Release checks

Keep the [Maps budgets](../maps/MAPS.md#source-and-budgets) at both
production resolutions. Generation has an 8 s limit, working memory
1.5 GiB and accepted sources 32 MiB. Keep cancellation within 100 ms.
The target for a 512-resolution epoch is 1.5 s. Higher resolutions or
larger durable fields require an explicit budget decision.

For physical changes, compare matched worlds and confirm reconstruction,
worker-count identity, cold and warm caches, cancellation and epoch path
independence. For durable changes, verify checkpoint recovery after deleting
`.daena/` in a disposable project, including authored content, external
edits and malformed input.

## Remaining work

### Epoch response and resource limits

- Check short offsets for overshoot and very long offsets for loss of ice
  history at the integration limit. Compare both signs, direct seeks,
  epoch zero, −21,000 years and the playback limits. Distinguish imposed
  forcing from realized temperature, freeze-out, land ice lag and sea level.
- Decide how to represent spatial ice sheets, crustal loading, mountain
  building, changing ocean gateways and long-term greenhouse forcing.
  Moving plates during playback requires a separate time model and
  reconsideration of ADR 0004.
- Resolve the high-resolution Atlas epoch memory overrun. Check generation,
  epoch preparation and rendering separately, including two open panes
  and retained memory on Windows and macOS.

### Product work after the realism pass

The [Atlas plan](atlas-redesign.md) and [physical-world roadmap](PHYSICAL_WORLD_ROADMAP.md)
own the detailed scope. The following decisions govern their interaction
with the engine.

| Work | Next outcome |
| --- | --- |
| Atlas and Studio | Extend the shared rendering and layer choices to remaining styles, world views, older recipes and vector exports. Complete labels, thematic fields, inspection and [river rendering](world-engine-realism.md#river-geometry) before retiring the older renderer. |
| D2 hazard fields | Start with tsunami exposure on ocean-connected low coasts. Compare sheltered and elevated sites. Assess severe convection, tornadoes, landslides and avalanches separately. Revisit storm shear, track concentration and volcanic activity. |
| D7 consequences | Allow eligible accepted events to propose explained, dated effects such as shaking, tsunami exposure, landslides or damage. Rejection leaves no writes and repeat acceptance creates no duplicates. Volcanic cooling must end and allow recovery. |
| L5 event presentation | Start with a recorded earthquake. Distinguish accepted events from hazard layers and retain the viewed epoch when navigating to Timeline or Lore. Draw only recorded geometry, even when only a point survives. |
| L3 road history | Share validity dates, closure and reopening rules between display and routing. Respect undated roads and optional Timeline links. Authors control status changes. |

Road history can proceed independently of new hazards. Event presentation
can start from existing records. Disabling a plugin must preserve those
records and their links.
