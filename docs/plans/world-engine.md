# World engine

## Priorities

Keep [Atlas compatibility and desktop verification](atlas-redesign.md#atlas-and-studio-priorities)
ahead of new hazards. In particular, an author must be able to reopen an
older world and recover its named features, layers and constraints before
we remove the compatible view. Move the physical editor last.

The next physics questions can be investigated independently.

- **Climate.** [Resolve freeze and thaw timing](world-engine-realism.md#improving-freeze-and-thaw-integration)
  before interpreting regional ice expansion on Shattered worlds.
- **Circulation.** [Verify ocean performance and streamline rendering on desktop](world-engine-circulation.md#delivery-order).
  Test atmospheric and upper-ocean dynamics within the existing time and
  memory limits before changing the physical grids.
- **Planetary diversity.** Start with [weathering and soil](world-engine-realism.md#c1-weathering-and-soil).
  Establish how much water and mobile material a slope can hold before
  using it to predict runoff or deposits.

See [remaining work](#remaining-work) for epoch behavior, resource limits
and hazards. The [physical-world roadmap](PHYSICAL_WORLD_ROADMAP.md) covers
the author’s decisions about events, consequences and roads.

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

Follow [ADR 0004](../adr/0004-physical-world-authority-and-determinism.md)
and the [physical model](../maps/WORLD_MODEL.md). During the pre-release
V2 realism pass keep versions unchanged. Before distribution, review
compatibility with accepted hashes. Reject unsupported sources and never
reassign feature IDs by proximity.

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
