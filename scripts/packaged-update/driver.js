// Loaded only by the disposable app. Exercise the rendered Settings and close
// dialogs so the test crosses the same IPC, save and restart boundaries as a user.
async function exercise({ from, to, project, attachment, windows }) {
  const invoke = (command, args) => window.__TAURI_INTERNALS__.invoke(command, args);
  const report = (step, done = false) =>
    invoke("plugin:event|emit", { event: "fixture-progress", payload: { step, done } });
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  async function see(selector, text = "") {
    const until = Date.now() + 30000;
    while (Date.now() < until) {
      const found = [...document.querySelectorAll(selector)].find((el) => el.innerText.includes(text) && !el.disabled);
      if (found) return found;
      await wait(100);
    }
    const status = [...document.querySelectorAll(".update-status, .dialog-message")].map((el) => el.innerText);
    throw Error(`Missing ${selector} ${text}. ${status.join(" ")}`);
  }
  async function click(selector, text) {
    (await see(selector, text)).click();
    await wait(150);
  }
  const check = (ok, message) => {
    if (!ok) throw Error(message);
  };
  const openProject = async () => {
    await click(".recent-project-open", "FixtureStory");
    await see(".rail:not(.startup-rail)");
  };
  const settings = () => click('.rail button[title="Settings"]');
  try {
    await see(".rail");
    const version = await invoke("app_version");
    const scenario = await invoke("fixture_case");
    if (scenario === "manual") {
      check(version === from, "Unexpected starting version");
      await settings();
      await click(".update-actions button", "Check for update");
      await see(".update-status", `v${to}`);
      await see(".update-status", "can’t update in place");
      await see(".update-actions button", "View release");
      check(!document.querySelector(".transfer"), "Offered a download from a restricted installation");
      await report("manual", true);
      return;
    }
    const saved = JSON.parse(localStorage.getItem("fixture"));
    if (version === to) {
      await see(".lifecycle-toast", `v${to} is now installed`);
      await openProject();
      const { entityId, assetId } = saved;
      const documents = await invoke("project_list_documents", { entityId });
      const bytes = await invoke("project_read_asset_bytes", { assetId });
      check(documents[0]?.body.trim() === "Last edit", "Document mismatch");
      check(new TextDecoder().decode(new Uint8Array(bytes)) === "test attachment", "Attachment mismatch");
      await settings();
      await see('.update-channel-options button[aria-pressed="true"]', "Beta");
      check((await see("label.automatic input")).checked, "Lost automatic check consent");
      await invoke("project_close");
      await report("reopened", true);
      return;
    }
    check(version === from, `Unexpected version ${version}`);
    if (!saved) {
      const info = await invoke("project_new", { path: project });
      const entity = await invoke("project_create_entity", {
        input: { name: "Updater example", entity_type: null },
        requestId: crypto.randomUUID(),
      });
      const asset = await invoke("project_register_asset_file", {
        input: {
          entity_id: entity.id,
          namespace: "language",
          source_path: attachment,
          filename: "notes.txt",
          mime_type: "text/plain",
        },
        expectedRevision: entity.revision,
        requestId: crypto.randomUUID(),
      });
      await invoke("settings_update", {
        update: { general: { recentProjects: [{ root: info.root, name: info.name, projectId: info.projectId }] } },
      });
      await invoke("project_close");
      localStorage.setItem("fixture", JSON.stringify({ entityId: entity.id, assetId: asset.id }));
      location.reload();
      return;
    }

    await openProject();
    await settings();
    check(!(await see("label.automatic input")).checked, "Automatic checks should start off");
    await click(".update-channel-options button", "Beta");
    await see('.update-channel-options button[aria-pressed="true"]', "Beta");
    const download = async () => {
      await click(".update-actions button", "Check for update");
      await click(".transfer button", "Download update");
    };
    await download();
    await see(".update-status.error", "couldn’t verify");
    check(!document.querySelector(".transfer button"), "Rejected package still has an action");
    await report("rejected");
    await download();
    await see(".update-status", `v${to} downloaded and verified`);
    await report("verified");
    await click("label.automatic input");
    await click(".transfer button", "Install and restart");
    await click(".dialog-cancel", "Later");
    await report("deferred");

    if (windows) {
      await invoke("fixture_peer", { start: true });
      try {
        await click(".transfer button", "Install and restart");
        await click(".dialog-confirm", "Install and restart");
        await see(".update-status.error", "Close other copies of Daena");
        await see(".rail:not(.startup-rail)");
        await see(".transfer button", "Install and restart");
      } finally {
        await invoke("fixture_peer", { start: false });
      }
      await report("blocked");
    }

    await invoke("project_save_document", {
      input: { entity_id: saved.entityId, body: "Last edit", format: "markdown" },
      expectedRevision: "",
      requestId: crypto.randomUUID(),
    });
    await click(".transfer button", "Install and restart");
    await see(".dialog-message", "close the open project");
    await report("confirmed");
    await click(".dialog-confirm", "Install and restart");
    await see(".update-status.error");
    throw Error("Installer did not restart the application");
  } catch (error) {
    await report(String(error), true);
  }
}
