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
    let mut items = Vec::new();
    match id {
        "selection-identity"=>items.extend(s.anchors.view(c,w)),
        "live-layout" => {
            let size = if s.scale_up { 24. } else { 15. };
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
                    .selectable(92.)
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
                "Ready    ·    Local font 15 px"
            };
            items.push(box_of([text(state, 15., c.accent)], c.bg, 12.).with_width(Fill(1.)));
        }
        "foundations" => {
            items.push(
                N::element(Signal(12))
                    .with_key("signal")
                    .with_width(Fill(1.)),
            );
            fn entry_text(i: usize) -> Vec<String> {
                let mut labels = vec![format!("Entry {:05}", i + 1)];
                if i.is_multiple_of(3) {
                    labels.push("This entry adds a second line. Resize the window to remeasure the visible rows.".into());
                }
                labels
            }
            let row = |i| {
                let mut labels = entry_text(i).into_iter();
                let mut row = vec![N::label(labels.next().unwrap_or_default()).bold()];
                if let Some(detail) = labels.next() {
                    row.push(N::wrapped_label(detail).muted().text_sm());
                }
                N::column(row).p(2).gap(1)
            };
            items.push(
                s.list.view_with_text(row, entry_text)
                    .with_key("demo-list")
                    .with_height(Px(285.)),
            );
        }
        "selection-surface" => items.push(
            Markdown::new("**BBUI** keeps the original text available for [selection](live-layout.md) and copying.")
                .selectable(86.),
        ),
        "assistant" => {
            items.push(view::prose(
                "Offline conversation. Send a message for a local sample reply.",
                c.muted,
            ));
            items.push(
                s.chat
                    .widget_tree(&chat::GeneratedCatalog::default())
                    .root
                    .with_height(Px(510.)),
            );
        }
        "terminal" => items.push(
            N::column([])
                .with_key("session")
                .with_height(Px(150.))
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
                ["ornament", "lcars", "eva"]
                    .into_iter()
                    .map(|id| MenuEntry::command(id, id.to_uppercase())),
            ));
        }
        "effects" => {
            let mut effect =
                bbui::widgets::UiTextEffects::gradient([c.accent, c.fg, c.muted, c.accent]);
            if !s.reduced {
                effect = effect.with_cycle(3.);
            }
            items.push(
                text("Chromatic", if w < 480. { 34. } else { 56. }, c.fg).with_text_effects(effect),
            );
        }
        "ornament" => {
            items.push(art(s, (w * 0.72).min(580.)));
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
            field.cell_radius = 15.;
            field.progress = 0.42;
            items.push(
                field
                    .view()
                    .with_key("field")
                    .with_height(Px(300.))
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
                            format!("SCANS    {:03}", s.count),
                            b,
                        ),
                    ],
                    t.palette.background,
                    12.,
                )
                .with_theme_scope(t.scope()),
            );
        }
        "buttons" => items.push(
            row([
                c.button("Add one", "increment", true),
                c.button("Reset", "reset", false)
                    .with_style(view::style(c.fg, c.line, 14., 6.)),
                text(s.count.to_string(), 20., c.accent),
            ])
            .with_height(Px(42.)),
        ),
        "inputs" => {
            items.push(N::text_field_with_placeholder("Type something", ""));
            items.push(
                N::text_area("Notes", "A native multiline text field.").with_height(Px(100.)),
            );
        }
        "selection" => {
            let entries = [
                N::switch("Notifications", true).with_width(Px(158.)),
                N::checkbox("Auto save", false).with_width(Px(124.)),
                N::choice_tabs(ChoiceTabs::new(["List", "Grid"], 0)).with_width(Px(156.)),
            ];
            items.push(if w > 536. {
                row(entries).with_height(Px(44.))
            } else {
                N::column(entries).with_gap(10.)
            });
        }
        "modal-dialog" => items.push(c.button("Open dialog", "dialog", true)),
        "sliders" => {
            items.push(N::slider_range("Opacity", 0.65, 0., 1., 0.01));
            items.push(N::stepper("Columns", 3., 1., 8., 1.));
        }
        "exact-numbers" => items.push(N::exact_i64("Signed integer", 9007199254740993)),
        "motion" => items.push(N::indeterminate_progress().with_height(Px(20.))),
        "colors" => {
            items.push(N::color_ramp_default("Gradient").with_height(Px(90.)));
            items.push(N::hsv_color_default("Color").with_height(Px(210.)));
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
                        row_height: 27,
                        ..default()
                    },
                )
                .with_height(Px(158.)),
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
            items.push(N::tree("Scene", TreeModel { nodes, ..default() }).with_height(Px(120.)));
        }
        "node-graph" => {
            let mut g = NodeGraph::default();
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
            items.push(N::node_graph("Shader graph", g).with_height(Px(310.)));
        }
        "curves" => items.push(N::curve_editor_default("Envelope").with_height(Px(254.))),
        _ => return text(format!("Unknown example {id}"), 14., c.muted),
    }
    box_of(items, c.panel, 14.).with_width(Fill(1.))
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
            content: chat::PartContent::Text(text),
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

pub fn mount_terminal(world: &mut World) {
    use bbui::terminal::{CellMetrics, Terminal, TerminalView};
    if let Some(e) = keyed(world, "session")
        && world.get::<TerminalView>(e).is_none()
        && let Ok(mut term) = Terminal::new(60, 7)
    {
        term.feed(b"\x1b[36mBBUI\x1b[0m  /  recorded session\r\n\r\n$ cargo check\r\n    \x1b[32mChecking\x1b[0m bbui\r\n    \x1b[32mFinished\x1b[0m dev profile\r\n$ ");
        world.entity_mut(e).insert((
            bbui_core::UiFocusable,
            TerminalView::new(
                term,
                CellMetrics {
                    width: 8.,
                    height: 19.,
                },
                14.,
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
    pub list: KeyedList<&'static str>,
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
    fn view(&self, c: &Skin, w: f32) -> Vec<N> {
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
                14.,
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
