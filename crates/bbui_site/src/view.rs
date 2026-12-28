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
pub fn rgb(n: u32) -> Rgba {
    Rgba(
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        1.,
    )
}
impl Skin {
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
        N::button(name)
            .with_key(key.to_owned())
            .with_accessible_name(name)
            .with_style(style(
                if selected { self.accent } else { self.fg },
                if selected { self.selected } else { self.panel },
                14.,
                6.,
            ))
            .with_height(Px(34.))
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
    N::label(value)
        .with_style(style(color, Rgba(0., 0., 0., 0.), size, 0.))
        .with_height(Px((size * 1.4).ceil() + 3.))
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
    N::column(children)
        .with_paint(surface(color, 8.))
        .with_gap(12.)
        .with_padding(UiEdges::all(pad))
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
fn sidebar(s: &Site, c: &Skin, w: f32) -> N {
    let mut links = vec![];
    let mut last = "";
    for p in PAGES {
        if last != p.section {
            last = p.section;
            links.push(text("", 5., c.muted));
            links.push(text(format!("  {last}"), 11., c.accent));
        }
        links.push(
            c.button(p.title, &format!("go:{}", p.path), s.current() == p.path)
                .with_height(Px(31.))
                .with_width(Fill(1.)),
        );
    }
    N::scroll(links)
        .with_paint(surface(c.panel, 0.))
        .with_key("navigation")
        .with_accessible_name("Documentation navigation")
        .with_style(style(c.fg, c.panel, 14., 0.))
        .with_gap(3.)
        .with_padding(UiEdges::all(14.))
        .with_width(Px(w))
        .with_height(Fill(1.))
}
fn home(s: &Site, c: &Skin, w: f32) -> Vec<N> {
    let intro=N::column([
 text("BEVY    /    RUST    /    WEBGPU",12.,c.accent),
 text("BBUI",if w<500.{52.}else{72.},c.fg),
 prose("Build interfaces in Rust. Compose native controls, editors and procedural visuals in one Bevy application.",c.fg),
 row([c.button("Get started","go:getting-started",true).with_width(Px(122.)),c.link("Widgets","widgets").with_width(Px(100.))]).with_height(Px(42.))
 ]).with_gap(10.).with_width(Fill(1.));
    let hero = if w > 668. {
        let width = (w * 0.52).min(530.);
        row([intro, art(s, width * 0.72).with_width(Px(width))])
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
                    prose(desc, c.muted),
                    c.link("Open example", path)
                        .with_style(style(ink, c.bg, 14., 5.))
                        .with_height(Px(33.)),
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
            N::row(cards).with_gap(14.).with_height(Px(181.))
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
fn search(s: &Site, c: &Skin) -> Vec<N> {
    let q = s.query.to_lowercase();
    let mut out = vec![text("Search results", 30., c.fg)];
    for title_only in [true, false] {
        for p in PAGES {
            let title = p.title.to_lowercase().contains(&q);
            if title != title_only {
                continue;
            }
            let Some(line) = p
                .source
                .lines()
                .find(|l| l.to_lowercase().contains(&q))
                .or(if title { Some(p.section) } else { None })
            else {
                continue;
            };
            let preview: String = line.chars().take(125).collect();
            out.push(box_of(
                [c.link(p.title, p.path), prose(preview, c.muted)],
                c.panel,
                12.,
            ));
        }
    }
    if out.len() == 1 {
        out.push(prose("No matching pages. Try another search.", c.muted));
    }
    out
}
pub fn tree(s: &mut Site) -> WidgetTree {
    let c = Skin::new(s.light);
    let w = s.size.x;
    let small = w < 800.;
    let mobile = w < 570.;
    let nav = if small { 0. } else { 218. };
    let outline = if w > 1140. && !s.current().is_empty() && s.query.is_empty() {
        210.
    } else {
        0.
    };
    let pad = if mobile { 16. } else { 36. };
    let content = (w - nav - outline - 2. * pad).max(150.);
    let mut top = vec![];
    if small {
        top.push(c.button("Menu", "menu", s.drawer).with_width(Px(60.)));
    }
    if !mobile {
        top.push(
            c.button("BBUI", "go:", true)
                .with_style(style(c.accent, c.panel, 25., 0.))
                .with_width(Px(105.)),
        );
        top.push(text("Documentation", 15., c.muted).with_width(Px(135.)));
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
        .with_width(Fill(1.))
        .with_height(Px(34.)),
    );
    top.push(
        c.button(if s.light { "Dark" } else { "Light" }, "theme", false)
            .with_width(Px(66.)),
    );
    if !mobile {
        top.push(
            c.button("GitHub", "url:https://github.com/urothis/bbui", false)
                .with_width(Px(82.)),
        );
    }
    let header = row(top)
        .with_paint(surface(c.panel, 0.))
        .with_padding(UiEdges::all(14.))
        .with_height(Px(64.))
        .with_style(style(c.fg, c.panel, 15., 0.));
    let header = header.with_height(Px(64.)).with_padding(UiEdges::all(14.));
    let mut cols = Vec::new();
    let menu = small && s.drawer && s.query.is_empty();
    if !small || menu {
        cols.push(sidebar(s, &c, if menu { w } else { nav }));
    }
    s.codes.clear();
    let mut headings = vec![];
    let current = page(s.current());
    browser::title(current.map_or("Page not found", |p| p.title));
    if !menu {
        let nodes = if !s.query.is_empty() {
            search(s, &c)
        } else if s.current().is_empty() {
            home(s, &c, content)
        } else if let Some(p) = current {
            document::render(p, s, &c, content, &mut headings)
        } else {
            vec![text("Page not found", 26., c.fg), c.link("Go home", "")]
        };
        cols.push(
            N::scroll(nodes)
                .with_key("reading")
                .with_accessible_name("Page content")
                .with_style(style(c.fg, c.bg, 16., 0.))
                .with_width(Fill(1.))
                .with_height(Fill(1.))
                .with_padding(UiEdges::all(pad))
                .with_gap(18.),
        );
        if outline > 0. {
            let mut toc = vec![
                text("ON THIS PAGE", 11., c.accent),
                c.link("Overview", s.current()),
            ];
            for (slug, title) in headings {
                let caption = if title.chars().count() > 22 {
                    format!("{}…", title.chars().take(21).collect::<String>())
                } else {
                    title.clone()
                };
                toc.push(
                    c.link(&caption, &format!("{}/{slug}", s.current()))
                        .with_accessible_name(title),
                );
            }
            cols.push(
                N::scroll(toc)
                    .with_paint(surface(c.panel, 0.))
                    .with_key("outline")
                    .with_width(Px(outline))
                    .with_height(Fill(1.))
                    .with_gap(6.)
                    .with_padding(UiEdges::all(14.)),
            );
        }
    }
    WidgetTree::new(
        N::column([header, N::row(cols).with_height(Fill(1.))])
            .with_style(style(c.fg, c.bg, 15., 0.))
            .with_width(Px(w))
            .with_height(Px(s.size.y))
            .with_theme_scope(UiThemeScope::new(Theme::new(c.kind))),
    )
}
