# Daena Physical World — Remaining Product Roadmap

Start with [the Mapper creation experience](mapper.md) for new physical
worlds. This roadmap covers the author-facing work that follows generation.
[Maps](../maps/MAPS.md) defines current behavior for planetary settings,
climate, biomes, storm climatology, Find Place, suggested routes and landmass
selection. The [engine plan](world-engine.md#d2-additional-hazard-fields)
covers new hazard fields. Preserve the [plugin](../plugins/PLUGIN_PLATFORM.md)
and [AI](../ai/AI_INTEGRATION.md) boundaries when proposing consequences.

An earthquake, eruption, storm or change of viewed year must leave the
accepted terrain intact. Keep the physical cause, the recorded event and
any accepted effect on authored content separately identifiable.

## 1. Remaining milestones

| ID | Feature | Depends on |
| --- | --- | --- |
| [D7](#2-d7-extended-natural-event-consequences) | Extended natural-event consequences | Accepted events and an explanation of the physical effect |
| [L5](#3-l5-natural-event-map-presentation) | Natural-event map presentation | Recorded events, dates and available geometry |
| [L3](#4-l3-epoch-aware-road-history) | Epoch-aware road history | Authored roads and agreed validity rules |

Start L5 with an existing recorded earthquake. D7 can use its shaking
without waiting for tsunami exposure. L3 can proceed independently once
road validity rules are agreed. A reference to Timeline is optional.

## 2. D7. Extended natural-event consequences

Build on existing earthquake and volcanic hazards and materialized events so a natural event can cause a physically plausible secondary effect without mutating canonical terrain.

### Acceptance checks

- [ ] Start with shaking from an accepted earthquake. Propose a dated
  effect area, link it to the source event and explain its severity.
  Rejecting the proposal must leave no writes. Accepting it twice must
  create one effect. Show the accepted area separately in L5.
- [ ] With [D2 exposure](world-engine.md#d2-additional-hazard-fields),
  compare a quake capable of displacing water with an ineligible offshore
  quake. Only the qualifying event should propose a tsunami.
- [ ] Extend proposals to landslides and infrastructure damage. Require
  explicit acceptance for changes to a named place or road. Verify that
  accepted links survive model upgrades and disabled plugins.
- [ ] Compare the same world with and without temporary volcanic forcing.
  Check the onset and end dates, the change in temperature, rain and
  biome stress, and recovery toward the original conditions.

### Tsunamis

Eligibility depends on water displacement. An offshore epicentre alone
is insufficient. For a qualifying source, describe the origin area,
affected coasts and relative severity. Leave arrival ordering for a model
that can support it. Later, evaluate volcanic collapse and major submarine
landslides as additional sources.

### Volcanic climate forcing

A large eruption can temporarily reduce sunlight, cool the surface, alter
precipitation and stress biomes. Bound the duration of its influence on
climate history. Keep the underlying planet unchanged.

### Earthquake consequences

Explain shaking, landslides, infrastructure damage and tsunami potential
from their physical causes. The author decides whether a settlement,
road, state, culture or character is affected. Timeline keeps the historical
record. Lore can link it to places and peoples. Once L3 exists, an author
could mark a road damaged, closed, abandoned or rebuilt through an event.

AI may propose narrative from accepted facts. The author controls canon.
Optional plugins can add consequences without becoming dependencies for
reading accepted history.

## 3. L5. Natural-event map presentation

Make accepted natural events understandable on the map without confusing them with persistent hazard fields.

- [ ] Select a recorded earthquake by its epicentre, open the event in
  Timeline or Lore and return to the same map, place and epoch. Repeat
  after changing pane focus. Check that time filters follow the record.
- [ ] Add eruptions, storms, floods and tsunami effects. Draw only saved
  geometry. If only an anchor remains, show a point. Never regenerate a
  missing track from the current hazard model.
- [ ] Disable Timeline or Lore, then reopen the project. Event identities,
  dates, geometry and links must survive.

Keep three meanings distinct on the map.

- **Hazard** describes long-term potential or a rate.
- **Event** identifies something recorded at a particular time.
- **Effect area** shows the extent of a consequence of that event.

Examples include an earthquake epicenter and affected zone, an eruption and its ash or climate influence, a hurricane track, and a tsunami-exposed coastline.

Selecting an event opens its existing entity and relationships. Later
changes to hazard modelling leave the recorded history intact.

## 4. L3. Epoch-aware road history

Accepting a route creates authored geometry. A road with no recorded dates
has no known historical limits.

- [ ] Define how inclusive dates, undated roads and open-ended intervals
  work. Decide how to display damaged, closed and abandoned roads and
  which states permit travel. Use the same rules for display and routing.
- [ ] Check the years immediately before, at and after construction,
  closure, reopening and abandonment. A closure must prevent routing over
  the road. Reopening must make an otherwise usable route available again.
- [ ] Repeat with and without a Timeline link. Verify that a hazard or a
  change in sea level cannot change the road’s authored status.

Roads have no automatic expiry. Record construction or start as a date or
physical offset, with an optional end or abandonment date. Support active,
damaged, closed, abandoned and ruined roads. A Timeline event can explain
construction, destruction, abandonment, rebuilding or restoration. The
author controls each transition.

## 5. Not in this roadmap

The following subjects fall outside these milestones.

- Real-time weather, computational fluid dynamics and daily forecasts.
- Plate motion after acceptance, earthquake deformation and automatic erosion.
- Automatic settlement destruction or road expiry.
- Deep-ocean circulation.
- Civilization, migration, economy or population simulation.
- Independent physical records in Atlas or AI-generated physics.

Settlement suggestions, travel time, trade networks, migration corridors,
agriculture, watershed or biome selection, historical route lineage and
consequence plugins remain possible later uses of physical data. They
require separate decisions before becoming commitments.

## 6. Product rules that still apply

- Derived suggestions become canon only through explicit acceptance.
- Epoch-sensitive answers must name the epoch.
- Recommendations should expose the world properties behind them.
- Git history records authored acceptance, not disposable derivation.
- Plugins and AI consume structured world facts. They do not redefine physical truth.
