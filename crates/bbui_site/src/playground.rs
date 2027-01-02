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
mod recipes;
mod share;

#[derive(Clone, Copy)]
pub(crate) struct Recipe {
    fields: &'static [Field],
    rust: &'static str,
    pub(crate) preview: fn(Settings, &Site, &Skin, f32, &str) -> Vec<N>,
}
fn recipe(id: &str) -> Recipe {
    recipes::recipe(id).unwrap_or(Recipe {
        fields: &[],
        rust: "",
        preview: |_, _, _, _, id| vec![N::label(format!("Unknown example {id}"))],
    })
}

#[derive(Default)]
pub struct Playgrounds {
    panels: HashMap<String, Panel>,
    pub reset: Option<String>,
    revisions: HashMap<String, u64>,
    pub jump: Option<String>,
    last_route: String,
    pages: HashMap<String, HashMap<String, Values>>,
}
#[derive(Default)]
struct Panel {
    filter: String,
    reference: bool,
    share: bool,
}
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Values {
    numbers: HashMap<String, i32>,
    strings: HashMap<String, String>,
}
#[derive(Clone, Copy)]
pub struct Settings<'a> {
    preset: &'static [(&'static str, &'static str)],
    fields: &'static [Field],
    pub(crate) recipe: Recipe,
    pub(crate) values: Option<&'a Values>,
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
    fn initial(self, key: &str, default: &'static str) -> &'static str {
        self.preset
            .iter()
            .find(|(name, _)| *name == key)
            .map_or(default, |(_, v)| v)
    }
    pub fn text(self, key: &str) -> &'a str {
        match self.field(key) {
            Some(Input(_, initial)) => self
                .values
                .and_then(|v| v.strings.get(key))
                .map_or(self.initial(key, initial), String::as_str),
            Some(Choice(_, options)) => options[self.n(key) as usize],
            _ => "",
        }
    }
    pub fn accent(self) -> bbui_style::Rgba {
        let hex = self.text("Accent hex").trim_start_matches('#');
        view::rgb(if hex.len() == 6 {
            u32::from_str_radix(hex, 16).unwrap_or(0x79e5cf)
        } else {
            0x79e5cf
        })
    }
    pub fn snippet(self) -> String {
        // Substitute into the original template only. User text may itself contain braces.
        let mut out = String::new();
        for (i, part) in self.recipe.rust.split('{').enumerate() {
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
    pub fn route_changed(&self, raw: &str) -> bool {
        raw != self.last_route
    }

    pub fn revision(&self, page: &str, id: &str) -> u64 {
        self.revisions
            .get(&format!("{page}/{id}"))
            .copied()
            .unwrap_or_default()
    }
    pub fn properties(id: &str) -> String {
        recipe(id)
            .fields
            .iter()
            .map(|f| f.label())
            .collect::<Vec<_>>()
            .join(" · ")
    }
    pub fn set_light(&mut self, light: bool) {
        self.pages
            .entry(String::new())
            .or_default()
            .entry("signal".into())
            .or_default()
            .numbers
            .insert("Theme".into(), i32::from(light));
    }
    pub fn share_open(&self, page: &str, id: &str) -> bool {
        self.panels
            .get(&format!("{page}/{id}"))
            .is_some_and(|p| p.share)
    }
    pub fn open_home(&mut self) {
        self.panels.entry("/signal".into()).or_default();
    }
    pub fn open(&self, page: &str, id: &str) -> bool {
        self.panels.contains_key(&format!("{page}/{id}"))
    }

    pub fn settings(&self, page: &str, id: &str) -> Settings<'_> {
        let recipe = recipe(id);
        Settings {
            preset: recipes::preset(page, id),
            fields: recipe.fields,
            recipe,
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
        // Pointer gestures commit a batch, keyboard toggles arrive individually.
        if let WidgetEvent::CheckboxPaintCommitted { changes } = event {
            use bbui::widgets::{CheckboxValue, WidgetValue};
            let mut changed = false;
            for change in changes {
                changed |= self.handle(
                    world,
                    &WidgetEvent::ValueChanged {
                        target: change.entity,
                        before: WidgetValue::Bool(change.before == CheckboxValue::On),
                        after: WidgetValue::Bool(change.after == CheckboxValue::On),
                    },
                );
            }
            return changed;
        }
        let target = match event {
            WidgetEvent::HsvColorCommitted { target, .. }
            | WidgetEvent::Activated { target }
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
        let key = if action == "filter" {
            key.strip_suffix("/reference").unwrap_or(key)
        } else {
            key
        };
        let Some((page, rest)) = key.split_once('/') else {
            return false;
        };
        if action == "toggle" {
            if self.panels.remove(key).is_none() {
                self.panels.insert(key.to_owned(), Panel::default());
                self.jump = Some(format!("preview:{key}"));
            }
            return true;
        }
        if let Some(panel) = self.panels.get_mut(key) {
            match action {
                "filter" => {
                    if let Some(field) = world.get::<TextField>(target) {
                        panel.filter.clone_from(&field.text);
                    }
                }
                "reference" => panel.reference = !panel.reference,
                "share" => panel.share = !panel.share,
                "reset" => {
                    *panel = Panel::default();
                    self.reset = Some(rest.to_owned());
                    *self.revisions.entry(key.to_owned()).or_default() += 1;
                    self.pages.entry(page.into()).or_default().remove(rest);
                }
                _ => return false,
            }
            return true;
        }
        let demos = self.pages.entry(page.into()).or_default();
        let Some((id, label)) = rest.split_once('/') else {
            return false;
        };
        let Some(field) = recipe(id).fields.iter().find(|f| f.label() == label) else {
            return false;
        };
        let values = demos.entry(id.into()).or_default();
        if action == "wheel"
            && label == "Accent hex"
            && let Some(color) = world.get::<bbui::widgets::HsvColorEditor>(target)
        {
            let bbui_style::Rgba(r, g, b, _) = color.color();
            values.strings.insert(
                label.into(),
                format!(
                    "{:02x}{:02x}{:02x}",
                    (r * 255.).round() as u8,
                    (g * 255.).round() as u8,
                    (b * 255.).round() as u8
                ),
            );
            return true;
        }
        let current = values
            .numbers
            .get(label)
            .copied()
            .unwrap_or_else(|| field.default_number());
        let next = match (field, event) {
            (
                Range(_, min, _, max),
                WidgetEvent::ValueChanged {
                    after: bbui::widgets::WidgetValue::Option(Some(index)),
                    ..
                },
            ) => (*index as i32).clamp(*min, *max),
            (
                Flag(..),
                WidgetEvent::ValueChanged {
                    after: bbui::widgets::WidgetValue::Bool(checked),
                    ..
                },
            ) => i32::from(*checked),
            _ => match field {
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
            },
        };
        if next == current {
            return false;
        }
        values.numbers.insert(label.into(), next);
        true
    }
    pub fn controls(&self, page: &str, id: &str, c: &Skin, width: f32, pinned: bool) -> N {
        let key = format!("{page}/{id}");
        let state = self.panels.get(&key);
        let open = state.is_some();
        let edit = format!("Edit  ·  {} properties", recipe(id).fields.len());
        let mut buttons = vec![
            c.button(
                if open { "Done" } else { &edit },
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
        if let Some(state) = state {
            buttons.push(
                c.button("Share", &format!("demo:share:{key}"), state.share)
                    .with_height(Px(36.)),
            );
        }
        let mut panel = vec![row(buttons).with_height(Px(36.))];
        if let Some(state) = state {
            let settings = self.settings(page, id);
            if state.share {
                let url = format!("{}#/{}", browser::base(), self.shared_path(page, id));
                panel.push(view::prose(
                    "This link includes your edited text and settings.",
                    c.muted,
                ));
                panel.push(c.code("url", url).responsive());
            }
            if settings.fields.len() > 8 {
                panel.push(
                    N::text_field_with_placeholder("Filter properties", state.filter.clone())
                        .with_key(format!("demo:filter:{key}"))
                        .with_width(Fill(1.))
                        .with_height(Px(36.)),
                );
            }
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
                .filter(|f| {
                    (id != "ornament" || f.label() != "Design")
                        && f.label()
                            .to_lowercase()
                            .contains(&state.filter.to_lowercase())
                })
                .collect();
            if fields.is_empty() {
                panel.push(view::prose("No matching properties", c.muted));
            }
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
            if id == "theme" && state.filter.is_empty() {
                panel.push(
                    N::hsv_color("Accent", settings.accent())
                        .with_key(format!("demo:wheel:{key}/Accent hex"))
                        .with_height(Px(if width < 432. { 376. } else { 244. }))
                        .with_width(Fill(1.))
                        .text_size(13.),
                );
            }
            if !pinned && width < 500. && (panel.len() > 9 || id == "theme") {
                let controls = panel.split_off(1);
                panel.push(
                    N::scroll([N::column(controls).with_width(Fill(1.)).with_gap(10.)])
                        .with_key(format!("fields:{key}"))
                        .with_width(Fill(1.))
                        .with_height(Px(266.)),
                );
            }
            if !pinned {
                panel.push(c.code("rust", settings.snippet()).responsive());
            }
            panel.push(bbui::widgets::document::disclosure(
                "property reference",
                &format!("demo:reference:{key}"),
                state.reference,
                || {
                    let mut entries = vec![
                        N::text_field_with_placeholder("Filter properties", state.filter.clone())
                            .with_key(format!("demo:filter:{key}/reference"))
                            .with_width(Fill(1.))
                            .with_height(Px(36.)),
                    ];
                    for field in &fields {
                        let description = match field {
                            Range(_, min, v, max) => format!("{min} to {max}   ·   default {v}"),
                            Flag(_, v) => format!("On or off   ·   default {v}"),
                            Input(name, v) => format!("Text   ·   {}", settings.initial(name, v)),
                            Choice(_, v) => v.join("   /   "),
                        };
                        entries.push(view::prose(
                            format!("{}    {description}", field.label()),
                            c.muted,
                        ));
                    }
                    N::column(entries).with_gap(8.).with_width(Fill(1.))
                },
            ));
        }
        N::column(panel)
            .with_gap(10.)
            .with_width(Fill(1.))
            .with_key(format!("editor:{key}"))
    }
}
pub(crate) fn named_examples<'a>(
    source: &'a str,
    mut title: &'a str,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    let mut lines = source.lines();
    std::iter::from_fn(move || {
        lines.find(|line| {
            if let Some(heading) = line.strip_prefix("## ") {
                title = heading;
            }
            *line == "```bbui-example"
        })?;
        let id = lines.next()?;
        (lines.next()? == "```").then_some((id, title))
    })
    .fuse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_switch_commits_to_the_player_and_snippet() {
        use bbui::widgets::{CheckboxValue, actions::CheckboxPaintChange};
        let mut demos = Playgrounds::default();
        demos.open_home();
        let mut world = World::new();
        let entity = world.spawn(UiKey("demo:field:/signal/Effects".into())).id();
        let event = WidgetEvent::CheckboxPaintCommitted {
            changes: vec![CheckboxPaintChange {
                entity,
                before: CheckboxValue::On,
                after: CheckboxValue::Off,
            }],
        };
        assert!(demos.handle(&world, &event));
        let settings = demos.settings("", "signal");
        assert!(!settings.yes("Effects"));
        assert!(settings.snippet().contains(r#"switch("Effects", false)"#));
    }

    #[test]
    fn reset_restores_lesson_defaults_without_remounting_neighbors() {
        let mut demos = Playgrounds::default();
        demos.route("widgets?edit=action&4c6162656c=47726f77".into());
        assert_eq!(demos.settings("widgets", "action").text("Label"), "Grow");
        let mut world = World::new();
        let target = world.spawn(UiKey("demo:reset:widgets/action".into())).id();
        assert!(demos.handle(&world, &WidgetEvent::Activated { target }));
        assert_eq!(
            demos.settings("widgets", "action").text("Label"),
            "Enable alerts"
        );
        assert_eq!(
            demos.shared_path("widgets", "action"),
            "widgets?edit=action"
        );
        assert_eq!(demos.revision("widgets", "action"), 1);
        assert_eq!(demos.revision("widgets", "buttons"), 0);
        assert_eq!(demos.reset.as_deref(), Some("action"));
    }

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
    fn example_fences_accept_windows_line_endings() {
        assert_eq!(
            named_examples("intro\r\n```bbui-example\r\nbuttons\r\n```\r\n", "Intro")
                .collect::<Vec<_>>(),
            [("buttons", "Intro")]
        );
    }
    #[test]
    fn every_route_has_three_independent_editors() {
        for page in catalog::PAGES {
            let ids: Vec<_> = page.examples().collect();
            assert!(ids.len() >= 3, "Too few examples on {}", page.path);
            assert_eq!(
                ids.len(),
                ids.iter().collect::<std::collections::HashSet<_>>().len(),
                "Duplicate editor on {}",
                page.path
            );
            for id in ids {
                let demos = Playgrounds::default();
                let settings = demos.settings(page.path, id);
                for &(key, _) in settings.preset {
                    assert!(matches!(settings.field(key), Some(Input(..))), "{id}/{key}");
                }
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
                        settings.recipe.rust.contains(&token)
                            && !settings.snippet().contains(&token),
                        "{id} {name}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "run scripts/check_site_snippets.py to type-check the generated Rust"]
fn export_snippets() -> std::io::Result<()> {
    use std::io::Write;
    let mut out = std::fs::File::create(std::env::var_os("BBUI_SNIPPETS").unwrap())?;
    writeln!(
        out,
        "#![allow(unused,unused_must_use,unused_comparisons)]\nfn main() {{}}"
    )?;
    let demos = Playgrounds::default();
    for page in catalog::PAGES {
        for id in page.examples() {
            let base = demos.settings(page.path, id);
            let variants = base
                .fields
                .iter()
                .map(|f| {
                    if let Choice(_, items) = f {
                        items.len()
                    } else {
                        2
                    }
                })
                .max()
                .unwrap_or(2);
            for case in 0..=variants {
                let mut changes = Values::default();
                if case > 0 {
                    for &field in base.fields {
                        let value = match field {
                            Range(_, min, _, max) => {
                                if case == 1 {
                                    max
                                } else {
                                    min
                                }
                            }
                            Flag(_, v) => i32::from(!v),
                            Choice(_, options) => (case % options.len()) as i32,
                            Input(name, _) => {
                                changes.strings.insert(name.into(), "A \"{Text}\n".into());
                                continue;
                            }
                        };
                        changes.numbers.insert(field.label().into(), value);
                    }
                }
                let opts = Settings {
                    values: Some(&changes),
                    ..base
                };
                writeln!(
                    out,
                    "// {id}\nfn check_{}_{case}() -> Result<(), Box<dyn std::error::Error>> {{\nuse bbui::prelude::*;\nlet _ = {{\n{}\n}};\nOk(())\n}}",
                    format!(
                        "{}_{}",
                        if page.path.is_empty() {
                            "home"
                        } else {
                            page.path
                        },
                        id
                    )
                    .replace('-', "_"),
                    opts.snippet()
                )?;
            }
        }
    }
    Ok(())
}
