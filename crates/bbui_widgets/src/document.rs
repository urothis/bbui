//! Shared rich text and Markdown. Destinations are data, never opened by the renderer.
use crate::{
    CodeBlock, CodeBlockPalette, WidgetNode as N,
    assistant_media::{RichMediaCache, RichMediaKind},
};
use bbui_layout::{
    UiEdges,
    UiLength::{Fill, Px},
};
use bbui_style::{
    Rgba, ThemeColorToken as Token, UiInlineStyle, UiStyleProperty as P, UiStyleValue as V,
};
use bbui_text::{UiFontFace, UiReadOnly};
use bevy_ecs::{component::Component, world::World};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use bbui_text::TextDocument;

#[derive(Component, Clone, Debug, PartialEq)]
struct Projection(u64);

impl N {
    /// A selectable projection of a persistent plain or styled document.
    pub fn document(doc: &TextDocument) -> Self {
        let (text, runs, revision) = doc.snapshot();
        let mut node = selectable_label(Self::wrapped_label(text))
            .with_component(doc.clone())
            .with_component(Projection(revision));
        if !runs.0.is_empty() {
            node = node.with_component(runs)
        }
        node
    }
}

// The Assistant append fast path has already projected the latest revision.
pub(crate) fn acknowledge_projection(world: &mut World, entity: bevy_ecs::entity::Entity) {
    if let Some(revision) = world
        .get::<TextDocument>(entity)
        .map(TextDocument::revision)
        && let Some(mut projection) = world.get_mut::<Projection>(entity)
    {
        projection.0 = revision;
    }
}
pub(crate) fn sync_documents(world: &mut World) {
    let pending: Vec<_> = world
        .query::<(bevy_ecs::entity::Entity, &TextDocument, &Projection)>()
        .iter(world)
        .filter(|(_, doc, projected)| doc.revision() != projected.0)
        .map(|(e, doc, _)| (e, doc.clone()))
        .collect();
    for (entity, doc) in pending {
        project(world, entity, &doc);
    }
}
fn project(world: &mut World, entity: bevy_ecs::entity::Entity, doc: &TextDocument) -> String {
    let (text, runs, revision) = doc.snapshot();
    world.entity_mut(entity).insert(Projection(revision));
    if runs.0.is_empty() {
        world.entity_mut(entity).remove::<bbui_text::UiTextRuns>();
    } else {
        world.entity_mut(entity).insert(runs);
    }
    if let Some(mut buffer) = world.get_mut::<bbui_text::TextBuffer>(entity)
        && buffer.as_str() != text
    {
        *buffer = bbui_text::TextBuffer::new(text.clone());
    }
    publish_label(world, entity, &text);
    text
}

