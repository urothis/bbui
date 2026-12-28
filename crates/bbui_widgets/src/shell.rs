//! Controlled navigation and responsive application layouts. The host owns routing and focus.
use crate::{Heading, RichText, TextSpan, WidgetNode as N};
use bbui_core::UiKey;
use bbui_layout::{
    UiEdges, UiLayoutResult,
    UiLength::{Fill, Px},
    UiScroll,
};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty as P, UiStyleValue as V};
use bevy_ecs::prelude::*;

/// Navigation and search colors, independent of syntax highlighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellPalette {
    pub fg: Rgba,
    pub panel: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub selected: Rgba,
    pub line: Rgba,
}
impl From<&bbui_style::Theme> for ShellPalette {
    fn from(t: &bbui_style::Theme) -> Self {
        use bbui_style::ThemeColorToken::*;
        Self {
            fg: t.color(Text),
            panel: t.color(Surface),
            muted: t.color(MutedText),
            accent: t.color(Accent),
            selected: t.color(SelectedSurface),
            line: t.color(Border),
        }
    }
}
impl Default for ShellPalette {
    fn default() -> Self {
        Self::from(&bbui_style::Theme::default())
    }
}

fn surface(color: Rgba, radius: f32) -> Primitive {
    Primitive::RoundedRect {
        rect: ClipRect {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
        },
        color,
        radius,
    }
}
fn style(fg: Rgba, bg: Rgba, size: f32) -> UiInlineStyle {
    let mut s = UiInlineStyle::default();
    for (p, v) in [
        (P::Foreground, V::Color(fg)),
        (P::Background, V::Color(bg)),
        (P::FontSize, V::Scalar(size)),
        (P::BorderWidth, V::Scalar(0.)),
        (P::CornerRadius, V::Scalar(6.)),
    ] {
        s.set(p, v);
    }
    s
}
pub struct Card {
    pub padding: f32,
    pub gap: f32,
    pub radius: f32,
    pub background: Rgba,
}
impl Card {
    pub fn new(background: Rgba) -> Self {
        Self {
            padding: 14.,
            gap: 12.,
            radius: 8.,
            background,
        }
    }
    pub fn view(self, children: impl IntoIterator<Item = N>) -> N {
        N::column(children)
            .with_paint(surface(self.background, self.radius))
            .with_gap(self.gap)
            .with_padding(UiEdges::all(self.padding))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Drawer {
    pub width: f32,
    pub breakpoint: f32,
    pub open: bool,
}
impl Drawer {
    pub fn collapsed(self, width: f32) -> bool {
        width < self.breakpoint
    }
    pub fn view(self, width: f32, sidebar: N, content: N) -> N {
        if self.collapsed(width) {
            if self.open {
                sidebar
                    .with_component(bbui_core::UiPageTarget)
                    .with_width(Fill(1.))
            } else {
                content
            }
        } else {
            N::row([sidebar.with_width(Px(self.width)), content]).with_gap(0.)
        }
    }
}
pub struct AppShell {
    pub width: f32,
    pub height: f32,
    pub drawer: Drawer,
    pub inspector_width: f32,
    pub inspector_breakpoint: f32,
    pub header: Option<N>,
    pub navigation: Option<N>,
    pub inspector: Option<N>,
    pub footer: Option<N>,
}
impl AppShell {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            drawer: Drawer {
                width: 218.,
                breakpoint: 800.,
                open: false,
            },
            inspector_width: 210.,
            inspector_breakpoint: 1140.,
            header: None,
            navigation: None,
            inspector: None,
            footer: None,
        }
    }
    pub fn header(mut self, node: N) -> Self {
        self.header = Some(node);
        self
    }
    pub fn navigation(mut self, node: N) -> Self {
        self.navigation = Some(node);
        self
    }
    pub fn inspector(mut self, node: N) -> Self {
        self.inspector = Some(node);
        self
    }
    pub fn footer(mut self, node: N) -> Self {
        self.footer = Some(node);
        self
    }
    pub fn content_width(&self, inspector: bool) -> f32 {
        let left = if self.navigation.is_some() && !self.drawer.collapsed(self.width) {
            self.drawer.width
        } else {
            0.
        };
        let right = if inspector && self.width > self.inspector_breakpoint {
            self.inspector_width
        } else {
            0.
        };
        (self.width - left - right).max(1.)
    }
    pub fn view(self, content: N) -> N {
        let mut blocks = Vec::from_iter(self.header);
        let content = content.with_component(bbui_core::UiPageTarget);
        let body = if let Some(nav) = self.navigation {
            self.drawer.view(self.width, nav, content)
        } else {
            content
        };
        let mut row = vec![body.with_width(Fill(1.)).with_height(Fill(1.))];
        if self.width > self.inspector_breakpoint
            && let Some(inspector) = self.inspector
        {
            row.push(inspector.with_width(Px(self.inspector_width)));
        }
        blocks.push(N::row(row).with_height(Fill(1.)).with_gap(0.));
        blocks.extend(self.footer);
        N::column(blocks)
            .with_width(Px(self.width))
            .with_height(Px(self.height))
            .with_gap(0.)
    }
}

