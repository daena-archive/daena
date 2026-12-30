import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

// The main window's close is held open natively (src-tauri/src/app_close.rs) until the shell answers.
// The close handler must answer on every branch:
// - the default is prevented before anything else, so the JS wrapper never destroys the window itself;
// - no project open: confirm straight away;
// - only a failed save can ask for the missing-folder choice. Other refusals keep the window open.
// - every check passed: confirm, which hands the teardown to Rust.

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFile(resolve(root, path), "utf8");

const between = (source, start, end) => {
  const from = source.indexOf(start);
  assert.notEqual(from, -1, `source contains ${start}`);
  const to = source.indexOf(end, from + start.length);
  assert.notEqual(to, -1, `source contains ${end} after ${start}`);
  return source.slice(from, to);
};

const page = await read("src/routes/+page.svelte");
const store = await read("src/lib/location/location-store.svelte.ts");
const groups = await read("src/lib/location/location-groups.ts");
const handler = between(page, "onCloseRequested(async (event) => {", ".then((cleanup) => {");

const preventIndex = handler.indexOf("event.preventDefault();");
assert.notEqual(preventIndex, -1, "the handler prevents the default");
assert.ok(preventIndex < handler.indexOf("await"), "the default is prevented before the first await");
assert.equal(
  handler.search(/\bawait\b/),
  handler.indexOf("await project.appCloseAck();"),
  "the acknowledgement is the handler's first await, before any save or guard",
);
assert.doesNotMatch(handler, /destroy\(/, "the shell never destroys the window itself");
assert.match(handler, /if \(closeDecisionPending\) return;/, "a second request during a decision is not decided again");
assert.match(handler, /finally \{\s*closeDecisionPending = false;/, "the decision flag is cleared on every path");
assert.match(
  handler,
  /const keepWindowOpen = \(\) => project\.appCloseCancel\(\)/,
  "keeping the window open goes through appCloseCancel",
);

const branches = [
  ["no project open", /if \(!ready\) \{\s*await project\.appCloseConfirm\(\);\s*return;\s*\}/],
  [
    "failed save is restricted to the same missing folder, other refusals cancel",
    /if \(!\(await prepareProjectClose\(\(\) => \(failedSave = true\)\)\)\) \{\s*if \(failedSave && root\) await project\.appCloseAfterFailedSave\(root\);\s*else await keepWindowOpen\(\);\s*return;/,
  ],
  ["every check passed", /await project\.appCloseConfirm\(\);\s*\} catch \(cause\)/],
  ["exception", /\} catch \(cause\) \{[\s\S]*?await keepWindowOpen\(\);\s*\} finally/],
];
for (const [name, pattern] of branches) {
  assert.match(handler, pattern, `the ${name} branch answers the shell`);
}

// Pooled Writing webviews outlive their view, so quit and project close must still destroy every one.
const guard = between(groups, "async guard(", "\n  }\n");
assert.match(guard, /stores = this\.all\(\)/);
assert.match(guard, /for \(const store of stores\) \{/);
for (const step of ["flushAutoSave", "canLeaveLanguageSection", "resolveDirtyMapSession"]) {
  assert.ok(guard.includes(`if (!(await store.${step}())) return`), `a refused ${step} stops the leave`);
}
assert.doesNotMatch(guard, /releasePluginView|destroy\(|closeNativePluginWebviews/);
assert.match(handler, /await prepareProjectClose\([\s\S]*?await project\.appCloseConfirm\(\)/);
assert.match(page, /if \(!locations\.hasPendingChanges\(\)\) return;\s*event\.preventDefault\(\);/);
assert.match(groups, /!this\.draftsClean\(stores\) \|\| stores\.some\(\(store\) => store\.hasDirtyMap\(\)\)/);
assert.match(groups, /stores\.every\(\(store\) => !store\.hasUnsavedChanges && !store\.hasPendingWritingDraft\)/);
assert.doesNotMatch(store, /closeAllPluginWebviews|closeNativePluginWebviews/);
assert.match(store, /this\.ctx\.closePluginWebview\(pluginId, instanceId\)/);
assert.match(page, /project\.unmountPluginWebview\(pluginId, instanceId\)/);
assert.match(
  between(page, "async function closeNativePluginWebviews(includeDetached = true)", "\n}\n"),
  /project\.closeAllPluginWebviews\(includeDetached\)/,
  "the sweep is plugin_close_all_webviews, not one plugin",
);
const pluginWebview = await read("src-tauri/src/plugin_webview.rs");
assert.match(
  between(pluginWebview, "fn plugin_close_all_webviews", "\n}\n"),
  /starts_with\("plugin:"\)/,
  "the sweep closes every plugin: label, hidden pool members included",
);
// Project close, project switch, import and restore close the webviews, then clear the pool with the session.
const prepare = between(page, "async function prepareProjectClose(", "\n}\n");
assert.match(
  prepare,
  /store\.captureMapClose\(\)[\s\S]*await locations\.guard\(\)[\s\S]*await locations\.finishNativeEdits\(\)[\s\S]*!mapChecks\.every[\s\S]*await closeNativePluginWebviews\(\)[\s\S]*approved = locations\.draftsClean\(\) && mapChecks\.every/,
  "late map edits must block close before and after native teardown",
);
assert.match(
  prepare,
  /if \(dialogState\.open \|\| .*\) return false;/,
  "resolve pending confirmations before changing projects",
);
assert.match(
  prepare,
  /const refusal = await locations\.guard\(\);[\s\S]*?if \(refusal\) \{[\s\S]*?return false;[\s\S]*?persistShellTabs\(\);/,
);
assert.match(
  prepare,
  /closingWebviews = true;\s*const closed = await closeNativePluginWebviews\(\);[\s\S]*?approved = locations\.draftsClean\(\)[\s\S]*?return approved;/,
  "flush debounced edits after the last asynchronous step before allowing a reset or exit",
);
assert.match(prepare, /if \(!approved\) closingWebviews = false;/);
assert.match(prepare, /if \(!closed && appUpdates\.installing\) return false;/);
const update = between(page, "async function prepareUpdateInstall()", "\n}\n");
assert.match(
  update,
  /if \(ready && !\(await prepareProjectClose\(\)\)\) return false;[\s\S]*closingWebviews = true;[\s\S]*projectTransitionBusy = true;/,
);
assert.doesNotMatch(update, /appCloseAfterFailedSave|appCloseConfirm/);
assert.match(handler, /if \(appUpdates\.installing\) \{[\s\S]*appCloseCancel\(\)[\s\S]*?return;/);
assert.match(page, /inert=\{finalizingClose \|\| closingWebviews \|\| entityEditDialog !== null\}/);
assert.match(
  prepare,
  /await locations.guard\(\)[\s\S]*finalizingClose = true;[\s\S]*await locations.finishNativeEdits\(\)[\s\S]*closingWebviews = true;/,
);
assert.match(
  between(page, "async function hideWebviews(", "\n}\n"),
  /await tick\(\);[\s\S]*await project.setPluginWebviewVisible\(ref.pluginId, ref.instanceId, false\);/,
);
assert.match(prepare, /finally \{\s*finalizingClose = false;/);
assert.match(page, /closingWebview=\{closingWebviews && !!shownWebviewFor\(store\)\}/);
for (const name of ["pickAndOpenProject", "openRecentProject"]) {
  const body = between(page, `async function ${name}(`, "\n}\n");
  assert.match(body, /await switchProjectDirectory\(/);
  assert.doesNotMatch(body, /project\.close\(/);
}
const switching = between(page, "async function switchProjectDirectory(", "\n}\n");
assert.match(switching, /await project\.inspectDirectory[\s\S]*await prepareProjectClose/);
assert.doesNotMatch(switching, /project\.close\(/);
for (const name of ["switchProjectDirectory", "closeProject", "importPortableCheckpoint", "restoreRecoveryBackup"]) {
  const body = between(page, `async function ${name}(`, "\n}\n");
  assert.match(
    body,
    /if \(!\(await prepareProjectClose\(\)\)\) return(?: false)?;[\s\S]*resetProjectSessionState\(\)/,
    `${name} guards all editors before reset`,
  );
}
assert.match(
  between(page, "function resetProjectSessionState() {", "shellNavigationBusy = false"),
  /webviewPool = emptyWebviewPool;/,
  "resetProjectSessionState clears the webview pool",
);

const client = await read("src/lib/project/client.ts");
assert.match(
  client,
  /appCloseConfirm: \(\) => invoke<void>\("app_close_confirm"\)/,
  "client confirms via app_close_confirm",
);
assert.match(
  client,
  /appCloseCancel: \(\) => invoke<void>\("app_close_cancel"\)/,
  "client cancels via app_close_cancel",
);

assert.match(client, /appCloseAck: \(\) => invoke<void>\("app_close_ack"\)/, "client acknowledges via app_close_ack");

const appClose = await read("src-tauri/src/app_close.rs");
const lib = await read("src-tauri/src/lib.rs");
for (const command of ["app_close_ack", "app_close_confirm", "app_close_cancel"]) {
  assert.match(
    appClose,
    new RegExp(`#\\[tauri::command\\]\\s*pub\\(crate\\) (?:async )?fn ${command}\\(`),
    `${command} is a Tauri command`,
  );
  assert.match(lib, new RegExp(`app_close::${command},`), `${command} is registered with the invoke handler`);
}
assert.match(
  lib,
  /api\.prevent_close\(\);\s*app_close::on_close_requested\(window\);/,
  "the native close request is held open before the shell decides",
);
assert.doesNotMatch(
  between(appClose, "pub(crate) fn request_close", "pub(crate) fn confirm_close"),
  /CLOSE_IN_PROGRESS/,
  "a pending request leaves project saves allowed",
);

assert.doesNotMatch(
  between(appClose, "pub(crate) fn acknowledge_close", "pub(crate) fn confirm_close"),
  /CLOSE_IN_PROGRESS/,
  "an acknowledgement leaves project saves allowed",
);
assert.match(
  lib,
  /if let tauri::RunEvent::ExitRequested \{ api, \.\. \} = event \{\s*app_close::on_exit_requested\(app_handle, &api\);/,
  "exit requests are routed through the close handshake",
);

// Quit on macOS: tauri's default menu sends terminate: (no close, no exit request), so the menu is ours.
const appMenu = await read("src-tauri/src/app_menu.rs");
for (const source of [appClose, appMenu]) {
  assert.doesNotMatch(source, /get_webview_window\("main"\)/, "pooled plugin views invalidate a single-view lookup");
  assert.match(source, /app\.get_window\("main"\)/, "the native window remains addressable with child views");
}
assert.doesNotMatch(appMenu, /PredefinedMenuItem::quit/, "the predefined Quit item is no longer used");
assert.doesNotMatch(lib, /Menu::default/, "the app does not fall back to tauri's default menu");
assert.match(
  appMenu,
  /pub\(crate\) const QUIT_ACCELERATOR: &str = "CmdOrCtrl\+Q";/,
  "the custom Quit item uses the CmdOrCtrl+Q accelerator",
);
assert.match(
  appMenu,
  /MenuItem::with_id\(\s*app,\s*QUIT_MENU_ID,[\s\S]*?Some\(QUIT_ACCELERATOR\)/,
  "the custom Quit item carries that accelerator",
);
assert.match(appMenu, /if event\.id == QUIT_MENU_ID/, "the Quit click is recognised by its id");
assert.match(appMenu, /event\.id == WINDOW_CLOSE_MENU_ID/, "Close Window is recognised by its id");
assert.match(appMenu, /window_close_action\(main\.is_some\(\)\)/, "Close Window consults window_close_action");
assert.match(appMenu, /menu_shortcut\(event\.id\.as_ref\(\)\)/, "tab items are mapped by menu_shortcut");
assert.match(
  appMenu,
  /emit_to\(\s*"main",\s*"shell-shortcut",\s*shortcut\s*\)/,
  "a tab menu item emits the shortcut name to the main webview",
);
assert.match(appMenu, /pub\(crate\) const WINDOW_CLOSE_ACCELERATOR: &str = "CmdOrCtrl\+Shift\+W";/);
assert.match(appMenu, /pub\(crate\) const TAB_CLOSE_ACCELERATOR: &str = "CmdOrCtrl\+W";/);
assert.match(appMenu, /pub\(crate\) const TAB_NEXT_ACCELERATOR: &str = "CmdOrCtrl\+Shift\+BracketRight";/);
assert.match(appMenu, /pub\(crate\) const TAB_PREVIOUS_ACCELERATOR: &str = "CmdOrCtrl\+Shift\+BracketLeft";/);
assert.doesNotMatch(appMenu, /PredefinedMenuItem::close_window/, "Cmd+W is no longer the predefined close-window item");
assert.match(appMenu, /window\.close\(\)/, "the Quit handler closes the main window");
assert.match(
  lib,
  /#\[cfg\(target_os = "macos"\)\]\s*let builder = builder\s*\.menu\(app_menu::build_macos_menu\)\s*\.on_menu_event\(app_menu::on_menu_event\);/,
  "the custom menu is installed on macOS only",
);
assert.match(appMenu, /"edit-undo"[\s\S]*"CmdOrCtrl\+Z"/);
assert.match(appMenu, /"edit-redo"[\s\S]*"CmdOrCtrl\+Shift\+Z"/);
assert.match(appMenu, /document\.hasFocus\(\).*document\.activeElement/);
assert.match(appMenu, /document\.execCommand/);
for (const item of [
  "about",
  "services",
  "hide",
  "hide_others",
  "cut",
  "copy",
  "paste",
  "select_all",
  "fullscreen",
  "minimize",
  "maximize",
]) {
  assert.match(appMenu, new RegExp(`PredefinedMenuItem::${item}\\(`), `the menu keeps the predefined ${item} item`);
}

console.log("window close handshake: ok");
