use super::*;
use UiLength::{Fill, Px};
pub use bbui::prelude::WidgetNode as N;
use bbui_layout::UiEdges;
use bbui_style::{
    Rgba, ThemeKind, UiInlineStyle, UiStyleProperty as P, UiStyleValue as V, UiThemeScope,
};

pub struct Skin {
    pub fg: Rgba,
    pub bg: Rgba,
    pub panel: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub selected: Rgba,
    pub line: Rgba,
    pub kind: ThemeKind,
}
pub fn rgb(n: u32) -> Rgba {
    Rgba(
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        1.,
    )
}
impl Skin {
    pub fn theme(&self) -> Theme {
        Theme {
            background: self.bg,
            surface: self.panel,
            selection: self.selected,
            surface_hover: self.line,
            surface_pressed: self.selected,
            text: self.fg,
            text_muted: self.muted,
            accent: self.accent,
            border: self.line,
            focus: self.accent,
            disabled_surface: self.line,
            disabled: self.muted,
            corner_radius: 6.,
            ..Theme::new(self.kind)
        }
    }
    pub fn palette(&self) -> ShellPalette {
        ShellPalette::from(&self.theme())
    }
    fn new(light: bool) -> Self {
        let [fg, bg, panel, muted, accent, selected, line] = if light {
            [
                0x172434, 0xfafcfc, 0xeff4f5, 0x425d6b, 0x006c60, 0xd5eee9, 0xc7d7da,
            ]
        } else {
            [
                0xe9f1f5, 0x0e131a, 0x151d27, 0x9aafbf, 0x79e5cf, 0x173735, 0x293744,
            ]
        }
        .map(rgb);
        Self {
            fg,
            bg,
            panel,
            muted,
            accent,
            selected,
            line,
            kind: if light {
                ThemeKind::Light
            } else {
                ThemeKind::Dark
            },
        }
    }
    pub fn button(&self, name: &str, key: &str, selected: bool) -> N {
        let button = N::button(name)
            .with_key(key)
            .with_accessible_name(name)
            .rounded_md()
            .text_size(14.)
            .property(P::BorderWidth, V::Scalar(0.));
        if selected {
            button.primary()
        } else {
            button.surface().fg(bbui_style::ThemeColorToken::Text)
        }
    }
    pub fn link(&self, text: &str, path: &str) -> N {
        self.button(text, &format!("go:{path}"), false)
    }
}
pub fn style(fg: Rgba, bg: Rgba, size: f32, radius: f32) -> UiInlineStyle {
    let mut s = UiInlineStyle::default();
    for (p, v) in [
        (P::Background, V::Color(bg)),
        (P::Foreground, V::Color(fg)),
        (P::FontSize, V::Scalar(size)),
        (P::BorderWidth, V::Scalar(0.)),
        (P::CornerRadius, V::Scalar(radius)),
    ] {
        s.set(p, v);
    }
    s
}
pub fn text(value: impl Into<String>, size: f32, color: Rgba) -> N {
    N::label(value).with_style(style(color, Rgba(0., 0., 0., 0.), size, 0.))
}
pub fn prose(value: impl Into<String>, color: Rgba) -> N {
    N::wrapped_label(value)
        .with_style(style(color, Rgba(0., 0., 0., 0.), 16., 0.))
        .with_width(Fill(1.))
}
fn surface(color: Rgba, radius: f32) -> bbui_render::Primitive {
    bbui_render::Primitive::RoundedRect {
        rect: bbui_render::ClipRect {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
        },
        color,
        radius,
    }
}
pub fn box_of(children: impl IntoIterator<Item = N>, color: Rgba, pad: f32) -> N {
    Card {
        padding: pad,
        ..Card::new(color)
    }
    .view(children)
}
pub fn row(children: impl IntoIterator<Item = N>) -> N {
    N::toolbar(children).with_gap(10.)
}
pub fn art(s: &Site, id: &str, h: f32) -> N {
    N::column([])
        .with_key(format!("art:{id}"))
        .with_component(ornament_paint(s.artwork[id].clone()))
        .with_width(Fill(1.))
        .with_height(Px(h))
        .with_accessible_name("Procedural botanical illustration")
}
fn sidebar(s: &Site, c: &Skin) -> N {
    let mut nav = NavigationSidebar::new();
    let mut last = "";
    for page in PAGES {
        if last != page.section {
            last = page.section;
            nav = nav.section(last);
        }
        nav = nav.item(format!("go:{}", page.path), page.title);
    }
    nav.view(&format!("go:{}", s.current()), c.palette())
        .with_key("navigation")
}
fn home(s: &Site, c: &Skin, w: f32) -> Vec<N> {
    let wide = w >= 1010.;
    let size = if w < 500. { 44. } else { 66. };
    let intro = N::column([
        text("BBUI   /   RUST + BEVY", 13., c.accent).bold(),
        N::column([
            text("Build UI", size, c.fg).bold(),
            N::row([
                text("in", size, c.fg).bold(),
                text("Rust.", size, c.accent).bold(),
            ])
            .with_gap(size * 0.23),
        ]),
        text(
            "Native and web. One widget tree.",
            if w < 500. { 16. } else { 20. },
            c.muted,
        ),
        row([
            c.button("Get started", "go:getting-started", true)
                .with_height(Px(44.)),
            c.link("Browse examples", "feature-inventory")
                .with_height(Px(44.)),
        ]),
    ])
    .with_width(Fill(1.))
    .with_gap(20.);
    let demo = examples::preview("signal", s, c, if wide { w * 0.61 } else { w });
    let mut nodes = vec![
        if wide {
            N::row([intro, demo])
                .with_width(Fill(1.))
                .with_gap(32.)
                .with_align_items(bbui_layout::UiAlign::Center)
        } else {
            N::column([intro, demo]).with_gap(26.).with_width(Fill(1.))
        },
        box_of([], c.line, 0.).with_height(Px(1.)),
        text("Learning path", 26., c.fg),
    ];
    let steps = [
        (
            "01",
            "Make a counter",
            "buttons",
            "Give a button a stable key and handle the click.",
        ),
        (
            "02",
            "Arrange controls",
            "layout",
            "Compare a row with a column. Adjust spacing.",
        ),
        (
            "03",
            "Read input",
            "inputs",
            "Keep user edits as the screen changes.",
        ),
        (
            "04",
            "Give feedback",
            "motion",
            "Use progress, motion and messages.",
        ),
        (
            "05",
            "Build a screen",
            "workspace",
            "Combine panels, tabs and commands.",
        ),
        (
            "06",
            "Scale it up",
            "performance",
            "Explore a list of 10,000 records.",
        ),
    ];
    let cols = if w > 870. {
        3
    } else if w > 560. {
        2
    } else {
        1
    };
    for chunk in steps.chunks(cols) {
        let cards = chunk.iter().map(|&(i, title, path, desc)| {
            box_of(
                [
                    text(i, 14., c.accent).bold(),
                    text(title, 21., c.fg),
                    prose(desc, c.muted),
                    c.link("Open lesson", path)
                        .with_style(style(c.accent, c.bg, 14., 6.)),
                ],
                c.panel,
                18.,
            )
            .with_width(Fill(1.))
        });
        nodes.push(N::row(cards).with_width(Fill(1.)).with_gap(14.));
    }
    for &(id, title) in &catalog::HOME[1..] {
        nodes.push(text(title, 22., c.fg));
        nodes.push(examples::preview(id, s, c, w.min(960.)));
    }
    nodes.push(prose("BBUI draws this entire window, including the examples and code blocks. Search with Ctrl K or Cmd K.",c.muted));
    nodes
}
pub fn tree(s: &mut Site) -> WidgetTree {
    let c = Skin::new(s.light);
    let w = s.size.x;
    let mut shell = AppShell::new(w, s.size.y);
    if !s.current().is_empty() || !s.query.is_empty() || shell.drawer.collapsed(w) {
        shell = shell.navigation(sidebar(s, &c));
    }
    let small = shell.drawer.collapsed(w);
    shell.drawer.open = s.drawer && s.query.is_empty();
    let mobile = w < 570.;
    let outline = !s.current().is_empty() && s.query.is_empty();
    let pad = if mobile { 16. } else { 36. };
    let available = (shell.content_width(outline) - 2. * pad).max(150.);
    let limit = match s.current() {
        "ornament" => available,
        "" => 1240.,
        _ => 960.,
    };
    let content = available.min(limit);
    let gutter = pad + (available - content) * 0.5;
    let mut top = vec![];
    if small {
        top.push(c.button("Menu", "menu", s.drawer));
    }
    if !mobile {
        top.push(
            c.button("BBUI", "go:", true)
                .with_style(style(c.accent, c.panel, 25., 0.)),
        );
        top.push(c.link("Docs", "getting-started"));
        if w >= 900. {
            top.push(c.link("Examples", "feature-inventory"));
        }
    }
    top.push(
        N::text_field_with_placeholder(
            if mobile {
                "Search"
            } else {
                "Search docs     Ctrl K"
            },
            s.query.clone(),
        )
        .with_key("query")
        .with_component(
            KeyContext::new("site.search")
                .bind([Stroke::plain(UiKeyCode::ArrowDown)], "next")
                .bind([Stroke::plain(UiKeyCode::ArrowUp)], "previous")
                .bind([Stroke::plain(UiKeyCode::Enter)], "open"),
        )
        .with_width(Fill(1.))
        .with_height(Px(34.)),
    );
    top.push(c.button(if s.light { "Dark" } else { "Light" }, "theme", false));
    if !mobile {
        top.push(c.button("GitHub", "url:https://github.com/urothis/bbui", false));
    }
    let header = row(top)
        .with_paint(surface(c.panel, 0.))
        .with_padding(UiEdges::all(14.))
        .with_height(Px(64.))
        .with_style(style(c.fg, c.panel, 15., 0.));
    shell = shell.header(header);
    let mut headings = vec![];
    let current = page(s.current());
    browser::title(current.map_or("Page not found", |p| p.title));
    let nodes = if small && shell.drawer.open {
        vec![]
    } else if !s.query.is_empty() {
        let results = s.results();
        let size = s.page_size();
        let start = results.selected / size * size;
        let mut controls = vec![
            text(format!("Results   ·   {}", results.hits.len()), 22., c.fg).with_width(Fill(1.)),
        ];
        if start > 0 {
            controls.push(c.button("Previous", "previous-results", true));
        }
        if start + size < results.hits.len() {
            controls.push(c.button("Next", "next-results", true));
        }
        vec![row(controls), results.view(c.palette(), content, size)]
    } else if s.current().is_empty() {
        home(s, &c, content)
    } else if let Some(p) = current {
        if p.path == "assistant" {
            s.chat.set_viewport_width(content - 28.);
        }
        document::render(p, s, &c, content, &mut headings)
    } else {
        vec![text("Page not found", 26., c.fg), c.link("Go home", "")]
    };
    let reading = N::scroll(nodes)
        .with_key("reading")
        .with_accessible_name("Page content")
        .with_style(style(c.fg, c.bg, 16., 0.))
        .with_width(Fill(1.))
        .with_height(Fill(1.))
        .with_padding(UiEdges::horizontal_vertical(gutter, pad))
        .with_gap(18.);
    if outline {
        shell = shell.inspector(
            DocumentOutline {
                headings: &headings,
                active: s.active.as_deref(),
            }
            .view(&format!("go:{}", s.current()), c.palette())
            .with_key("outline"),
        );
    }
    WidgetTree::new(
        shell
            .view(reading)
            .with_style(style(c.fg, c.bg, 15., 0.))
            .with_theme_scope(UiThemeScope::new(c.theme())),
    )
}
