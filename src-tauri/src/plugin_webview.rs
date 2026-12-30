// Plugin webview lifecycle and bounds.
use super::*;

pub(super) fn open_plugin_webview(
    app: &tauri::AppHandle,
    plugin_id: &str,
    project_id: &str,
    host: &PluginHost,
    view_id: Option<&str>,
) -> Result<(), String> {
    let entry = host
        .runtime_entry(project_id, plugin_id)
        .ok_or_else(|| "plugin is not installed".to_string())?;
    if entry.manifest.kind != daena_plugin_api::PluginKind::Sandboxed {
        return Err("only sandboxed plugins have UI webviews".into());
    }
    if host.lifecycle.state(project_id, plugin_id).state != daena_plugin_api::LifecycleState::Active
    {
        return Err("plugin is not active".into());
    }
    let policy =
        webview_policy(&entry.manifest).ok_or_else(|| "plugin has no UI entrypoint".to_string())?;
    validate_plugin_view(&entry.manifest, view_id)?;
    let host_surface = host_surface_for_view(&entry.manifest, view_id);
    if let Some(window) = app.get_webview_window(&policy.label) {
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())?;
        return Ok(());
    }
    let mut url = format!("{}?project={}", policy.url, percent_encode(project_id));
    append_host_surface_query(&mut url, host_surface);
    if let Some(view_id) = view_id {
        url.push_str("&view=");
        url.push_str(&percent_encode(view_id));
    }
    let title = PLUGIN_TITLES
        .lock()
        .ok()
        .and_then(|titles| {
            titles
                .get(plugin_id)
                .filter(|text| text.source == entry.manifest.name)
                .map(|text| text.title.clone())
        })
        .unwrap_or_else(|| entry.manifest.name.clone());
    let document_origin = plugin_document_origin(&policy.origin, cfg!(windows));
    tauri::WebviewWindowBuilder::new(
        app,
        policy.label,
        tauri::WebviewUrl::External(
            url.parse()
                .map_err(|error| format!("invalid plugin URL: {error}"))?,
        ),
    )
    .use_https_scheme(true)
    .initialization_script(plugin_webview_init_script(
        host.translations_for(&entry.manifest),
    ))
    .on_navigation(move |url| plugin_navigation_allowed(url, &document_origin))
    .on_page_load(|window, payload| {
        if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
            let _ = window.eval(plugin_language_script());
        }
    })
    .title(title)
    .inner_size(980.0, 720.0)
    .visible(true)
    .build()
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub(super) fn host_surface_for_view<'a>(
    manifest: &'a PluginManifest,
    view_id: Option<&str>,
) -> Option<(&'a str, u32)> {
    let view = view_id
        .and_then(|id| manifest.views.iter().find(|view| view.id == id))
        .or_else(|| manifest.views.first())?;
    match &view.renderer {
        daena_plugin_api::ViewRenderer::HostSurface { id, major } => Some((id.as_str(), *major)),
        _ => None,
    }
}

pub(super) fn append_host_surface_query(url: &mut String, host_surface: Option<(&str, u32)>) {
    let Some((id, major)) = host_surface else {
        return;
    };
    url.push_str("&hostSurface=");
    url.push_str(&percent_encode(id));
    url.push_str("&hostSurfaceMajor=");
    url.push_str(&major.to_string());
}

fn close_plugin_surface(app: &tauri::AppHandle, label: &str) -> tauri::Result<()> {
    // Closing just the webview of a detached window leaves the native window's label occupied.
    if let Some(window) = app.get_window(label) {
        window.close()?;
    } else if let Some(webview) = app.get_webview(label) {
        webview.close()?;
    }
    Ok(())
}

pub(super) fn close_plugin_webview(app: &tauri::AppHandle, plugin_id: &str) {
    // Bare external window, plus every embedded instance label of this plugin.
    // Cancel each origin before its webview goes away. Sessions are not
    // revoked here; lookup includes revoked ids. Another instance's origin
    // is a different label, so its requests stay.
    let mut labels = app
        .webviews()
        .into_keys()
        .filter(|label| label_belongs_to_plugin(label, plugin_id))
        .collect::<Vec<_>>();
    let bare = plugin_window_label(plugin_id);
    if !labels.iter().any(|label| label == &bare) {
        labels.push(bare);
    }
    for label in &labels {
        cancel_plugin_webview_ai(app, label);
    }
    for label in &labels {
        if let Ok(mut states) = embedded_webview_states().lock() {
            states.remove(label);
        }
        let _ = close_plugin_surface(app, label);
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PluginWebviewBounds {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    #[serde(rename = "viewportWidth")]
    pub(super) viewport_width: f64,
    #[serde(rename = "viewportHeight")]
    pub(super) viewport_height: f64,
}

#[derive(Debug, Clone)]
pub(super) struct EmbeddedPluginWebviewState {
    pub(super) bounds: PluginWebviewBounds,
    pub(super) ready: bool,
    /// What the document was loaded with (see `embedded_mount_key`). A mount
    /// with `reuse` adopts the live webview only when this equals the new key.
    pub(super) mount_key: String,
    /// The shell hid this webview (overlay or suspend). A document that
    /// finishes loading while it is set stays hidden instead of popping up
    /// over whatever the shell shows now.
    pub(super) hidden: bool,
    pub(super) focused: bool,
    // Clicks are ordered against the shortcut itself. A passive focus/blur
    // report may also predate the actual native responder change.
    pub(super) focus_after: u64,
    pub(super) responder_at: u64,
    pub(super) focus_token: uuid::Uuid,
}

/// One embedded plugin instance, as the shell names it in `retain`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct WebviewInstanceRef {
    pub(super) plugin_id: String,
    pub(super) instance_id: String,
}

/// What `plugin_mount_webview` did, as the shell sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum MountOutcome {
    /// The live webview was adopted with new bounds and its document untouched.
    Reused,
    /// A new webview was created (any previous one with this label closed).
    Created,
}

