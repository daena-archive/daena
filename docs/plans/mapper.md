# Mapper · Creating a physical world

Start in **Maps → Generate physical world**. The
[preview and creation rules](../maps/MAPS.md#previewing-and-creating-a-world)
keep exploration separate from creating a map. The next priority is finding
settings without losing sight of the preview.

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

Give World and Planet permanent positions. Keep the groups stable before
and after generation. Follow the existing
[planetary controls](../maps/MAPS.md#planetary-configuration).

| Group | What the author finds |
| --- | --- |
| World | World preset with a short description, Custom land target (5–95%), Standard (512) or Detailed (1024), editable and copyable seed |
| Planet | Planet preset and concise readouts for gravity, sunlight and year length |
| Day and seasons | Tilt, rotation and year in Earth days, with the equivalent in local days |
| Star and orbit | Brightness, mass, distance and eccentricity. Explain that setting the year adjusts distance |
| Size and gravity | Radius and density with the resulting surface gravity |
| Atmosphere and ocean | Retained heat, reflectivity, sea-level pressure and ocean salinity |

- [ ] Keep each advanced group one expansion away within Planet, with units
  and a brief summary visible when closed. Expose errors at the field and
  its group. Block invalid generation and explain the correction. Preserve
  custom values across panel switches. Make preset replacements explicit.
- [ ] Verify every preset and both resolutions. Find salinity and tilt without
  scrolling past results. Check a long-day planet, a custom year, a dry
  world and a high-pressure ocean world. Changing the view must leave inputs
  untouched. Distinguish requested land fraction from measured coverage.

## M3 · Judge the world on the map

- [ ] Fit the whole world on first display and open on terrain. Make temperature, rainfall and biomes easy to reach.
  Keep freeze, wind, aridity, storm and hazard views, seasonal choices,
  legends, overlays and full statistics discoverable on the preview side.
  Put view and layer controls beside zoom and fit. Reserve one place for
  progress, warnings and pending edits.
  Show units and only relevant season choices. Keep world summaries separate
  from the selected location. Keep the map still as inspection text changes.
- [ ] Preserve pan and zoom when changing layers or opening review. Support
  **Fit world** and a larger view with settings collapsed. Fit a new seed
  and clear the previous selection. Keep the chosen view for repeated
  comparisons. None of these viewing actions should regenerate a world.
- [ ] Inspect coasts, water, ice and inland terrain before creation and
  revisit the same places afterwards. Cover Shattered, Frozen, Water world
  and Desert. Handle absent features without suggesting missing data.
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
