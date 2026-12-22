# World engine

## Priorities

Keep [Atlas compatibility and desktop verification](atlas-redesign.md#atlas-and-studio-priorities)
ahead of new hazards. In particular, an author must be able to reopen an
older world and recover its named features, layers and constraints before
we remove the compatible view. Move the physical editor last.

The next physics questions can be investigated independently.

- **Climate.** [Resolve freeze and thaw timing](world-engine-realism.md#improving-freeze-and-thaw-integration)
  before interpreting regional ice expansion on Shattered worlds.
- **Circulation.** [Verify ocean performance on desktop and replace flow arrows with streamlines](world-engine-circulation.md#delivery-order).
  Test atmospheric and upper-ocean dynamics within the existing time and
  memory limits before changing the physical grids.
- **Planetary diversity.** Start with [weathering and soil](world-engine-realism.md#c1-weathering-and-soil).
  Establish how much water and mobile material a slope can hold before
  using it to predict runoff or deposits.

See [remaining work](#remaining-work) for epoch behavior, resource limits
and hazards. The [physical-world roadmap](PHYSICAL_WORLD_ROADMAP.md) covers
the author’s decisions about events, consequences and roads.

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
- The world engine owns physical causes and outcomes. Maps and Atlas
  may present estimates, but must distinguish them from modelled values.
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

- [ ] Compare a short seek with a longer playback that stops at the same
  year. Check for overshoot near zero and loss of ice history at the
  playback limits. Include both directions, zero and −21,000 years.
  For each seed, compare imposed forcing with realized temperature,
  freeze-out, lag in land ice storage and sea level. Confirm the accepted source
  remains unchanged.
- [ ] Verify [peak and retained memory](atlas-redesign.md#performance-and-memory)
  during generation, epoch changes, rendering and two live panes on
  Windows and macOS. Keep the 1.5 GiB limit. Investigate repeated route
  searches at high resolution and cancellation while switching climate
  views if these delay interaction.
- [ ] Before offering higher resolutions, check whether an accepted world
  still fits the source and recovery budgets. Revisit compatibility before
  distributing worlds that authors need to retain.
- [ ] Treat spatial ice sheets, crustal loading, mountain building, changing
  ocean gateways and long-term greenhouse forcing as research questions.
  Moving plates during playback requires a separate time model and
  reconsideration of ADR 0004.

### Product work after the realism pass

#### D2. Additional hazard fields

- [ ] Start with tsunami exposure. Compare low coasts connected by ocean to
  a subduction source with elevated, sheltered and disconnected sites.
  Keep the exposure field separate from any recorded tsunami or damage.
- [ ] Assess severe convection and tornado potential on moist and dry
  interiors, landslides on wet and dry slopes, and avalanche potential
  on snowy and bare slopes. Vary each cause separately. Check the
  [release limits](#release-checks) and reproducibility for each field.
- [ ] Investigate whether wind shear changes storm formation and whether
  sharp wind transitions concentrate tracks artificially. Recheck drought,
  extreme rain and floods after the [rainfall review](world-engine-realism.md#rainfall-and-seasonal-circulation).
  Assess how volcanic activity should depend on local geological causes.

#### Authored history

Use the [physical-world roadmap](PHYSICAL_WORLD_ROADMAP.md#1-remaining-milestones)
for the acceptance criteria for D7, L5 and L3. A recorded earthquake can
support shaking proposals and event navigation before new hazard fields
exist. Road validity can proceed independently. An exposure field alone
cannot establish that an event happened or that a road closed.
