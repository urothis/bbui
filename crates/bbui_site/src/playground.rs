//! Per-page example settings. Only the currently expanded editor mounts controls.
use super::*;
use UiLength::{Fill, Px};
use view::{N, Skin, row};

#[derive(Default)]
pub struct Playgrounds {
    open: Option<String>,
    values: HashMap<String, HashMap<String, i32>>,
}

struct Knob {
    label: &'static str,
    min: i32,
    initial: i32,
    max: i32,
    rust: &'static str,
}

fn knob(id: &str) -> Option<Knob> {
    let (label, min, initial, max, rust) = match id {
        "buttons" => ("Increment", 1, 1, 20, "count += $;"),
        "lcars" => ("Scans per tap", 1, 1, 10, "scans += $;"),
        "inputs" => (
            "Notes height",
            72,
            112,
            240,
            "notes.with_height(UiLength::Px($.0))",
        ),
        "selection" => (
            "Tab width",
            140,
            164,
            240,
            "tabs.with_width(UiLength::Px($.0))",
        ),
        "sliders" | "shortcuts" => (
            "Step (%)",
            1,
            1,
            25,
            "WidgetNode::slider_range(\"Opacity\", 0.65, 0., 1., $.0 / 100.)",
        ),
        "exact-numbers" => (
            "Offset",
            0,
            1,
            99,
            "WidgetNode::exact_i64(\"Integer\", (1_i64 << 53) + $)",
        ),
        "colors" => (
            "Stop (%)",
            5,
            50,
            95,
            "ramp.add_stop($.0 / 100., Rgba(0.16, 0.75, 0.69, 1.));",
        ),
        "collections" => ("Row height", 24, 32, 54, "table.row_height = $;"),
        "modal-dialog" => ("Actions", 1, 2, 3, "actions.truncate($);"),
        "toasts" => (
            "Seconds",
            1,
            4,
            12,
            "ToastLifetime::For(Duration::from_secs($))",
        ),
        "commands" => ("Destinations", 2, 3, 6, "destinations.into_iter().take($)"),
        "ornament" => ("Density", 2, 6, 10, "ornament.density = $.0;"),
        "eva" => ("Cell radius", 8, 15, 32, "field.cell_radius = $.0;"),
        "effects" => ("Text size", 18, 36, 60, "label.text_size($.0)"),
        "motion" => (
            "Bar height",
            8,
            20,
            48,
            "WidgetNode::indeterminate_progress().with_height(UiLength::Px($.0))",
        ),
        "assistant" => (
            "Chat height",
            430,
            510,
            740,
            "chat.with_height(UiLength::Px($.0))",
        ),
        "terminal" => (
            "Font size",
            10,
            14,
            19,
            "TerminalView::new(term, metrics, $.0)",
        ),
        "node-graph" => ("Zoom (%)", 60, 100, 120, "graph.zoom = $.0 / 100.;"),
        "curves" => (
            "Midpoint (%)",
            0,
            65,
            100,
            "curve.add_point(0.5, $.0 / 100.);",
        ),
        "foundations" | "performance" => (
            "List height",
            150,
            285,
            480,
            "list.with_height(UiLength::Px($.0))",
        ),
        "selection-identity" => (
            "Row padding",
            6,
            14,
            22,
            "card.with_padding(UiEdges::all($.0))",
        ),
        "live-layout" => ("Local font", 12, 15, 28, "sample.text_size($.0)"),
        "selection-surface" => ("Text size", 12, 16, 26, "markdown.size = $.0;"),
        "chrome" => ("Bar height", 40, 48, 84, "appearance.height = $.0;"),
        "workspace" => (
            "Pane height",
            160,
            248,
            440,
            "host.with_height(UiLength::Px($.0))",
        ),
        "theme" => ("Corner radius", 0, 8, 24, "theme.corner_radius = $.0;"),
        "accessibility" => (
            "Target height",
            32,
            44,
            80,
            "button.with_height(UiLength::Px($.0))",
        ),
        "world-space" => (
            "Panel width",
            180,
            240,
            260,
            "surface.resolution = UVec2::new($, $ / 2);",
        ),
        "architecture" | "widget-packages" => (
            "Spacing",
            0,
            10,
            32,
            "WidgetNode::column(children).with_gap($.0)",
        ),
        "invalidation" => (
            "Progress (%)",
            0,
            48,
            100,
            "WidgetNode::progress($.0 / 100.)",
        ),
        _ => return None,
    };
    Some(Knob {
        label,
        min,
        initial,
        max,
        rust,
    })
}

impl Playgrounds {
    pub fn value(&self, page: &str, id: &str) -> i32 {
        self.values
            .get(page)
            .and_then(|values| values.get(id))
            .copied()
            .unwrap_or_else(|| knob(id).map_or(0, |k| k.initial))
    }

    pub fn handle(&mut self, world: &World, event: &WidgetEvent) -> bool {
        let target = match event {
            WidgetEvent::Activated { target }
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
        let Some((page, id)) = key.split_once('/') else {
            return false;
        };
        match action {
            "toggle" => self.open = (self.open.as_deref() != Some(key)).then(|| key.to_owned()),
            "reset" => {
                if let Some(values) = self.values.get_mut(page) {
                    values.remove(id);
                }
            }
            "value" => {
                let Some(slider) = world.get::<Slider>(target) else {
                    return false;
                };
                let n = slider.value_projection().round() as i32;
                if self
                    .values
                    .entry(page.to_owned())
                    .or_default()
                    .insert(id.to_owned(), n)
                    == Some(n)
                {
                    return false;
                }
            }
            _ => return false,
        }
        true
    }

    pub fn controls(&self, page: &str, id: &str, c: &Skin) -> N {
        let Some(field) = knob(id) else {
            return N::column([]);
        };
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
            let n = self.value(page, id);
            panel.push(
                row([
                    view::text(field.label, 14., c.muted).with_width(Px(104.)),
                    N::integer_slider_range("", n as f64, field.min as f64, field.max as f64, 1.)
                        .with_accessible_name(field.label)
                        .with_key(format!("demo:value:{key}"))
                        .with_width(Fill(1.))
                        .with_height(Px(36.)),
                ])
                .with_height(Px(36.)),
            );
            panel
                .push(CodeBlock::new("rust", field.rust.replace('$', &n.to_string())).responsive());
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
                let Some(k) = knob(id) else {
                    panic!("Missing controls for {id}")
                };
                assert!((k.min..=k.max).contains(&k.initial));
                assert!(k.rust.contains('$'));
            }
        }
    }
}
