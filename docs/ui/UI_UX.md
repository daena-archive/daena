# Daena Archive UI/UX

This document defines current behavior and author-facing vocabulary for the
shell, workspaces, entity lifecycle, Houses and Tree, and Fields & Types.
Follow the [design language](./DESIGN_LANGUAGE.md) when presenting these
actions and states. Update the relevant section here when behavior or labels
change, including any effect on keyboard access, saving, or recovery.

See [architecture](../ARCHITECTURE.md), [storage](../storage/STORAGE.md),
and [Houses](../houses/HOUSES.md) for the underlying product and data contracts.

Author-facing labels in the app must match this vocabulary. Do not invent
parallel names for the same actions. Shared host chrome for these actions lives
in `src/lib/entity-lifecycle`.

## Principles

- An entity keeps one stable ID across modules. Rename and type change never
  replace that ID.
- Modules interpret shared entities; they do not copy them into private stores.
- Interactive lists and pickers use paged queries. Do not load the full project
  to open a collection or picker.
- Mutations use opaque revisions and stable request IDs. Conflicts offer reload,
  review draft, and retry — never silent overwrite.
- Schema customization is a project-owned overlay on immutable package defaults.
- Permanent deletion stays in Project Center → Archive. Everyday workspace menus
  only archive.

Lore **Profile** is the structured capability on an entity (attributes, skills,
traits). **Portrait** is the entity image. Storage for that image remains asset
`role: profile`. Do not use “Sheet” or “Stats” as the product name. See
[`ADR 0006`](../adr/0006-lore-profiles.md).

## Display language

**Settings → General → Display language** changes the shell, bundled views and
macOS menus without reopening the project. English is the default. Japanese is
available as **Alpha**. The preference applies across projects on this device.
If local storage is unavailable, the choice lasts for the current session.

