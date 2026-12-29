use super::*;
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
    let value = s.demos.value(s.current(), id);
    let setting = value as f32;
    let mut items = Vec::new();
    match id {
        "selection-identity" => items.extend(s.anchors.view(c, w, setting)),
        "live-layout" => {
            let size = if s.scale_up { setting * 1.6 } else { setting };
            items.push(text("Relative widths", 18., c.fg).bold());
            for (caption, length, tint) in [
                ("36 vw", UiUnits::vw(36.), c.accent),
                (
                    "16 em",
                    UiUnits::em(16.),
                    bbui_style::Rgba(0.52, 0.65, 1., 1.),
                ),
                (
                    "18 rem",
                    UiUnits::rem(18.),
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
                .with_timeout(std::time::Duration::from_millis(1200))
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
                "Focus the text above and press G twice within 1.2 seconds to change the local font size.",
                c.muted,
            ));
            let state = if s.waiting {
                "G    ›    Waiting for the second G…"
            } else if s.timed_out {
                "Time expired    ·    Press G to try again"
            } else if s.scale_up {
                "G  G    ·    Local font enlarged to 24 px"
            } else {
                "Ready    ·    Press G twice"
            };
            items.push(box_of([text(state, 15., c.accent)], c.bg, 12.).with_width(Fill(1.)));
        }
        "foundations" | "performance" => {
            items.push(
                N::element(Signal(12))
                    .with_key("signal")
                    .with_width(Fill(1.)),
            );
            items.push(
                s.list.view(|&i| {
                    let mut row = vec![N::label(format!("Entry {:05}", i + 1)).bold()];
                    if i.is_multiple_of(3) {
                        row.push(N::wrapped_label("This entry adds a second line. Resize the window to remeasure the visible rows.").muted().text_sm());
                    }
                    N::column(row).p(2).gap(1)
                })
                    .with_key("demo-list")
                    .with_height(Px(setting)),
            );
        }
        "selection-surface" => {
            let mut markdown = Markdown::new(
                "**BBUI** keeps the original text available for [selection](live-layout.md) and copying.",
            );
            markdown.size = setting;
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
                    .with_height(Px(setting)),
            );
        }
        "terminal" => items.push(
            N::column([])
                .with_key(format!("session-{value}"))
                .with_height(Px((setting + 5.) * 7. + 16.))
                .with_width(Fill(1.)),
        ),
        "toasts" => {
            items.push(c.button("Show notification", "notify", true));
            items.push(s.toasts.view(s.window));
        }
        "commands" => {
            use bbui::widgets::MenuEntry;
            items.push(N::menu(
                "Navigate to",
                ["ornament", "lcars", "eva", "buttons", "colors", "curves"]
                    .into_iter()
                    .take(value as usize)
                    .map(|id| MenuEntry::command(id, id.to_uppercase())),
            ));
        }
        "effects" => {
            let mut effect =
                bbui::widgets::UiTextEffects::gradient([c.accent, c.fg, c.muted, c.accent]);
            if !s.reduced {
                effect = effect.with_cycle(3.);
            }
            items.push(text("Chromatic", setting.min(inner / 5.6), c.fg).with_text_effects(effect));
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
                        c.button(v, &format!("design:{v}"), format!("{:?}", s.design) == *v)
                            .with_width(Fill(1.))
                    }))
                    .with_height(Px(36.)),
                );
            }
            items.push(c.button("Replay growth", "replay", true));
        }
        "eva" => {
            let mut field = EvaHexField::new(EvaTheme::new(EvaPreset::Original, c.kind));
            field.mode = HexFieldMode::Spread;
            field.title = Some("PROPAGATION".into());
            field.eyebrow = Some("EVA  /  FIELD MONITOR".into());
            field.cell_radius = setting;
            field.progress = 0.42;
            items.push(
                field
                    .view()
                    .with_key("field")
                    .with_height(Px((inner * 0.56).clamp(270., 440.)))
                    .with_width(Fill(1.)),
            );
        }
        "lcars" => {
            let t = LcarsTheme::default();
            let a = t.palette.upper;
            let b = t.highlight;
            let header = N::row([
                t.elbow(Corner::TopLeft, a),
                N::column([
                    t.rail([(a, Fill(1.)), (b, Px(42.))]),
                    t.label_in(bbui_lcars::TextRole::Readout, "SCIENCE", b),
                ])
                .with_gap(18.)
                .with_width(Fill(1.)),
            ])
            .with_height(Px(104.));
            let keys = t.button_bank([
                t.pill_button("SCAN", a)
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
            theme.corner_radius = setting;
            items.push(
                N::column([
                    c.button("Add one", "increment", true)
                        .with_height(Px(54.))
                        .with_style(view::style(c.bg, c.accent, 16., setting)),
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
                height: setting,
                menu_label: "Go to".into(),
                show_window_controls: false,
                ..default()
            };
            items.push(DesktopChrome::new("BBUI editor").view_with(&registry, &appearance));
        }
        "architecture" | "widget-packages" => items.push(
            N::column([
                view::prose("Widget tree", c.muted),
                c.button("Dispatch event", "increment", true),
                view::prose(format!("Events received   {}", s.count()), c.accent),
            ])
            .with_gap(setting),
        ),
        "invalidation" => {
            items.push(view::prose(
                "Edit progress to update the fill without moving the surrounding labels.",
                c.muted,
            ));
            items.push(
                N::progress(setting / 100.)
                    .with_width(Fill(1.))
                    .with_height(Px(26.)),
            );
        }
        "world-space" => {
            items.push(view::prose(
                "2:1 surface preview. The native example maps this panel to a mesh.",
                c.muted,
            ));
            items.push(
                box_of(
                    [
                        c.button("Activate", "increment", true),
                        text(format!("Hits   {}", s.count()), 15., c.fg),
                    ],
                    c.bg,
                    8.,
                )
                .with_width(Px(setting.min(inner)))
                .with_height(Px(setting.min(inner) / 2.)),
            );
        }
        "workspace" => items.push(
            N::column([])
                .with_key("workspace-demo")
                .with_width(Fill(1.))
                .with_height(Px(setting)),
        ),
        "accessibility" => {
            items.push(
                c.button("Activate", "increment", true)
                    .with_height(Px(setting))
                    .with_accessible_name("Increment activation count"),
            );
            items.push(view::prose(
                format!(
                    "Activations   {}   ·   Focus with Tab, then press Space.",
                    s.count()
                ),
                c.muted,
            ));
        }
        "buttons" => items.push(
            row([
                c.button(&format!("Add {value}"), "increment", true),
                c.button("Reset", "reset", false)
                    .with_style(view::style(c.fg, c.line, 14., 6.)),
                text(s.count().to_string(), 20., c.accent),
            ])
            .with_height(Px(42.)),
        ),
        "inputs" => {
            items.push(
                N::text_field_with_placeholder("Type something", "")
                    .with_width(Fill(1.))
                    .with_height(Px(40.)),
            );
            items.push(
                N::text_area("Notes", "A native multiline text field.")
                    .with_height(Px(setting))
                    .with_width(Fill(1.)),
            );
        }
        "selection" => {
            let entries = [
                row([
                    N::switch("", true)
                        .with_accessible_name("Notifications")
                        .with_width(Px(48.)),
                    text("Notifications", 15., c.fg),
                ])
                .with_width(Px(168.))
                .with_height(Px(36.)),
                N::checkbox("Auto save", false).with_width(Px(124.)),
                N::choice_tabs(ChoiceTabs::new(["List", "Grid"], 0))
                    .with_width(Px(setting.min(inner))),
            ];
            items.push(if inner > 320. + setting {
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
                N::slider_range("Opacity", 0.65, 0., 1., f64::from(value) / 100.)
                    .with_width(Fill(1.))
                    .with_height(Px(44.)),
            );
            items.push(
                row([
                    text("Columns", 15., c.fg).with_width(Px(86.)),
                    N::stepper("Columns", 3., 1., 8., 1.).with_width(Fill(1.)),
                ])
                .with_height(Px(36.)),
            );
        }
        "exact-numbers" => items.push(
            N::exact_i64("Integer", (1_i64 << 53) + i64::from(value))
                .with_width(Fill(1.))
                .with_height(Px(36.)),
        ),
        "motion" => items.push(
            N::indeterminate_progress()
                .with_width(Fill(1.))
                .with_height(Px(setting)),
        ),
        "colors" => {
            let mut ramp = ColorRamp::default();
            ramp.add_stop(setting / 100., bbui_style::Rgba(0.16, 0.75, 0.69, 1.));
            items.push(
                N::color_ramp("Gradient", ramp)
                    .with_width(Fill(1.))
                    .with_height(Px(200.))
                    .text_size(13.),
            );
            items.push(
                N::hsv_color_default("Color")
                    .with_width(Fill(1.))
                    .with_height(Px(if inner < 432. { 376. } else { 244. }))
                    .text_size(13.),
            );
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
                            TableColumn::new("Layer", 145.),
                            TableColumn::new("Index", 110.),
                        ],
                        rows,
                        row_height: value as u32,
                        ..default()
                    },
                )
                .with_height(Px(5. * setting + 22.))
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
                    expanded: true,
                    enabled: true,
                })
                .collect();
            items.push(
                N::tree("Scene", TreeModel { nodes, ..default() })
                    .with_height(Px(120.))
                    .with_width(Fill(1.)),
            );
        }
        "node-graph" => {
            let mut g = NodeGraph::default();
            g.zoom = setting / 100.;
            let a = g.add_node_with_category(
                "Noise",
                [20., 40.],
                vec![NodeSocket::output("Value", SocketType::Float)],
                NodeCategory::Texture,
            );
            let b = g.add_node_with_category(
                "Ramp",
                if w > 480. { [250., 100.] } else { [48., 160.] },
                vec![NodeSocket::input("Factor", SocketType::Float)],
                NodeCategory::Color,
            );
            let _ = g.create_link(a, 0, b, 0);
            items.push(
                N::node_graph("Shader graph", g)
                    .with_height(Px(350.))
                    .with_width(Fill(1.)),
            );
        }
        "curves" => {
            let mut curve = CurveEditor::default();
            curve.add_point(0.5, setting / 100.);
            items.push(
                N::curve_editor("Envelope", curve)
                    .with_height(Px((inner * 0.58).clamp(245., 360.)))
                    .with_width(Fill(1.)),
            );
        }
        _ => return text(format!("Unknown example {id}"), 14., c.muted),
    }
    items.push(s.demos.controls(s.current(), id, c));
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

