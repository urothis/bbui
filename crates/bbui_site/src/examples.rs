use super::*;
use bbui::widgets::{ChoiceTabsVariant, Interpolation, ProgressStyle};
use bbui_eva::hex_field::HexFieldBands;
use bbui_layout::UiEdges;
use playground::Settings;
fn interpolation(opts: Settings) -> Interpolation {
    match opts.text("Interpolation") {
        "Smooth" => Interpolation::Smooth,
        "Constant" => Interpolation::Constant,
        _ => Interpolation::Linear,
    }
}

use UiLength::{Fill, Px};
use bbui::widgets::{
    DataTable, NodeCategory, NodeSocket, SocketType, TableColumn, TableRow, TreeNode,
};
use bbui_eva::{
    EvaPreset, EvaTheme,
    hex_field::{EvaHexField, HexFieldMode},
};
use bbui_lcars::{Corner, LcarsTheme};
use view::{N, Skin, art, box_of, row, text};

pub fn preview(id: &str, s: &Site, c: &Skin, w: f32) -> N {
    let w = match id {
        "colors" | "sliders" | "inputs" | "collections" | "curves" | "node-graph" | "lcars"
        | "terminal" => w.min(660.),
        "eva" => w.min(820.),
        "ornament" | "foundations" | "selection-identity" | "live-layout" | "assistant"
        | "selection-surface" | "workspace" => w,
        _ => w.min(620.),
    };
    let inner = (w - 28.).max(1.);
    let opts = s.demos.settings(s.current(), id);
    let n = |key: &str| opts.n(key);
    let f = |key: &str| opts.f(key);
    let yes = |key: &str| opts.yes(key);
    let string = |key: &str| opts.text(key);
    let enabled = || yes("Enabled");
    let mut items = Vec::new();
    match id {
        "selection-identity" => items.extend(s.anchors.view(c, w, opts)),
        "live-layout" => {
            let size = if s.scale_up {
                f("Local font") * 1.6
            } else {
                f("Local font")
            };
            items.push(text("Relative widths", 18., c.fg).bold());
            for (caption, length, tint) in [
                (
                    format!("{} vw", n("Viewport %")),
                    UiUnits::vw(f("Viewport %")),
                    c.accent,
                ),
                (
                    format!("{} em", n("Em")),
                    UiUnits::em(f("Em")),
                    bbui_style::Rgba(0.52, 0.65, 1., 1.),
                ),
                (
                    format!("{} rem", n("Rem")),
                    UiUnits::rem(f("Rem")),
                    bbui_style::Rgba(0.92, 0.62, 0.39, 1.),
                ),
            ] {
                let bar = box_of([], tint, 0.)
                    .text_size(size)
                    .with_height(Px(16.))
                    .clamp_width(0., length, (w - 132.).max(1.));
                items.push(row([text(caption, 15., c.fg).with_width(Px(72.)), bar]));
            }
            items.push(text("Select across styles", 18., c.fg).bold());
            let g = Stroke::plain(UiKeyCode::Character('g'));
            let sample = concat!(
                "From **bold type** to *italics*, then `inline code` and ~~deleted words~~.\n\n",
                "Select across paragraphs, including **café** and **β**."
            );
            let context = KeyContext::new("live-layout")
                .with_timeout(std::time::Duration::from_millis(n("Timeout ms") as u64))
                .bind([g, g], "scale");
            items.push(
                Markdown::new(sample)
                    .view(inner)
                    .with_height(Px(if w < 500. { 162. } else { 92. }))
                    .with_key("live-selection")
                    .with_component(context),
            );
            items.push(text("Keyboard shortcut", 18., c.fg).bold());
            items.push(view::prose(
                format!("Focus the text above and press G twice within {} seconds to change the local font size.", f("Timeout ms")/1000.),
                c.muted,
            ));
            let state = if s.waiting {
                "G    ›    Waiting for the second G…"
            } else if s.timed_out {
                "Time expired    ·    Press G to try again"
            } else if s.scale_up {
                "G  G    ·    Local font enlarged"
            } else {
                "Ready    ·    Press G twice"
            };
            items.push(box_of([text(state, 15., c.accent)], c.bg, 12.).with_width(Fill(1.)));
        }
        "foundations" | "performance" => {
            items.push(
                N::element(Signal(n("Meter") as u32))
                    .with_key("signal")
                    .with_width(Fill(1.)),
            );
            items.push(
                {
 let (pad,gap,detail,prefix)=(n("Padding") as u16,n("Spacing") as u16,n("Detail every") as usize,string("Prefix").to_owned());
 s.list.view(move |&i| {
                    let mut row = vec![N::label(format!("{prefix} {:05}", i + 1)).bold()];
                    if i.is_multiple_of(detail) {
                        row.push(N::wrapped_label("This entry adds a second line. Resize the window to remeasure the visible rows.").muted().text_sm());
                    }
                    N::column(row).p(pad).gap(gap)
                })}
                    .with_key("demo-list")
                    .with_height(Px(f("List height"))),
            );
        }
        "selection-surface" => {
            let mut markdown = Markdown::new(string("Markdown"));
            markdown.foreground = yes("Accent").then_some(c.accent);
            markdown.hide_title = yes("Hide title");
            markdown.anchors = yes("Anchors");
            markdown.size = f("Text size");
            items.push(markdown.view(inner));
        }
        "assistant" => {
            items.push(view::prose(
                "Offline conversation. Send a message for a local sample reply.",
                c.muted,
            ));
            items.push(
                s.chat
                    .widget_tree(&chat::GeneratedCatalog::default())
                    .root
                    .with_height(Px(f("Chat height"))),
            );
        }
        "terminal" => items.push(
            N::column([])
                .with_key(session_key(opts))
                .with_height(Px((f("Font size") + f("Leading")) * f("Rows") + 16.))
                .with_width(Fill(1.)),
        ),
        "toasts" => {
            items.push(c.button("Show notification", "notify", true));
            items.push(s.toasts.view(s.window));
        }
        "commands" => {
            use bbui::widgets::MenuEntry;
            let mut destinations = ["ornament", "lcars", "eva", "buttons", "colors", "curves"];
            if yes("Reverse") {
                destinations.reverse();
            }
            items.push(
                N::menu(
                    string("Label"),
                    destinations
                        .into_iter()
                        .take(n("Destinations") as usize)
                        .map(|id| {
                            MenuEntry::command(
                                id,
                                if yes("Uppercase") {
                                    id.to_uppercase()
                                } else {
                                    id.to_owned()
                                },
                            )
                        }),
                )
                .with_enabled(enabled()),
            );
        }
        "effects" => {
            let mut colors = [c.accent, c.fg, c.muted, c.accent];
            if yes("Reverse") {
                colors.reverse();
            }
            let mut effect = bbui::widgets::UiTextEffects::gradient(colors);
            if !s.reduced && yes("Animate") {
                effect = effect.with_cycle(f("Cycle (s)"));
            }
            items.push(
                text(string("Text"), f("Text size"), c.fg)
                    .with_letter_spacing(f("Tracking"))
                    .with_text_effects(effect)
                    .with_width(Fill(1.)),
            );
        }
        "ornament" => {
            items.push(art(s, (inner * 0.72).min(580.)));
            let choices = [
                "Gilded",
                "Porcelain",
                "Verdant",
                "Nocturne",
                "Circuit",
                "Illuminated",
            ];
            for chunk in choices.chunks(if w < 640. { 2 } else { 3 }) {
                items.push(
                    row(chunk.iter().map(|v| {
                        c.button(v, &format!("design:{v}"), string("Design") == *v)
                            .with_width(Fill(1.))
                    }))
                    .with_height(Px(36.)),
                );
            }
            items.push(c.button("Replay growth", "replay", true));
        }
        "eva" => {
            let preset = match string("Preset") {
                "Modern" => EvaPreset::Modern,
                "Mono" => EvaPreset::Mono,
                _ => EvaPreset::Original,
            };
            let mut field = EvaHexField::new(EvaTheme::new(preset, c.kind));
            field.mode = match string("Mode") {
                "Operation" => HexFieldMode::Operation,
                "Breach" => HexFieldMode::Breach,
                "Lattice" => HexFieldMode::Lattice,
                _ => HexFieldMode::Spread,
            };
            field.bands = match string("Bands") {
                "Top" => HexFieldBands::Top,
                "Bottom" => HexFieldBands::Bottom,
                "None" => HexFieldBands::None,
                _ => HexFieldBands::Both,
            };
            let caption = |name: &str, max: usize| {
                (!string(name).is_empty()).then(|| string(name).chars().take(max).collect())
            };
            field.title = caption("Title", 24);
            field.eyebrow = caption("Eyebrow", 28);
            field.subtitle = caption("Subtitle", 16);
            field.frame = yes("Frame");
            field.label = yes("Label");
            field.interactive = yes("Interactive");
            field.progress = f("Progress %") / 100.;
            field.cell_radius = f("Cell radius");
            field.line_width = f("Line ×10") / 10.;
            field.bloom_strength = f("Bloom %") / 100.;
            items.push(
                field
                    .view()
                    .with_key("field")
                    .with_height(Px((inner * 0.56).clamp(270., 440.)))
                    .with_width(Fill(1.)),
            );
        }
        "lcars" => {
            let t = LcarsTheme {
                geometry: bbui_lcars::LcarsGeometry::new(f("Rail"), f("Turn"), f("Bar"), f("Gap"))
                    .unwrap_or_default(),
                ..default()
            };
            let a = match string("Color") {
                "lower" => t.palette.lower,
                "accent" => t.palette.accent,
                _ => t.palette.upper,
            };
            let b = t.highlight;
            let header = N::row([
                t.elbow(Corner::TopLeft, a),
                N::column([
                    t.rail([(a, Fill(1.)), (b, Px(42.))]),
                    t.label_in(bbui_lcars::TextRole::Readout, string("Readout"), b),
                ])
                .with_gap(18.)
                .with_width(Fill(1.)),
            ])
            .with_height(Px(f("Turn")));
            let keys = t.button_bank([
                t.pill_button(string("Action"), a)
                    .with_key("increment")
                    .with_width(Fill(1.)),
                t.pill_button("RESET", b)
                    .with_key("reset")
                    .with_width(Fill(1.)),
            ]);
            items.push(
                box_of(
                    [
                        header,
                        keys,
                        t.label_in(
                            bbui_lcars::TextRole::Status,
                            format!("SCANS    {:03}", s.count()),
                            b,
                        ),
                    ],
                    t.palette.background,
                    12.,
                )
                .with_theme_scope(t.scope()),
            );
        }
        "theme" => {
            let mut theme = c.theme();
            theme.corner_radius = f("Corner radius");
            items.push(
                N::column([
                    c.button(string("Label"), "increment", true)
                        .with_enabled(enabled())
                        .with_height(Px(f("Height")))
                        .with_style(view::style(
                            c.bg,
                            match string("Accent") {
                                "Blue" => bbui_style::Rgba(0.48, 0.7, 1., 1.),
                                "Gold" => bbui_style::Rgba(1., 0.75, 0.2, 1.),
                                "Rose" => bbui_style::Rgba(1., 0.52, 0.69, 1.),
                                _ => c.accent,
                            },
                            f("Text size"),
                            f("Corner radius"),
                        )),
                    view::prose(format!("Count   {}", s.count()), c.fg),
                ])
                .with_gap(10.)
                .with_theme_scope(bbui_style::UiThemeScope::new(theme)),
            );
        }
        "chrome" => {
            let mut registry = bbui::widgets::CommandRegistry::default();
            for id in ["buttons", "inputs", "sliders"] {
                let _ = registry.register(bbui::widgets::Command::new(id, id.to_uppercase()));
            }
            let appearance = DesktopChromeAppearance {
                height: f("Bar height"),
                menu_label: string("Menu").into(),
                gap: f("Gap"),
                padding: UiEdges::horizontal_vertical(f("Inset"), f("Vertical")),
                show_window_controls: false,
                ..default()
            };
            items.push(DesktopChrome::new(string("Title")).view_with(&registry, &appearance));
        }
        "architecture" | "widget-packages" => {
            let mut children = vec![
                view::prose(string("Title"), c.muted),
                c.button(string("Action"), "increment", true)
                    .with_enabled(enabled()),
            ];
            if yes("Show events") {
                children.push(view::prose(
                    format!("Events received   {}", s.count()),
                    c.accent,
                ));
            }
            items.push(
                N::column(children)
                    .with_gap(f("Spacing"))
                    .with_padding(UiEdges::all(f("Padding"))),
            );
        }
        "world-space" => {
            items.push(view::prose(
                "Interactive surface preview. The native example maps this panel to a mesh.",
                c.muted,
            ));
            items.push(
                box_of(
                    [
                        c.button(string("Action"), "increment", true)
                            .with_enabled(enabled()),
                        text(format!("Hits   {}", s.count()), 15., c.fg),
                    ],
                    c.bg,
                    f("Padding"),
                )
                .with_width(Px(f("Panel width").min(inner)))
                .with_height(Px(f("Height"))),
            );
        }
        "workspace" => items.push(
            N::column([])
                .with_key("workspace-demo")
                .with_width(Fill(1.))
                .with_height(Px(f("Pane height"))),
        ),
        "accessibility" => {
            items.push(
                c.button(string("Label"), "increment", true)
                    .with_enabled(enabled())
                    .text_size(f("Text size"))
                    .with_height(Px(f("Target height")))
                    .with_accessible_name(string("Name")),
            );
            items.push(view::prose(
                format!(
                    "Activations   {}   ·   Focus with Tab, then press Space.",
                    s.count()
                ),
                c.muted,
            ));
        }
        "buttons" => {
            let primary = yes("Primary");
            let action = c
                .button(
                    &format!("{} {}", string("Label"), n("Increment")),
                    "increment",
                    primary,
                )
                .with_style(view::style(
                    if primary { c.accent } else { c.fg },
                    if primary { c.selected } else { c.line },
                    f("Text size"),
                    f("Radius"),
                ))
                .with_enabled(enabled())
                .with_height(Px(f("Height")));
            let mut buttons = vec![action];
            if yes("Show reset") {
                buttons.push(
                    c.button("Reset", "reset", false)
                        .with_style(view::style(c.fg, c.line, 14., 6.)),
                );
            }
            buttons.push(text(s.count().to_string(), 20., c.accent));
            items.push(row(buttons).with_height(Px(f("Height").max(42.))));
        }
        "inputs" => {
            items.push(
                N::text_field_with_placeholder(string("Placeholder"), string("Initial text"))
                    .text_size(f("Text size"))
                    .with_enabled(enabled())
                    .with_width(Fill(1.))
                    .with_height(Px(f("Field height"))),
            );
            items.push(
                N::text_area("Notes", string("Notes"))
                    .text_size(f("Text size"))
                    .with_enabled(enabled())
                    .with_height(Px(f("Notes height")))
                    .with_width(Fill(1.)),
            );
        }
        "selection" => {
            let entries = [
                row([
                    N::switch("", yes("Notifications"))
                        .with_enabled(enabled())
                        .with_accessible_name("Notifications")
                        .with_width(Px(48.)),
                    text("Notifications", 15., c.fg),
                ])
                .with_width(Px(168.))
                .with_height(Px(36.)),
                N::checkbox("Auto save", yes("Auto save"))
                    .with_enabled(enabled())
                    .with_width(Px(124.)),
                N::choice_tabs(
                    ChoiceTabs::new(["List", "Grid"], n("View") as usize)
                        .with_variant(match string("Variant") {
                            "Outline" => ChoiceTabsVariant::Outline,
                            "Underline" => ChoiceTabsVariant::Underline,
                            _ => ChoiceTabsVariant::Pill,
                        })
                        .with_animated_selection(yes("Animate")),
                )
                .with_enabled(enabled())
                .with_width(Px(f("Tab width").min(inner))),
            ];
            items.push(if inner > 320. + f("Tab width") {
                row(entries).with_height(Px(44.))
            } else {
                N::column(entries).with_gap(10.)
            });
        }
        "modal-dialog" => items.push(c.button("Open dialog", "dialog", true)),
        "sliders" | "shortcuts" => {
            if id == "shortcuts" {
                items.push(view::prose(
                    "Focus the slider, then use the arrow keys, Home or End.",
                    c.muted,
                ));
            }
            items.push(
                {
                    let slider = N::slider_range(
                        string("Label"),
                        f64::from(n("Initial %")) / 100.,
                        f64::from(n("Min %")) / 100.,
                        f64::from(n("Max %")) / 100.,
                        f64::from(n("Step (%)")) / 100.,
                    );
                    if yes("Filled") {
                        slider.with_role("filled-slider")
                    } else {
                        slider
                    }
                }
                .with_enabled(enabled())
                .with_width(Fill(1.))
                .with_height(Px(44.)),
            );
            items.push(
                row([
                    text("Columns", 15., c.fg).with_width(Px(86.)),
                    N::stepper("Columns", f64::from(n("Columns")), 1., 8., 1.)
                        .with_enabled(enabled())
                        .with_width(Fill(1.)),
                ])
                .with_height(Px(36.)),
            );
        }
        "exact-numbers" => {
            let num = (1_i64 << n("Exponent")) + i64::from(n("Offset"));
            let input = if yes("Unsigned") {
                N::exact_u64(string("Label"), num.unsigned_abs())
            } else {
                N::exact_i64(string("Label"), num)
            };
            items.push(
                input
                    .with_enabled(enabled())
                    .with_width(Fill(1.))
                    .with_height(Px(36.)),
            );
        }
        "motion" | "invalidation" => {
            let mut style = if yes("Gradient") {
                ProgressStyle::gradient([c.accent, c.fg])
            } else {
                ProgressStyle::solid(c.accent)
            };
            if n("Segments") > 0 {
                style = style.with_segments(n("Segments") as usize);
            }
            if n("Ticks") > 0 {
                style = style.with_ticks(n("Ticks") as usize);
            }
            let bar = if yes("Indeterminate") {
                N::indeterminate_progress()
            } else {
                N::progress(f("Progress %") / 100.)
            };
            items.push(
                bar.with_progress_style(style)
                    .with_width(Fill(1.))
                    .with_height(Px(f("Bar height"))),
            );
        }
        "colors" => {
            let mut ramp = ColorRamp::default();
            let color = bbui_style::Rgba(
                f("Red %") / 100.,
                f("Green %") / 100.,
                f("Blue %") / 100.,
                f("Alpha %") / 100.,
            );
            ramp.interpolation = interpolation(opts);
            ramp.add_stop(f("Stop (%)") / 100., color);
            items.push(
                N::color_ramp("Gradient", ramp)
                    .with_width(Fill(1.))
                    .with_height(Px(200.))
                    .text_size(13.),
            );
            if yes("Show wheel") {
                items.push(
                    N::hsv_color(
                        "Color",
                        if yes("Match wheel") {
                            color
                        } else {
                            bbui_style::Rgba(1., 0., 0., 1.)
                        },
                    )
                    .with_width(Fill(1.))
                    .with_height(Px(if inner < 432. { 376. } else { 244. }))
                    .text_size(13.),
                );
            }
        }
        "collections" => {
            let rows = ["Sky", "Ocean", "Forest", "Stone"]
                .iter()
                .enumerate()
                .map(|(i, n)| TableRow {
                    id: i as u64 + 1,
                    cells: vec![n.to_string(), format!("0{}", i + 1)],
                })
                .collect();
            items.push(
                N::data_table(
                    "Layers",
                    DataTable {
                        columns: vec![
                            TableColumn::new("Layer", f("Layer width")),
                            TableColumn::new("Index", f("Index width")),
                        ],
                        rows,
                        row_height: n("Row height") as u32,
                        multi_select: yes("Multi-select"),
                        ..default()
                    },
                )
                .with_height(Px(5. * f("Row height") + 22.))
                .with_width(Fill(1.)),
            );
            let nodes = ["Scene", "Camera", "Light"]
                .iter()
                .enumerate()
                .map(|(i, v)| TreeNode {
                    id: i as u64 + 1,
                    parent: (i != 0).then_some(1),
                    children: if i == 0 { vec![2, 3] } else { vec![] },
                    value: v.to_string(),
                    expanded: yes("Expanded"),
                    enabled: true,
                })
                .collect();
            items.push(
                N::tree("Scene", TreeModel { nodes, ..default() })
                    .with_enabled(yes("Tree enabled"))
                    .with_height(Px(120.))
                    .with_width(Fill(1.)),
            );
        }
        "node-graph" => {
            let mut g = NodeGraph::default();
            g.zoom = f("Zoom (%)") / 100.;
            g.pan = [f("Pan X"), f("Pan Y")];
            let a = g.add_node_with_category(
                string("Source"),
                [20., 40.],
                vec![NodeSocket::output("Value", SocketType::Float)],
                NodeCategory::Texture,
            );
            let b = g.add_node_with_category(
                string("Target"),
                if w > 480. { [250., 100.] } else { [48., 160.] },
                vec![NodeSocket::input("Factor", SocketType::Float)],
                NodeCategory::Color,
            );
            if yes("Connected") {
                let _ = g.create_link(a, 0, b, 0);
            }
            items.push(
                N::node_graph("Shader graph", g)
                    .with_height(Px(f("Height")))
                    .with_width(Fill(1.)),
            );
        }
        "curves" => {
            let mut curve = CurveEditor::default();
            curve.add_point(f("Position %") / 100., f("Midpoint (%)") / 100.);
            curve.interpolation = interpolation(opts);
            curve.zoom = f("Zoom %") / 100.;
            curve.pan = [f("Pan X") / 100., f("Pan Y") / 100.];
            items.push(
                N::curve_editor(string("Label"), curve)
                    .with_height(Px((inner * 0.58).clamp(245., 360.)))
                    .with_width(Fill(1.)),
            );
        }
        _ => return text(format!("Unknown example {id}"), 14., c.muted),
    }
    items.push(s.demos.controls(s.current(), id, c, inner));
    box_of(items, c.panel, 14.).with_width(Px(w))
}

