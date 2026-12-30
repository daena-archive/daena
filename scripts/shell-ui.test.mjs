import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

import { compile } from "svelte/compiler";

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFile(resolve(root, path), "utf8");

const componentPaths = [
  "src/lib/location/LocationView.svelte",
  "src/lib/maps/MapCreationOptions.svelte",
  "src/lib/writing/WritingStart.svelte",
  "src/lib/ProjectCenter.svelte",
  "src/lib/SettingsView.svelte",
  "src/lib/GitSettingsPanel.svelte",
  "src/lib/EntityHoverCard.svelte",
  "src/lib/shell/AppSidebar.svelte",
  "src/lib/shell/GlobalToolbar.svelte",
  "src/lib/shell/InspectorPane.svelte",
  "src/lib/shell/InspectorOverview.svelte",
  "src/lib/shell/InspectorSection.svelte",
  "src/lib/shell/EntityFieldsDialog.svelte",
  "src/lib/shell/PaneResizeHandle.svelte",
  "src/lib/shell/ProjectSwitcher.svelte",
  "src/lib/shell/RailContextMenu.svelte",
  "src/lib/entity-lifecycle/EntityRowActions.svelte",
  "src/lib/shell/QuickOpen.svelte",
  "src/lib/shell/StatusCenter.svelte",
  "src/lib/shell/TabStrip.svelte",
  "src/lib/shell/WorkbenchState.svelte",
  "src/lib/shell/WorkspaceViewNav.svelte",
];

const components = new Map();
for (const path of componentPaths) {
  const source = await read(path);
  compile(source, { filename: resolve(root, path), css: "injected" });
  components.set(path, source);
}

