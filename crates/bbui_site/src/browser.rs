#[cfg(target_arch = "wasm32")]
mod web {
    pub fn shortcut() -> bool {
        if let Some(canvas) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("bbui"))
            && canvas.has_attribute("data-search")
        {
            let _ = canvas.remove_attribute("data-search");
            return true;
        }
        false
    }
    pub fn base() -> String {
        web_sys::window()
            .and_then(|w| w.location().href().ok())
            .unwrap_or_default()
            .split('#')
            .next()
            .unwrap_or_default()
            .to_owned()
    }
    pub fn route() -> String {
        web_sys::window()
            .and_then(|w| w.location().hash().ok())
            .unwrap_or_default()
            .trim_start_matches("#/")
            .to_owned()
    }
    pub fn go(path: &str) {
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_hash(&format!("/{path}"));
        }
    }
    pub fn title(name: &str) {
        if let Some(d) = web_sys::window().and_then(|w| w.document()) {
            d.set_title(&format!("{name} · BBUI"));
        }
    }
    pub fn open(url: &str) {
        if let Some(w) = web_sys::window() {
            let _ = w.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer");
        }
    }
    pub fn theme(value: Option<bool>) -> bool {
        let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
        if let Some(store) = storage {
            if let Some(light) = value {
                let _ = store.set_item("bbui-light", &light.to_string());
            }
            return store.get_item("bbui-light").ok().flatten().as_deref() == Some("true");
        }
        false
    }
    pub fn reduced() -> bool {
        web_sys::window()
            .and_then(|w| {
                w.match_media("(prefers-reduced-motion: reduce)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|q| q.matches())
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::*;
#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    pub fn base() -> String {
        String::new()
    }
    pub fn shortcut() -> bool {
        false
    }
    pub fn route() -> String {
        String::new()
    }
    pub fn go(_: &str) {}
    pub fn title(_: &str) {}
    pub fn open(_: &str) {}

    pub fn theme(_: Option<bool>) -> bool {
        false
    }
    pub fn reduced() -> bool {
        false
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use desktop::*;
