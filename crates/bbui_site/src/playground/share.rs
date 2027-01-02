//! The fragment stays local to the browser. Never interpret a shared value as Rust.
use super::*;
use std::fmt::Write;

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 2);
    for byte in value.bytes() {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
fn decode(value: &str) -> Option<String> {
    if !value.is_ascii() || !value.len().is_multiple_of(2) {
        return None;
    }
    let bytes = value
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}
impl Playgrounds {
    pub(crate) fn shared_path(&self, page: &str, id: &str) -> String {
        let mut path = format!("{page}?edit={id}");
        let settings = self.settings(page, id);
        for &field in settings.fields {
            let key = field.label();
            let value = match field {
                Input(_, initial) if settings.text(key) != settings.initial(key, initial) => {
                    encode(settings.text(key))
                }
                Input(..) => continue,
                _ if settings.n(key) != field.default_number() => settings.n(key).to_string(),
                _ => continue,
            };
            let _ = write!(path, "&{}={value}", encode(key));
        }
        path
    }
    pub fn route(&mut self, raw: String) -> String {
        if self.last_route != raw {
            self.last_route.clone_from(&raw);
            self.jump = None;
            if let Some((path, data)) = raw.split_once("?edit=") {
                self.restore(path, data, true);
            } else if let Some((path, id)) = raw.split_once("?example=") {
                self.restore(path, id, false);
            }
        }
        raw.split('?').next().unwrap_or_default().into()
    }
    fn restore(&mut self, path: &str, data: &str, shared: bool) {
        let Some(route) = page(path) else { return };
        let mut parts = data.split('&');
        let Some(id) = parts.next() else { return };
        if !route.examples().any(|v| v == id) {
            return;
        };
        if shared {
            let mut values = Values::default();
            for part in parts {
                let Some((key, raw)) = part.split_once('=') else {
                    continue;
                };
                let Some(name) = decode(key) else { continue };
                let Some(field) = recipe(id).fields.iter().find(|f| f.label() == name) else {
                    continue;
                };
                if matches!(field, Input(..)) {
                    if raw.len() <= 8192
                        && let Some(text) = decode(raw)
                    {
                        values.strings.insert(name, text);
                    }
                    continue;
                }
                let Ok(n) = raw.parse::<i32>() else { continue };
                let valid = match field {
                    Range(_, min, _, max) => (*min..=*max).contains(&n),
                    Choice(_, options) => (0..options.len() as i32).contains(&n),
                    Flag(..) => matches!(n, 0 | 1),
                    Input(..) => false,
                };
                if valid {
                    values.numbers.insert(name, n);
                }
            }
            self.pages
                .entry(path.into())
                .or_default()
                .insert(id.into(), values);
        }
        self.panels.insert(format!("{path}/{id}"), Panel::default());
        self.jump = Some(format!("preview:{path}/{id}"));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_links_open_each_editor_without_closing_its_neighbors() {
        let mut demos = Playgrounds::default();
        for route in crate::catalog::PAGES {
            for id in route.examples() {
                let link = demos.shared_path(route.path, id);
                assert_eq!(demos.route(link), route.path);
                assert_eq!(
                    demos.jump.take(),
                    Some(format!("preview:{}/{id}", route.path))
                );
            }
            assert!(route.examples().all(|id| demos.open(route.path, id)));
        }
        demos.route("buttons?edit=wave".into());
        assert!(!demos.open("buttons", "wave"));
        assert!(demos.jump.is_none());
    }

    #[test]
    fn shared_text_stays_data_and_unknown_values_are_ignored() {
        let mut a = Playgrounds::default();
        let input = "A & β / {foo}";
        a.pages
            .entry("buttons".into())
            .or_default()
            .entry("buttons".into())
            .or_default()
            .strings
            .insert("Label".into(), input.into());
        let link = a.shared_path("buttons", "buttons");
        let mut b = Playgrounds::default();
        assert_eq!(b.route(link), "buttons");
        assert_eq!(b.settings("buttons", "buttons").text("Label"), input);
        b.route(format!(
            "selection?edit=selection&{}=200",
            encode("Variant")
        ));
        assert_eq!(b.settings("selection", "selection").text("Variant"), "Pill");
    }
}
