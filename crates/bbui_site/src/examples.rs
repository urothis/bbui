use super::*;
use bbui::widgets::Interpolation;
use bbui_layout::UiEdges;
use playground::Settings;
pub(crate) fn interpolation(opts: Settings) -> Interpolation {
    match opts.text("Interpolation") {
        "Smooth" => Interpolation::Smooth,
        "Constant" => Interpolation::Constant,
        _ => Interpolation::Linear,
    }
}

use UiLength::{Fill, Px};
use view::{N, Skin, box_of, row, text};

pub fn preview(id: &str, s: &Site, c: &Skin, w: f32) -> N {
    build_preview(id, s, c, w).with_key(format!("preview:{}/{id}", s.current()))
}
fn build_preview(id: &str, s: &Site, c: &Skin, w: f32) -> N {
    let available = w;
    let pinned = s.demos.open(s.current(), id)
        && available >= 820.
        && !matches!(
            id,
            "workspace" | "assistant" | "foundations" | "selection-identity" | "performance"
        );
    let w = if pinned {
        (available * 0.54).max(420.)
    } else {
        w
    };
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
    let items = (opts.recipe.preview)(opts, s, c, inner, id);
    let revision = s.demos.revision(s.current(), id);
    let mut items = vec![
        N::column(items)
            .with_width(Fill(1.))
            .with_gap(12.)
            .with_key(format!("content:{}/{id}/{revision}", s.current())),
    ];
    if id == "signal" {
        let side_by_side = available >= 640.;
        let width = if side_by_side {
            (available - 1.) * 0.5
        } else {
            available
        };
        items.push(s.demos.controls("", id, c, width - 32., true));
        let preview = N::column(items)
            .with_padding(UiEdges::all(16.))
            .with_gap(16.)
            .with_width(Fill(1.));
        let code = CodeBlock::new("rust", opts.snippet())
            .embedded()
            .with_padding(UiEdges::all(16.))
            .with_width(Fill(1.));
        let content = if side_by_side {
            SplitPane::new(SplitAxis::Horizontal, c.line).view(preview, code)
        } else {
            N::column([
                preview,
                N::column([])
                    .with_width(Fill(1.))
                    .with_height(Px(1.))
                    .with_rect_fill(c.line, 0.),
                code,
            ])
            .with_gap(0.)
        };
        let frame =
            content
                .with_width(Fill(1.))
                .with_paint(bbui_render::Primitive::RoundedBorder {
                    rect: bbui_render::ClipRect {
                        x: 0.,
                        y: 0.,
                        width: 1.,
                        height: 1.,
                    },
                    width: 1.,
                    radius: 10.,
                    color: c.line,
                });
        return N::column([frame])
            .with_width(Px(available))
            .with_rect_fill(c.panel, 10.);
    }
    if pinned {
        let width = available - w - 16.;
        let editor = N::scroll([s.demos.controls(s.current(), id, c, width - 28., true)])
            .with_key(format!("options:{id}"))
            .with_width(Px(width))
            .with_height(Px((s.size.y - 315.).clamp(320., 680.)))
            .with_padding(UiEdges::all(12.))
            .with_style(view::style(c.fg, c.panel, 15., 8.));
        let demo = N::column([
            box_of(items, c.panel, 14.).with_width(Fill(1.)),
            CodeBlock::new("rust", opts.snippet()).responsive(),
        ])
        .with_gap(14.)
        .with_width(Px(w));
        return N::row([demo, editor])
            .with_align_items(bbui_layout::UiAlign::Start)
            .with_width(Fill(1.))
            .with_gap(16.);
    }
    items.push(s.demos.controls(s.current(), id, c, inner, false));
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

pub(crate) fn session_key(id: &str) -> String {
    format!("session:{id}")
}
pub fn mount_sessions(world: &mut World, s: &Site) {
    mount_workspace(world, s);
    if s.current() != "terminal" {
        return;
    }
    for id in ["terminal", "ansi", "log"] {
        mount_terminal(world, id, s.demos.settings("terminal", id));
    }
}
#[derive(Component, Clone, PartialEq)]
struct TerminalSettings(playground::Values);
fn mount_terminal(world: &mut World, id: &str, opts: Settings) {
    let font = opts.f("Font size");
    use bbui::terminal::{CellMetrics, Terminal, TerminalView};
    let settings = TerminalSettings(opts.values.cloned().unwrap_or_default());
    if let Some(e) = keyed(world, &session_key(id))
        && world.get::<TerminalSettings>(e) != Some(&settings)
        && let Ok(mut term) = Terminal::new(opts.n("Columns") as usize, opts.n("Rows") as usize)
    {
        match id {
            "ansi" => {
                let weight = if opts.yes("Bold") { 1 } else { 22 };
                term.feed(
                    format!(
                        "\x1b[{weight};{};{}m {} \x1b[0m\r\nNormal text",
                        opts.n("Foreground"),
                        opts.n("Background"),
                        opts.text("Text")
                    )
                    .as_bytes(),
                );
            }
            "log" => {
                for i in 1..=opts.n("Lines") {
                    let flag = if i % opts.n("Warning every") == 0 {
                        "\x1b[33mWARN"
                    } else {
                        "\x1b[32m OK "
                    };
                    term.feed(format!("{flag}\x1b[0m {} {i:02}\r\n", opts.text("Task")).as_bytes());
                }
            }
            _ => {
                let (cyan, green, reset) = if opts.yes("Color") {
                    ("\x1b[36m", "\x1b[32m", "\x1b[0m")
                } else {
                    ("", "", "")
                };
                let cmd = opts.text("Command");
                term.feed(format!("{cyan}BBUI{reset}  /  recorded session\r\n\r\n$ {cmd}\r\n    {green}Checking{reset} bbui\r\n    {green}Finished{reset} dev profile\r\n$ ").as_bytes());
            }
        }
        world.entity_mut(e).insert((
            settings,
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
pub struct Signal(pub u32);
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
    pub(crate) fn view(&self, c: &Skin, w: f32, opts: Settings) -> Vec<N> {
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
struct WorkspaceSettings(TabGroup, bool);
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
    let current = WorkspaceSettings(group.clone(), s.size.x < 660.);
    if world.get::<WorkspaceSettings>(parent) == Some(&current)
        && world.contains_resource::<Workspace>()
    {
        return;
    }
    world.entity_mut(parent).insert(current);
    let layout = WorkspaceLayout::new(DockNode::Split {
        id: "workbench".into(),
        axis: if s.size.x < 660. {
            SplitAxis::Vertical
        } else {
            SplitAxis::Horizontal
        },
        children: vec![
            DockNode::Tabs(group),
            DockNode::Tabs(TabGroup::new("properties", vec!["details".into()])),
        ],
        shares: vec![0.56, 0.44],
    });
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
        workspace.register_pane("details", "Inspector", |world, parent| {
            let _ = WidgetTree::new(N::column([
                N::label("Opacity"),
                N::slider_range("", 0.7, 0., 1., 0.05)
                    .with_height(Px(38.))
                    .with_width(Fill(1.)),
            ]))
            .spawn(world, Some(parent));
        });
        world.insert_resource(workspace);
    }
}