/// A section is a list of entries. Nested entries use the same model.
#[derive(Clone, Debug)]
pub struct NavItem {
    pub key: String,
    pub label: String,
    pub children: Vec<NavItem>,
    pub expanded: bool,
    pub badge: Option<String>,
    pub icon: Option<String>,
}
impl NavItem {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            children: vec![],
            expanded: true,
            badge: None,
            icon: None,
        }
    }
}
#[derive(Default)]
pub struct NavigationSidebar {
    pub sections: Vec<(String, Vec<NavItem>)>,
    pub compact: bool,
    pub filter: String,
}
impl NavigationSidebar {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn section(mut self, name: impl Into<String>) -> Self {
        self.sections.push((name.into(), vec![]));
        self
    }
    pub fn item(mut self, key: impl Into<String>, label: impl Into<String>) -> Self {
        if self.sections.is_empty() {
            self = self.section("");
        }
        if let Some((_, items)) = self.sections.last_mut() {
            items.push(NavItem::new(key, label));
        }
        self
    }
    pub fn view(&self, selected: &str, c: ShellPalette) -> N {
        let mut links = vec![];
        let filter = self.filter.to_lowercase();
        for (name, items) in &self.sections {
            let mut group = vec![];
            let mut stack: Vec<_> = items.iter().rev().map(|i| (i, 0)).collect();
            while let Some((item, level)) = stack.pop() {
                if item.expanded || !filter.is_empty() {
                    stack.extend(item.children.iter().rev().map(|i| (i, level + 1)));
                }
                if !item.label.to_lowercase().contains(&filter) {
                    continue;
                }
                let mut label = "   ".repeat(level);
                if !item.children.is_empty() {
                    label.push_str(if item.expanded { "▾ " } else { "▸ " });
                }
                if let Some(icon) = &item.icon {
                    label += icon;
                    label.push(' ');
                }
                if item.icon.is_none() || !self.compact {
                    label += &item.label;
                }
                if let Some(badge) = &item.badge {
                    label += "   ";
                    label += badge;
                }
                group.push(
                    nav_button(&label, &item.key, item.key == selected, c)
                        .with_accessible_name(&item.label),
                );
            }
            if group.is_empty() {
                continue;
            }
            if !name.is_empty() && !self.compact {
                links.push(N::label("").with_height(Px(10.)));
                links.push(
                    N::label(format!("  {name}"))
                        .with_height(Px(19.))
                        .with_style(style(c.accent, c.panel, 11.)),
                );
            }
            links.extend(group);
        }
        panel(links, c).with_accessible_name("Navigation")
    }
}
fn nav_button(label: &str, key: &str, active: bool, c: ShellPalette) -> N {
    N::button(label)
        .with_component(crate::ButtonCaptionAlign::Start)
        .with_key(key)
        .with_height(Px(31.))
        .with_width(Fill(1.))
        .with_style(if active {
            style(c.accent, c.selected, 14.)
        } else {
            style(c.fg, c.panel, 14.)
        })
}
fn panel(children: Vec<N>, c: ShellPalette) -> N {
    N::scroll(children)
        .with_paint(surface(c.panel, 0.))
        .with_style(style(c.fg, c.panel, 14.))
        .with_gap(3.)
        .with_padding(UiEdges::all(14.))
        .with_height(Fill(1.))
}
pub struct DocumentOutline<'a> {
    pub headings: &'a [Heading],
    pub active: Option<&'a str>,
}
impl DocumentOutline<'_> {
    pub fn view(&self, prefix: &str, c: ShellPalette) -> N {
        let mut nodes = vec![
            N::label("ON THIS PAGE")
                .with_height(Px(19.))
                .with_style(style(c.accent, c.panel, 11.)),
            nav_button("Overview", prefix, self.active.is_none(), c),
        ];
        for h in self.headings {
            let indent = "  ".repeat(h.level.saturating_sub(2) as usize);
            let caption = format!("{indent}{}", h.title);
            nodes.push(
                nav_button(
                    &caption,
                    &format!("{prefix}/{}", h.id),
                    self.active == Some(&h.id),
                    c,
                )
                .with_accessible_name(&h.title),
            );
        }
        panel(nodes, c)
            .with_accessible_name("Document outline")
            .with_gap(6.)
    }
}
/// Anchor coordinates are relative to the scrolling viewport, including its current offset.
pub struct ScrollAnchor;
impl ScrollAnchor {
    pub fn jump(world: &mut World, viewport: Entity, target: Entity, inset: f32) -> Option<()> {
        let y = world.get::<UiLayoutResult>(target)?.rect.y
            - world.get::<UiLayoutResult>(viewport)?.rect.y
            - inset;
        let mut scroll = world.get_mut::<UiScroll>(viewport)?;
        scroll.offset[1] = (scroll.offset[1] + y).max(0.);
        Some(())
    }
    pub fn current(
        world: &mut World,
        viewport: Entity,
        prefix: &str,
        inset: f32,
    ) -> Option<String> {
        let top = world.get::<UiLayoutResult>(viewport)?.rect.y + inset;
        world
            .query::<(&UiKey, &UiLayoutResult, &bbui_core::UiParent)>()
            .iter(world)
            .filter(|(_, r, p)| p.0 == viewport && r.rect.y <= top)
            .filter_map(|(k, r, _)| Some((k.0.strip_prefix(prefix)?, r.rect.y)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0.to_owned())
    }
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub key: String,
    pub title: String,
    pub group: String,
    pub excerpt: String,
}
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    pub selected: usize,
    query: String,
}
impl SearchResults {
    /// Stable ranking by exact title, title prefix, substring, then body.
    pub fn find<'a>(
        query: &str,
        entries: impl IntoIterator<Item = (&'a str, &'a str, &'a str, &'a str)>,
    ) -> Self {
        let q = query.trim().to_lowercase();
        let mut matches = vec![];
        for (key, title, group, source) in entries {
            let t = title.to_lowercase();
            let rank = if t == q {
                0
            } else if t.starts_with(&q) {
                1
            } else if t.contains(&q) {
                2
            } else {
                3
            };
            let mut prose = source.lines().map(str::trim).filter(|line| {
                !line.is_empty() && !line.starts_with(['#', '|']) && !line.starts_with("```")
            });
            let line = prose
                .clone()
                .find(|line| line.chars().count() > 12 && line.to_lowercase().contains(&q))
                .or_else(|| {
                    source
                        .lines()
                        .map(str::trim)
                        .find(|l| l.to_lowercase().contains(&q))
                });
            if rank == 3 && line.is_none() {
                continue;
            }
            let text = if rank < 3 {
                prose.find(|l| l.len() > 20).or(line).unwrap_or(group)
            } else {
                line.unwrap_or(group)
            };
            let clean = crate::Markdown::new(text).plain_text();
            let text = if clean.trim().is_empty() {
                text
            } else {
                clean.trim()
            };
            let lower = text.to_lowercase();
            let start = lower
                .find(&q)
                .map(|i| lower[..i].chars().count().saturating_sub(36))
                .unwrap_or(0);
            let mut excerpt: String = text.chars().skip(start).take(125).collect();
            if start > 0
                && let Some((_, words)) = excerpt.split_once(' ')
            {
                excerpt = format!("… {words}");
            }
            if text.chars().count() > start + 125
                && let Some((words, _)) = excerpt.rsplit_once(' ')
            {
                excerpt = format!("{words}…");
            }
            matches.push((
                rank,
                SearchHit {
                    key: key.into(),
                    title: title.into(),
                    group: group.into(),
                    excerpt,
                },
            ));
        }
        matches.sort_by_key(|m| m.0);
        Self {
            hits: matches.into_iter().map(|m| m.1).collect(),
            selected: 0,
            query: q,
        }
    }
    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.hits.len().saturating_sub(1));
    }
    pub fn current(&self) -> Option<&SearchHit> {
        self.hits.get(self.selected)
    }
    /// Render only the requested page. Selection is an absolute index.
    pub fn view(&self, c: ShellPalette, width: f32, page_size: usize) -> N {
        let size = page_size.max(1);
        let start = self.selected / size * size;
        let mut cards = vec![];
        if self.hits.is_empty() {
            cards.push(
                N::wrapped_label("No matching pages. Try another search.")
                    .with_style(style(c.muted, c.panel, 15.)),
            );
        }
        for (i, hit) in self.hits.iter().enumerate().skip(start).take(size) {
            let label = format!("{}    /    {}", hit.group, hit.title);
            let mut excerpt = RichText::new();
            if let Some((start, _)) = hit.excerpt.to_lowercase().match_indices(&self.query).next()
                && let Some(m) = hit.excerpt.get(start..start + self.query.len())
                && m.to_lowercase() == self.query
            {
                let left = &hit.excerpt[..start];
                let right = &hit.excerpt[start + m.len()..];
                let from = left
                    .char_indices()
                    .rev()
                    .find(|(_, ch)| ch.is_whitespace())
                    .map_or(0, |(i, ch)| i + ch.len_utf8());
                let to = start + m.len() + right.find(char::is_whitespace).unwrap_or(right.len());
                for (value, ink) in [
                    (&hit.excerpt[..from], c.muted),
                    (&hit.excerpt[from..to], c.accent),
                    (&hit.excerpt[to..], c.muted),
                ] {
                    excerpt = excerpt.span(TextSpan {
                        text: value.into(),
                        color: Some(ink),
                        ..Default::default()
                    });
                }
            } else {
                excerpt = excerpt.span(TextSpan {
                    text: hit.excerpt.clone(),
                    color: Some(c.muted),
                    ..Default::default()
                });
            }
            cards.push(Card::new(c.panel).view([
                nav_button(&label, &hit.key, i == self.selected, c),
                excerpt.view((width - 28.).max(1.)),
            ]));
        }
        N::column(cards).with_gap(10.).with_width(Fill(1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breakpoints_reserve_only_visible_columns() {
        let mut shell = AppShell::new(1400., 880.).navigation(N::label("nav"));
        assert_eq!(shell.content_width(true), 972.);
        shell.width = 1000.;
        assert_eq!(shell.content_width(true), 782.);
        shell.width = 390.;
        assert_eq!(shell.content_width(true), 390.);
        shell.drawer.open = true;
        let n = shell
            .drawer
            .view(390., N::label("nav").with_key("nav"), N::label("document"));
        assert_eq!(n.key.as_deref(), Some("nav"));
    }
    #[test]
    fn search_is_ranked_and_windowed() {
        let mut results = SearchResults::find(
            "api",
            [
                ("a", "Other", "Refs", "API"),
                ("b", "API keys", "Help", ""),
                ("c", "API", "Help", ""),
            ],
        );
        assert_eq!(results.current().unwrap().key, "c");
        results.select(9);
        assert_eq!(results.current().unwrap().key, "a");
        assert_eq!(
            results
                .view(ShellPalette::default(), 400., 2)
                .children
                .len(),
            1
        );
    }
    #[test]
    fn anchor_jump_is_relative_to_viewport() {
        let mut w = World::new();
        let layout = |y| UiLayoutResult {
            window: Entity::PLACEHOLDER,
            rect: bbui_layout::Rect::new(0., y, 100., 60.),
            clip: None,
            z: 0,
            content_size: [100., 600.],
            dpi_scale: 1.,
        };
        let parent = w.spawn((layout(50.), UiScroll { offset: [0., 20.] })).id();
        let child = w
            .spawn((
                layout(150.),
                UiKey("section:one".into()),
                bbui_core::UiParent(parent),
            ))
            .id();
        ScrollAnchor::jump(&mut w, parent, child, 8.).unwrap();
        assert_eq!(w.get::<UiScroll>(parent).unwrap().offset[1], 112.);
        assert_eq!(
            ScrollAnchor::current(&mut w, parent, "section:", 100.).as_deref(),
            Some("one")
        );
    }
}