/// Edit a mounted plain label or a document projection. Use the returned value in the host model
/// before reconciling. Standalone rich declarations require a fresh declaration.
pub fn edit_label(
    world: &mut World,
    entity: bevy_ecs::entity::Entity,
    edits: &[bbui_text::TextEdit],
) -> Result<String, LabelEditError> {
    if let Some(doc) = world.get::<TextDocument>(entity).cloned() {
        doc.apply_edits(edits).map_err(LabelEditError::Invalid)?;
        return Ok(project(world, entity, &doc));
    }
    if world.get::<bbui_text::UiTextRuns>(entity).is_some()
        || world.get::<crate::Label>(entity).is_none()
        || !matches!(
            world.get::<crate::WidgetElement>(entity).map(|e| &e.spec),
            Some(crate::WidgetSpec::Label { .. })
        )
    {
        return Err(LabelEditError::NotPlainLabel);
    }
    let mut buffer = world
        .get_mut::<bbui_text::TextBuffer>(entity)
        .ok_or(LabelEditError::NotPlainLabel)?;
    buffer.apply_edits(edits).map_err(LabelEditError::Invalid)?;
    let text = buffer.as_str().to_owned();
    publish_label(world, entity, &text);
    Ok(text)
}
fn publish_label(world: &mut World, entity: bevy_ecs::entity::Entity, text: &str) {
    if let Some(mut label) = world.get_mut::<crate::Label>(entity) {
        text.clone_into(&mut label.text);
    }
    if let Some(mut element) = world.get_mut::<crate::WidgetElement>(entity)
        && let crate::WidgetSpec::Label { text: declared, .. } = &mut element.spec
    {
        text.clone_into(declared);
    }
    if let Some(mut dirty) = world.get_resource_mut::<bbui_core::UiDirty>() {
        use bbui_core::UiDirtyDomain::*;
        for domain in [TextMeasure, TextLayout, Paint, Accessibility] {
            dirty.mark(domain, entity);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelEditError {
    NotPlainLabel,
    Invalid(bbui_text::InvalidTextEdit),
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct Hyperlink {
    pub label: String,
    pub destination: String,
}
impl Hyperlink {
    pub fn new(label: impl Into<String>, destination: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            destination: destination.into(),
        }
    }
    pub fn view(&self) -> N {
        let mut style = UiInlineStyle::default();
        style.set(P::Background, V::Color(Rgba::TRANSPARENT));
        style.set(P::BorderWidth, V::Scalar(0.));
        style.set_color_token(P::Foreground, Token::Accent);
        style.set(P::FontSize, V::Scalar(14.));
        N::button(&self.label)
            .with_accessible_name(&self.label)
            .with_style(style)
            .with_component(self.clone())
            .with_text_inset(0., 0.)
    }
}

#[derive(Clone, Debug, Default)]
pub struct TextSpan {
    pub text: String,
    pub strong: bool,
    pub emphasis: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
    pub color: Option<Rgba>,
    pub face: Option<UiFontFace>,
    pub size: Option<f32>,
}
#[derive(Default, Clone, Debug)]
pub struct RichText {
    spans: Vec<TextSpan>,
}
impl RichText {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn span(mut self, span: TextSpan) -> Self {
        self.spans.push(span);
        self
    }
    pub fn text(self, text: impl Into<String>) -> Self {
        self.span(TextSpan {
            text: text.into(),
            ..Default::default()
        })
    }
    pub fn strong(self, text: impl Into<String>) -> Self {
        self.span(TextSpan {
            text: text.into(),
            strong: true,
            ..Default::default()
        })
    }
    pub fn emphasis(self, text: impl Into<String>) -> Self {
        self.span(TextSpan {
            text: text.into(),
            emphasis: true,
            ..Default::default()
        })
    }
    pub fn code(self, text: impl Into<String>) -> Self {
        self.span(TextSpan {
            text: text.into(),
            code: true,
            ..Default::default()
        })
    }
    pub fn link(self, text: impl Into<String>, url: impl Into<String>) -> Self {
        self.span(TextSpan {
            text: text.into(),
            link: Some(url.into()),
            ..Default::default()
        })
    }
    pub fn plain_text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
    /// Create a persistent styled paragraph. Interactive links own separate
    /// targets, so keep those paragraphs in the declarative renderer.
    pub fn to_document(&self) -> Option<TextDocument> {
        if self.spans.iter().any(|s| s.link.is_some()) {
            return None;
        }
        let doc = Markdown::new("");
        let (text, runs, _) = self.shape_input(&doc, doc.size, &mut 0);
        if text.is_empty() {
            Some(TextDocument::new(text))
        } else {
            TextDocument::styled(text, runs)
        }
    }
    /// Select and copy a continuous range in a read-only text surface.
    pub fn selectable(&self, height: f32) -> N {
        selectable_rich(self, &Markdown::new(""), height)
    }
    pub fn view(&self, width: f32) -> N {
        self.render(&Markdown::new(""), width, 0, &mut 0)
    }
    fn render(&self, doc: &Markdown, _width: f32, heading: u8, ordinal: &mut usize) -> N {
        let role = if heading > 0 { "heading" } else { "paragraph" };
        let size = match heading {
            0 => doc.size,
            1 => doc.size + 12.,
            2 => doc.size + 8.,
            _ => doc.size + 3.,
        };
        let style = |span: &TextSpan| {
            let mut style = UiInlineStyle::default();
            style.set(P::FontSize, V::Scalar(span.size.unwrap_or(size)));
            if let Some(color) = span.color {
                style.set(P::Foreground, V::Color(color));
            } else if span.strong {
                style.set_color_token(P::Foreground, Token::Accent);
            } else if span.emphasis || span.strike {
                style.set_color_token(P::Foreground, Token::MutedText);
            } else if let Some(fg) = doc.foreground {
                style.set(P::Foreground, V::Color(fg));
            }
            if span.code {
                style.set_color_token(P::Background, Token::Surface);
            }
            style
        };
        if self.spans.len() == 1 {
            let span = &self.spans[0];
            if !span.strong
                && !span.emphasis
                && !span.code
                && !span.strike
                && span.link.is_none()
                && span.face.is_none()
            {
                return selectable_label(N::wrapped_label(&span.text))
                    .with_style(style(span))
                    .with_width(Fill(1.))
                    .with_role(doc.role(role));
            }
        }
        let (text, runs, links) = self.shape_input(doc, size, ordinal);
        let mut label = N::wrapped_label(text)
            .text_size(size)
            .with_width(Fill(1.))
            .with_component(runs)
            .with_role(doc.role(role));
        if self.spans.iter().any(|s| s.code) {
            label = label.with_font_face(UiFontFace::new("DejaVu Sans Mono", 400));
        }
        with_links(selectable_label(label), links)
    }

    fn shape_input(
        &self,
        doc: &Markdown,
        size: f32,
        ordinal: &mut usize,
    ) -> (String, bbui_text::UiTextRuns, Vec<N>) {
        let mut text = String::new();
        let mut runs = bbui_text::UiTextRuns::default();
        let mut links = vec![];
        for span in &self.spans {
            let start = text.len();
            let value = if span.text.is_empty() {
                span.link.as_deref().unwrap_or("")
            } else {
                &span.text
            };
            if value.is_empty() {
                continue;
            }
            text.push_str(value);
            runs.0.push(text_run(span, doc, size, text.len()));
            if let Some(url) = &span.link {
                // A keyboard/accessibility target per link. Text stays in one shaped paragraph.
                let mut link = Hyperlink::new(value, url)
                    .view()
                    .with_role(doc.role("markdown-link"))
                    .with_component(InlineLink(start..text.len()))
                    .with_hit_test_excluded()
                    .absolute(Default::default())
                    .with_width(Px(1.))
                    .with_height(Px(1.));
                if let Some(prefix) = &doc.namespace {
                    link = link.with_key(format!("markdown-link-{prefix}-{ordinal}"));
                }
                *ordinal += 1;
                links.push(link);
            }
        }
        (text, runs, links)
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct DocumentBlock(pub usize);
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct CodeBody;
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct SelectionScope;
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct CodePanel;
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(summary_tick)]
pub struct SelectableText;

#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(summary_tick)]
pub(crate) struct SelectionPart(pub u64);
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct CodeLine(pub usize);

pub(crate) fn selectable_label(node: N) -> N {
    node.with_component(SelectableText)
        .with_component(bbui_core::UiSelectionAnchor)
        .with_component(UiReadOnly)
        .with_component(bbui_text::UiExternalClipboard)
        .with_component(bbui_text::UiMultiline)
        .with_component(bbui_core::UiFocusable)
        .with_component(bbui_core::UiTabIndex(-1))
}

fn with_links(label: N, links: Vec<N>) -> N {
    if links.is_empty() {
        return label;
    }
    N::column(std::iter::once(label).chain(links))
        .with_width(Fill(1.))
        .with_gap(0.)
}

fn text_run(span: &TextSpan, doc: &Markdown, size: f32, end: usize) -> bbui_text::UiTextRun {
    let mut font = bbui_text::ui_default_text_font(span.size.unwrap_or(size));
    if span.strong {
        font.weight = bevy_text::FontWeight(700);
    }
    if span.emphasis {
        font.style = bevy_text::FontStyle::Italic;
    }
    if let Some(face) = &span.face {
        font.font = bevy_text::FontSource::Family(face.family.clone().into());
        font.weight = bevy_text::FontWeight(face.weight);
    } else if span.code {
        font.font = bevy_text::FontSource::Family("DejaVu Sans Mono".into());
    }
    let token = if span.color.is_some() {
        None
    } else if span.link.is_some() || span.strong {
        Some(Token::Accent)
    } else if span.emphasis || span.strike {
        Some(Token::MutedText)
    } else {
        None
    };
    bbui_text::UiTextRun {
        end,
        font,
        color: span.color.or(doc.foreground),
        token,
        strike: span.strike,
    }
}
fn selectable_rich(rich: &RichText, doc: &Markdown, height: f32) -> N {
    let (text, runs, links) = rich.shape_input(doc, doc.size, &mut 0);
    let mut node = selectable(text, height)
        .text_size(doc.size)
        .with_component(runs);
    if rich.spans.iter().any(|span| span.code) {
        node = node.with_font_face(UiFontFace::new("DejaVu Sans Mono", 400));
    }
    with_links(node, links)
}
fn selectable(text: String, height: f32) -> N {
    N::text_area("", text)
        .with_component(UiReadOnly)
        .with_accessible_name("Selectable text")
        .with_height(Px(height))
        .with_width(Fill(1.))
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub title: String,
    pub id: String,
}
pub fn slug(text: &str) -> String {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '-')
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
pub struct Document {
    pub blocks: Vec<N>,
    pub headings: Vec<Heading>,
}
impl Document {
    pub fn view(self) -> N {
        N::column(self.blocks).with_width(Fill(1.)).with_gap(8.)
    }
}
#[derive(Component, Clone, Debug, PartialEq)]
struct Media(RichMediaKind, String, f32);
/// Resolve local math and Mermaid blocks when the host has a media cache.
/// Leave a readable fallback in place until the cache is ready.
pub fn resolve_document_media(node: &mut N, world: &mut World, cache: &mut RichMediaCache) {
    if let Some(Media(kind, source, width)) = node.component::<Media>()
        && let Ok(image) = cache.register(world, *kind, source)
    {
        let scale = (*width / image.width as f32).min(1.);
        *node = N::image(
            image.asset_id,
            image.width as f32 * scale,
            image.height as f32 * scale,
        )
        .with_role("markdown-media");
    } else {
        for child in &mut node.children {
            resolve_document_media(child, world, cache);
        }
    }
}

/// Host overrides for fenced blocks, images and math. Returning None keeps the default.
pub enum Embed<'a> {
    Fence { language: &'a str, source: &'a str },
    Image { url: &'a str, alt: &'a str },
    Math { source: &'a str, display: bool },
}
pub struct Markdown<'a> {
    source: &'a str,
    pub namespace: Option<String>,
    pub size: f32,
    pub foreground: Option<Rgba>,
    pub palette: Option<CodeBlockPalette>,
    pub hide_title: bool,
    pub anchors: bool,
    pub role_prefix: String,
}
impl<'a> Markdown<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            size: 15.,
            foreground: None,
            palette: None,
            namespace: None,
            hide_title: false,
            anchors: false,
            role_prefix: String::new(),
        }
    }
    pub fn with_namespace(mut self, key: impl Into<String>) -> Self {
        self.namespace = Some(key.into());
        self
    }
    pub fn with_heading_anchors(mut self, on: bool) -> Self {
        self.anchors = on;
        self
    }
    pub fn with_code_palette(mut self, palette: CodeBlockPalette) -> Self {
        self.palette = Some(palette);
        self
    }
    /// One read-only shaped buffer supports continuous selection across styles and paragraphs.
    /// Press and release on a link to activate it, or drag to select across it.
    pub fn selectable(&self, height: f32) -> N {
        selectable_rich(&self.selection_text(), self, height)
    }
    pub fn plain_text(&self) -> String {
        self.selection_text().plain_text()
    }
    fn selection_text(&self) -> RichText {
        let mut rich = RichText::new();
        let mut attrs = TextSpan::default();
        let mut stack = Vec::new();
        for event in self.events() {
            let mut span = attrs.clone();
            span.text = match event {
                Event::Start(tag) => {
                    stack.push(attrs.clone());
                    match tag {
                        Tag::Strong | Tag::TableHead => attrs.strong = true,
                        Tag::Emphasis => attrs.emphasis = true,
                        Tag::Strikethrough => attrs.strike = true,
                        Tag::Link { dest_url, .. } => attrs.link = Some(dest_url.into_string()),
                        Tag::Heading { level, .. } => {
                            attrs.strong = true;
                            attrs.size = Some(
                                self.size
                                    + match level as u8 {
                                        1 => 12.,
                                        2 => 8.,
                                        _ => 3.,
                                    },
                            );
                        }
                        Tag::CodeBlock(_) => attrs.code = true,
                        _ => {}
                    }
                    continue;
                }
                Event::End(tag) => {
                    attrs = stack.pop().unwrap_or_default();
                    match tag {
                        TagEnd::TableCell => "\t".into(),
                        TagEnd::Paragraph
                        | TagEnd::Item
                        | TagEnd::Heading(_)
                        | TagEnd::TableRow
                        | TagEnd::TableHead
                        | TagEnd::CodeBlock => "\n".into(),
                        _ => continue,
                    }
                }
                Event::Text(t) | Event::InlineMath(t) | Event::DisplayMath(t) => t.into_string(),
                Event::Code(t) => {
                    span.code = true;
                    t.into_string()
                }
                Event::SoftBreak => " ".into(),
                Event::HardBreak => "\n".into(),
                _ => continue,
            };
            rich.spans.push(span);
        }
        rich
    }
    pub fn selectable_source(&self, height: f32) -> N {
        selectable(self.source.to_string(), height)
    }
    pub fn view(&self, width: f32) -> N {
        self.render(width, |_| None).view()
    }
    fn role(&self, name: &str) -> String {
        format!("{}{name}", self.role_prefix)
    }
    fn events(&self) -> impl Iterator<Item = Event<'a>> {
        Parser::new_ext(
            self.source,
            Options::ENABLE_TABLES
                | Options::ENABLE_STRIKETHROUGH
                | Options::ENABLE_TASKLISTS
                | Options::ENABLE_MATH,
        )
    }
    pub fn destination(&self, index: usize) -> Option<String> {
        self.events()
            .filter_map(|e| match e {
                Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.to_string()),
                _ => None,
            })
            .nth(index)
    }
    pub fn render(&self, width: f32, mut embed: impl FnMut(Embed<'_>) -> Option<N>) -> Document {
        let width = width.max(1.);
        let mut doc = Document {
            blocks: vec![],
            headings: vec![],
        };
        let mut rich = RichText::new();
        let mut attrs = TextSpan::default();
        let mut link_label = None::<String>;
        let mut list = Vec::new();
        let mut quote = 0usize;
        let mut heading = 0;
        let mut ordinal = 0;
        let mut code = None::<(String, String)>;
        let mut image = None::<(String, String)>;
        let mut rows = Vec::new();
        let mut cells = Vec::new();
        let mut columns = 0;
        let mut ids = std::collections::HashSet::new();
        let flush = |rich: &mut RichText,
                     doc: &mut Document,
                     level: u8,
                     indent: usize,
                     quote: usize,
                     ordinal: &mut usize| {
            if rich.spans.is_empty() {
                return;
            }
            let runs = std::mem::take(rich);
            if level == 1 && self.hide_title {
                return;
            }
            let left = indent.saturating_sub(1) as f32 * 18. + quote as f32 * 16.;
            let mut n = runs.render(self, (width - left).max(1.), level, ordinal);
            if left > 0. {
                n = N::column([n])
                    .with_padding(UiEdges {
                        left,
                        ..Default::default()
                    })
                    .with_width(Fill(1.));
            }
            doc.blocks.push(n);
        };
        macro_rules! finish {
            () => {
                flush(
                    &mut rich,
                    &mut doc,
                    heading,
                    list.len(),
                    quote,
                    &mut ordinal,
                )
            };
        }
        for event in self.events() {
            match event {
                Event::Start(Tag::Strong) => attrs.strong = true,
                Event::End(TagEnd::Strong) => attrs.strong = false,
                Event::Start(Tag::Emphasis) => attrs.emphasis = true,
                Event::End(TagEnd::Emphasis) => attrs.emphasis = false,
                Event::Start(Tag::Strikethrough) => attrs.strike = true,
                Event::End(TagEnd::Strikethrough) => attrs.strike = false,
                Event::Start(Tag::Link { dest_url, .. }) => {
                    attrs.link = Some(dest_url.to_string());
                    link_label = Some(String::new());
                }
                Event::End(TagEnd::Link) => {
                    let label = link_label.take().unwrap_or_default();
                    rich.spans.push(TextSpan {
                        text: label,
                        ..attrs.clone()
                    });
                    attrs.link = None;
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    image = Some((dest_url.to_string(), String::new()))
                }
                Event::End(TagEnd::Image) => {
                    if let Some((url, alt)) = image.take() {
                        finish!();
                        doc.blocks.push(
                            embed(Embed::Image {
                                url: &url,
                                alt: &alt,
                            })
                            .unwrap_or_else(|| {
                                Hyperlink::new(if alt.is_empty() { &url } else { &alt }, &url)
                                    .view()
                            }),
                        );
                    }
                }
                Event::Start(Tag::BlockQuote(_)) => {
                    finish!();
                    quote += 1;
                    rich = rich.strong("│ ");
                }
                Event::End(TagEnd::BlockQuote(_)) => {
                    finish!();
                    quote = quote.saturating_sub(1);
                }
                Event::Start(Tag::List(start)) => {
                    finish!();
                    list.push(start);
                }
                Event::End(TagEnd::List(_)) => {
                    finish!();
                    list.pop();
                }
                Event::Start(Tag::Item) => {
                    finish!();
                    rich = rich.text(match list.last_mut() {
                        Some(Some(n)) => {
                            let label = format!("{n}. ");
                            *n += 1;
                            label
                        }
                        _ => "• ".into(),
                    });
                }
                Event::TaskListMarker(done) => rich = rich.text(if done { "☑ " } else { "☐ " }),
                Event::Start(Tag::Heading { level, .. }) => {
                    finish!();
                    heading = level as u8;
                }
                Event::End(TagEnd::Heading(_)) => {
                    let title = rich.plain_text();
                    let before = doc.blocks.len();
                    finish!();
                    if before < doc.blocks.len() {
                        let mut base = slug(&title);
                        if base.is_empty() {
                            base = "section".into();
                        }
                        let mut id = base.clone();
                        let mut count = 0;
                        while !ids.insert(id.clone()) {
                            count += 1;
                            id = format!("{base}-{count}");
                        }
                        if self.anchors
                            && let Some(n) = doc.blocks.last_mut()
                        {
                            n.key = Some(format!(
                                "{}section:{id}",
                                self.namespace
                                    .as_ref()
                                    .map(|s| format!("{s}:"))
                                    .unwrap_or_default()
                            ));
                        }
                        doc.headings.push(Heading {
                            level: heading,
                            title,
                            id,
                        });
                    }
                    heading = 0;
                }
                Event::Start(Tag::Table(cols)) => {
                    finish!();
                    columns = cols.len().max(1);
                }
                Event::Start(Tag::TableHead) => attrs.strong = true,
                Event::End(TagEnd::TableCell) => {
                    let w = if width < 550. {
                        width
                    } else {
                        width / columns as f32
                    };
                    cells.push(
                        std::mem::take(&mut rich)
                            .render(self, (w - 12.).max(1.), 0, &mut ordinal)
                            .with_width(Fill(1.)),
                    );
                }
                Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                    attrs.strong = false;
                    let cells = std::mem::take(&mut cells);
                    rows.push(
                        if width < 550. {
                            N::column(cells)
                        } else {
                            N::row(cells)
                        }
                        .with_width(Fill(1.))
                        .with_padding(UiEdges::all(4.))
                        .with_gap(4.),
                    );
                }
                Event::End(TagEnd::Table) => {
                    columns = 0;
                    doc.blocks.push(
                        N::column(std::mem::take(&mut rows))
                            .with_role(self.role("table"))
                            .with_gap(4.)
                            .with_width(Fill(1.)),
                    );
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    finish!();
                    code = Some((
                        match kind {
                            CodeBlockKind::Fenced(tag) => {
                                tag.split_whitespace().next().unwrap_or("").to_string()
                            }
                            _ => String::new(),
                        },
                        String::new(),
                    ));
                }
                Event::End(TagEnd::CodeBlock) => {
                    if let Some((lang, source)) = code.take() {
                        let n = embed(Embed::Fence {
                            language: &lang,
                            source: &source,
                        })
                        .unwrap_or_else(|| {
                            let mut snippet = CodeBlock::new(&lang, &source);
                            snippet.palette = self.palette;
                            let block = snippet
                                .responsive_with_hint(Some(width))
                                .with_role(self.role("code-block"));
                            if lang == "mermaid" {
                                block.with_component(Media(RichMediaKind::Mermaid, source, width))
                            } else {
                                block
                            }
                        });
                        doc.blocks.push(n);
                    }
                }
                Event::InlineMath(ref value) | Event::DisplayMath(ref value) => {
                    let display = matches!(event, Event::DisplayMath(_));
                    let kind = if display {
                        RichMediaKind::DisplayMath
                    } else {
                        RichMediaKind::InlineMath
                    };
                    let math = embed(Embed::Math {
                        source: value,
                        display,
                    })
                    .unwrap_or_else(|| {
                        N::wrapped_label(value.to_string()).with_component(Media(
                            kind,
                            value.to_string(),
                            width,
                        ))
                    });
                    if columns == 0 {
                        finish!();
                        doc.blocks.push(math);
                    } else {
                        rich = rich.code(value.to_string());
                    }
                }
                Event::Text(ref value) | Event::Code(ref value) => {
                    if let Some((_, s)) = &mut code {
                        s.push_str(value);
                    } else if let Some((_, s)) = &mut image {
                        s.push_str(value);
                    } else if let Some(label) = &mut link_label {
                        label.push_str(value);
                    } else {
                        rich.spans.push(TextSpan {
                            text: value.to_string(),
                            code: matches!(event, Event::Code(_)),
                            ..attrs.clone()
                        });
                    }
                }
                Event::SoftBreak if link_label.is_some() => {
                    if let Some(label) = &mut link_label {
                        label.push(' ');
                    }
                }
                Event::SoftBreak => rich = rich.text(" "),
                Event::HardBreak | Event::End(TagEnd::Paragraph | TagEnd::Item) => finish!(),
                Event::Rule => {
                    finish!();
                    doc.blocks
                        .push(N::label("────────────────").with_role(self.role("rule")));
                }
                _ => {}
            }
        }
        finish!();
        doc.blocks = doc
            .blocks
            .into_iter()
            .enumerate()
            .map(|(index, node)| node.with_component(DocumentBlock(index)))
            .collect();
        doc
    }
}
impl N {
    pub fn markdown(source: &str, width: f32) -> Self {
        Markdown::new(source).view(width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn headings_are_stable_and_namespaced() {
        let doc = Markdown::new("# A\n## A\n### A-1\n## A")
            .with_namespace("left")
            .with_heading_anchors(true)
            .render(400., |_| None);
        assert_eq!(
            doc.headings
                .iter()
                .map(|h| h.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "a-1", "a-1-1", "a-2"]
        );
        assert_eq!(doc.blocks[1].key.as_deref(), Some("left:section:a-1"));
    }
    #[test]
    fn custom_fences_and_media_fallbacks() {
        let doc =
            Markdown::new("```demo\nshow\n```\n\n```mermaid\ngraph LR\n```\n\n![plot](figure)")
                .render(320., |embed| match embed {
                    Embed::Fence {
                        language: "demo",
                        source,
                    } => Some(N::button(source).with_key("demo")),
                    Embed::Image {
                        alt: "plot",
                        url: "figure",
                    } => Some(N::image(3, 80., 60.).with_key("plot")),
                    _ => None,
                });
        assert_eq!(doc.blocks[0].key.as_deref(), Some("demo"));
        assert!(doc.blocks[1].component::<Media>().is_some());
        assert_eq!(doc.blocks[2].key.as_deref(), Some("plot"));
    }
    #[test]
    fn selectable_markdown_retains_nested_runs_and_unicode_boundaries() {
        let doc = Markdown::new("**Bold *β***, ~~old~~ and `code`.\n\n[Next](page)");
        let text = doc.plain_text();
        assert_eq!(text, "Bold β, old and code.\nNext\n");
        let node = doc.selectable(110.);
        let runs = node.children[0]
            .component::<bbui_text::UiTextRuns>()
            .unwrap();
        assert!(runs.valid_for(&text));
        assert!(
            runs.0
                .iter()
                .any(|r| r.font.weight.0 == 700 && r.font.style == bevy_text::FontStyle::Italic)
        );
        assert!(runs.0.iter().any(|r| r.strike));
        let mut buffer = bbui_text::TextBuffer::new(text.clone());
        buffer.set_selection(text.len() - 1, text.find('β').unwrap());
        assert_eq!(buffer.copy().as_deref(), Some("β, old and code.\nNext"));
    }
    #[test]
    fn links_and_selection_keep_original_text() {
        let text = RichText::new()
            .text("See ")
            .link("β", "guide")
            .strong(" now");
        assert_eq!(text.plain_text(), "See β now");
        let surface = text.selectable(60.);
        let selected = &surface.children[0];
        assert!(surface.children[1].hit_test_exclude);
        assert!(selected.component::<UiReadOnly>().is_some());
        let runs = selected.component::<bbui_text::UiTextRuns>().unwrap();
        assert!(runs.valid_for(&text.plain_text()));
        assert_eq!(runs.0[1].token, Some(Token::Accent));
        assert_eq!(
            text.view(500.).children[1]
                .component::<Hyperlink>()
                .unwrap()
                .destination,
            "guide"
        );
    }
}

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct InlineLink(pub std::ops::Range<usize>);

/// Resolve links using all shaped line fragments, including wrapped continuations.
pub fn link_at(
    world: &World,
    label: bevy_ecs::entity::Entity,
    point: [f32; 2],
) -> Option<bevy_ecs::entity::Entity> {
    world.get::<bbui_text::UiTextRuns>(label)?;
    let layout = world.get::<bbui_text::UiTextLayout>(label)?;
    let parent = world.get::<bbui_core::UiParent>(label)?.0;
    let children = &world.get::<bbui_core::UiChildren>(parent)?.0;
    if children.first() != Some(&label) {
        return None;
    }
    children.iter().copied().find(|&e| {
        world.get::<InlineLink>(e).is_some_and(|link| {
            layout.range_rects(link.0.clone()).iter().any(|r| {
                bbui_layout::Rect::new(r.x, r.y, r.width, r.height).contains(point[0], point[1])
            })
        })
    })
}

#[derive(Component, PartialEq)]
pub(crate) struct LinkGeometry {
    pub fragments: Vec<bbui_layout::Rect>,
    pub hovered: bool,
}

pub(crate) fn sync_links(world: &mut World) {
    use bbui_core::{UiChildren, UiDirty, UiDirtyDomain, UiFocus, UiHitBox, UiParent};
    use bbui_layout::{Rect, UiLayoutResult};
    let mut q = world.query::<(bevy_ecs::entity::Entity, &InlineLink, &UiParent)>();
    let updates = q
        .iter(world)
        .filter_map(|(entity, link, parent)| {
            let label = *world.get::<UiChildren>(parent.0)?.0.first()?;
            let bounds = world.get::<UiLayoutResult>(label)?;
            let fragments: Vec<_> = world
                .get::<bbui_text::UiTextLayout>(label)?
                .range_rects(link.0.clone())
                .into_iter()
                .filter_map(|r| Rect::new(r.x, r.y, r.width, r.height).intersection(bounds.rect))
                .collect();
            let hovered = world
                .get_resource::<UiFocus>()
                .and_then(|f| f.state(bounds.window))
                .filter(|s| s.hovered == Some(label) && s.captured.is_none())
                .and_then(|s| s.pointer_position)
                .is_some_and(|[x, y]| fragments.iter().any(|r| r.contains(x, y)));
            Some((entity, LinkGeometry { fragments, hovered }))
        })
        .collect::<Vec<_>>();
    for (e, geometry) in updates {
        // The proxy stays in the tab order. Only the text surface participates in hit testing.
        if let Some(&rect) = geometry.fragments.first() {
            if let Some(mut hit) = world.get_mut::<UiHitBox>(e)
                && hit.rect != rect
            {
                hit.rect = rect;
            }
            if let Some(mut result) = world.get_mut::<UiLayoutResult>(e)
                && result.rect != rect
            {
                result.rect = rect;
            }
        }
        if world.get::<LinkGeometry>(e) != Some(&geometry) {
            world.entity_mut(e).insert(geometry);
            if let Some(mut dirty) = world.get_resource_mut::<UiDirty>() {
                dirty.mark(UiDirtyDomain::Paint, e);
            }
        }
    }
}