pub fn mount_sessions(world: &mut World, s: &Site) {
    mount_workspace(world);
    let font = s.demos.value("terminal", "terminal") as f32;
    use bbui::terminal::{CellMetrics, Terminal, TerminalView};
    if let Some(e) = keyed(world, &format!("session-{font}"))
        && world.get::<TerminalView>(e).is_none()
        && let Ok(mut term) = Terminal::new(60, 7)
    {
        term.feed(b"\x1b[36mBBUI\x1b[0m  /  recorded session\r\n\r\n$ cargo check\r\n    \x1b[32mChecking\x1b[0m bbui\r\n    \x1b[32mFinished\x1b[0m dev profile\r\n$ ");
        world.entity_mut(e).insert((
            bbui_core::UiFocusable,
            TerminalView::new(
                term,
                CellMetrics {
                    width: font * 0.57,
                    height: font + 5.,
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
    fn view(&self, c: &Skin, w: f32, padding: f32) -> Vec<N> {
        let line = self.line.clone();
        let colors = (c.muted, c.accent, c.fg, c.selected, c.bg);
        let list = self.list.view(move |&key| {
            let (caption, value, color) = match key {
                "compiler" => ("Compiler", "Compiled  ·  183 modules", colors.0),
                "renderer" => ("Renderer", "", colors.1),
                "assets" => ("Assets", "Loaded  ·  42 textures", colors.0),
                name => (name, "Cached", colors.0),
            };
            let heading = text(caption, 16., color).bold().with_width(Px(115.));
            let value = if key == "renderer" {
                N::document(&line).with_style(view::style(
                    colors.2,
                    bbui_style::Rgba(0., 0., 0., 0.),
                    17.,
                    0.,
                ))
            } else {
                text(value, 17., colors.2)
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
                if key == "renderer" {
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

fn mount_workspace(world: &mut World) {
    let Some(parent) = keyed(world, "workspace-demo") else {
        world.remove_resource::<Workspace>();
        return;
    };
    if world.contains_resource::<Workspace>() {
        return;
    }
    let layout = WorkspaceLayout::new(DockNode::Tabs(TabGroup::new(
        "editor",
        vec!["scene".into(), "layers".into()],
    )));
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