/// Everything that is read once, when the document loads: the plugin, the view
/// and every mount param. A JSON array, so no value can run into its
/// neighbour and `None` differs from an empty string.
pub(super) fn embedded_mount_key(
    plugin_id: &str,
    view_id: Option<&str>,
    map_entity_id: Option<&str>,
    link_id: Option<&str>,
    entity_id: Option<&str>,
    module_state: Option<&str>,
) -> String {
    serde_json::json!([
        plugin_id,
        view_id,
        map_entity_id,
        link_id,
        entity_id,
        module_state
    ])
    .to_string()
}

/// A mount adopts the live webview only when the caller asked for reuse and the
/// stored key (None when the label has no state) equals the new one.
pub(super) fn mount_should_reuse(reuse: bool, stored_key: Option<&str>, new_key: &str) -> bool {
    reuse && stored_key == Some(new_key)
}

/// Turns the shell's `retain` list into labels. An instance the host would
/// not accept in a label is an error: the whole mount is refused, not skipped.
pub(super) fn retain_labels(retain: &[WebviewInstanceRef]) -> Result<BTreeSet<String>, String> {
    retain
        .iter()
        .map(|item| plugin_instance_label(&item.plugin_id, &item.instance_id))
        .collect()
}

pub(super) fn mount_retention(
    retain: &[WebviewInstanceRef],
    label: &str,
) -> Result<BTreeSet<String>, String> {
    let mut kept = retain_labels(retain)?;
    kept.insert(label.to_owned());
    if kept.len() > 5 {
        return Err("at most five embedded webviews can be retained".into());
    }
    Ok(kept)
}

/// The embedded labels a mount closes: every `plugin:` webview that is not the
/// one being mounted, not retained, and not an external bare window
/// (`is_window`). The mounting label is never in the result.
pub(super) fn embedded_labels_to_close(
    existing: &[(String, bool)],
    mounting: &str,
    retain: &BTreeSet<String>,
) -> Vec<String> {
    existing
        .iter()
        .filter(|(label, is_window)| {
            label.starts_with("plugin:")
                && !is_window
                && label != mounting
                && !retain.contains(label)
        })
        .map(|(label, _)| label.clone())
        .collect()
}

pub(super) fn embedded_webview_states(
) -> &'static Mutex<BTreeMap<String, EmbeddedPluginWebviewState>> {
    static STATES: OnceLock<Mutex<BTreeMap<String, EmbeddedPluginWebviewState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(BTreeMap::new()))
}

impl PluginWebviewBounds {
    pub(super) fn validate(&self) -> Result<(), String> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
            || !self.viewport_width.is_finite()
            || !self.viewport_height.is_finite()
            || self.x < 0.0
            || self.y < 0.0
            || !(1.0..=10_000.0).contains(&self.width)
            || !(1.0..=10_000.0).contains(&self.height)
            || !(1.0..=10_000.0).contains(&self.viewport_width)
            || !(1.0..=10_000.0).contains(&self.viewport_height)
        {
            return Err("plugin webview bounds are invalid".into());
        }
        Ok(())
    }
}

/// Maps a rectangle measured in the main webview's CSS viewport onto the
/// window's content view. The width ratio is the page zoom. Any height the
/// content view has beyond the zoomed viewport is a top inset, not zoom: on
/// macOS in windowed mode the main webview spans the title bar and WebKit
/// starts the page below it (content view 869pt tall, viewport 837pt).
pub(super) fn scale_plugin_bounds(
    bounds: PluginWebviewBounds,
    native_viewport_width: f64,
    native_viewport_height: f64,
) -> PluginWebviewBounds {
    let zoom = native_viewport_width / bounds.viewport_width;
    let top_inset = (native_viewport_height - bounds.viewport_height * zoom).max(0.0);
    PluginWebviewBounds {
        x: bounds.x * zoom,
        y: top_inset + bounds.y * zoom,
        width: bounds.width * zoom,
        height: bounds.height * zoom,
        viewport_width: native_viewport_width,
        viewport_height: native_viewport_height,
    }
}

