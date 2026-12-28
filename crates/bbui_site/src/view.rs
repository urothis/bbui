use super::*;
use UiLength::{Fill, Px};
pub use bbui::prelude::WidgetNode as N;
use bbui_layout::{UiAlign, UiEdges};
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
fn rgb(n: u32) -> Rgba {
    Rgba(
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        1.,
    )
}
impl Skin {
    fn theme(&self) -> Theme {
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
    N::row(children)
        .with_gap(10.)
        .with_align_items(UiAlign::Center)
}
pub fn art(s: &Site, h: f32) -> N {
    N::column([])
        .with_key("art")
        .with_component(ornament_paint(s.handle.clone()))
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
    let intro=N::column([
        text("BEVY    /    RUST    /    WEBGPU",12.,c.accent),
        text("BBUI",if w<500.{52.}else{72.},c.fg),
        prose("Build interfaces in Rust. Compose native controls, editors and procedural visuals in one Bevy application.",c.fg),
        N::action_row([
            c.button("Get started","go:getting-started",true).with_height(Px(40.)),
            c.link("Widgets","widgets").with_height(Px(40.))
        ])
    ]).with_gap(10.).with_width(Fill(1.));
    let hero = if w > 668. {
        let width = (w * 0.52).min(530.);
        row([
            intro,
            art(s, width * 0.72)
                .with_width(Px(width))
                .with_height(UiLength::Auto)
                .aspect_ratio(1., 0.72),
        ])
        .with_gap(28.)
        .with_height(Px((width * 0.72).max(275.)))
    } else {
        N::column([intro, art(s, (w * 0.72).min(350.))]).with_gap(18.)
    };
    let mut cards = vec![];
    for (n, path, desc, ink) in [
        (
            "01   Ornaments",
            "ornament",
            "Grow a seeded botanical pattern on the GPU.",
            c.accent,
        ),
        (
            "02   EVA",
            "eva",
            "Watch a signal travel through a hex field.",
            if s.light {
                rgb(0x993900)
            } else {
                rgb(0xffad68)
            },
        ),
        (
            "03   LCARS",
            "lcars",
            "Try a console with curved rails and command keys.",
            if s.light {
                rgb(0x6942ab)
            } else {
                rgb(0xc1a6ff)
            },
        ),
    ] {
        cards.push(
            box_of(
                [
                    text(n, 20., ink),
                    prose(desc, c.muted).with_height(Px(if w > 660. && w < 970. {
                        64.
                    } else {
                        44.
                    })),
                    c.link("Open example", path)
                        .with_style(style(ink, c.bg, 14., 5.))
                        .with_width(Px(136.))
                        .with_height(Px(36.)),
                ],
                c.panel,
                18.,
            )
            .with_width(Fill(1.)),
        );
    }
    vec![
        hero,
        box_of([], c.line, 0.).with_height(Px(1.)),
        text("Live examples", 26., c.fg),
        if w > 660. {
            N::row(cards)
                .with_gap(14.)
                .with_height(Px(if w < 970. { 192. } else { 172. }))
        } else {
            N::column(cards).with_gap(10.)
        },
        text("Try the controls", 25., c.fg),
        examples::preview("selection", s, c, w),
        prose(
            "This whole window runs on BBUI. Choose a topic in the sidebar or use Ctrl K to search.",
            c.muted,
        ),
    ]
}
pub fn tree(s: &mut Site) -> WidgetTree {
    let c = Skin::new(s.light);
    let w = s.size.x;
    let mut shell = AppShell::new(w, s.size.y).navigation(sidebar(s, &c));
    let small = shell.drawer.collapsed(w);
    shell.drawer.open = s.drawer && s.query.is_empty();
    let mobile = w < 570.;
    let outline = !s.current().is_empty() && s.query.is_empty();
    let pad = if mobile { 16. } else { 36. };
    let content = (shell.content_width(outline) - 2. * pad).max(150.);
    let mut top = vec![];
    if small {
        top.push(c.button("Menu", "menu", s.drawer));
    }
    if !mobile {
        top.push(
            c.button("BBUI", "go:", true)
                .with_style(style(c.accent, c.panel, 25., 0.)),
        );
        top.push(text("Documentation", 15., c.muted));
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
        .with_padding(UiEdges::all(pad))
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
