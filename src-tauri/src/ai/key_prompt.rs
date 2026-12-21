//! Called on the desktop UI thread. The value never enters a webview.
#[cfg(target_os = "macos")]
pub(super) fn prompt(endpoint: &str) -> Result<Option<String>, String> {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSSecureTextField};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    let mtm = MainThreadMarker::new().ok_or("Key entry requires the main thread")?;
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str("Save API key"));
    alert.setInformativeText(&NSString::from_str(&format!(
        "Enter the key for {endpoint}. Daena will store it in Keychain."
    )));
    let field = NSSecureTextField::initWithFrame(
        NSSecureTextField::alloc(mtm),
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(350., 26.)),
    );
    alert.setAccessoryView(Some(&field));
    alert.addButtonWithTitle(&NSString::from_str("Save key"));
    alert.addButtonWithTitle(&NSString::from_str("Cancel"));
    alert.window().setInitialFirstResponder(Some(&field));
    let saved = alert.runModal() == NSAlertFirstButtonReturn;
    let result = saved.then(|| field.stringValue().to_string());
    field.setStringValue(&NSString::from_str(""));
    Ok(result)
}

#[cfg(target_os = "linux")]
pub(super) fn prompt(endpoint: &str) -> Result<Option<String>, String> {
    use gtk::{prelude::*, Dialog, DialogFlags, Entry, Label, ResponseType};
    let dialog = Dialog::with_buttons(
        Some("Save API key"),
        None::<&gtk::Window>,
        DialogFlags::MODAL,
        &[
            ("Cancel", ResponseType::Cancel),
            ("Save key", ResponseType::Accept),
        ],
    );
    let body = dialog.content_area();
    body.set_border_width(16);
    body.set_spacing(12);
    let label = Label::new(Some(&format!("Enter the API key for {endpoint}")));
    label.set_line_wrap(true);
    label.set_max_width_chars(60);
    body.add(&label);
    let input = Entry::new();
    input.set_visibility(false);
    input.set_input_purpose(gtk::InputPurpose::Password);
    input.set_activates_default(true);
    dialog.set_default_response(ResponseType::Accept);
    body.add(&input);
    dialog.show_all();
    input.grab_focus();
    let result = (dialog.run() == ResponseType::Accept).then(|| input.text().to_string());
    input.set_text("");
    dialog.close();
    Ok(result)
}

#[cfg(target_os = "windows")]
pub(super) fn prompt(endpoint: &str) -> Result<Option<String>, String> {
    use windows_sys::Win32::{
        Foundation::{ERROR_CANCELLED, ERROR_SUCCESS},
        Security::Credentials::*,
    };
    let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let title = wide("Daena · Save API key");
    let message = wide(&format!(
        "Paste the API key for {endpoint} in the password field."
    ));
    let target = wide("Daena");
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        pszCaptionText: title.as_ptr(),
        pszMessageText: message.as_ptr(),
        ..Default::default()
    };
    let mut user = [0u16; 514];
    user[..8].copy_from_slice(&wide("API key"));
    let mut value = [0u16; 257];
    // SAFETY: all UTF-16 buffers live through the synchronous call and lengths
    // include terminators. Windows must not persist a second credential.
    let status = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            target.as_ptr(),
            std::ptr::null(),
            0,
            user.as_mut_ptr(),
            user.len() as u32,
            value.as_mut_ptr(),
            value.len() as u32,
            std::ptr::null_mut(),
            CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    let result = match status {
        ERROR_SUCCESS => String::from_utf16(value.split(|c| *c == 0).next().unwrap_or_default())
            .map(Some)
            .map_err(|_| "Invalid API key".into()),
        ERROR_CANCELLED => Ok(None),
        _ => Err("Could not open Windows credential entry".into()),
    };
    value.fill(0);
    result
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub(super) fn prompt(_: &str) -> Result<Option<String>, String> {
    Err("Native key entry unavailable on this platform".into())
}