pub(super) fn native_plugin_bounds(
    app: &tauri::AppHandle,
    bounds: PluginWebviewBounds,
) -> Result<PluginWebviewBounds, String> {
    bounds.validate()?;
    let main = app
        .get_window("main")
        .ok_or_else(|| "main window is not available".to_string())?;
    let scale_factor = main.scale_factor().map_err(|error| error.to_string())?;
    let native_size = main
        .inner_size()
        .map_err(|error| error.to_string())?
        .to_logical::<f64>(scale_factor);
    // `add_child` attaches the plugin webview to the main window's content
    // view, so the bounds are converted into content-view space here; see
    // `scale_plugin_bounds` for the title-bar inset WebKit applies to the page.
    let native_bounds = scale_plugin_bounds(bounds, native_size.width, native_size.height);
    native_bounds.validate()?;
    Ok(native_bounds)
}

/// Largest mount-time `state` JSON the shell may hand a plugin webview.
pub(super) const MAX_MODULE_STATE_BYTES: usize = 4096;

/// Largest shell-to-plugin message `plugin_webview_post` will dispatch.
pub(super) const MAX_HOST_MESSAGE_BYTES: usize = 64 * 1024;

pub(super) fn validate_module_state(module_state: &str) -> Result<(), String> {
    if module_state.len() > MAX_MODULE_STATE_BYTES {
        return Err(format!(
            "plugin module state exceeds {MAX_MODULE_STATE_BYTES} bytes"
        ));
    }
    serde_json::from_str::<serde_json::Value>(module_state)
        .map(|_| ())
        .map_err(|error| format!("plugin module state is not valid JSON: {error}"))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plugin_webview_url(
    policy: &daena_plugin_host::PluginWebviewPolicy,
    project_id: &str,
    view_id: Option<&str>,
    host_surface: Option<(&str, u32)>,
    map_entity_id: Option<&str>,
    link_id: Option<&str>,
    entity_id: Option<&str>,
    module_state: Option<&str>,
    bounds: PluginWebviewBounds,
) -> Result<tauri::WebviewUrl, String> {
    let mut url = format!(
        "{}?project={}&width={}&height={}",
        policy.url,
        percent_encode(project_id),
        bounds.width,
        bounds.height
    );
    append_host_surface_query(&mut url, host_surface);
    if let Some(view_id) = view_id {
        url.push_str("&view=");
        url.push_str(&percent_encode(view_id));
    }
    if let Some(map_entity_id) = map_entity_id {
        url.push_str("&mapEntityId=");
        url.push_str(&percent_encode(map_entity_id));
    }
    if let Some(link_id) = link_id {
        url.push_str("&linkId=");
        url.push_str(&percent_encode(link_id));
    }
    if let Some(entity_id) = entity_id {
        url.push_str("&entityId=");
        url.push_str(&percent_encode(entity_id));
    }
    if let Some(module_state) = module_state {
        validate_module_state(module_state)?;
        url.push_str("&state=");
        url.push_str(&percent_encode(module_state));
    }
    Ok(tauri::WebviewUrl::External(
        url.parse()
            .map_err(|error| format!("invalid plugin URL: {error}"))?,
    ))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) async fn plugin_mount_webview(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    plugin_id: String,
    instance_id: String,
    view_id: Option<String>,
    map_entity_id: Option<String>,
    link_id: Option<String>,
    entity_id: Option<String>,
    module_state: Option<String>,
    bounds: PluginWebviewBounds,
    reuse: bool,
    retain: Vec<WebviewInstanceRef>,
) -> Result<MountOutcome, String> {
    let label = plugin_instance_label(&plugin_id, &instance_id)?;
    let retained = mount_retention(&retain, &label)?;
    let bounds = native_plugin_bounds(&app, bounds)?;
    let project_id = current_info(state.inner())?
        .map(|info| info.root)
        .ok_or_else(|| "project is not open".to_string())?;
    let (policy, url, init_script) = {
        let host = plugins
            .lock()
            .map_err(|_| "plugin host lock poisoned".to_string())?;
        let entry = host
            .runtime_entry(&project_id, &plugin_id)
            .ok_or_else(|| "plugin is not installed".to_string())?;
        if entry.manifest.kind != daena_plugin_api::PluginKind::Sandboxed {
            return Err("only sandboxed plugins have UI webviews".into());
        }
        if host.lifecycle.state(&project_id, &plugin_id).state
            != daena_plugin_api::LifecycleState::Active
        {
            return Err("plugin is not active".into());
        }
        let policy = webview_policy(&entry.manifest)
            .ok_or_else(|| "plugin has no UI entrypoint".to_string())?;
        validate_plugin_view(&entry.manifest, view_id.as_deref())?;
        let host_surface = host_surface_for_view(&entry.manifest, view_id.as_deref());
        let url = plugin_webview_url(
            &policy,
            &project_id,
            view_id.as_deref(),
            host_surface,
            map_entity_id.as_deref(),
            link_id.as_deref(),
            entity_id.as_deref(),
            module_state.as_deref(),
            bounds,
        )?;
        (
            policy,
            url,
            plugin_webview_init_script(host.translations_for(&entry.manifest)),
        )
    };
    let mount_key = embedded_mount_key(
        &plugin_id,
        view_id.as_deref(),
        map_entity_id.as_deref(),
        link_id.as_deref(),
        entity_id.as_deref(),
        module_state.as_deref(),
    );

    // The shell names the instances that survive this mount (`retain`);
    // every other embedded webview closes, so nothing leaks. A closed
    // webview's session origin is its label: cancel its AI first. The
    // mounting label is never closed by this loop, and a legacy external
    // plugin window is left alone.
    let existing = app
        .webviews()
        .into_keys()
        .map(|existing_label| {
            let is_window = app.get_webview_window(&existing_label).is_some();
            (existing_label, is_window)
        })
        .collect::<Vec<_>>();
    for other_label in embedded_labels_to_close(&existing, &label, &retained) {
        cancel_plugin_webview_ai(&app, &other_label);
        if let Ok(mut states) = embedded_webview_states().lock() {
            states.remove(&other_label);
        }
        if let Some(webview) = app.get_webview(&other_label) {
            let _ = webview.close();
        }
    }

    // Reuse adopts a live webview whose document was loaded with exactly
    // these params. Query params are read only at document load, so any other
    // mount recreates the webview: keeping it would keep the previous source
    // (for example the old mapEntityId) and never load the requested entity.
    if app.get_webview_window(&label).is_none() {
        if let Some(webview) = app.get_webview(&label) {
            let adopted = {
                let mut states = embedded_webview_states()
                    .lock()
                    .map_err(|_| "embedded webview state lock poisoned".to_string())?;
                match states.get_mut(&label) {
                    Some(state)
                        if mount_should_reuse(
                            reuse,
                            Some(state.mount_key.as_str()),
                            &mount_key,
                        ) =>
                    {
                        state.bounds = bounds;
                        state.hidden = true;
                        Some(state.ready)
                    }
                    _ => None,
                }
            };
            if let Some(ready) = adopted {
                // A document that is still loading is positioned and shown by
                // its page-load handler, using the bounds stored above.
                if ready {
                    webview
                        .set_position(tauri::LogicalPosition::new(bounds.x, bounds.y))
                        .map_err(|error| error.to_string())?;
                    webview
                        .set_size(tauri::LogicalSize::new(bounds.width, bounds.height))
                        .map_err(|error| error.to_string())?;
                    webview.hide().map_err(|error| error.to_string())?;
                }
                return Ok(MountOutcome::Reused);
            }
        }
    }
    if let Some(window) = app.get_webview_window(&label) {
        window.close().map_err(|error| error.to_string())?;
    }
    if let Some(webview) = app.get_webview(&label) {
        cancel_plugin_webview_ai(&app, &label);
        if let Ok(mut states) = embedded_webview_states().lock() {
            states.remove(&label);
        }
        webview.close().map_err(|error| error.to_string())?;
    }

    let document_origin = plugin_document_origin(&policy.origin, cfg!(windows));
    let main = app
        .get_window("main")
        .ok_or_else(|| "main window is not available".to_string())?;
    let focus_token = uuid::Uuid::new_v4();
    let builder = tauri::WebviewBuilder::new(label.clone(), url)
        .focused(false)
        .initialization_script(embedded_focus_script(focus_token))
        .use_https_scheme(true)
        .initialization_script(init_script)
        .on_navigation(move |url| plugin_navigation_allowed(url, &document_origin))
        .on_page_load(move |webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let loaded = embedded_webview_states()
                    .lock()
                    .ok()
                    .and_then(|mut states| {
                        let state = states.get_mut(webview.label())?;
                        if state.focus_token != focus_token {
                            return None;
                        }
                        state.ready = true;
                        Some((state.bounds, state.hidden))
                    });
                if let Some((bounds, hidden)) = loaded {
                    let _ = webview.eval(plugin_language_script());
                    let _ = webview.set_position(tauri::LogicalPosition::new(bounds.x, bounds.y));
                    let _ = webview.set_size(tauri::LogicalSize::new(bounds.width, bounds.height));
                    if !hidden {
                        let _ = show_embedded_webview(&webview);
                    } else {
                        let _ = webview.hide();
                    }
                }
            }
        });
    // Keep the child effectively invisible until its first document has
    // painted. Showing a newly-created native webview at its final bounds can
    // expose its platform background for a frame, which appears as a flash.
    {
        let mut states = embedded_webview_states()
            .lock()
            .map_err(|_| "embedded webview state lock poisoned".to_string())?;
        states.insert(
            label.clone(),
            EmbeddedPluginWebviewState {
                bounds,
                ready: false,
                mount_key,
                hidden: true,
                focused: false,
                focus_after: 0,
                responder_at: 0,
                focus_token,
            },
        );
    }
    if let Err(error) = main.add_child(
        builder,
        tauri::LogicalPosition::new(0.0, 0.0),
        tauri::LogicalSize::new(1.0, 1.0),
    ) {
        if let Ok(mut states) = embedded_webview_states().lock() {
            states.remove(&label);
        }
        return Err(error.to_string());
    }
    Ok(MountOutcome::Created)
}

