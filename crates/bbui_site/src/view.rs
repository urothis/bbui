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
    pub fn code(&self, lang: &str, source: impl Into<String>) -> CodeBlock {
        let [keyword, literal, ty] = match self.kind {
            ThemeKind::Light => [0x8037a5, 0x006e50, 0x165f9b],
            _ => [0xf49cc0, 0xf3c692, 0x93d2fd],
        }
        .map(rgb);
        CodeBlock::new(lang, source).with_palette(CodeBlockPalette {
            fg: self.fg,
            panel: self.panel,
            accent: self.accent,
            selected: self.selected,
            muted: self.muted,
            line: self.line,
            keyword,
            literal,
            ty,
        })
    }
    pub fn palette(&self) -> ShellPalette {
        ShellPalette::from(&self.theme())
    }
    fn new(light: bool) -> Self {
        let [fg, bg, panel, muted, accent, selected, line] = if light {
            [
                0x101f30, 0xf8fbfc, 0xedf4f6, 0x3a5366, 0x006c50, 0xc4f6dd, 0xc3d4d9,
            ]
        } else {
            [
                0xf8f9fb, 0x080e1b, 0x111a24, 0xc3ccdc, 0x72f6b9, 0x153936, 0x33404d,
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
    let wide = w >= 998.;
    let demo_width = if wide { w * 0.598 } else { w };
    let column = if wide { w - demo_width - 24. } else { w };
    let size = (column / if wide { 6.85 } else { 7.2 }).clamp(29., 67.);
    let title = N::row([
        text("Build UI in", size, c.fg)
            .bold()
            .with_letter_spacing(-size * 0.045),
        text("Rust.", size, c.accent)
            .bold()
            .with_letter_spacing(-size * 0.045),
    ])
    .with_gap(size * 0.22);
    let compact = column < 375.;
    let start = c
        .button("Get started  →", "go:getting-started", false)
        .with_style(style(c.bg, c.accent, if compact { 16. } else { 20. }, 9.))
        .bold()
        .with_width(if compact { Fill(1.2) } else { Px(196.) });
    let examples = c
        .link("Examples", "feature-inventory")
        .with_style(style(c.fg, c.bg, if compact { 16. } else { 20. }, 9.))
        .bold()
        .with_visual_effects(
            UiVisualEffects::default().with_border(UiBorderEffect::solid(c.muted, 1.2, 9.)),
        )
        .with_width(if compact { Fill(1.) } else { Px(158.) });
    let h = if compact { 46. } else { 52. };
    let intro = N::column([
        title,
        text(
            "Native and web. One widget tree.",
            (column / 15.45).min(29.),
            c.muted,
        )
        .with_letter_spacing(-0.45),
        N::column([]).with_height(Px(if wide { 24. } else { 4. })),
        row([start.with_height(Px(h)), examples.with_height(Px(h))])
            .with_gap(if compact { 12. } else { 18. })
            .with_height(Px(h))
            .with_width(Fill(1.)),
    ])
    .with_width(Fill(1.))
    .with_gap(10.)
    .with_padding(UiEdges {
        left: if wide { 5. } else { 0. },
        bottom: if wide { 7. } else { 0. },
        ..default()
    });
    let demo = examples::preview("signal", s, c, demo_width);
    let mut nodes = vec![
        if wide {
            N::row([intro, demo])
                .with_width(Fill(1.))
                .with_gap(24.)
                .with_align_items(bbui_layout::UiAlign::Center)
        } else {
            N::column([intro, demo]).with_gap(26.).with_width(Fill(1.))
        },
        N::column([]).with_height(Px(if wide { 22. } else { 2. })),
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
fn content_size(s: &Site, shell: &AppShell, outline: bool, landing: bool) -> (f32, f32, f32) {
    let mobile = s.size.x < 570.;
    let pad = if mobile {
        16.
    } else if landing {
        28.
    } else {
        36.
    };
    let available = (shell.content_width(outline) - 2. * pad).max(150.);
    let limit = match s.current() {
        "ornament" => available,
        "" => 1240.,
        _ => 960.,
    };
    let content = available.min(limit);
    (pad, content, available)
}
pub fn prepare(s: &mut Site) {
    if s.current() == "assistant" {
        let shell = AppShell::new(s.size.x, s.size.y).navigation(sidebar(s, &Skin::new(s.light)));
        let (_, width, _) = content_size(s, &shell, true, false);
        s.chat.set_viewport_width(width - 28.);
    }
}
pub fn tree(s: &Site) -> WidgetTree {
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
    let landing = s.current().is_empty() && s.query.is_empty() && !s.drawer;
    let (pad, content, available) = content_size(s, &shell, outline, landing);
    let gutter = pad + (available - content) * 0.5;
    let github = N::icon_button("", "BBUI on GitHub")
        .with_key("url:https://github.com/urothis/bbui")
        .with_accessible_name("BBUI on GitHub")
        .with_width(Px(40.))
        .with_height(Px(40.))
        .with_style(style(c.fg, Rgba(0., 0., 0., 0.), 14., 6.))
        .with_paint(bbui_render::Primitive::Icon {
            rect: bbui_render::ClipRect {
                x: 0.,
                y: 0.,
                width: 1.,
                height: 1.,
            },
            asset_id: s.github_icon,
            tint: c.fg,
        });
    let header = if !landing || small {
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
        top.push(github);
        row(top)
            .with_paint(surface(c.panel, 0.))
            .with_padding(UiEdges::all(14.))
            .with_height(Px(64.))
            .with_style(style(c.fg, c.panel, 15., 0.))
    } else {
        let nav = |name: &str, key: &str, width: f32| {
            c.button(name, key, false)
                .with_style(style(c.fg, c.bg, 17., 0.))
                .with_width(Px(width))
                .with_height(Px(54.))
        };
        let brand = N::column([
            c.button("BBUI", "go:", false)
                .with_style(style(c.fg, c.bg, 28., 0.))
                .bold()
                .with_width(Px(88.))
                .with_height(Px(60.)),
            N::column([])
                .with_width(Px(70.))
                .with_height(Px(3.))
                .with_rect_fill(c.accent, 0.),
        ])
        .with_gap(0.)
        .with_width(Px(88.))
        .with_align_items(bbui_layout::UiAlign::Center);
        let bar = row([
            brand,
            nav("Docs", "go:getting-started", 84.),
            nav("Examples", "go:feature-inventory", 102.),
            N::column([]).with_width(Fill(1.)),
            github,
        ])
        .with_width(Fill(1.))
        .with_height(Px(63.))
        .with_gap(16.);
        N::column([
            bar,
            N::column([])
                .with_width(Fill(1.))
                .with_height(Px(1.))
                .with_rect_fill(c.line, 0.),
        ])
        .with_gap(0.)
        .with_height(Px(64.))
        .with_padding(UiEdges::horizontal_vertical(gutter, 0.))
        .with_width(Fill(1.))
        .with_rect_fill(c.bg, 0.)
    };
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
        .with_padding(UiEdges::horizontal_vertical(
            gutter,
            if landing && !mobile { 31. } else { pad },
        ))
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