const shell = await read("src/routes/+page.svelte");
const createActionsStart = shell.indexOf('class="create-dialog-actions"');
const createActions = shell.slice(createActionsStart, shell.indexOf("</form>", createActionsStart));
assert.match(createActions, /\{#if fieldProblem\}\s*<p role="alert"/, "the field warning stays with the fixed actions");
assert.match(createActions, /disabled=\{[^}]*!!fieldProblem\}/, "the same problem disables Create");
const shellEscape = shell.slice(
  shell.indexOf('if (event.key !== "Escape"'),
  shell.indexOf('window.addEventListener("keydown", onKey, true)'),
);
assert.ok(shellEscape.includes("closeQuickOpen()"));
assert.doesNotMatch(
  shellEscape,
  /(?:fieldsDialogOpen|profileEditorOpen)\s*=\s*false/,
  "capturing Escape must not bypass the Profile leave guard",
);
compile(shell, { filename: resolve(root, "src/routes/+page.svelte"), css: "injected" });

for (const component of ["AppSidebar", "GlobalToolbar", "LocationView", "QuickOpen", "StatusCenter"]) {
  assert.match(shell, new RegExp(`<${component}`), `the shell mounts ${component}`);
}

const locationView = components.get("src/lib/location/LocationView.svelte");
const filters = locationView.slice(
  locationView.indexOf('class="filter-popover"'),
  locationView.indexOf("{#snippet collectionItems()"),
);
const choices = filters.match(/<input\b[^>]*type="(?:radio|checkbox)"[^>]*>/g);
assert.equal(choices.length, 5);
for (const input of choices) assert.match(input, /class="choice-input"/);
assert.doesNotMatch(locationView, /\.collection-search\s+input\s*\{/, "search styles must exclude filter choices");
assert.match(locationView, /WikiView\s+refreshEpoch=\{loc.collectionRefreshEpoch\}/);
assert.match(locationView, /projectionSandboxOpen\("lore"\)\s*\?\s*loc.collectionRefreshEpoch/);
const mapChoices = await read("src/lib/maps/MapCreationOptions.svelte");
assert.equal(locationView.match(/<MapCreationOptions/g)?.length, 2, "empty library and header share map choices");
assert.match(locationView, /loc\.createMap\(provider\)/);
assert.match(mapChoices, /provider: "canvas"[\s\S]*?editable GeoJSON/);
assert.match(mapChoices, /provider: "physical"[\s\S]*?Generate continents/);
assert.match(mapChoices, /aria-describedby=\{description\}/);
assert.match(mapChoices, /disabled=\{!!unavailable\}/);
assert.doesNotMatch(locationView, /Import (vector|image) map|loc\.createMap\("(vector|image)"\)/);
for (const component of [
  "SettingsView",
  "ProjectCenter",
  "ProjectHome",
  "WorkspaceViewNav",
  "CollectionPane",
  "ContentPane",
  "InspectorPane",
]) {
  assert.match(locationView, new RegExp(`<${component}\\b`), `LocationView mounts ${component}`);
}

// The toolbar and the selected tab's panel are siblings. Switching tabs preserves the panel ID.
assert.equal(shell.match(/<LocationView\b/g)?.length, 1);
assert.ok(shell.indexOf("<GlobalToolbar") < shell.indexOf("<LocationView"));
assert.doesNotMatch(shell, /role="tabpanel"/);
assert.doesNotMatch(locationView, /<(?:GlobalToolbar|TabStrip|QuickOpen|DialogHost|HostGuide|EntityHoverCard)\b/);
assert.equal(locationView.match(/role="tabpanel"/g)?.length, 1);
assert.match(shell, /return "shell-tabpanel-" \+ group\.id/);
assert.match(shell, /panels = \$derived\(shellTabs\.groups\.map/);
assert.match(shell, /\{#each panels as \{ group, store \} \(store\)\}/);
assert.match(
  shell,
  /<LocationView\s+loc=\{store\}\s+panelId=\{panelId\(group\)\}\s+activeTabId=\{group\.activeTabId\}/,
);
assert.match(shell, /shellNavigationHistory=\{groupActiveTab\(group\)\.history\}/);
assert.match(shell, /groupStrip\(folded \? activeGroup\(shellTabs\) : shellTabs\.groups\[0\]\)/);
assert.match(shell, /groupStrip\(shellTabs\.groups\[1\]\)/);
assert.match(shell, /<TabStrip[\s\S]*?panelId=\{panelId\(group\)\}/);
assert.match(shell, /currentTabPresentation\(locations\.get\(group\.id\)\)/);
assert.match(shell, /focusGroup\(shellTabs, id, Date\.now\(\)\)/);
assert.match(shell, /const tabs = activeGroup\(shellTabs\)\.tabs/);
assert.match(shell, /function selectQuickOpenItem[\s\S]*?const loc = focusedLocation\(\)/);
assert.match(shell, /class:folded=\{hidden\} inert=\{hidden \|\| store\.webviewFrozen\}/);
assert.equal(
  shell.match(/openInNewTab\(loc\.openProjectHome, \{ position: "end", dedupe: false \}\)/g)?.length,
  2,
  "New Tab stays in the clicked group even if the neighbour is on Home",
);
assert.doesNotMatch(shell + locationView, /blockedWebview|webviewOwner|Only one plugin view/);
assert.match(shell, /webviewVisible=\{webviewVisibleFor\(store\)\}/);
assert.match(shell, /store\.layout\.covered/, "temporary panels hide the native editor without releasing it");
assert.match(locationView, /class:covered=\{loc\.layout\.covered/);
assert.doesNotMatch(locationView, /max-height: 23%|--compact-columns/);
const paneControls = locationView.slice(
  locationView.indexOf("{#snippet workbenchPaneToggles()}"),
  locationView.indexOf("<WorkspaceHeader", locationView.indexOf("{#snippet workbenchPaneToggles()}")),
);
assert.equal(paneControls.match(/<(PanelLeft|LayoutGrid) size=\{15\}[^>]*\/>\s*<\/button>/g)?.length, 2);
assert.doesNotMatch(paneControls, /<PanelRight|<DetailsToggle/);
assert.match(paneControls, /aria-label=\{listLabel\}/);
const documentActions = locationView.slice(
  locationView.indexOf('class="document-actions"'),
  locationView.indexOf("<StatusSummary"),
);
const titleBlock = locationView.slice(
  locationView.indexOf('class="editor-title entry-title"'),
  locationView.indexOf('class="editor-header-controls"'),
);
assert.match(titleBlock, /<h2[\s\S]*openSelectedMapEditor[\s\S]*Open canvas[\s\S]*Open map editor/);
assert.doesNotMatch(documentActions, /openSelectedMapEditor/);
assert.match(documentActions, /<DocumentMode[\s\S]*<DetailsToggle[\s\S]*<EntryActions/);
assert.match(documentActions, /open=\{loc\.layout\.inspector\}/);
const details = await read("src/lib/entity-lifecycle/DetailsToggle.svelte");
assert.match(details, /aria-pressed=\{open\}/);
assert.match(details, /<PanelRight[^>]*aria-hidden="true"[\s\S]*\$ui\("Details"\)/);
assert.match(paneControls, /aria-label=\{\$ui\("Layout"\)\}/);
for (const command of ["Focus document", "Browse list only", "Restore layout"]) {
  assert.ok(paneControls.includes(command));
}
assert.match(locationView, /onpointerdowncapture=\{onFocusGroup\}/);
assert.match(locationView, /onfocusin=\{onFocusGroup\}/);
assert.match(locationView, /onOpenToSide=/);
const resetSelection = shell.slice(
  shell.indexOf("resetSelectionShellState: () => {"),
  shell.indexOf("recordShellDeparture: (location)"),
);
assert.ok(resetSelection.includes("createEraContexts"));
assert.doesNotMatch(
  resetSelection,
  /projectDiagnostics\s*=/,
  "changing a tab selection cannot resolve an external edit",
);
assert.match(
  locationView,
  /<\/script>\s*<div[^>]*role="tabpanel"[^>]*id=\{panelId\}[^>]*aria-labelledby=\{`shell-tab-\$\{activeTabId\}`\}/,
);
assert.equal(locationView.match(/name=\{`\$\{panelId\}-sortField`\}/g)?.length, 3);
assert.match(locationView, /name=\{`\$\{panelId\}-pageSize`\}/);
for (const attribute of ["id", "aria-labelledby"]) {
  assert.ok(locationView.includes(`${attribute}={\`\${panelId}-ai-rewrite-title\`}`));
}

// The global preview button is outside both tab panels. Route every intent from the originating tab.
const hover = components.get("src/lib/EntityHoverCard.svelte");
assert.match(locationView, /data-tab-id=\{activeTabId\}/);
assert.match(hover, /originTabId = target\.closest<HTMLElement>\("\.location-view"\)\?\.dataset\.tabId/);
assert.match(hover, /onOpen\(entity, openIntent\(event, isMac\), originTabId\)/);
assert.match(hover, /onOpen\(entity, "new-tab", originTabId\)/);
assert.match(shell, /<EntityHoverCard[\s\S]*?onOpen=\{openHoveredEntity\}/);
const openHovered = shell.slice(
  shell.indexOf("function openHoveredEntity("),
  shell.indexOf("function openEntityWithIntent("),
);
assert.match(
  openHovered,
  /locations\.forInstance\(originTabId\)[\s\S]*focusShellGroup\(group\.id\);\s*openEntityWithIntent\(entity, intent, origin\)/,
);

for (const operation of ["backup", "recoveryBackup", "exportMarkdown"]) {
  const call = shell.indexOf("project." + operation + "(");
  assert.ok(call > 0);
  assert.match(
    shell.slice(shell.lastIndexOf("async function ", call), call),
    /if \(!\(await locations\.flushDrafts\(\)\)\) throw/,
  );
}

const settings = components.get("src/lib/SettingsView.svelte");
assert.doesNotMatch(settings, /> Plugins<\/button>|> Snapshots<\/button>|> Schema<\/button>/);

const projectCenter = components.get("src/lib/ProjectCenter.svelte");
for (const section of ["Overview", "Data & recovery", "Extensions", "Fields & Types", "AI", "Snapshots"])
  assert.ok(projectCenter.includes(`$ui("${section}")`), `Project Center includes ${section}`);
// Developer fixtures are allowed but must stay gated in Advanced > details.raw-controls
assert.match(projectCenter, /<details[^>]*class="raw-controls"[^>]*>/);
assert.match(projectCenter, /Developer fixtures/);
assert.match(projectCenter, /Add example world/);

const quickOpen = components.get("src/lib/shell/QuickOpen.svelte");
assert.match(quickOpen, /role="combobox"/);
assert.match(quickOpen, /aria-activedescendant/);
assert.match(quickOpen, /trapModalTab/);
assert.match(quickOpen, /onSelect\(item, "side"\)/);
assert.match(quickOpen, /"⌥↵", "Option\+Enter".*"Alt\+Enter"/);
assert.match(quickOpen, /"⌘↵", "Command\+Enter".*"Ctrl\+Enter"/);
assert.match(quickOpen, /class="sr-only">\{\$ui\(words\)\}/);

const resizeHandle = components.get("src/lib/shell/PaneResizeHandle.svelte");
assert.match(resizeHandle, /ArrowLeft|ArrowRight/);
assert.match(resizeHandle, /onpointerdown/);

const projectSwitcher = components.get("src/lib/shell/ProjectSwitcher.svelte");
assert.match(projectSwitcher, /\$messages\.projectSwitcher\.create/);
assert.match(projectSwitcher, /\$messages\.projectSwitcher\.open\}/);
assert.match(projectSwitcher, /\$messages\.projectSwitcher\.hint/);
const english = await read("src/lib/i18n/en.ts");
assert.match(english, /create: "New project"/);
assert.match(english, /open: "Open folder"/);
assert.match(english, /hint: "Projects are saved in a folder you choose\."/);

const statusCenter = components.get("src/lib/shell/StatusCenter.svelte");
assert.match(statusCenter, /aria-live="polite"/);
assert.match(statusCenter, /prefers-reduced-motion/);
assert.match(shell, /async function refreshGit[\s\S]+?catch [\s\S]+?gitStatus = null/);
assert.doesNotMatch(shell, /Snapshot status unavailable/);

const workspaceNav = components.get("src/lib/shell/WorkspaceViewNav.svelte");
assert.match(workspaceNav, /tabindex=\{activeView === view\.id \? 0 : -1\}/);

assert.doesNotMatch(shell, /Private studio/, "MVP Private studio crumb is gone");
assert.match(shell, /<TabStrip/, "the shell renders TabStrip");
assert.match(
  shell,
  /function currentTabPresentation\([\s\S]*?shellBreadcrumbs\(/,
  "currentTabPresentation uses shellBreadcrumbs",
);
assert.match(shell, /entityBelongs/, "entity crumbs drop when the module no longer owns the entry");
assert.match(shell, /activeTab\(shellTabs\)\.history/, "history reads go through the active tab");
const toolbar = components.get("src/lib/shell/GlobalToolbar.svelte");
assert.match(toolbar, /tabs\?: Snippet/, "GlobalToolbar takes a tabs snippet");
const tabStrip = components.get("src/lib/shell/TabStrip.svelte");
assert.match(tabStrip, /role="tablist"/);
assert.match(tabStrip, /role="tab"/);
assert.match(tabStrip, /aria-selected/);
assert.match(tabStrip, /aria-controls=\{panelId\}/);
assert.match(tabStrip, /onClose/, "TabStrip closes a tab");
assert.match(tabStrip, /onNew/, "TabStrip opens a new tab");
assert.match(tabStrip, /class="tab-new"[\s\S]*?disabled=\{tabs.length >= TAB_GROUP_LIMIT\}/);
assert.match(tabStrip, /actionItem\(\$ui\("New tab"\), tabs\.length >= TAB_GROUP_LIMIT, onNew\)/);
assert.match(tabStrip, /\$ui\("Duplicate tab"\), !canDuplicate\(menuTab\.id\), \(\) => onDuplicate\(menuTab\.id\)/);
assert.match(tabStrip, /narrow && popoverKind === "list" \? activeTabId : menuTabId/);
assert.match(shell, /onDuplicate=\{\(id\) => void duplicateShellTab\(id\)\}/);
assert.match(tabStrip, /"Close all tabs"/, "the tab menu closes every unpinned tab");
assert.match(tabStrip, /onCloseAll/, "TabStrip reports Close all tabs to the shell");
assert.match(tabStrip, /aria-label=\{\$ui\("Close \{0\}", tab\.title\)\}/, "a tab's close button names the tab");
assert.match(tabStrip, /role="presentation"/, "the tab pill is not a nested button");
assert.match(tabStrip, /role="menu"/);
assert.match(tabStrip, /data-shell-popover=\{popoverKind === "list" \? "tab-list" : "tab-menu"\}/);
assert.match(tabStrip, /menuitemradio/);
assert.match(tabStrip, /aria-label=\{popoverKind === "list" \? \$ui\("All tabs"\) : \$ui\("Tab actions"\)\}/);
assert.match(tabStrip, /ContextMenu/);
assert.match(tabStrip, /F10/);
assert.match(tabStrip, /shiftKey/);
assert.match(tabStrip, /tabDropIndex/);
assert.match(tabStrip, /Move to other side/);
assert.match(tabStrip, /Close other side/);
assert.match(toolbar, /Switch to other side/);
const runItem = tabStrip.slice(tabStrip.indexOf("function runItem("), tabStrip.indexOf("function checkOverflow("));
assert.ok(
  runItem.indexOf("action()") >= 0 && runItem.indexOf("action()") < runItem.indexOf("closePopover("),
  "menu items run before the popover closes, because closing clears the menu's tab",
);
assert.match(
  shell.replace(/\s+/g, " "),
  /showProjectMenu \|\| statusCenterOpen \|\| tabStripPopoverOpen \|\| railMenuOpen/,
);
assert.match(
  shell,
  /openInNewTab\(\(store\) => openNavigationItem\(item, store\), \{\s*dedupe: false,\s*group: intent === "side" \? "other" : "same"/,
  "opening a workspace from the rail in a new tab never folds into an existing tab of it",
);
assert.match(
  shell,
  /identity === originIdentity\s*\?\s*null\s*:\s*otherTabByIdentity\(shellTabs, identity, \[id, originId\]\)/,
  "opening the current tab's own place in a new tab always makes a copy, however many tabs already show it",
);
for (const name of [
  "switchToTab",
  "openInNewTab",
  "closeShellTab",
  "closeAllShellTabs",
  "persistShellTabs",
  "loadShellTabs",
  "snapshotActiveTab",
  "applyTabsChange",
  "pruneUnavailableShellTabs",
  "reopenShellTab",
]) {
  assert.match(shell, new RegExp(`function ${name}\\(`), `the shell defines ${name}`);
}

assert.match(shell, /await locations\.entryRemoved\(/);
assert.match(shell, /canReopen=\{locations\.canReopen\(group\)\}/);
const vocabulary = await read("src/lib/entity-lifecycle/vocabulary.ts");
assert.match(vocabulary, /get openInNewTab\(\)\s*\{\s*return localizeUi\("Open in new tab"\)/);

const rowActions = components.get("src/lib/entity-lifecycle/EntityRowActions.svelte");
assert.match(rowActions, /ENTITY_ACTIONS\.openInNewTab/, "the row menu offers Open in new tab");
assert.match(rowActions, /addEventListener\("contextmenu"/, "a right-click on the row opens the row menu");
const rowActionUses = locationView.match(/<EntityRowActions[\s\S]*?\/>/g) ?? [];
assert.equal(rowActionUses.length, 2, "entry lists share a menu and the manuscript outline has its own");
assert.match(locationView, /@render collectionRow\(entity, true\)/);
assert.match(locationView, /@render collectionRow\(entity, false\)/);
for (const use of rowActionUses) {
  assert.match(use, /onOpenToSide=/);
  assert.match(use, /onOpenInNewTab=\{/, "every collection row menu passes onOpenInNewTab");
  assert.match(use, /contextHost="\.collection-item"/, "every collection row menu opens on right-click of its row");
}

const railMenu = components.get("src/lib/shell/RailContextMenu.svelte");
assert.match(railMenu, /role="menu"/);
assert.match(railMenu, /data-shell-popover="rail-menu"/);
const railRunItem = railMenu.slice(railMenu.indexOf("function runItem("), railMenu.indexOf("function onMenuKeydown("));
assert.ok(
  railRunItem.indexOf("action()") >= 0 && railRunItem.indexOf("action()") < railRunItem.indexOf("onClose()"),
  "a rail menu item runs its action before the menu closes",
);

const sidebar = components.get("src/lib/shell/AppSidebar.svelte");
assert.match(sidebar, /ENTITY_ACTIONS\.openToSide/);
assert.match(sidebar, /RailContextMenu/, "the rail opens RailContextMenu");
assert.match(
  sidebar,
  /oncontextmenu=/,
  "the rail's Home, workspace and tool buttons open the rail menu on right-click",
);
assert.match(shell, /bind:menuOpen=\{railMenuOpen\}/, "the shell binds the rail menu state");
assert.match(
  shell,
  /if \(railMenuOpen\) \{\s*railMenuOpen = false;/,
  "dismissing transient menus closes the rail menu",
);

const controls = await read("src/lib/shell/controls.css");
assert.match(controls, /:focus-visible/);
assert.match(controls, /@media \(pointer: coarse\)/);
assert.match(controls, /@media \(prefers-reduced-motion: reduce\)/);
assert.match(controls, /@media \(forced-colors: active\)/);

const inspector = components.get("src/lib/shell/InspectorSection.svelte");
assert.match(inspector, /nested\?: boolean/);
assert.match(
  inspector,
  /\.inspector-group\[open\] > summary/,
  "open chevron rotation must not apply to nested relationship groups",
);
assert.match(shell, /groupedInspectorRelationships/);
assert.match(shell, /sortByPopulated: false/);
assert.match(locationView, /sticky/);
assert.match(locationView, /InspectorOverview/);
assert.match(locationView, /EntityFieldsDialog/);
assert.match(shell, /openFieldsDialog/);
assert.match(inspector, /sticky\?: boolean/);

const wikiView = await read("src/lib/lore/WikiView.svelte");
const wikiSidebar = await read("src/lib/lore/WikiSidebar.svelte");
assert.match(wikiView, /import \{ openIntent, type OpenIntent \} from "\$lib\/navigation\/open-intent"/);
assert.doesNotMatch(wikiView, /openEntity\([^,()]*\)/, "no WikiView button opens an entry without an intent");
assert.equal(
  wikiView.match(/onclick=\{\(event\) => openEntity\([^)]*openIntent\(event, isMac\)\)\}/g)?.length,
  6,
  "the six WikiView entity buttons pass openIntent(...) to openEntity",
);
assert.equal(
  wikiView.match(/onauxclick=\{\(event\) => openEntityOnMiddleClick\(event, /g)?.length,
  6,
  "the same six WikiView buttons open a new tab on middle-click",
);
assert.match(wikiView, /isMac = false,/, "WikiView takes isMac and defaults it to false");
assert.match(
  wikiSidebar,
  /onOpen: \(id: string, intent\?: OpenIntent\) => void;/,
  "WikiSidebar's onOpen accepts an open intent",
);
assert.equal(
  wikiSidebar.match(/onclick=\{\(event\) => onOpen\(item\.id, openIntent\(event, isMac\)\)\}/g)?.length,
  2,
  "both WikiSidebar lists pass the open intent",
);
assert.equal(
  wikiSidebar.match(/onauxclick=\{\(event\) => openOnMiddleClick\(event, item\.id\)\}/g)?.length,
  2,
  "both WikiSidebar lists open a new tab on middle-click",
);
const wikiTag = locationView.slice(
  locationView.indexOf("<WikiView"),
  locationView.indexOf("/>", locationView.indexOf("<WikiView")),
);
assert.match(wikiTag, /isMac=\{workspace\.isMac\(\)\}/, "the shell passes the platform to WikiView");
assert.match(wikiTag, /onHome=\{\(\) => loc\.showLoreWikiHome\(\)\}/, "Wiki Home updates the owning store");
assert.match(wikiView, /await onHome\(\)[^}]*currentId = null/, "Wiki waits for the shell before leaving the article");

console.log(`shell UI boundary checks passed (${componentPaths.length + 1} Svelte files compiled)`);
