# Daena Archive design language

**A working atlas for writers.** An author should recognize Mira Vale in a
chapter, a family tree, and an encounter. In each view, make it clear what
Mira has to do with the work at hand. In a chapter that may take only an
underlined name. In a tree it takes a direction, a relationship, and another
person.

Apply these standards to new and revised surfaces in the shell and first-party
workspaces, including bundled webviews. The [UI contract](./UI_UX.md) owns
current behavior and labels. [Workspace tabs](./TABS.md) owns navigation,
split groups, and saving across panes. Examples here illustrate design choices.
They do not introduce commands, change save semantics, or grant permissions.

## Hierarchy and density

Lead with the author's subject. Give its name more weight than its type, a
collection total, or the name of the workspace. Keep the forest navigation
rail, warm paper, and editorial typography recognizable across views. Let the
author's own names, writing, maps, and connections distinguish each project.

| Task | Give priority to | Keep available |
| --- | --- | --- |
| Write or resume | The current draft or entry and a clear next action | Creation, navigation, and any work at risk |
| Read or explore | A comfortable text column and real links to other entries | Search, an index, and a way back |
| Find or edit | A scannable list, the selected name, and the values already entered | Filters, field labels, validation, and row actions |
| Trace a relationship | The selected subject, nearby names, and the words connecting them | Direction, type, scope, and a way to explore further |
| Work on a canvas | The map, tree, or timeline and the active tool | Scale or date context, tool instructions, and a clear exit |
| Configure or recover | The affected project or device, its actual state, and the next decision | Consequences, available choices, and recovery |

Use a continuous surface for related work. Group with alignment and space
first, then a fine rule. Enclose a region when its boundary explains how to
interact with it, as with an input or dialog. Reserve elevation for temporary
surfaces. Keep useful density in indexes, timelines, and tools.

## Type and spacing

Use these defaults at 100% desktop scale. Preserve the author's reading and
editor preferences. Use a suitable fallback for the script being displayed.
Allow names and translated labels to wrap and their containers to grow.

| Role | Default | Detail |
| --- | --- | --- |
| Project title | Georgia, 34–36 px, line height 1.15 | Once at the head of a project page |
| Current subject | Georgia, 26–28 px, line height 1.2 | Entry, page, or dialog title |
| Section or featured name | Georgia, 18–22 px, line height 1.3 | Up to 24 px for a major section |
| Article prose | Georgia, 19 px, line height 1.64 | Aim for 63ch with 32 px above the first paragraph |
| Controls and list rows | Inter or system sans, 13–14 px, line height 1.4 | Medium weight for labels |
| Secondary information | System sans, 12–13 px | Use tabular figures for aligned dates and numbers |

- Use a 4 px spacing unit. Allow 4–8 px within controls, 12–16 px between
  related items, and 24–32 px between groups.
- Start with 36 px controls and 36–40 px list rows. Keep touch targets at
  least 44 px. A 16–18 px outline icon sits inside the larger target.
- Use 1 px separators and 4–6 px corner radii on controls. Make interactive
  boundaries and keyboard focus stronger than decorative rules.
- Give wide content such as tables its own horizontal scroll area. Keep
  adjacent prose and controls within the available pane.

## Color and themes

Use the active theme's semantic roles in the host and bundled views. The
built-in palettes below illustrate the intended hierarchy. Values are
references for design review. Resolve colors through the theme so project
overrides, installed packs, and changes of mode reach every surface.

| Role | Warm paper | Forest night | Use |
| --- | --- | --- | --- |
| Canvas | `#F7F6F2` | `#0E1714` | Workspace background |
| Surface | `#FFFEFA` | `#131F1B` | Reading and editing |
| Ink | `#25251F` | `#F2EEE4` | Body text and names |
| Secondary ink | `#6C6B62` | `#B8B1A5` | Metadata |
| Separator | `#E4E1D8` | `#31443A` | Decorative rules |
| Forest rail | `#283A30` | `#283A30` | Persistent navigation |
| Brass | `#B4773F` | `#C58A4A` | Sparse accents and connections |

For links on the reading surface, aim for the contrast of forest
(`#365342`) on paper and pale green (`#ABD4AE`) on dark green. Underline links
in prose. Style link text independently of filled buttons. Use light text on
a forest button and deep ink on a pale green one. Check both foreground and
background in hover, selected, pressed, and focused states.

