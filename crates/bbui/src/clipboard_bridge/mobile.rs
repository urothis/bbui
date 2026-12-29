//! Plain text adapters for targets without Bevy's system clipboard backend.
#[cfg(target_os = "android")]
pub(super) fn write(text: String) -> bool {
    if let Err(error) = android_clipboard::set_text(text) {
        bevy::log::warn!("BBUI clipboard write failed: {error}");
        return false;
    }
    true
}
#[cfg(target_os = "android")]
pub(super) fn read() -> Option<String> {
    android_clipboard::get_text().ok()
}

#[cfg(target_os = "ios")]
pub(super) fn write(text: String) -> bool {
    use objc2_foundation::{NSData, NSString};
    objc2_ui_kit::UIPasteboard::generalPasteboard().setData_forPasteboardType(
        &NSData::with_bytes(text.as_bytes()),
        &NSString::from_str("public.utf8-plain-text"),
    );
    true
}
#[cfg(target_os = "ios")]
pub(super) fn read() -> Option<String> {
    let data = objc2_ui_kit::UIPasteboard::generalPasteboard().dataForPasteboardType(
        &objc2_foundation::NSString::from_str("public.utf8-plain-text"),
    )?;
    String::from_utf8(data.to_vec()).ok()
}
