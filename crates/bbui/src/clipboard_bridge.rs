//! Fulfill one-shot widget clipboard requests through the platform clipboard.

use bbui_core::{UiFocus, UiInputEvent, UiInputQueue};
use bbui_widgets::actions::{ClipboardRequest, ClipboardRequestQueue};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use bevy::clipboard::Clipboard;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod mobile;
use bevy::prelude::*;

#[derive(Default)]
pub struct CopyFeedback {
    pending: std::collections::HashMap<Entity, (String, f64)>,
    #[cfg(target_arch = "wasm32")]
    replies: std::sync::Arc<std::sync::Mutex<Vec<(Entity, bool)>>>,
}

pub fn process_clipboard_requests(
    time: Res<Time>,
    mut feedback: Local<CopyFeedback>,
    mut buttons: Query<&mut bbui_widgets::Button>,
    mut requests: ResMut<ClipboardRequestQueue>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))] mut clipboard: ResMut<Clipboard>,
    focus: Res<UiFocus>,
    mut input: ResMut<UiInputQueue>,
) {
    let now = time.elapsed_secs_f64();
    feedback.pending.retain(|&target, (label, expires)| {
        let Ok(mut button) = buttons.get_mut(target) else {
            return false;
        };
        if button.label != *label {
            return false;
        }
        if now >= *expires {
            button.label = "Copy".into();
            return false;
        }
        true
    });
    #[cfg(target_arch = "wasm32")]
    let replies = std::mem::take(
        &mut *feedback
            .replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    #[cfg(not(target_arch = "wasm32"))]
    let mut replies = vec![];
    for request in requests.drain() {
        match request {
            ClipboardRequest::CopyCode { target, text } => {
                #[cfg(any(target_os = "android", target_os = "ios"))]
                replies.push((target, mobile::write(text)));
                #[cfg(not(any(
                    target_arch = "wasm32",
                    target_os = "android",
                    target_os = "ios"
                )))]
                replies.push((target, clipboard.set_text(text).is_ok()));
                #[cfg(target_arch = "wasm32")]
                {
                    let replies = feedback.replies.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        let ok = if let Some(window) =
                            web_sys::window().filter(|w| w.is_secure_context())
                        {
                            wasm_bindgen_futures::JsFuture::from(
                                window.navigator().clipboard().write_text(&text),
                            )
                            .await
                            .is_ok()
                        } else {
                            false
                        };
                        replies
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push((target, ok));
                    });
                }
            }
            ClipboardRequest::Write(text) => {
                #[cfg(any(target_os = "android", target_os = "ios"))]
                mobile::write(text);
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                if let Err(error) = clipboard.set_text(text) {
                    warn!("BBUI clipboard write failed: {error}");
                }
            }
            ClipboardRequest::Read { target } => {
                let Some((&window, _)) = focus
                    .windows
                    .iter()
                    .find(|(_, state)| state.focused == Some(target))
                else {
                    continue;
                };
                #[cfg(any(target_os = "android", target_os = "ios"))]
                if let Some(text) = mobile::read().filter(|text| !text.is_empty()) {
                    input.push(UiInputEvent::Text { window, text });
                }
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                match clipboard.fetch_text().poll_result() {
                    Some(Ok(text)) if !text.is_empty() => {
                        input.push(UiInputEvent::Text { window, text })
                    }
                    Some(Err(error)) => warn!("BBUI clipboard read failed: {error}"),
                    _ => {}
                }
            }
        }
    }
    for (target, ok) in replies {
        if let Ok(mut button) = buttons.get_mut(target) {
            button.label = if ok { "Copied" } else { "Retry" }.into();
            feedback
                .pending
                .insert(target, (button.label.clone(), now + 1.6));
        }
    }
}