use bbui::widgets::assistant as chat;
pub fn conversation() -> chat::ConversationView {
    let mut chat = chat::ConversationView::new(chat::ConversationSnapshot {
        thread_id: chat::ThreadId(1),
        sequence: 0,
        messages: vec![],
    });
    message(&mut chat,chat::MessageRole::Assistant,"**Ready to build?** Add a button to your widget tree.\n\n```rust\nlet save = WidgetNode::button(\"Save\")\n    .with_key(\"save\");\n```\n\nSee the [Markdown guide](markdown.md) for more examples.".into());
    chat
}
pub fn message(view: &mut chat::ConversationView, role: chat::MessageRole, text: String) {
    let seq = view.snapshot().sequence + 1;
    let message = chat::Message {
        id: chat::MessageId(seq),
        role,
        status: chat::MessageStatus::Complete,
        run_id: None,
        parent_id: None,
        parts: vec![chat::MessagePart {
            id: chat::PartId(seq),
            content: chat::PartContent::Text(text.into()),
        }],
    };
    if let Err(e) = view.apply(chat::ConversationInput::Update(chat::ConversationUpdate {
        thread_id: chat::ThreadId(1),
        sequence: seq,
        change: chat::ConversationChange::UpsertMessage(message),
    })) {
        warn!("{e:?}");
    }
}