Target at least 4.5:1 contrast for normal text and 3:1 for focus indicators
and meaningful control boundaries against adjacent colors. Pair color with
words, shape, or a mark. These are rendered UI targets. The
[theme pack contract](../plugins/PLUGIN_PLATFORM.md#13-theme-packs) defines
public tokens, pack validation, fallback, and application versus project scope.

## Entries and relationships

- Use the same entry name, type icon, and chosen type color wherever the
  entry appears. A single-type group can identify its rows once. In mixed
  results, identify each type and give namesakes enough context to choose.
- Use real, visible project content. Respect archived and hidden entries,
  custom names, and link text. Omit an unavailable preview. Label dates by
  the event they represent, such as an update or a visit.
- Make the relationship readable from the current subject. “Rowan is Mira's
  parent” and “Mira's parent is Rowan” describe the same fact. Preserve
  direction when changing views. Use the author's wording for custom links
  and only use an inverse when one is defined. Keep partnerships symmetric.
- Give focused links readable, horizontal labels. When labels collide,
  emphasize nearby relationships and provide a text route to the rest.
  Support focus as well as hover. Keep tree root, current selection, and
  keyboard focus visually distinct.
- Preserve meaningful precision. A timeline must distinguish a known day,
  a span, and a year-only date even when color is unavailable.

## Controls and navigation

**Actions.** Give one action visual priority when a task has a clear next
step. Give equivalent choices equal weight. Put actions near the object
they affect. Label unfamiliar actions visibly. Use a consistent outline icon
family and give every icon-only button an accessible name. Make toggle state
visible and available to assistive technology.

**Lists and tools.** Keep row selection distinct from opening its menu. Use
a restrained tint and a leading mark for the selected row, with a separate
focus outline. Show existing values before controls for adding more. Keep a
canvas tool's active mode, instruction, and exit together, clear of the target.

**Fields and dialogs.** Size the form to its contents. Keep labels visible
after typing, expose required fields, and explain optional sections with real
field names. Use a plausible, localized example only when it clarifies the
expected value. Keep examples out of saved data. Associate errors with their
fields and retain the author's input. Name the affected item and consequence
in confirmations.

**Keyboard and layout.** Keep reading and tab order aligned. Make essential
actions reachable without hover or dragging. Move focus into a dialog, keep
it inside while modal, and restore it to the opener or the next logical item
on close. Dismiss nested surfaces from the inside out. Honor search clearing
and unsaved-work prompts.

Size workspace panes to their [tab group's available width](./UI_UX.md#workspace-layout).
The [tab strip and split view](./TABS.md#narrow-windows) have separate width
rules. Wrap or move secondary controls before shrinking labels. Preserve
the draft, undo history, selection, scroll, and zoom during inspection.
Respect reduced motion and avoid unsolicited camera movement.

## Language and feedback

Use sentence case and the [shared action vocabulary](./UI_UX.md#shared-lifecycle).
Write complete, translatable phrases. Preserve author text and project labels
on a [display language change](./UI_UX.md#display-language). Explain an
unfamiliar term when it helps the author choose. Keep precise terms such as
*language family* and *date span*.

| State | What the author needs |
| --- | --- |
| First use | An available action and, when useful, one technique they can try |
| No matches | The active constraint and a way to clear it without losing context |
| Unavailable action | The reason and a route to enable or repair it when possible |
| Loading or saving | The work in progress, with duplicate submissions prevented |
| Saved or staged | Which change took effect and whether another step remains |
| Conflict or failure | Which work is affected, what remains safe, and how to review, retry, or recover |
| Permission request | What will happen, what data is involved, where it will go, and what declining means |

Distinguish closing a live-saving dialog, changing a draft, and publishing a
change. Report success only after confirmation. Keep [mutation feedback](./UI_UX.md#mutation-status)
and [save recovery](./TABS.md#saving-and-recovery) reachable even when the
affected pane is hidden. A current checkpoint, snapshot history, and external
backup answer different questions. State each independently.

## Patterns to avoid

| Avoid | Prefer |
| --- | --- |
| A heading, introduction, and empty counters repeating the same fact | A useful next action or the author's existing work |
| A card around every row, a badge for every noun | Aligned rows, a group label, and counts that help someone decide |
| Decorative sparkles, floating markers, or artwork that looks clickable | Illustration with a clear boundary between decoration and controls |
| A raw relationship identifier or a suffix appended to a translated sentence | A complete phrase in the author's vocabulary |
| A repeated instruction in a toolbar and overlay | One instruction beside the active tool |
| A generic success message while a draft still needs publication | The actual save scope and remaining action |

## Review checklist

For each affected view, check the applicable items in the rendered product.

- [ ] Can a writer identify the subject, the next action, and any work at risk?
- [ ] Do names, type cues, link directions, and custom labels survive a change
      of view? Try long names, namesakes, and translated labels.
- [ ] Are first use, no matches, loading, unavailable content, and failure
      distinguishable? Can the author recover without losing input?
- [ ] Can a keyboard user complete the task and return with focus and context
      intact? Check nested dialogs, reduced motion, and enlarged text.
- [ ] Do narrow and wide groups preserve usable controls, the active draft,
      and saved layout preferences? Try both sides of a split.
- [ ] Are text, links, focus, and selection legible in light and dark modes
      and an installed pack? Check the affected host and bundled views.
- [ ] Do labels, save scope, permissions, and recovery agree with the current
      product contracts?
