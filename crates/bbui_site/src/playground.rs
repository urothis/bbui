//! Per-example settings. The same schema drives controls, defaults and Rust fragments.
use super::*;
use Field::*;
use UiLength::{Fill, Px};
use view::{N, Skin, row};

#[derive(Clone, Copy)]
enum Field {
    Range(&'static str, i32, i32, i32),
    Flag(&'static str, bool),
    Choice(&'static str, &'static [&'static str]),
    Input(&'static str, &'static str),
}
impl Field {
    fn label(self) -> &'static str {
        match self {
            Range(l, ..) | Flag(l, ..) | Choice(l, ..) | Input(l, ..) => l,
        }
    }
    fn default_number(self) -> i32 {
        match self {
            Range(_, _, v, _) => v,
            Flag(_, v) => v.into(),
            _ => 0,
        }
    }
}
mod schema;
use schema::schema;

#[derive(Default)]
pub struct Playgrounds {
    open: Option<String>,
    pages: HashMap<String, HashMap<String, Values>>,
}
#[derive(Default)]
struct Values {
    numbers: HashMap<String, i32>,
    strings: HashMap<String, String>,
}
#[derive(Clone, Copy)]
pub struct Settings<'a> {
    fields: &'static [Field],
    template: &'static str,
    values: Option<&'a Values>,
}
impl<'a> Settings<'a> {
    fn field(self, key: &str) -> Option<Field> {
        self.fields.iter().copied().find(|f| f.label() == key)
    }
    pub fn n(self, key: &str) -> i32 {
        self.values
            .and_then(|v| v.numbers.get(key))
            .copied()
            .unwrap_or_else(|| self.field(key).map_or(0, Field::default_number))
    }
    pub fn f(self, key: &str) -> f32 {
        self.n(key) as f32
    }
    pub fn yes(self, key: &str) -> bool {
        self.n(key) != 0
    }
    pub fn text(self, key: &str) -> &'a str {
        match self.field(key) {
            Some(Input(_, initial)) => self
                .values
                .and_then(|v| v.strings.get(key))
                .map_or(initial, String::as_str),
            Some(Choice(_, options)) => options[self.n(key) as usize],
            _ => "",
        }
    }
    pub fn snippet(self) -> String {
        // Substitute into the original template only. User text may itself contain braces.
        let mut out = String::new();
        for (i, part) in self.template.split('{').enumerate() {
            if i > 0 {
                if let Some((name, tail)) = part.split_once('}')
                    && let Some(field) = self.field(name)
                {
                    let value = match field {
                        Input(..) => format!("{:?}", self.text(name)),
                        Choice(..) => self.text(name).into(),
                        Flag(..) => self.yes(name).to_string(),
                        Range(..) => self.n(name).to_string(),
                    };
                    out.push_str(&value);
                    out.push_str(tail);
                    continue;
                }
                out.push('{');
            }
            out.push_str(part);
        }
        out
    }
}
impl Playgrounds {
    pub fn settings(&self, page: &str, id: &str) -> Settings<'_> {
        let (fields, template) = schema(id);
        Settings {
            fields,
            template,
            values: self.pages.get(page).and_then(|p| p.get(id)),
        }
    }
    pub fn choose(&mut self, page: &str, id: &str, label: &str, option: &str) {
        if let Some(Choice(_, options)) = self.settings(page, id).field(label)
            && let Some(index) = options.iter().position(|v| *v == option)
        {
            self.pages
                .entry(page.into())
                .or_default()
                .entry(id.into())
                .or_default()
                .numbers
                .insert(label.into(), index as i32);
        }
    }
    pub fn handle(&mut self, world: &World, event: &WidgetEvent) -> bool {
        let target = match event {
            WidgetEvent::Activated { target }
            | WidgetEvent::TextChanged { target, .. }
            | WidgetEvent::ValueChanged { target, .. }
            | WidgetEvent::NumericChanging { target, .. }
            | WidgetEvent::NumericCommitted { target, .. }
            | WidgetEvent::NumericCancelled { target, .. } => *target,
            _ => return false,
        };
        let Some((action, key)) = world
            .get::<UiKey>(target)
            .and_then(|k| k.0.strip_prefix("demo:")?.split_once(':'))
        else {
            return false;
        };
        let Some((page, rest)) = key.split_once('/') else {
            return false;
        };
        if action == "toggle" {
            self.open = (self.open.as_deref() != Some(key)).then(|| key.to_owned());
            return true;
        }
        let demos = self.pages.entry(page.into()).or_default();
        if action == "reset" {
            demos.remove(rest);
            return true;
        }
        let Some((id, label)) = rest.split_once('/') else {
            return false;
        };
        let Some(field) = schema(id).0.iter().find(|f| f.label() == label) else {
            return false;
        };
        let values = demos.entry(id.into()).or_default();
        let current = values
            .numbers
            .get(label)
            .copied()
            .unwrap_or_else(|| field.default_number());
        let next = match field {
            Input(..) => {
                let Some(text) = world.get::<TextField>(target) else {
                    return false;
                };
                if !matches!(event, WidgetEvent::TextChanged { .. }) {
                    return false;
                }
                values.strings.insert(label.into(), text.text.clone());
                return true;
            }
            Range(_, min, _, max) => {
                let Some(slider) = world.get::<Slider>(target) else {
                    return false;
                };
                (slider.value_projection().round() as i32).clamp(*min, *max)
            }
            Flag(..) if matches!(event, WidgetEvent::Activated { .. }) => 1 - current,
            Choice(_, options) if matches!(event, WidgetEvent::Activated { .. }) => {
                (current + 1) % options.len() as i32
            }
            _ => return false,
        };
        if next == current {
            return false;
        }
        values.numbers.insert(label.into(), next);
        true
    }
    pub fn controls(&self, page: &str, id: &str, c: &Skin, width: f32) -> N {
        let key = format!("{page}/{id}");
        let open = self.open.as_deref() == Some(&key);
        let mut buttons = vec![
            c.button(
                if open { "Done" } else { "Edit example" },
                &format!("demo:toggle:{key}"),
                true,
            )
            .with_height(Px(36.)),
        ];
        if open {
            buttons.push(
                c.button("Defaults", &format!("demo:reset:{key}"), false)
                    .with_style(view::style(c.fg, c.line, 14., 6.))
                    .with_height(Px(36.)),
            );
        }
        let mut panel = vec![row(buttons).with_height(Px(36.))];
        if open {
            let settings = self.settings(page, id);
            let columns = if width >= 900. {
                3
            } else if width >= 570. {
                2
            } else {
                1
            };
            // Design already has dedicated buttons alongside the artwork.
            let fields: Vec<_> = settings
                .fields
                .iter()
                .copied()
                .filter(|f| f.label() != "Design")
                .collect();
            for group in fields.chunks(columns) {
                let mut cells = vec![];
                for &field in group {
                    let label = field.label();
                    let value = settings.n(label);
                    let control = match field {
                        Range(_, min, _, max) => {
                            N::integer_slider_range("", value as f64, min as f64, max as f64, 1.)
                        }
                        Input(..) => N::text_field_with_placeholder(label, settings.text(label)),
                        Flag(..) | Choice(..) => {
                            let title = match field {
                                Flag(..) if value == 0 => "Off".into(),
                                Flag(..) => "On".into(),
                                _ => format!("{}  ›", settings.text(label)),
                            };
                            c.button(&title, "", true)
                                .with_style(view::style(
                                    if value == 0 && matches!(field, Flag(..)) {
                                        c.muted
                                    } else {
                                        c.accent
                                    },
                                    if value == 0 && matches!(field, Flag(..)) {
                                        c.line
                                    } else {
                                        c.selected
                                    },
                                    14.,
                                    6.,
                                ))
                                .with_accessible_name(format!("{label} {title}"))
                        }
                    };
                    let control = if matches!(field, Range(..) | Input(..)) {
                        control.with_accessible_name(label)
                    } else {
                        control
                    };
                    cells.push(
                        row([
                            view::text(label, 14., c.muted).with_width(Px(104.)),
                            control
                                .with_key(format!("demo:field:{key}/{label}"))
                                .with_width(Fill(1.))
                                .with_height(Px(36.)),
                        ])
                        .with_width(Fill(1.))
                        .with_height(Px(36.)),
                    );
                }
                while cells.len() < columns {
                    cells.push(N::column([]).with_width(Fill(1.)));
                }
                panel.push(row(cells).with_height(Px(36.)));
            }
            panel.push(CodeBlock::new("rust", settings.snippet()).responsive());
        }
        N::column(panel)
            .with_gap(10.)
            .with_width(Fill(1.))
            .with_key(format!("editor:{key}"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_scoped_and_user_text_is_not_a_template() {
        let mut demos = Playgrounds::default();
        let values = demos
            .pages
            .entry("buttons".into())
            .or_default()
            .entry("buttons".into())
            .or_default();
        values
            .strings
            .insert("Label".into(), r#"Press "{Increment}"#.into());
        values.numbers.insert("Increment".into(), 7);
        let snippet = demos.settings("buttons", "buttons").snippet();
        assert!(snippet.contains(r#"Press \"{Increment}"#));
        assert!(snippet.contains("count += 7;"));
        assert_eq!(demos.settings("markdown", "buttons").n("Increment"), 1);
        demos.choose("ornament", "ornament", "Design", "Circuit");
        assert!(
            demos
                .settings("ornament", "ornament")
                .snippet()
                .contains("Design::Circuit")
        );
    }
    #[test]
    fn every_route_has_an_editable_example() {
        for page in catalog::PAGES {
            let mut ids = Vec::new();
            if page.path.is_empty() {
                ids.push("selection");
            } else if let Some(id) = document::page_demo(page.path) {
                ids.push(id);
            }
            ids.extend(
                page.source
                    .split("```bbui-example\n")
                    .skip(1)
                    .filter_map(|s| s.lines().next()),
            );
            assert!(!ids.is_empty(), "Missing demo on {}", page.path);
            for id in ids {
                let demos = Playgrounds::default();
                let settings = demos.settings(page.path, id);
                assert!(settings.fields.len() >= 3, "{id}");
                let mut seen = std::collections::HashSet::new();
                for &field in settings.fields {
                    let name = field.label();
                    assert!(seen.insert(name));
                    if let Range(_, a, v, b) = field {
                        assert!(a <= v && v <= b);
                    }
                    let mut changed = Values::default();
                    match field {
                        Input(..) => {
                            changed.strings.insert(name.into(), "Alternative".into());
                        }
                        Range(_, min, initial, max) => {
                            changed
                                .numbers
                                .insert(name.into(), if initial == min { max } else { min });
                        }
                        Choice(_, options) => {
                            assert!(options.len() > 1);
                            changed.numbers.insert(name.into(), 1);
                        }
                        Flag(_, initial) => {
                            changed.numbers.insert(name.into(), i32::from(!initial));
                        }
                    }
                    let altered = Settings {
                        values: Some(&changed),
                        ..settings
                    };
                    assert_ne!(settings.snippet(), altered.snippet(), "{id} {name}");
                    let token = format!("{{{name}}}");
                    assert!(
                        settings.template.contains(&token) && !settings.snippet().contains(&token),
                        "{id} {name}"
                    );
                }
            }
        }
    }
}
