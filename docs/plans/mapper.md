# Mapper · Creating a physical world

Start in **Maps → Generate physical world**. The
[preview and creation rules](../maps/MAPS.md#previewing-and-creating-a-world)
keep exploration separate from creating a map. The current priority is verifying
the complete creation workflow in the packaged desktop app.

## M1 · Make iteration safe

Keep these checks for the packaged desktop app alongside the
[shared acceptance checks](#checks-for-each-change).

- [ ] With pointer and keyboard, generate, reroll twice and repeatedly
  activate Review. Verify no map exists until explicit creation. Check
  name focus, Enter in a field, Escape and focus restoration. Compare the
  reopened physical identity with the reviewed world.
- [ ] Change seed, resolution and a planet value separately. Restore each,
  update with the same seed, cancel once and interrupt a preview load.
  Confirm the caption, inspector and review eligibility always match the
  visible world. Interrupt creation and verify recovery finds a committed
  map without creating a duplicate.
- [ ] Exercise Back, tab closure and switching projects during generation,
  preview and review. Verify discard confirmation and resource release.
  Leave a preview open through expiry and regenerate with the original
  settings. Verify that review is required again.

## M2 · Make settings easy to find

Use the [planetary controls](../maps/MAPS.md#planetary-configuration) and
[preview rules](../maps/MAPS.md#previewing-and-creating-a-world) for these
packaged desktop checks.

- [ ] Confirm World and Planet stay in place before and after generation.
  Check preset descriptions, both detail levels and copying the seed into
  a fresh draft. Try the 5% and 95% land targets.
- [ ] Check each Planet group takes one expansion, shows units and keeps a
  useful summary when closed. Verify gravity, sunlight and year readouts.
  Follow an error back to its field from another panel and verify generation
  stays blocked until corrected. Keep custom edits across panel switches,
  decline a preset replacement, then explicitly apply one.
- [ ] Verify every preset and both resolutions. Find salinity and tilt without
  scrolling past results. Check a long-day planet, a custom year, a dry
  world and a high-pressure ocean world. Changing the view must leave inputs
  untouched. Distinguish requested land fraction from measured coverage.

## M3 · Judge the world on the map

Check the [preview controls and location handoff](../maps/MAPS.md#previewing-and-creating-a-world)
in the packaged app.

- [ ] Verify terrain opens with the whole world visible. Find temperature,
  rainfall, biomes, freeze, wind, aridity, storm and hazard views beside
  zoom and fit. Check relevant seasons, units, legends, overlays and full
  statistics. Verify progress, warnings and pending edits share one place.
- [ ] Compare a location with world statistics. Verify the map stays still
  as readings change. Pan and zoom, switch layers, open review and return.
  Check **Fit world** with settings visible and collapsed. Confirm none of
  these actions generates a new world.
- [ ] Update the same seed and verify the location survives. Reroll and check
  that the new seed fits the viewport, clears the selection and keeps the
  chosen view. Cancel a replacement and verify the previous reading remains.
- [ ] Inspect coasts, water, ice and inland terrain in Shattered, Frozen,
  Water world and Desert. Verify absent features are understandable. Create
  a map with a point selected and check Studio opens at that location.
  Reopen the map and revisit the coordinates. Check the projection limit
  near the poles and confirm no permanent pin was added.
  [Shared terrain with Studio](atlas-redesign.md#atlas-and-studio-priorities)
  remains a separate rendering task.

## Checks for each change

Use focused interaction and generation checks for the affected behavior.
Exercise the actual desktop flow at 1100 × 720 and 1440 × 900, including
keyboard navigation, increased text size and both themes. Keep the map,
generation action and review accessible without scrolling the whole page.
Ask an author to try three worlds, change salinity, inspect a coastline and
create one map. Verify zero project writes before confirmation and one map
afterwards, including after reopening the project.

Compare time to a usable preview and peak and retained memory before and
after repeated rerolls at both resolutions on the same inputs. Stay within
the [world budgets](../maps/MAPS.md#source-and-budgets). Release superseded
worlds promptly and check that memory stops growing across successive runs.

## Later

- [ ] **Recover a previous roll.** Decide whether to offer one-step undo or
  a small recent-seed list after measuring regeneration cost. Start with
  settings and seeds. Verify exact reproduction without retaining a full
  world per roll, including after expiry.
- [ ] **Compare candidates.** If returning to one seed is insufficient,
  explore synchronized views once memory costs are known. Verify that the
  selected candidate remains unambiguous through creation.
- [ ] **Other Maps workflows.** Audit blank, imported and existing maps
  separately before reusing the layout. Check that editing a saved map
  keeps its own save and recovery rules. Track subsequent physical authoring
  in the [physical-world roadmap](PHYSICAL_WORLD_ROADMAP.md).
