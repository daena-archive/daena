use daena_atlas::{encode::encode_canvas_sheet, request::AtlasFormat};
use tauri::{
    ipc::{InvokeBody, Request},
    AppHandle,
};
use tauri_plugin_dialog::DialogExt;

fn dimensions(orientation: &str, size: usize) -> Result<(u32, u32), String> {
    const PAGE_BYTES: usize = 3508 * 2480 * 4;
    match (orientation, size) {
        ("landscape", PAGE_BYTES) => Ok((3508, 2480)),
        ("portrait", PAGE_BYTES) => Ok((2480, 3508)),
        _ => Err("Invalid A4 canvas buffer".into()),
    }
}

// Raw RGBA keeps the preview lossless and avoids parsing documents from the webview.
// The destination comes exclusively from the native picker.
#[tauri::command(async)]
pub fn project_export_map_canvas(app: AppHandle, request: Request<'_>) -> Result<bool, String> {
    let InvokeBody::Raw(rgba) = request.body() else {
        return Err("Missing canvas pixels".into());
    };
    let header = |key: &str| {
        request
            .headers()
            .get(key)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    };
    let (width, height) = dimensions(header("x-canvas-orientation"), rgba.len())?;
    let (format, ext, label) = match header("x-canvas-format") {
        "png" => (AtlasFormat::Png, "png", "PNG image"),
        "pdf" => (AtlasFormat::Pdf, "pdf", "PDF document"),
        _ => return Err("Unsupported canvas format".into()),
    };
    let Some(file) = app
        .dialog()
        .file()
        .add_filter(label, &[ext])
        .set_file_name(format!("map-sheet.{ext}"))
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    if !path
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Choose a file ending in .{ext}"));
    }
    let bytes = encode_canvas_sheet(width, height, rgba, format).map_err(|e| e.message)?;
    crate::atlas_jobs::install_artifact(&path, &bytes[..], ext)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canvas_export_accepts_only_complete_a4_pages() {
        let bytes = 3508 * 2480 * 4;
        assert_eq!(dimensions("portrait", bytes).unwrap(), (2480, 3508));
        assert_eq!(dimensions("landscape", bytes).unwrap(), (3508, 2480));
        assert!(dimensions("portrait", bytes - 1).is_err());
        assert!(dimensions("portrait", bytes + 1).is_err());
        assert!(dimensions("", bytes).is_err());
    }
}