#[tauri::command]
pub(super) async fn plugin_resize_webview(
    app: tauri::AppHandle,
    bounds: PluginWebviewBounds,
    plugin_id: String,
    instance_id: String,
) -> Result<(), String> {
    let bounds = native_plugin_bounds(&app, bounds)?;
    let label = plugin_instance_label(&plugin_id, &instance_id)?;
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| "embedded plugin webview is not mounted".to_string())?;
    let ready = embedded_webview_states()
        .lock()
        .map(|mut states| {
            let Some(state) = states.get_mut(&label) else {
                return false;
            };
            state.bounds = bounds;
            state.ready
        })
        .map_err(|_| "embedded webview state lock poisoned".to_string())?;
    if !ready {
        return Ok(());
    }
    webview
        .set_position(tauri::LogicalPosition::new(bounds.x, bounds.y))
        .map_err(|error| error.to_string())?;
    webview
        .set_size(tauri::LogicalSize::new(bounds.width, bounds.height))
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub(super) fn plugin_unmount_webview(
    app: tauri::AppHandle,
    plugin_id: String,
    instance_id: String,
) -> Result<(), String> {
    let label = plugin_instance_label(&plugin_id, &instance_id)?;
    // Teardown used to call `close_plugin_webview`, which cancelled this
    // origin. Cancel only this instance so a newer instance of the same
    // plugin, mounted in the meantime, keeps its requests.
    cancel_plugin_webview_ai(&app, &label);
    if let Ok(mut states) = embedded_webview_states().lock() {
        states.remove(&label);
    }
    if let Some(webview) = app.get_webview(&label) {
        // Embedded children are not windows. A bare external window shares
        // no instance label, so this close cannot reach it.
        if app.get_webview_window(&label).is_none() {
            webview.close().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Builds the script that delivers one shell message to a plugin webview.
/// The message is serialised with serde_json so no user text is spliced into
/// JS source as raw code.
pub(super) fn host_message_script(message: &serde_json::Value) -> Result<String, String> {
    let json = serde_json::to_string(message).map_err(|error| error.to_string())?;
    if json.len() > MAX_HOST_MESSAGE_BYTES {
        return Err("plugin host message exceeds 64 KiB".into());
    }
    Ok(format!(
        "try {{ window.dispatchEvent(new CustomEvent(\"daena:host-message\", {{ detail: {json} }})); }} catch (error) {{ console.error(\"daena:host-message dispatch failed\", error); }}"
    ))
}

#[tauri::command]
pub(super) fn plugin_webview_post(
    app: tauri::AppHandle,
    plugin_id: String,
    instance_id: String,
    message: serde_json::Value,
) -> Result<(), String> {
    let script = host_message_script(&message)?;
    let label = plugin_instance_label(&plugin_id, &instance_id)?;
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| "embedded plugin webview is not mounted".to_string())?;
    webview.eval(&script).map_err(|error| error.to_string())
}

// A child can finish loading after its visibility command has returned.
// Notify the shell only once the native reveal actually succeeds.
fn show_embedded_webview(webview: &tauri::Webview) -> tauri::Result<()> {
    if let Err(error) = webview.show() {
        // Do not let a queued focus operation mistake a failed reveal for
        // a visible child while the attachment is waiting to retry.
        if let Ok(mut states) = embedded_webview_states().lock() {
            if let Some(state) = states.get_mut(webview.label()) {
                state.hidden = true;
            }
        }
        return Err(error);
    }
    if let Some((plugin_id, instance_id)) = parse_plugin_instance_label(webview.label()) {
        let _ = webview.app_handle().emit_to(
            "main",
            "plugin-webview-shown",
            serde_json::json!({"pluginId": plugin_id, "instanceId": instance_id}),
        );
    }
    Ok(())
}

pub(super) fn group_focus_current(
    states: &BTreeMap<String, EmbeddedPluginWebviewState>,
    requested_at: u64,
) -> bool {
    states
        .values()
        .all(|state| state.focus_after <= requested_at)
}

pub(super) fn record_group_focus(
    states: &mut BTreeMap<String, EmbeddedPluginWebviewState>,
    label: &str,
    requested_at: u64,
    applied_at: u64,
) {
    if !group_focus_current(states, requested_at) {
        return;
    }
    for (key, state) in states {
        state.focus_after = requested_at;
        state.responder_at = applied_at;
        state.focused = key == label;
    }
}

/// Group shortcuts must move the native first responder too. A folded or
/// loading child cannot take focus until its visibility operation completes.
#[tauri::command]
pub(super) fn focus_tab_group(
    webview: tauri::Webview,
    target: Option<WebviewInstanceRef>,
    requested_at: u64,
) -> Result<bool, String> {
    if webview.label() != "main" {
        return Err("only the shell can focus a tab group".into());
    }
    let child = if let Some(target) = target {
        let label = plugin_instance_label(&target.plugin_id, &target.instance_id)?;
        let visible = embedded_webview_states()
            .lock()
            .map_err(|_| "embedded webview state lock poisoned".to_string())?
            .get(&label)
            .is_some_and(|state| state.ready && !state.hidden);
        if visible {
            webview.app_handle().get_webview(&label)
        } else {
            None
        }
    } else {
        None
    };
    // A pointer event can overtake this IPC. Check at dispatch, before
    // changing first responder, and never hold the state lock across AppKit.
    {
        let states = embedded_webview_states()
            .lock()
            .map_err(|_| "embedded webview state lock poisoned".to_string())?;
        if !group_focus_current(&states, requested_at) {
            return Ok(false);
        }
    }
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let responder = child.as_ref().unwrap_or(&webview);
    responder.set_focus().map_err(|error| error.to_string())?;
    let mut states = embedded_webview_states()
        .lock()
        .map_err(|_| "embedded webview state lock poisoned".to_string())?;
    record_group_focus(&mut states, responder.label(), requested_at, at);
    Ok(child.is_some())
}

/// Hides or shows the embedded plugin webview so shell overlays can cover it.
/// A webview that is not mounted is not an error.
#[tauri::command]
pub(super) fn plugin_set_webview_visible(
    app: tauri::AppHandle,
    plugin_id: String,
    instance_id: String,
    visible: bool,
) -> Result<(), String> {
    let label = plugin_instance_label(&plugin_id, &instance_id)?;
    let Some(webview) = app.get_webview(&label) else {
        return Ok(());
    };
    if visible {
        let ready = embedded_webview_states()
            .lock()
            .map_err(|_| "embedded webview state lock poisoned".to_string())?
            .get_mut(&label)
            .is_some_and(|state| {
                state.hidden = false;
                state.ready
            });
        if !ready {
            return Ok(());
        }
        show_embedded_webview(&webview)
    } else {
        hide_embedded_webview(&app, &webview)
    }
    .map_err(|error| error.to_string())
}

/// Child events never bubble into the shell. Capture trusted events before plugin code runs.
/// The closure can report only focus, never a plugin id, tab id or command.
fn embedded_focus_script(token: uuid::Uuid) -> String {
    format!(
        r#"(() => {{
        if (window !== window.top) return;
        const send = window.fetch.bind(window);
        const now = Date.now.bind(Date);
        const report = event => {{
            if (!event.isTrusted) return;
            send("/__focus", {{method:"POST", body:"{token}:" + now() + ":" + event.type}}).catch(() => {{}});
        }};
        window.addEventListener("pointerdown", report, true);
        window.addEventListener("focus", report);
        window.addEventListener("blur", report);
    }})();"#
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum EmbeddedFocusEvent {
    PointerDown,
    Focus,
    Blur,
}

pub(super) fn record_embedded_focus(
    states: &mut BTreeMap<String, EmbeddedPluginWebviewState>,
    label: &str,
    body: &[u8],
) -> Option<(EmbeddedFocusEvent, u64)> {
    let (token, report) = std::str::from_utf8(body).ok()?.split_once(':')?;
    let (sent_at, value) = report.split_once(':')?;
    let sent_at = sent_at.parse().ok()?;
    let state = states.get(label)?;
    if state.hidden
        || sent_at <= state.focus_after
        || state.focus_token != uuid::Uuid::parse_str(token).ok()?
    {
        return None;
    }
    let event = match value {
        "pointerdown" => EmbeddedFocusEvent::PointerDown,
        "focus" => EmbeddedFocusEvent::Focus,
        "blur" => EmbeddedFocusEvent::Blur,
        _ => return None,
    };
    if event != EmbeddedFocusEvent::PointerDown && sent_at <= state.responder_at {
        return None;
    }
    if event == EmbeddedFocusEvent::Blur {
        states.get_mut(label)?.focused = false;
    } else {
        for (key, state) in states {
            if event == EmbeddedFocusEvent::PointerDown {
                state.focus_after = sent_at;
            }
            state.focused = key == label;
        }
    }
    Some((event, sent_at))
}

pub(super) fn embedded_focus_changed(label: &str, body: &[u8]) {
    let Some((plugin_id, instance_id)) = parse_plugin_instance_label(label) else {
        return;
    };
    let event = embedded_webview_states()
        .lock()
        .ok()
        .and_then(|mut states| {
            let (kind, sent_at) = record_embedded_focus(&mut states, label, body)?;
            let overtaken = kind == EmbeddedFocusEvent::PointerDown
                && sent_at <= states.get(label)?.responder_at;
            Some((kind, sent_at, overtaken))
        });
    if let Some((kind, sent_at, overtaken)) = event {
        if let Some(app) = APP_HANDLE.get() {
            // A click can precede the native set_focus call while its report
            // arrives afterwards. Repair the actual responder as well as the
            // flags, provided no newer action or hide has superseded it.
            if overtaken {
                let label = label.to_owned();
                let _ = app.run_on_main_thread(move || {
                    let current = embedded_webview_states().lock().ok().is_some_and(|states| {
                        states.get(&label).is_some_and(|state| {
                            state.focus_after == sent_at && state.ready && !state.hidden
                        })
                    });
                    if current {
                        if let Some(child) = app.get_webview(&label) {
                            let _ = child.set_focus();
                        }
                    }
                });
            }
            let _ = app.emit_to(
                "main",
                "plugin-webview-focus",
                serde_json::json!({
                    "pluginId": plugin_id, "instanceId": instance_id, "kind": kind, "sentAt": sent_at
                }),
            );
        }
    }
}

/// Only the child losing keyboard focus needs a new first responder.
fn hide_embedded_webview(app: &tauri::AppHandle, webview: &tauri::Webview) -> tauri::Result<()> {
    let focused = embedded_webview_states()
        .lock()
        .ok()
        .is_some_and(|mut states| {
            states.get_mut(webview.label()).is_some_and(|state| {
                state.hidden = true;
                std::mem::take(&mut state.focused)
            })
        });
    if focused {
        if let Some(main) = app.get_webview("main") {
            let _ = main.set_focus();
        }
    }
    webview.hide()
}

// Writing retains the editor and review dialog across tab switches. Closing or
// evicting the instance still cancels its requests through session teardown.
pub(super) fn cancel_ai_on_suspend(plugin_id: &str) -> bool {
    plugin_id != "daena.writing"
}

#[tauri::command]
pub(super) fn plugin_suspend_webview(
    app: tauri::AppHandle,
    plugin_id: String,
    instance_id: String,
) -> Result<(), String> {
    let label = plugin_instance_label(&plugin_id, &instance_id)?;
    let Some(webview) = app.get_webview(&label) else {
        return Ok(());
    };
    if cancel_ai_on_suspend(&plugin_id) {
        cancel_plugin_webview_ai(&app, &label);
    }
    hide_embedded_webview(&app, &webview).map_err(|error| error.to_string())
}

pub(super) fn validate_plugin_view(
    manifest: &PluginManifest,
    view_id: Option<&str>,
) -> Result<(), String> {
    let Some(view_id) = view_id else {
        return Ok(());
    };
    if manifest.views.iter().any(|view| view.id == view_id) {
        Ok(())
    } else {
        Err(format!("plugin view is not declared: {view_id}"))
    }
}

#[tauri::command]
pub(super) fn plugin_open_webview(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    plugin_id: String,
    view_id: Option<String>,
) -> Result<(), String> {
    let project_id = current_info(state.inner())?
        .map(|info| info.root)
        .ok_or_else(|| "project is not open".to_string())?;
    let host = plugins
        .lock()
        .map_err(|_| "plugin host lock poisoned".to_string())?;
    open_plugin_webview(&app, &plugin_id, &project_id, &host, view_id.as_deref())
}

#[tauri::command]
pub(super) async fn plugin_host_view_data(
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    plugin_id: String,
    view_id: String,
    selected_entity_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let project_id = current_info(state.inner())?
        .map(|info| info.root)
        .ok_or_else(|| "project is not open".to_string())?;
    let view = plugins
        .lock()
        .map_err(|_| "plugin host lock poisoned".to_string())?
        .host_view(&project_id, &plugin_id, &view_id)
        .map_err(|error| error.to_string())?;

    with_core(state, move |core| {
        let project = core.project(trusted_shell())?;
        let all_entities = project.list_entities()?;
        let mut lists = serde_json::Map::new();
        let mut list_entity_types = BTreeMap::new();
        for component in &view.components {
            if let ViewComponent::EntityList {
                id,
                entity_type,
                limit,
                ..
            } = component
            {
                let entities = all_entities
                    .iter()
                    .filter(|entity| {
                        !entity.deleted
                            && entity.entity_type.as_deref() == Some(entity_type.as_str())
                    })
                    .take(*limit as usize)
                    .cloned()
                    .collect::<Vec<_>>();
                lists.insert(
                    id.clone(),
                    serde_json::to_value(entities)
                        .map_err(|error| CoreError::Validation(error.to_string()))?,
                );
                list_entity_types.insert(id.clone(), entity_type.clone());
            }
        }

        let selected = selected_entity_id.as_deref().and_then(|id| {
            all_entities.iter().find(|entity| {
                !entity.deleted
                    && entity.id == id
                    && entity.entity_type.as_ref().is_some_and(|entity_type| {
                        list_entity_types
                            .values()
                            .any(|listed| listed == entity_type)
                    })
            })
        });
        let selected_id = selected.map(|entity| entity.id.as_str());
        let mut fields = serde_json::Map::new();
        if let Some(selected_id) = selected_id {
            for component in &view.components {
                if let ViewComponent::FieldForm {
                    source,
                    namespace,
                    fields: requested_fields,
                    ..
                } = component
                {
                    let Some(source_type) = list_entity_types.get(source) else {
                        continue;
                    };
                    let Some(selected_entity) = selected else {
                        continue;
                    };
                    if selected_entity.entity_type.as_deref() != Some(source_type.as_str()) {
                        continue;
                    }
                    for field in project.list_fields(selected_id.to_string())? {
                        if field.namespace == *namespace && requested_fields.contains(&field.key) {
                            fields.insert(field.key, field.value);
                        }
                    }
                }
            }
        }

        Ok(serde_json::json!({
            "lists": lists,
            "selected": selected,
            "fields": fields,
        }))
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(super) async fn plugin_host_view_set_field(
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    plugin_id: String,
    view_id: String,
    component_id: String,
    entity_id: String,
    key: String,
    value: serde_json::Value,
) -> Result<(), String> {
    let project_id = current_info(state.inner())?
        .map(|info| info.root)
        .ok_or_else(|| "project is not open".to_string())?;
    let view = plugins
        .lock()
        .map_err(|_| "plugin host lock poisoned".to_string())?
        .host_view(&project_id, &plugin_id, &view_id)
        .map_err(|error| error.to_string())?;
    let Some(ViewComponent::FieldForm {
        source,
        namespace,
        fields,
        editable: true,
        ..
    }) = view
        .components
        .iter()
        .find(|component| component_id == component_id_of(component))
    else {
        return Err("host field form is not declared or is read-only".into());
    };
    if !fields.iter().any(|field| field == &key) {
        return Err("field is not declared by the host field form".into());
    }
    let source_type = view
        .components
        .iter()
        .find_map(|component| match component {
            ViewComponent::EntityList {
                id, entity_type, ..
            } if id == source => Some(entity_type.as_str()),
            _ => None,
        })
        .ok_or_else(|| "host field form source is invalid".to_string())?
        .to_owned();
    let namespace = namespace.clone();
    with_core(state, move |core| {
        let project = core.project(trusted_shell())?;
        let entity = project
            .list_entities()?
            .into_iter()
            .find(|entity| entity.id == entity_id && !entity.deleted);
        if entity
            .as_ref()
            .and_then(|entity| entity.entity_type.as_deref())
            != Some(source_type.as_str())
        {
            return Err(CoreError::NotFound(
                "entity is outside the host view source".into(),
            ));
        }
        project.set_field(FieldValue {
            entity_id,
            namespace,
            key,
            value,
            revision: String::new(),
        })
    })
    .await
}

#[tauri::command]
pub(super) fn plugin_host_invoke_command(
    state: tauri::State<'_, SharedCore>,
    plugins: tauri::State<'_, SharedPluginHost>,
    plugin_id: String,
    view_id: Option<String>,
    command_id: String,
    payload: Option<serde_json::Value>,
) -> Result<String, String> {
    let project_id = current_info(state.inner())?
        .map(|info| info.root)
        .ok_or_else(|| "project is not open".to_string())?;
    let payload = payload.unwrap_or_else(|| serde_json::json!({}));
    let host = plugins
        .lock()
        .map_err(|_| "plugin host lock poisoned".to_string())?;
    let action = match view_id.as_deref() {
        Some(view_id) => {
            host.invoke_command_with_payload(&project_id, &plugin_id, view_id, &command_id, payload)
        }
        None => host.invoke_broker_command(&project_id, &plugin_id, &command_id, payload),
    }
    .map_err(|error| error.to_string())?;
    Ok(match action {
        CommandAction::RefreshView => "refresh-view".into(),
    })
}

pub(super) fn component_id_of(component: &ViewComponent) -> &str {
    match component {
        ViewComponent::Heading { id, .. }
        | ViewComponent::Text { id, .. }
        | ViewComponent::EntityList { id, .. }
        | ViewComponent::EntityDetail { id, .. }
        | ViewComponent::FieldForm { id, .. }
        | ViewComponent::Button { id, .. } => id,
    }
}

#[tauri::command]
pub(super) fn plugin_close_webview(app: tauri::AppHandle, plugin_id: String) -> Result<(), String> {
    close_plugin_webview(&app, &plugin_id);
    Ok(())
}

#[tauri::command]
pub(super) fn plugin_close_all_webviews(
    app: tauri::AppHandle,
    include_detached: Option<bool>,
) -> Result<(), String> {
    let labels: Vec<String> = app
        .webviews()
        .into_keys()
        .filter(|label| {
            label.starts_with("plugin:")
                && (include_detached.unwrap_or(true) || app.get_window(label).is_none())
        })
        .collect();
    for label in &labels {
        cancel_plugin_webview_ai(&app, label);
    }
    let mut result = Ok(());
    for label in labels {
        if let Ok(mut states) = embedded_webview_states().lock() {
            states.remove(&label);
        }
        // Attempt every close while preserving the first failure for the shell.
        result = result.and(close_plugin_surface(&app, &label));
    }
    result.map_err(|error| error.to_string())
}