fn session_key(opts: Settings) -> String {
    format!(
        "session-{}-{}-{}-{}-{}-{}",
        opts.n("Columns"),
        opts.n("Rows"),
        opts.n("Font size"),
        opts.n("Leading"),
        opts.yes("Color"),
        opts.text("Command")
    )
}
pub fn mount_sessions(world: &mut World, s: &Site) {
    mount_workspace(world, s);
    if s.current() != "terminal" {
        return;
    }
    let opts = s.demos.settings("terminal", "terminal");
    let font = opts.f("Font size");
    use bbui::terminal::{CellMetrics, Terminal, TerminalView};
    if let Some(e) = keyed(world, &session_key(opts))
        && world.get::<TerminalView>(e).is_none()
        && let Ok(mut term) = Terminal::new(opts.n("Columns") as usize, opts.n("Rows") as usize)
    {
        let (cyan, green, reset) = if opts.yes("Color") {
            ("\x1b[36m", "\x1b[32m", "\x1b[0m")
        } else {
            ("", "", "")
        };
        let cmd = opts.text("Command");
        term.feed(format!("{cyan}BBUI{reset}  /  recorded session\r\n\r\n$ {cmd}\r\n    {green}Checking{reset} bbui\r\n    {green}Finished{reset} dev profile\r\n$ ").as_bytes());
        world.entity_mut(e).insert((
            bbui_core::UiFocusable,
            TerminalView::new(
                term,
                CellMetrics {
                    width: font * 0.57,
                    height: font + opts.f("Leading"),
                },
                font,
            ),
        ));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal(u32);
impl bbui::widgets::Element for Signal {
    fn measure(&self) -> [f32; 2] {
        [240., 52.]
    }
    fn focusable(&self) -> bool {
        true
    }
    fn event(&mut self, event: &bbui_core::UiRoutedEvent) {
        use bbui_core::UiRoutedEvent::*;
        if matches!(
            event,
            Click { .. }
                | Key {
                    key: UiKeyCode::Enter,
                    pressed: true,
                    repeat: false,
                    ..
                }
        ) {
            self.0 = self.0 % 20 + 1;
        }
    }
    fn paint(&self, b: Rect, theme: &Theme) -> Vec<bbui::render::Primitive> {
        let step = b.width / 20.;
        (0..20)
            .map(|i| {
                let h = b.height * (0.25 + 0.75 * i as f32 / 19.);
                bbui::render::Primitive::RoundedRect {
                    rect: Rect::new(b.x + i as f32 * step, b.y + b.height - h, step * 0.81, h)
                        .into(),
                    radius: 3.,
                    color: if i < self.0 {
                        theme.accent
                    } else {
                        let mut inactive = theme.text_muted;
                        inactive.3 = 0.35;
                        inactive
                    },
                }
            })
            .collect()
    }
}

pub struct AnchorDemo {
    pub list: VirtualList<&'static str>,
    line: TextDocument,
    status: &'static str,
}
impl AnchorDemo {
    const COPY: &'static str = "Ready    ";
    const LINE: &'static str = "Ready    Ready    Ready";
    pub fn new() -> Self {
        Self {
            list: VirtualList::items(["compiler", "renderer", "assets"], 60.).with_key(|key| *key),
            line: TextDocument::new(Self::LINE),
            status: "Select a word to begin",
        }
    }
    pub fn apply(&mut self, world: &mut World, action: &str) -> bool {
        const EXTRA: [&str; 12] = [
            "Shaders", "Fonts", "Icons", "Audio", "Textures", "Meshes", "Network", "Scripts",
            "Scenes", "Effects", "Styles", "Logs",
        ];
        if action == "toggle" {
            if self.list.len() == 3 {
                for name in EXTRA {
                    self.list.insert(self.list.len(), name);
                }
                self.list.move_row(
                    self.list.position("renderer").unwrap_or(1),
                    self.list.len() - 1,
                );
                self.status = "Renderer is offscreen · row 15 of 15";
            } else {
                self.list.move_row(self.list.len() - 1, 1);
                while self.list.len() > 3 {
                    self.list.remove(self.list.len() - 1);
                }
                self.status = "Renderer remounted · selection restored";
            }
            self.list.scroll_to(0);
            return true;
        }
        if action == "move" && self.list.len() == 3 {
            self.list.move_row(2, 0);
            self.status = match self.list.position("renderer") {
                Some(0) => "Renderer moved to row 1 of 3",
                Some(1) => "Renderer moved to row 2 of 3",
                _ => "Renderer moved to row 3 of 3",
            };
            return true;
        }
        let line = self.line.text();
        let offscreen = keyed(world, "renderer-line").is_none();
        let (end, insert, status) = match action {
            "insert" if line.starts_with("Ready") && line.len() < 60 => (
                0,
                Self::COPY,
                if offscreen {
                    "Inserted “Ready” while Renderer was unmounted"
                } else {
                    "Inserted an identical word at the start"
                },
            ),
            "delete" if line.starts_with(Self::COPY) => {
                (Self::COPY.len(), "", "Deleted the first word")
            }
            "replace" => (
                line.len(),
                Self::LINE,
                "Replaced the whole line and cleared the selection",
            ),
            _ => return false,
        };
        if self
            .line
            .apply_edits(&[TextEdit::new(TextRange::new(0, end), insert)])
            .is_ok()
        {
            self.status = status;
            true
        } else {
            false
        }
    }
    fn view(&self, c: &Skin, w: f32, opts: Settings) -> Vec<N> {
        let padding = opts.f("Row padding");
        let size = opts.f("Text size");
        let width = opts.f("Key width");
        let highlight = opts.yes("Highlight");
        let line = self.line.clone();
        let colors = (c.muted, c.accent, c.fg, c.selected, c.bg);
        let list = self.list.view(move |&key| {
            let (caption, value, color) = match key {
                "compiler" => ("Compiler", "Compiled  ·  183 modules", colors.0),
                "renderer" => ("Renderer", "", colors.1),
                "assets" => ("Assets", "Loaded  ·  42 textures", colors.0),
                name => (name, "Cached", colors.0),
            };
            let heading = text(caption, 16., color).bold().with_width(Px(width));
            let value = if key == "renderer" {
                N::document(&line).with_style(view::style(
                    colors.2,
                    bbui_style::Rgba(0., 0., 0., 0.),
                    size,
                    0.,
                ))
            } else {
                text(value, size, colors.2)
            }
            .with_width(Fill(1.))
            .with_key(format!("{key}-line"));
            let inner = if w > 540. {
                row([heading, value])
            } else {
                N::column([heading, value]).with_gap(4.)
            };
            box_of(
                [inner],
                if key == "renderer" && highlight {
                    colors.3
                } else {
                    colors.4
                },
                padding,
            )
            .with_width(Fill(1.))
        });
        let mut context = KeyContext::new("selection-demo");
        let mut keys = Vec::new();
        for (key, action, caption) in [
            ('i', "insert", "Insert"),
            ('m', "move", "Move row"),
            ('d', "delete", "Delete"),
            ('r', "replace", "Replace"),
            (
                'v',
                "toggle",
                if self.list.len() == 3 {
                    "Move offscreen"
                } else {
                    "Bring back"
                },
            ),
        ] {
            context = context.bind([Stroke::plain(UiKeyCode::Character(key))], action);
            keys.push(row([
                box_of(
                    [text(key.to_ascii_uppercase().to_string(), 15., c.accent).bold()],
                    c.bg,
                    7.,
                ),
                text(caption, 14., c.fg),
            ]));
        }
        vec![
            row([
                text("BUILD LOG", 14., c.accent).bold(),
                N::label("").with_width(Fill(1.)),
                text(self.status, 15., c.muted),
            ]),
            list.with_component(context)
                .with_key("anchor-list")
                .with_height(Px(if w > 540. { 150. } else { 246. })),
            if w > 760. {
                row(keys).with_gap(16.)
            } else {
                N::column(keys)
            },
        ]
    }
}

#[derive(Component, PartialEq)]
struct WorkspaceSettings(TabGroup);
fn mount_workspace(world: &mut World, s: &Site) {
    let Some(parent) = keyed(world, "workspace-demo") else {
        world.remove_resource::<Workspace>();
        return;
    };

    let opts = s.demos.settings("workspace", "workspace");
    let mut group = TabGroup::new("editor", vec!["scene".into(), "layers".into()]);
    group.active = Some(opts.text("Active").into());
    group.options.reorderable = opts.yes("Reorder");
    group.options.movable = opts.yes("Movable");
    group.options.accepts_drops = opts.yes("Allow drops");
    group.options.show_single_tab = opts.yes("Single tab");
    let current = WorkspaceSettings(group.clone());
    if world.get::<WorkspaceSettings>(parent) == Some(&current)
        && world.contains_resource::<Workspace>()
    {
        return;
    }
    world.entity_mut(parent).insert(current);
    let layout = WorkspaceLayout::new(DockNode::Tabs(group));
    if let Some(mut workspace) = world.get_resource_mut::<Workspace>() {
        workspace.set_mount_parent(parent);
        if let Err(e) = workspace.restore(layout) {
            warn!("{e:?}");
        }
        return;
    }
    if let Ok(mut workspace) = Workspace::new(layout) {
        workspace.set_mount_parent(parent);
        workspace.register_pane("scene", "Scene", |world, parent| {
            let _ = WidgetTree::new(N::text_field_with_placeholder("Scene name", "Garden"))
                .spawn(world, Some(parent));
        });
        workspace.register_pane("layers", "Layers", |world, parent| {
            let _ = WidgetTree::new(N::checkbox("Visible", true)).spawn(world, Some(parent));
        });
        world.insert_resource(workspace);
    }
}