New or revised UI may appear in English while translation work catches up.
Plain English labels remain visible in every language. Missing translations
use the English message. Names, manuscript text,
project-specific labels and stored values stay as the author entered them.
For example, switching to Japanese translates the built-in Person label but
keeps a project override such as Hero. Installed extensions supply their own
[translation catalogs](../plugins/PLUGIN_SDK.md#localizing-a-plugin).

See the [development checks](../../README.DEV.md#ui-translation-checks) and
[work before a third language](../plans/localization.md).

## Launcher

**Open folder** and **Open another folder** require an existing Daena
project. **New project** uses an empty folder outside other projects. You
can create and name a folder in the system picker. The folder name becomes
the initial project name. Hidden files count toward the empty-folder check.
See [project folders](../storage/STORAGE.md#opening-and-creating-project-folders).

If a recent folder is missing or contains a different project, Daena shows
the saved project name and the location it checked. **Locate project** lets
you choose another folder. Daena checks the project ID and updates the
shortcut only after a successful open. **Remove from recent** clears the
shortcut and leaves files untouched. **Cancel** or Escape keeps the shortcut.
Older shortcuts acquire an ID the first time they open successfully.

**Explore Eldermere** asks for a parent folder and creates a separate
`Eldermere` project there. Choose a location outside existing projects.
Daena validates the copy before opening it and refuses to replace an existing
destination. Canceling leaves the launcher and project files unchanged.

Daena checks the destination before asking about unsaved edits. The current
project stays open if the destination fails validation or the current project
cannot save. After a successful switch, the destination’s status replaces the
previous project’s checkpoint notifications.

## Project overview

**Project → Overview** shows whether portable files are current, pending or
need review. **Data & recovery** opens import, export and backup tools.
Snapshot history has its own status, including setup, changes and conflicts.
A current checkpoint makes no claim about snapshots or external backups.
In **Project status**, **Set up Snapshots** opens the setup page.
If Daena cannot read history, open **Snapshots** to check again.

In **Advanced**, reviewing portable files shows **Files match** only when
both versions are available and no differences were found. **Back up and
refresh files** archives both copies, writes the local version to disk and
updates the inventory. Cancel leaves the files alone. If versions differ,
review the comparison and confirm which version to use for the whole project.

**Project → AI** shows whether AI is enabled for this project. Expanding
Project provider, ComfyUI or Prompt templates leaves that setting and remote
permissions unchanged. Enabling AI requires confirmation. Access for a remote
text provider is a separate decision for this project and destination.
Switching to another saved provider stops current AI work and turns off
automatic indexing. The ComfyUI connection and image generation switch
apply to all projects on this computer. Generating images also requires
AI to be enabled in the current project.

## Appearance

**Settings → General** controls display language, color mode, the application
theme pack and the release channel on this computer. Removing a recent
project clears its shortcut and leaves the project folder intact.

The launcher map follows the application’s light or dark appearance,
including live changes in System mode. An open project can follow the
application theme or override it. The shell and bundled views update
together when the mode or pack changes. A pack can supply a usable button color that is too
faint for a link on paper. Links and button labels use readable fallback
colors independently, leaving the rest of the pack in place. See the
[theme pack contract](../plugins/PLUGIN_PLATFORM.md#13-theme-packs).

## Application updates

**Settings → General → Updates** shows the installed version and the last
successful check on this device. **Check for update** contacts GitHub on
request. **Auto** follows the installed build's [release channel](../ARCHITECTURE.md#git-and-external-integrations).
It never enables network checks.

**Automatically check for updates** starts off. When enabled, Daena checks
at startup or while open if at least 24 hours have passed since the last
attempt, including a manual or failed check. After sleep, one overdue
check is enough. GitHub can require a longer wait. Turning checks off
stops the schedule and ignores any pending automatic reply. If the device
cannot save the preference, automatic checks stay off for this session.

A newer release found automatically appears in the sidebar. Select it
to review Updates or dismiss it to hide that version on the same channel.
Manual checks still show dismissed versions. **View release** opens the
matching GitHub page for manual download. Checks never download installers.
Check errors leave the last successful time unchanged.

**Download update** appears when the installation supports signed updates
and the selected release has a package for this platform. Otherwise,
Updates explains why a manual download is needed. Before trying a preview,
back up your projects in **Project Center → Data & recovery**.

On macOS, copy Daena out of the disk image and open the installed app
directly. Launching through a symbolic link can limit updates to manual
downloads. On Linux, both the AppImage and its containing folder must be
writable. If the installation becomes read-only after download, Daena
checks again before closing the project.

You can leave Settings and return to see progress. Daena shows the amount
received when the total is unknown. **Cancel** stops the transfer. After
cancellation or a connection failure, **Retry** starts from the beginning.
A failed verification discards the download. Check again for a corrected
release. If the download control had focus, focus moves to **View release**.

The progress bar exposes the current value to screen readers. The live
status reports progress in steps of 10 percentage points through 90%, or
25 MB when the total is unknown, then reports verification and its result.

After verification, choose **Install and restart** and confirm the version.
**Later** or **Escape** returns focus to **Install and restart** and keeps
the package in memory until you install it, choose **Discard download**,
switch channels or quit. Discarding from the keyboard returns focus to
**Download update**. Scheduled checks pause
while a download is in progress or held in memory. Quitting never installs
an update.

Daena checks both editor groups, including hidden editors, before closing
the open project. If an editor cannot confirm its changes, a save fails or
the [checkpoint](../storage/STORAGE.md#editor-saves) cannot finish, the
project stays open. A decision to discard a map applies only to the edits
you reviewed. If new map edits arrive while another editor is saving,
Daena stops the restart so you can review them.
The launcher skips project saves when no project is open.

On Windows, save your work and close other copies of Daena before
installing. If Daena detects another copy before closing the project,
the project stays open and you can retry with the verified download.

If installation fails after the project closes, Daena returns to the launcher
with **View release** available in Updates. On macOS, a failed bundle
replacement leaves the installed app in place. After restart, Daena confirms
success only when the running version matches the verified version.
Otherwise it offers the release page for manual recovery. It never
automatically retries installation.

## Shared lifecycle

Every first-party workspace uses the same actions:

| Action             | Label              | Where it appears                                                           |
| ------------------ | ------------------ | -------------------------------------------------------------------------- |
| New                | New                | Workspace header, rail, mobile FAB                                         |
| Open               | Open               | Collection row overflow                                                    |
| Open to the side   | Open to the side   | Home, Quick Open, collection row overflow and right-click, rail right-click |
| Open in new tab    | Open in new tab    | Collection row overflow and right-click, rail right-click                  |
| Open in…           | Open in…           | Row and dock menus; moves to a specialized view without copying the entity |
| Edit identity      | Edit identity      | Row overflow, docks, editor; rename, and type change only when safe        |
| Archive            | Archive            | Row overflow, editor, specialized Overview; reversible                     |
| View Archive       | View Archive       | Post-archive follow-up; routes to Project Center → Archive                 |
| Restore            | Restore            | Project Center → Archive only                                              |
| Delete permanently | Delete permanently | Project Center → Archive only                                              |
| Open tree          | Open tree          | Houses collection and House detail                                         |
| Open in Lore       | Open in Lore       | Tree Person dock                                                           |
| Make root          | Make root          | Tree Person dock / Shift+Enter                                             |
| New person         | New person         | Tree landing                                                               |
| New house          | New house          | Houses header and Tree landing                                             |

### Confirmations

| Action             | Title                          | Message                                                                                          | Confirm            |
| ------------------ | ------------------------------ | ------------------------------------------------------------------------------------------------ | ------------------ |
| Archive            | `Archive {name}?`              | `{name} will be archived and hidden from the workspace.`                                         | Archive            |
| Restore            | `Restore "{name}"?`            | `Returns the entry to the workspace and search.`                                                 | Restore            |
| Delete permanently | `Delete "{name}" permanently?` | `Removes the entry, its content, and relationships. This cannot be undone.`                      | Delete permanently |
| Remove membership  | Names the person and house     | `Removes this person from the house. The person remains in Lore and is not archived or deleted.` | Remove from House  |

Shared chrome for every lifecycle action:

- the same icon family for New, Archive, Restore, and Delete permanently;
- pending label `Working…` on confirm buttons while the mutation runs;
- focus returns to the invoking control after close, or to the next collection
  row after archive.

### Mutation status

| State    | Author-facing signal                | Recovery                                               |
| -------- | ----------------------------------- | ------------------------------------------------------ |
| Idle     | No status chrome                    | —                                                      |
| Saving   | Saving…                             | Disable duplicate submits                              |
| Saved    | Saved                               | Optional timestamp                                     |
| Conflict | This record changed in another view | Reload current values · Review draft · Retry when safe |
| Failed   | The change could not be saved       | Retry · Dismiss                                        |

Optimistic-concurrency failures use the machine code `revision-conflict`.

### Personal Home

**Customize Home** opens a live preview and a draft for this project folder
on this device. Select a section to change its title, heading icon and contents.
Drag sections and shortcuts or use the arrows to reorder them. Clearing a label
or choosing **Use default** for the icon restores the inherited value without
changing the destination. The @ tip appears on Home only when there’s a person
to link and a manuscript template is available. **Save layout**
applies the draft. **Cancel** on the layout discards it. **Back** and **Done**
return from a section to the draft. Escape backs out one level. Closing
customization with unsaved layout or note edits offers **Keep editing**,
**Discard changes** and **Save layout**. Empty custom button sections are saved but stay hidden on Home until
they contain a button. The editor labels them and offers a workspace
destination when available. **Reset layout** previews the defaults
and keeps nonempty notes as hidden sections. If saving fails, the draft stays
open for retry. If another window saved first, cancel to load its layout.

You can hide every section. Project settings, Snapshots, warnings, workspace
access, **Customize Home** and rail **New** remain available. Add a template
list, a group of buttons or a plain-text note. A button can open an entry,
workspace, creation template, Project settings, Extensions or Snapshots.
Entry names follow renames unless you set a label. Unavailable buttons and
template shortcuts disappear from Home. The editor keeps them for replacement
or removal. Restoring the same entry or enabling its workspace brings them back.
Removing a shortcut leaves the entry or template intact.

Layouts and notes stay in local application storage, outside project files,
snapshots and backups. Moving a project or working on a separate copy in a
different folder starts a separate layout. Removing a nonempty note requires
confirmation and takes effect when you save the layout.

**Continue working** and **Recent edits** share the six most recently updated
active entries. With Continue working hidden, Recent edits can show all six.
**Show recent activity** hides both without changing either switch, pinned
buttons, the underlying history or Quick Open.

### Contextual New

By default, Home offers the project's enabled Manuscript, Person and Place templates
in that order. **All templates** includes custom templates. Without a usable
template, open **Extensions** to enable one. **Browse workspaces** reveals
the enabled workspaces and their entry counts. Project settings, Snapshots
and portable file warnings stay above the work.

After the first save, **Continue working** offers the most recently updated
active entry. Open it here or use **Open to the side**. In the default layout, the creation
shortcuts follow, then **Recent edits** lists up to five other active entries.
Saving a document updates its entry's timestamp, including in the portable
checkpoint. Viewing an entry leaves the order alone. Archiving it removes it
from both sections. Empty lists and zero totals stay hidden.

**New** on the rail or Cmd/Ctrl+N opens **New entry**. Search by template or
workspace name, including custom templates. Read down the first column and
then the second. Narrow windows use one column. Up and Down move through the
list, Left and Right move between columns, and Enter chooses a template.
Focus a choice to read its description. **All templates** returns to the
choice with the search intact. Escape clears a search before closing the
dialog.

Choose a template to focus **Name**. Create becomes available once the name
and required fields are filled in. **More details** lists optional fields
and an opening note when the template offers one. Lore fields can also be
edited afterwards in **Details**. Returning to the gallery keeps the draft
for that template. Switching to a different template or closing the dialog
asks before discarding changes.

When an unfiltered collection finishes loading with no entries and no
selection, its first actions fill the workspace. This applies independently
to each collection tab. For example, a project with events can still start
its first calendar. The view switcher, global New and manual Guide remain
available where supported. The start screen hides the list and pane controls
and skips the automatic tour. Saved pane preferences stay intact.

In empty Lore and Events, the manual Guide offers the same creation action
as the highlighted button. **Skip guide** or Escape dismisses the hint.
Longer tours keep their step controls. Guides, Quick Open and Import material
share a theme backdrop that darkens the surrounding workspace in both modes.

Short text fields start at one line and accept multiline text. A child
manuscript identifies its parent above Name. Change opens the Parent
picker and Remove parent starts a top-level manuscript.

Cancel returns focus to the action. After creation the same action moves
to the header. Lore and Timeline also offer **All templates**. If the
template or Maps provider is unavailable, open **Project → Extensions**.
If portable files need attention, review them before creating a map.

The contextual action names the type it creates.

| Workspace      | Default New                                             |
| -------------- | ------------------------------------------------------- |
| Lore           | First enabled Lore template                             |
| Timeline       | Current Events or Calendars tab template                |
| Writing Studio | Current Manuscripts or Reference tab template           |
| Language       | Language template via the shared dialog                 |
| Houses         | House template                                          |
| Houses / Tree  | **New person** and **New house** on Tree landing        |
| Maps           | New canvas or Generate physical world                   |

After creation, route to the owning workspace, select the new entity, and keep
the previous location in the active tab’s history.

### Collection rows

Collection row menus show the available actions in this order.

1. Open
2. Open to the side
3. Open in new tab
4. Edit identity
5. Archive
6. Workspace actions such as Open tree and Open in…

The overflow must not steal the row’s primary selection action. Its accessible
name includes the entity name (for example `Actions for Aria`). Permanent delete
is absent.

After Archive, focus follows the refreshed list to the row at the same
position, the preceding row at the end, or search when no rows remain.
When the last entry gives way to the start screen, focus goes to its first
available action.

Closing the last document tab keeps its workspace collection and search.
When another tab takes over, its own location takes precedence.

Hovering over or focusing the **View Archive** notification pauses its timer.
After dismissal, use Quick Open → **Open Archive** or Project → Archive.
Restore returns the entry to search and moves focus to the next available
Restore button or the Archive heading. Resolve or cancel a pending confirmation
before closing or switching projects. Permanent deletion stays in Project Center.

<a id="inspector"></a>

## Details

Open **Details** beside **Article** and **Edit** to change basic fields,
properties, chronology and calendar settings where available. For example,
change a person’s occupation while reading their article. **Edit** switches
to prose editing. Opening Details leaves the document mode unchanged.

A place’s **Population** can be blank or zero. A negative value blocks
creation or saving the edited count. Correct it or clear the field to resume
autosave. Older negative counts remain visible for correction and do not
block unrelated edits.

**More details** opens a modal for the remaining sections. It starts on
Relationships if applicable, then Profile if available. Otherwise the
button reads **Manage attachments** and opens Assets. Shortcuts open the
matching tab directly. A shortcut stays available when empty and shows a
count only when it has items. Fill with AI reviews suggestions in the pane.
Link changes apply directly. The nested relationship editor applies its
notes and other properties only when you choose **Save details**.
Changing the selected entry retargets
the modal and keeps the current tab when that tab still applies.

| Tab            | Contents                                              | Shown when                          |
| -------------- | ----------------------------------------------------- | ----------------------------------- |
| Relationships  | Module-grouped relationship fields                    | When defined                              |
| Profile        | Profile editor and, for events, Profile Changes       | Lore-capable types or timeline events |
| Assets         | Attachments                                           | Always                              |
| Maps           | Entity map pins                                       | Maps is enabled                     |
| Backlinks      | Document links and other incoming relationships       | Always                              |

Backlinks lists each other active entry that links to the selected entry
in its saved document once, even when several @ mentions use different
labels. Code examples and ordinary text do not count. Edit the source
document to change these links. Incoming relationships appear separately
when no relationship field already displays them.

Relationship fields are grouped by the module that defines them (Lore, Houses,
Maps, Timeline, Language), not by the current workspace. Groups with no links
start collapsed and preview up to three field names, followed by a count of
any additional fields. Each linked row shows the entry name and type.
For an Encounter, **Add location** or **Add participant** opens the matching
paged search. For a single-valued field, **Change** replaces the current
choice. A successful choice closes search and returns focus to its trigger.
A failed save leaves search open. **Edit details** appears for links with
editable metadata. **Unlink** removes only the relationship after confirmation.
Escape closes the nested editor first. Closing the fields dialog returns
focus to the shortcut or button that opened it.
Hover over or focus a linked entry in Relationships or Backlinks to preview
it. Click or press Enter to reach **Open fully**. Escape closes the preview
and returns focus to its row. Unavailable entries have no Open action.
Field order stays put when a link is added so the picker does
not jump. Expanding a group keeps it open while editing. Era links stay in
Details → Chronology.

**Use** selects a preset for the current Profile. **Project default**
is a separate choice for future setups. **More** reveals preset management
actions. Field identifiers appear under **Advanced**.

A changed Profile preset needs a name and valid fields before **Save preset**
is available in either the editor or its closing prompt. An incomplete draft
offers **Keep editing** and **Discard draft**.

Map-to-map fields apply only to map types. Entity map pins stay in the Maps
tab. Nested editors (asset, relationship metadata, Profile) stack on the fields
modal; Escape closes the innermost dialog first.

Wiki infobox links use the same module grouping. Each linked page shows
relationship attributes when the edge has metadata (for example parent type
or membership role), including fields defined by Houses and other modules.

## Houses and Tree

Houses and Tree are two views of the same records, not two products.

**Houses** is the master-detail workspace: searchable Houses with member count
and head/heir summary; House document and author-facing fields; inspector with
members, leadership, relationships, assets, and backlinks. Primary actions are
New house and Open tree.

**Tree** is exploration and relationship editing. Landing searches the same
paged House and Person sources. Creation buttons stay visible even when the
collections are not empty. Opening a House from either view lands on the same
House Tree session. Back returns to the prior Houses location when entered from
a House.

### Membership

Membership is a relationship (`family_member_of`) with roles from the Houses
schema (`member`, `head`, `consort`, `heir`, `founder`, and `custom`) plus notes.
The default role may be `member`; the author can change it. Removing membership
deletes only that relationship. The Person remains in Lore.

In **Link existing**, arrow keys move focus. Click a person or press Enter
to choose them before using **Add to House**. A check marks the choice.
If everyone on a page is excluded, paging still works.

Choosing a parent, partner or child also requires confirmation with the
corresponding Link button. Notes belong to the relationship. An empty
house keeps its first membership actions in the center. The dock adds
member tools after the first link. Each root list offers search once it
has candidates. A failed search keeps its query available.

Creating or linking a relative updates **On this tree** and removes that
relative from the matching **Link existing** choices. A creation notice
offers **Open in Lore** without interrupting the next edit. If creating
the person succeeds but linking fails, retry the relationship without
creating another person. A partial link to one parent identifies the
parent whose link failed.

A shared branch represents matching parent types. When the types differ,
each parent has a separate branch to the child, including a dashed line
for an adoptive parent. Single-parent children of a couple member share
the row with children of the couple when the layout permits.

The House dock provides:

- editable House name and Open full entry;
- member search and role filters;
- Add existing Person;
- Create Person and add;
- Edit membership;
- Remove from House;
- Open Person; and
- Archive House.

Archive House leaves its People intact. Roles identify leadership positions.

Automatic Fit limits magnification on sparse trees. Manual zoom remains
available. Focus a card for its full description. The minimap appears
when enabled and part of a multi-node tree is outside the viewport.

### Tree scope

| Scope                           | Label                      | Behavior                                                                         |
| ------------------------------- | -------------------------- | -------------------------------------------------------------------------------- |
| `members-only`                  | Members only               | Default. House members and kinship edges whose both endpoints are members        |
| `members-plus-immediate-family` | Members + immediate family | Plus one-hop parents, partners, and children outside the House, muted and capped |

Legend:

- full emphasis = house member;
- muted = relative outside the house;
- role text = head, heir, founder, and so on.

The Root label stays with the starting person as selection moves. Branch
buttons below the card show hidden relatives. A connection follows the
displayed cards. Select the connection to review its relationship.

**Edit details** describes parentage in the recorded direction from either
person. Partners share a symmetric description. For unfamiliar links,
the arrow runs from the recorded source to the target. **Save details**
applies the metadata. A conflict leaves the draft available for review.

Disconnected components state `{N} family groups` instead of looking like a
layout error. Fit all groups by default.

### Toolbar and docks

Open-tree toolbar groups:

1. Navigation: Back, current Person selector (person trees)
2. View: scope (house trees), secondary label, Fit
3. Expansion: Reset branches
4. More: generation limits (person trees), person cap, minimap, reduced detail, warning details

Domain actions do not live in View settings. The secondary-label control appears
once.

The Person dock contains Open in Lore, Edit identity, Make root, Add parent /
child / partner, House memberships with role, visible connections, and Archive
Person in a destructive section.

The relationship dock uses “A and B” for partnerships and “A → B” only for
parent links, shows the type in author language, and restores focus to the
originating edge or node on close.

### Keyboard

| Input           | Behavior                                                         |
| --------------- | ---------------------------------------------------------------- |
| Tab             | Enters the canvas at the selected or root Person card            |
| Arrow keys      | Move visual selection and focus to the nearest Person            |
| Enter           | Opens the Person dock                                            |
| Shift+Enter     | Makes the Person the root                                        |
| R               | Opens or cycles a relationship of the focused person             |
| Escape          | Closes dock or popover and returns focus to the origin           |
| Tab within card | Branch controls remain separately tabbable on the focused person |

Hidden help is referenced with `aria-describedby`. Popovers implement Escape,
initial focus, and focus return. Icon-only controls have stable labels and meet
the repository minimum target size. Reduced motion disables layout and viewport
animation. Prefer ordinary grouped controls over application semantics unless
the latter clearly helps screen readers.

## Shell chrome

The topbar contains Back and Forward, the [workspace tabs](TABS.md),
Quick Open and project status. Hover over a tab to see its full location.
The status icon expands to show a label when work is in progress or needs
attention. It reports save problems in either pane.

Each workspace header groups its title, view switcher, pane controls, Guide
and New. Controls wrap as space narrows. The title's tooltip and accessible
description explain the workspace. Wiki, Graph, Timeline and Tree keep the same workspace title and view switcher.
Empty Wiki and Graph offer a return to Library. An empty Timeline offers
**New event** when available. Dates from other workspaces can still populate
the plot before the first event.

### Extensions

**Project → Extensions** opens Installed. **Discover** shows the saved
catalog and its date when available. On a first visit, **Browse extensions**
explains the GitHub connection before fetching the catalog. **Install from
file** remains available offline. **Automatically refresh the catalog**
is optional and follows the [catalog refresh rules](../plugins/PLUGIN_REGISTRY.md#host-behavior).

After installation, **Enable in this project** opens the
[permission review](../plugins/PLUGIN_PLATFORM.md#12-user-experience-and-administration)
from the confirmation notice or the extension’s **Discover** card. Each
eligible card keeps its action while you install other extensions. Cancel
leaves the extension installed and disabled. After approval the card shows
**Enabled in this project**. Use **Installed** to turn it off or manage access.

If Daena cannot refresh the project’s extension list, **Retry loading
extensions** stays available even if you open and cancel another file
review. A successful retry restores the action for the package you
installed, including a file absent from Discover. It never installs the
package again.

### Workspace layout

In populated Lore, Writing, Timeline and Houses collections, the list fills
the group until an entry is selected. A search with no results offers
**Clear search**, which keeps type filters and returns focus to search.
Type exclusions that hide all entries leave **Clear filters** available.
A failed request keeps **Retry** available. These states keep the list
accessible even when the saved layout would hide it and no entry is open.
Previous and Next appear only when results span multiple pages. A manuscript
outline pages by roots and counts all manuscripts in the heading.

The count and view controls sit above search in every collection. Type
groups share an icon, label and count. Rows keep namesake context, house
summaries and manuscript hierarchy where applicable. Flat lists and
search results keep each entry’s type label and icon. Flat Lore rows leave
extra space above and below the name and type. A leading rule marks
the selected entry. A separate outline follows keyboard focus or the search
match. Long names wrap. The row’s actions menu stays separate from Open.

Each tab group uses its own available width. Its header has compact icons
for the list (**Manuscripts** or **Entries**) and **Layout**. The selected
entry’s controls sit at the top right beside the title. Long titles and
narrow panes can move the controls to the next line. The [Details](#details)
toggle sits apart from the **Article** and **Edit** modes. **Open canvas**
and **Open map editor** appear on the left below the map title. A filled
button marks an open pane or menu. When the list covers the selected
document, **Show details** is available in Layout.

- **Above 1180 px**, the list and Details are resizable. Writing starts with
  the list and draft. Lore also shows Details. Toggling either side column
  saves that preference for the workspace. Existing preferences take priority.
- **761–1180 px**, a visible list stays beside the document. Opening Details
  temporarily replaces the list. Close Details to bring the list back.
- **760 px or less**, the selected document fills the group. With no selection
  the list appears first. Open the list or Details in place of the document.
  Selecting a row reveals its document. Use the close button to leave
  Details when it fills the group.

Escape dismisses a temporary panel and returns focus to the button that
opened it. A search query clears first.

**Layout** offers **Focus document**, **Browse list only** and **Restore layout**
as applicable. These views, resizing the window and moving the split divider
leave saved column preferences intact. Opening a temporary panel keeps the
draft and its undo history available.

In Lore and Writing, the entry actions button offers
**Edit identity** and **Archive**. Archive asks for confirmation. The formatting
row keeps bold, italic, underline, links, lore mentions and Find visible.
Open **More** and press Tab to reach the other commands. Escape closes the
extra controls and returns focus to More.

**Article** centres the prose in a reading column up to 63 characters wide,
with 32 px of space above it at desktop scale. Wide tables scroll within the
column. Tab to a wide table to scroll it with the arrow keys. Switching back
to **Edit** keeps the separate editing font and wrapping. A fine outline
marks the writing area and strengthens when the text has focus.

When a loaded entry has no prose, Article explains the empty page.
**Start writing** opens Edit and focuses the document when editing is available.
This prompt stays outside the document and its exports.

In an article, a solid underline marks a link, a dotted underline marks an
archived entry and a dashed underline marks a missing entry. Focus or hover
over an unavailable reference to check its status.

**Link to lore entry** opens the picker even immediately after punctuation.
When results include namesakes, a short document excerpt and an ID prefix
help distinguish them. Generated labels follow renames. Custom link text
stays as written. Archived targets retain their names and can be restored
from Archive. Find counts matches in references and explains why Replace
skips them.

Edit preserves repeated spaces within prose on save and reopen. Pasting
plain text such as `[Quay](Quay.md)` keeps the filename literal. Use an
explicit web address to link to a website ending in `.md`.

### Opening entries and searching collections

At least one usable pane stays visible. The last visible pane's toggle is
disabled. An older layout with every available pane hidden opens with content
visible. Language has no Details pane, so its last pane is either the collection
or the editor.

Opening or creating an entry reveals its editor, even if the same entry is
already selected. If the other group owns the editor, Daena focuses that
group and reveals the editor there. Opening a row again preserves pending
edits. A single group with up to twelve entries starts expanded. An explicit
collapse survives history restoration. A collapsed group identifies the
current selection. In a grouped collection, opening an entry expands its type and brings
the row into view when it is on the current page.

While searching, the collection shows matching rows directly. Typing leaves
the current document open. Once the page finishes loading, use Up and Down
to highlight a match and Enter to open it. The [tab modifiers](TABS.md#open-a-location)
also work with Enter. Escape in the search field clears the query. Clearing
the query brings back the collection's groups and, if the scope and sort
are unchanged, the previous page and scroll position. **Clear filters**
removes both the search and type exclusions.

Quick Open lists recent entries first when available. Destinations describe
what opens there. Creation actions show the owning module below the template
name. Earlier descriptions still match searches. Use Up and Down to move
through results, Home and End to jump to the first and last, and Enter to
open the highlighted result. Cmd+Enter on macOS or Ctrl+Enter on Windows
and Linux opens an entry in a new tab.

Opening an entry from Home or Quick Open selects the entry as its workspace
opens. If the workspace is disabled, the shortcut points to **Project →
Extensions**. A creation shortcut with no matching template explains what
is missing and leaves the current entry open.

### Side-by-side tabs

For entries, map features and destinations, Quick Open offers **Open to the
side** on the highlighted result. For **New tab**, use Command+Enter on macOS
or Ctrl+Enter on Windows and Linux. For **Open to the side**, use Option+Enter on macOS or Alt+Enter
on Windows and Linux. Both routes follow the [same rules](TABS.md#open-a-location)
for an entry already open in another group.

Each group has its own strip, workspace header and panel. The divider lines
up with the boundary between the strips. The outline around the active tab
identifies the focused group for navigation and shortcuts. A narrow window
can show compact tab buttons or fold the split to one visible pane while
keeping both groups open.

Each workspace adapts to its own group width. In a narrow group, Wiki puts
the navigation above the article and the reference cards below it. Tree
places details below the canvas and keeps the selected person in view as
the canvas changes size. Project and Settings move navigation above their
controls. Find and Replace stay within the editor when the divider moves.

See [Work side by side](TABS.md#work-side-by-side) for layout and sizing,
[Keyboard shortcuts](TABS.md#keyboard-shortcuts) for controls, and
[Desktop behavior and limits](TABS_DESKTOP.md) for editor and platform details.

## Workspaces

### Lore

New is visible from Library and defaults to a Lore template. Rows use the
[collection row actions](#collection-rows). After opening a Person from Tree,
use Back once in the same tab to return to the same Tree root and person
dock. Forward opens the person in Lore again. Identity edits refresh Library,
Wiki, Graph, Timeline and Tree labels without changing the entity ID.

Relationship pickers distinguish namesakes with short IDs. See
[Details](#details) for editing and unlinking.
An open Wiki article and World graph refresh after relationship changes in
another pane. Graph fits the initial layout to its canvas. As space narrows, it prioritizes
the focused entry and its neighbours. Arrow keys reveal the names of crowded
markers and the details below the plot list connections in words.
Graph counts show visible entities and links against project
totals. All relation types, including parents, partners and house memberships,
start visible. Use **Relations** to hide individual types. When filters hide
every entity type, **Show all** restores visibility.

Select a node or focus it with the keyboard to keep its relationship verbs
visible. Arrow keys move between visible entries. Arrows on the graph mark
directed relationships. The list below the graph gives the full wording
even when there is no room for a label between nodes. Type icons remain
at overview scale. Filtering keeps positions, zoom, pan and any selection
still visible. **Fit graph** frames visible entries. **Rearrange** recomputes
placement.

World graph and Chronology offer **Show on map** when the Maps service
reports a location for the selected entry. With several links, Daena opens
the first location returned by Maps. If the link disappears, the inspector
reports that the destination is unavailable and keeps the selection.

Wiki home starts with a paginated index of active Lore pages. Returning from
an article highlights the last eligible page read in this Wiki view, its
opening paragraph when present and up to three linked pages. Relationship
labels describe the link from the featured page. Reading history stays in
the view and is independent of modification dates. Searching shows matches
in place of the reading preview.

Wiki search uses the visible labels of inline references. An automatic label
tracks a rename and a custom label keeps its wording. Markdown and standalone
HTML exports preserve both kinds of labels and include relationship details
in each direction. Archived targets retain their names. Restore a target in
**Project → Archive** before opening its page.

### Timeline

New defaults to the current tab. Calendar creation and template creation use the
same lifecycle language. Archive is available from collection and detail.
Date, era, and participant relationships survive identity edits. The chronology
view updates after create, archive, restore, or type change. Type chips and
filters show schema names, not raw type IDs.

The selected event has a page marker beside its list row. The sidebar
[returns to the event](TABS.md) when there is no open Timeline tab and
the event is still available.

**Configure calendar** arranges months down two columns in wide dialogs
and down one column in narrow dialogs. Moving up or down follows month
order. Long names remain editable in either layout.

In a calendar’s Details, **Add era** opens a name field. **Create era**
saves the named era linked to that calendar and opens it in Events.
**Cancel** or Escape in the name field leaves the calendar unchanged.

An event can start and end on the same date. An end entirely before the
start blocks creation or saving a changed range. For example, a start of
2026-2-28 can end in 2026 or February 2026, but cannot end in 2025.
The create dialog keeps the range warning with the actions while the fields
scroll. In Details, **Correct dates to save** keeps the draft open until the
range is valid. Correcting or clearing the end date resumes autosave without
a manual retry.

An invalid month or day stays visible with its allowed range. Submitting
focuses the invalid field. The previous saved date remains until the author
corrects the draft. Year-only and month-only dates are valid. A month
needs a year, a day needs a month and
a time needs a full date. For a custom month, the stored Gregorian start
day (`anchorDay`) preserves the conversion without adding day precision.
Older month-only records without this information use the first day of the
stored Gregorian month.

An explicit first month or first day of year one appears in both Details
and Chronology. Legacy unpadded Gregorian defaults (`1-1` and `1-1-1`)
remain blank. New edits use `0001-01` and `0001-01-01` for these dates.

**Configure calendar** keeps changes in a draft until saved. Jump between
Year, Months, Epoch, Display, Weekdays and Seasons without leaving the draft.
Activate a month or weekday arrow with Enter or Space to move the row.
Focus follows the row. The footer previews the date while you edit. Closing an
unchanged editor is immediate. Leaving a changed configuration offers
**Keep editing**, **Discard changes** and, for valid drafts, **Save**.
A failed save keeps the draft open.

The epoch must be a real Gregorian day. Each season boundary must fit its
chosen month. New dates before the calendar's first year require **Allow
years before the first year**. Changing that rule leaves existing stored
dates intact. Restoring a calendar updates open date editors. Chronology
uses the displayed calendar for the outline and selection details. The
item count follows the year and search filters. Selecting a point keeps
the current zoom. With just one point and no visible era, **Fit** centers
a week on a date-only event or six hours on an explicitly timed event.
Minor ticks show the month and day or the time so neighboring ticks remain
distinct in narrow groups. Major labels retain the date context.

Chronology uses UTC for placement. Custom month and year divisions follow
the selected calendar, including unequal months. A dot marks a date, a
bar spans an interval and a dashed outline indicates year or month
precision. Search and layer changes keep the visible interval and any
eligible selection. Use **Fit** to frame the filtered items. Clustering
is available from 40 visible events. The chronological outline still
lists individual events and unplaced items stay available separately.
Short spans keep their actual dates. Their clickable names extend into
separate rows when space is tight. **Filters** shows the number of changes
from the default filters and layers. A narrow group starts on the chart.
**Show outline** and **Show chart** alternate views without changing the
selection or the wide layout’s outline preference.
Choosing an unplaced or relative item clears the plot highlight. Its details
stay selected through resizing and outline changes. Searching or filtering
by type also narrows these items and clears a selection that no longer matches.

### Writing Studio

An empty Manuscripts or Reference tab keeps both tabs available and offers
one action for its template. In Manuscripts, type **@** and a person's name
to link them from Lore when available. The list, outline and search return
as entries are added. A search with no matches offers **Clear search**.
An unavailable template leads to Extensions. A failed query offers **Retry**.

New defaults to Manuscript or Reference according to the active tab. Edit identity and
Archive remain available while document autosave is visible. Leaving for an
identity action flushes or explicitly resolves unsaved text. Returning from
Archive restores the entry to its correct tab.

The editor for manuscripts and reference pages runs in an isolated Writing
webview with the entry title, Article, Edit, Details, editor,
conflict banner, AI rewrite and generate dialog, and footer. The shell keeps the
sidebar, collection tabs, outline, create flow, quick open, history, and the
Details pane. Edit identity, Archive, Cmd/Ctrl+K, Cmd/Ctrl+N, Alt+Left and Alt+Right from
the editor run the shell's own dialogs and navigation, full screen fills the
window, and errors and diagnostics show in a strip above the editor. Every
exit from the pane saves first and stays put if the save fails. Other
entity types in a Writing tab, and Lore and Maps entries, keep the shell
editor. Following a link to a Person keeps the columns at the same
height and uses the same empty editor prompt as opening that Person in Lore.

Manuscripts stay one type. Parent, contents, revisions, and world links are
optional relationships. A sketch or short story is a manuscript with no parent.
A series is nested with `part_of` only when the author links it. On Manuscripts,
**grouped** is a containment outline for the library (series → book → chapter),
not grouping by entity type. Sketches stay top-level roots. Rows show an inferred
Series, Book, Chapter, or Manuscript label. Flat is the unscoped paged list.
Search stays a flat hit list and shows the parent path (for example Book 1 ·
Chapter 4). When a manuscript is selected, **New in this manuscript** creates a
child. Lore inspector Appearances list the manuscripts that feature the entry
and show the parent path.

### Language

**New language** uses the shared template dialog. The editor mounts for a
selected language. Entering Languages without a selection can open the
first language in the loaded results. An empty collection leaves the
whole workspace available for the first action. Collection row actions and the
specialized Overview use the same labels, confirmation text, and mutation
status. Identity edits refresh the collection, tab title and location tooltip.
Archive clears specialized state and focuses the remaining collection. Lexicon
and Grammar record deletion is record management, not entity archive.
Overview reports save status beside the entry menu, where **Archive** opens
the confirmation. Each empty list offers its first action beside the explanation.
Once records exist, the action moves to the toolbar.
In the Grammar starter, **Save answer** saves the current system and advances.
**Skip**, **Back to section** and **Exit starter** leave earlier saves intact.
The leave prompt protects changed answers. **Continue starter** returns to the
first unconfigured question, including any skipped earlier.

In Lexicon, saving a word without a **Lemma** focuses the required field
and shows the explanation directly below it. Typing a value clears the error.
The editor asks the system to leave spelling and case alone in lemmas,
glosses, word forms, sound symbols, IPA, example words and consonant and
vowel features. In Sounds, entering a nonblank **Symbol** clears the
required-field warning immediately. IPA is optional.

Writing system coverage counts a sound only when its mapping has a written
form. Paradigm matches and affixes use literal text. For example, adding
the suffix `s` to `zara` gives `zaras`, while `-s` gives `zara-s`.

JSON import warns before
adding identical entries, including repeats within the file. The warning
lists sample row numbers and lemmas. Cancel to edit the file or choose
**Add including duplicates** to keep all rows. Different senses for the
same lemma remain distinct. Morphology shows generated forms after you
choose a lexeme or enter a stem.

Overview keeps **Native name**, **Language family**, **Writing system**
and **Notes** with the language. Switching the display language changes
the labels and preserves authored text.

### Maps

An empty Maps library shows both [creation choices](../maps/MAPS.md#map-canvases)
directly. **Create map** keeps them available above a populated collection.
Existing map rows still expose Edit identity
and Archive when the map is not in a blocking save or conflict state. Identity
changes do not replace provider IDs, map entity IDs, assets, or projections.
Archive requires editor flush or recovery and removes the map from active
collections without silently deleting recovery copies.

### Houses

New House is visible in Houses and Tree at all times. Open tree is available
from each House row and House detail. Member count and leadership summary update
after membership mutations. House rename updates landing, cards, Tree title, and
Person membership badges.

## Fields & Types

Project Center lists each overlay-capable module with author-facing name; counts
of active Types, Fields, and Templates; Default or Customized; validation
status; and a Managed by extension explanation when overlays are unavailable.

Inside a module, a two-pane workbench shows a searchable Types / Fields /
Templates list with status filters on the left and the selected item on the
right, with one shared save/discard bar. Narrow layouts use list → detail with
Back.

### Author terms

Default labels: Name, Kind, Used by, Applies to, Choices, Required, Show on
Timeline.

Advanced disclosure only: stable IDs and keys, relationship type identifiers,
metadata storage keys, one-of internals, namespace and ownership, Timeline
role/group/layer, package/local qualification.

### Types

Each Type shows origin (Built in or Project custom), enabled state, icon and
color, existing entity count, applying fields, creating templates, and
projections that understand it.

Built-in Types only change enabled state and appearance. Changing a custom Type
name never rewrites its stable ID after entities use it.

Removing a custom Type requires:

- reassignment of existing entities to another compatible Type;
- explicit disposition of dependent fields and templates (remove, disable, or
  reassign — never broaden an exclusive field to all Types); and
- a live-data impact preview before Save.

### Fields

Kind groups: Basic (Text, Number, Yes/No, Date, Choice), Linking (Relationship),
Advanced (One of). The detail panel changes by Kind and validates inline.
Built-in fields use one list row with status and an Enable toggle.
Module totals count each enabled field key once. Creation and Details use
the project's active field definitions and type restrictions.

For field definitions, relationship attributes and Timeline settings, choose
**Apply to draft** or **Cancel** before switching sections. **Discard**
abandons unpublished changes. **Save schema** publishes the draft.
A change of kind is blocked if any populated value, including one on an
archived entry, is incompatible. Review the affected count and move or clear
those values before retrying. Narrowing **Applies to** requires review
when values exist. If the new scope excludes populated entries, review
shows the count and up to five names. Include their types or move or
clear those values first. An unchecked Yes/No value counts as populated.

### Templates

Order shown to the author: Type, included Fields, which are required, defaults,
description, opening document behavior. A read-only Preview create form uses the
same field renderer as the real create dialog.

### Impact and concurrency

Risky overlay saves show a structured preview: errors keyed to Type, Field, or
Template; warnings; entity and stored-field counts; templates and relationship
metadata affected; projection notes; and whether the change is additive,
hiding-only, or requires reassignment. The preview does not mutate data.

Load and save use an opaque overlay revision and a request ID retained for
retry. On conflict, keep the draft and offer Compare current vs draft, Reload
current, and Reapply draft onto current when safe. Core rejects unresolved type
removals even if the UI is bypassed. Disabled fields stay stored; values are
hidden, not purged.

The workbench represents every schema namespace on a package, not only the
first.

## Schema customization policy

Do not grant overlay capability only to make plugin cards look the same.

| Module   | Fields & Types       | Notes                                                                                                                        |
| -------- | -------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| Lore     | Workbench            | Full Types, Fields, Templates, relationship metadata, Timeline options.                                                      |
| Timeline | Workbench            | Full Types, Fields, Templates; calendar and date invariants via preview.                                                     |
| Writing  | Workbench            | Full Types, Fields, Templates.                                                                                               |
| Houses   | Workbench            | House authoring fields, templates, and custom Types. Tree stays contract-limited.                                            |
| Language | Managed by extension | Specialized Overview still reads packaged fields. Overlay stays off until that workspace renders custom fields consistently. |
| Maps     | Managed by extension | Provider and internal fields stay extension-managed. Future author map metadata would be a separate namespace.               |

Tree hydrates only Person (`daena.lore:person`) and House (`daena.houses:house`).
In the Houses type editor, only the contract House type is Tree-compatible.
Every other Houses type — including custom types — is collection-only: it
appears in the Houses collection and generic editor, never as a Tree node. Open
tree remains available only for the contract House type.

Projection labels:

- builtin House → Houses collection, Tree
- all other Houses types → Houses collection only
- Lore → Library, Wiki, Graph (Person also lists Tree)
- Timeline → Timeline
- Writing → Writing Studio

## Surfaces

Stable surface IDs for review and fixtures:

| ID                                                                            | Role                                                  |
| ----------------------------------------------------------------------------- | ----------------------------------------------------- |
| `dialog.create-template`                                                      | Template gallery and schema-driven create form        |
| `dialog.edit-identity`                                                        | Name and guarded type change                          |
| `dialog.archive-confirm`                                                      | Archive confirmation                                  |
| `project.archive`                                                             | Restore and Delete permanently                        |
| `picker.async-entity`                                                         | Paged entity search with exclusions and type scopes   |
| `workspace.lore.library` / `workspace.lore.entity-editor`                     | Lore collection and editor                            |
| `workspace.timeline.events` / `workspace.timeline.calendars`                  | Tabbed Timeline collections                           |
| `workspace.writing.manuscripts` / `workspace.writing.reference`               | Tabbed Writing Studio                                 |
| `workspace.language.collection` / `workspace.language.overview`               | Language collection and specialized Overview          |
| `workspace.maps.collection` / `workspace.maps.editor`                         | Maps collection and editor                            |
| `workspace.houses.collection`                                                 | Houses collection with member summaries and Open tree |
| `workspace.houses.tree.landing`                                               | Tree People and Houses landing                        |
| `workspace.houses.tree.open-person`                                           | Person tree and Person dock                           |
| `workspace.houses.tree.open-house`                                            | House tree and House dock                             |
| `workspace.houses.tree.root-picker`                                           | Tree root picker                                      |
| `workspace.houses.tree.relationship-dock`                                     | Relationship metadata                                 |
| `project.fields.plugin-list`                                                  | Fields & Types module cards                           |
| `project.fields.types` / `project.fields.fields` / `project.fields.templates` | Schema workbench tabs                                 |

Representative scenarios: empty project, large project, disconnected House,
multiple memberships, malformed edge, custom schema with live data, and
revision conflict.

## Guardrails

- Do not add a Houses-only entity store, membership table, or schema format.
- Do not bypass core relationship validation from Tree.
- Do not use frontend-only checks as authority for type reassignment or schema
  compatibility.
- Do not silently purge values when a Field is hidden or disabled.
- Do not silently broaden a Field’s scope after removing a Type.
- Do not change stable entity IDs during rename or type change.
- Do not expose Maps provider fields as author schema.
- Do not restore full-project list-and-filter behavior for convenience.
- Do not combine permanent deletion with ordinary Archive.
