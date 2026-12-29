//! Shared rich text and Markdown. Destinations are data, never opened by the renderer.
mod figure;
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
pub use figure::{DocumentImage, disclosure};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use bbui_text::{DocumentLink, TextDocument};

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Projection(pub u64);

/// The editable source behind a rendered paragraph. Each segment pairs
/// displayed bytes with their parser-provided source range.
#[derive(Component, Clone, Debug, PartialEq)]
#[component(summary_tick)]
pub(crate) struct SourceMap {
    pub source: TextDocument,
    origin: bbui_text::TextAnchor,
    pub spans: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)>,
}
impl SourceMap {
    pub fn source_byte(&self, byte: usize, start: bool) -> Option<usize> {
        let mut matches = self
            .spans
            .iter()
            .filter(|(view, _)| view.start <= byte && byte <= view.end);
        let (view, source) = if start {
            matches.next_back()?
        } else {
            matches.next()?
        };
        let origin = self.source.resolve_anchor(&self.origin)?;
        Some(
            origin
                + if byte == view.end {
                    source.end
                } else if source.len() == view.len() {
                    source.start + byte - view.start
                } else {
                    source.start
                },
        )
    }
    pub fn display_byte(&self, byte: usize) -> Option<usize> {
        let byte = byte.checked_sub(self.source.resolve_anchor(&self.origin)?)?;
        self.spans.iter().find_map(|(view, source)| {
            if byte < source.start || byte > source.end {
                return None;
            }
            Some(if byte == source.end {
                view.end
            } else if source.len() == view.len() {
                view.start + byte - source.start
            } else {
                view.start
            })
        })
    }
}

// A restart point is a parser-confirmed top-level block following a
// blank line. Blank lines inside nested lists and fences are not boundaries.
#[derive(Clone, Debug, Default, PartialEq)]
struct Restart {
    origin: Option<bbui_text::TextAnchor>,
    block: usize,
    ordinal: usize,
    headings: imbl::HashSet<String>,
    paragraph: bool,
}
impl Restart {
    fn byte(&self, source: &TextDocument) -> usize {
        self.origin
            .as_ref()
            .and_then(|a| source.resolve_anchor(a))
            .unwrap_or_default()
    }
}
#[derive(Component, Clone, Debug, PartialEq)]
struct MarkdownView {
    markdown: Markdown,
    revision: u64,
    width: f32,
    restarts: imbl::Vector<Restart>,
}
impl MarkdownView {
    // An edit inside a standalone paragraph cannot change later parsing
    // when both boundaries survive and no link or heading numbering changes.
    fn isolated(&mut self, changed: usize, rev: u64) -> Option<(usize, Document, bool)> {
        let source = self.markdown.document.clone();
        let (range, inserted) = source.splice_since(self.revision)?;
        if self.restarts.back()?.byte(&source) <= changed {
            return None;
        }
        let i = self
            .restarts
            .binary_search_by_key(&changed, |p| p.byte(&source))
            .unwrap_or_else(|i| i.saturating_sub(1));
        let start = self.restarts.get(i)?;
        let next = self.restarts.get(i + 1)?;
        if !start.paragraph
            || next.block != start.block + 1
            || next.ordinal != start.ordinal
            || range.start <= start.byte(&source)
            || range.start + inserted + 2 > next.byte(&source)
        {
            return None;
        }
        let end = next.byte(&source);
        let input = source.snapshot_range(start.byte(&source)..end, rev)?;
        let text = input.as_ref();
        let line = text.strip_suffix("\n\n")?;
        if line.contains(['\r', '\n', '[', ']', '<', '>', '$'])
            || !line.starts_with(char::is_alphanumeric)
        {
            return None;
        }
        let mut marks = Default::default();
        let doc = self
            .markdown
            .parse(self.width, |_| None, text, start, &mut marks);
        if !matches!(doc.blocks.as_slice(), [n] if n.component::<SourceMap>().is_some() && n.key.is_none())
            || !marks.front()?.paragraph
        {
            return None;
        }
        let first = start.block;
        self.revision = rev;
        Some((first, doc, true))
    }
    fn update(&mut self) -> (usize, Document, bool) {
        let source = self.markdown.document.clone();
        let rev = source.revision();
        let changed = source.changed_from(self.revision).unwrap_or(0);
        if let Some(result) = self.isolated(changed, rev) {
            return result;
        }
        while self
            .restarts
            .back()
            .is_some_and(|p| p.byte(&source) >= changed)
        {
            self.restarts.pop_back();
        }
        let mut start = self.restarts.pop_back().unwrap_or_default();
        let mut input = source.snapshot_from(start.byte(&source), rev);
        // Reference definitions may change links anywhere. Restart globally
        // on a racing edit, too, so offsets always describe one revision.
        if input.as_ref().is_none_or(|text| text.contains("]:")) {
            self.restarts.clear();
            start = Restart::default();
            input = None;
        }
        let input = if let Some(input) = input {
            self.revision = rev;
            input
        } else {
            let (text, _, latest) = source.snapshot();
            self.revision = latest;
            text.into()
        };
        let result = self
            .markdown
            .parse(self.width, |_| None, &input, &start, &mut self.restarts);
        if input.contains("]:") {
            self.restarts.clear();
        }
        (start.block, result, false)
    }
}

#[derive(Component, Clone, Debug, PartialEq)]
struct LinkedParagraph {
    document: TextDocument,
    revision: u64,
    namespace: Option<String>,
    role: String,
    ordinal: usize,
}
impl LinkedParagraph {
    fn targets(&self) -> Vec<N> {
        let text = self.document.text();
        self.document
            .links()
            .into_iter()
            .enumerate()
            .filter_map(|(i, link)| {
                let value = text.get(link.range.clone())?;
                let mut target = Hyperlink::new(value, link.destination)
                    .keyboard_target()
                    .with_role(&self.role)
                    .with_component(InlineLink(link.range))
                    .with_hit_test_excluded()
                    .absolute(Default::default())
                    .with_width(Px(1.))
                    .with_height(Px(1.));
                if let Some(prefix) = &self.namespace {
                    target =
                        target.with_key(format!("markdown-link-{prefix}-{}", self.ordinal + i));
                }
                Some(target)
            })
            .collect()
    }
}

impl N {
    /// Mount a shared plain, styled or Markdown document.
    pub fn document(doc: &TextDocument) -> Self {
        if doc.is_markdown() {
            return Markdown::from_document(doc).view(640.);
        }
        let label = paragraph_label(doc);
        with_links(label, doc, None, "markdown-link".into(), &mut 0)
    }
}

fn paragraph_label(doc: &TextDocument) -> N {
    let (text, runs, revision) = doc.snapshot();
    let mut node = selectable_label(N::wrapped_label(text))
        .with_component(doc.clone())
        .with_component(Projection(revision));
    if !runs.0.is_empty() {
        node = node.with_component(runs)
    }
    node
}

pub(crate) fn sync_documents(world: &mut World) {
    use bevy_ecs::entity::Entity;
    let pending: Vec<_> = world
        .query::<(Entity, &MarkdownView)>()
        .iter(world)
        .filter(|(_, v)| v.markdown.document.revision() != v.revision)
        .map(|(e, v)| (e, v.clone()))
        .collect();
    for (entity, mut view) in pending {
        let (first, doc, isolated) = view.update();
        if let Err(error) =
            crate::declarative::refresh_blocks(world, entity, first, &doc.blocks, isolated)
        {
            eprintln!("BBUI document reconciliation failed on {entity:?} {error:?}");
        } else {
            world.entity_mut(entity).insert(view);
        }
    }
    let pending: Vec<_> = world
        .query::<(Entity, &LinkedParagraph)>()
        .iter(world)
        .filter(|(_, v)| v.document.revision() != v.revision)
        .map(|(e, v)| (e, v.clone()))
        .collect();
    for (entity, mut view) in pending {
        view.revision = view.document.revision();
        // The label keeps its style, key, focus and selection. Only the generated
        // accessibility targets are reconciled against the new link spans.
        if let Err(error) = crate::declarative::refresh_link_targets(world, entity, view.targets())
        {
            eprintln!("BBUI document reconciliation failed on {entity:?} {error:?}");
        } else {
            world.entity_mut(entity).insert(view);
        }
    }
    let pending: Vec<_> = world
        .query::<(Entity, &TextDocument, &Projection)>()
        .iter(world)
        .filter(|(_, doc, projected)| doc.revision() != projected.0)
        .map(|(e, doc, _)| (e, doc.clone()))
        .collect();
    for (entity, doc) in pending {
        let (text, runs, revision) = doc.snapshot();
        world.entity_mut(entity).insert(Projection(revision));
        if runs.0.is_empty() {
            world.entity_mut(entity).remove::<bbui_text::UiTextRuns>();
        } else {
            world.entity_mut(entity).insert(runs);
        }
        if let Some(mut buffer) = world.get_mut::<bbui_text_internal::TextBuffer>(entity)
            && buffer.as_str() != text
        {
            *buffer = bbui_text_internal::TextBuffer::new(text.clone());
        }
        publish_label(world, entity, &text);
    }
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
        N::document(
            &RichText::new()
                .link(&self.label, &self.destination)
                .to_document()
                .declaration(),
        )
    }
    fn keyboard_target(&self) -> N {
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
    offsets: Vec<(usize, std::ops::Range<usize>)>,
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
    /// Create an editable paragraph with document-owned styles and links.
    pub fn to_document(&self) -> TextDocument {
        let doc = Markdown::new("");
        self.paragraph(&doc, doc.size).0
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
        let (paragraph, map) = self.paragraph(doc, size);
        let paragraph = paragraph.declaration();
        let mut label = paragraph_label(&paragraph)
            .text_size(size)
            .with_width(Fill(1.))
            .with_role(doc.role(role));
        if let Some(map) = map {
            label = label.with_component(map);
        }
        if self.spans.iter().any(|s| s.code) {
            label = label.with_font_face(UiFontFace::new("DejaVu Sans Mono", 400));
        }
        with_links(
            label,
            &paragraph,
            doc.namespace.clone(),
            doc.role("markdown-link"),
            ordinal,
        )
    }
    fn paragraph(&self, doc: &Markdown, size: f32) -> (TextDocument, Option<SourceMap>) {
        let mut text = String::new();
        let mut runs = bbui_text::UiTextRuns::default();
        let mut links = Vec::new();
        let mut spans = Vec::new();
        let mut offsets = self.offsets.iter().peekable();
        for (index, span) in self.spans.iter().enumerate() {
            let start = text.len();
            let value = if span.text.is_empty() {
                span.link.as_deref().unwrap_or("")
            } else {
                &span.text
            };
            let offset = offsets.next_if(|(i, _)| *i == index);
            if value.is_empty() {
                continue;
            }
            text.push_str(value);
            runs.0.push(text_run(span, doc, size, text.len()));
            if let Some((_, range)) = offset {
                spans.push((start..text.len(), range.clone()));
            }
            if let Some(destination) = &span.link {
                links.push(DocumentLink {
                    range: start..text.len(),
                    destination: destination.clone(),
                });
            }
        }
        let paragraph =
            TextDocument::paragraph(&text, runs, links).unwrap_or_else(|| TextDocument::new(text));
        let map = spans.first().map(|(_, range)| range.start).map(|base| {
            let origin = doc
                .document
                .create_anchor(base, bbui_text::AnchorBias::Before);
            for (_, range) in &mut spans {
                range.start -= base;
                range.end -= base;
            }
            SourceMap {
                source: doc.document.clone(),
                origin,
                spans,
            }
        });
        (paragraph, map)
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

fn with_links(
    label: N,
    document: &TextDocument,
    namespace: Option<String>,
    role: String,
    ordinal: &mut usize,
) -> N {
    if !document.has_links() {
        return label;
    }
    let binding = LinkedParagraph {
        document: document.clone(),
        revision: document.revision(),
        namespace,
        role,
        ordinal: *ordinal,
    };
    let links = binding.targets();
    *ordinal += links.len();
    N::column(std::iter::once(label).chain(links))
        .with_width(Fill(1.))
        .with_gap(0.)
        .with_component(binding)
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
#[derive(Debug, Clone, PartialEq)]
pub struct Markdown {
    document: TextDocument,
    pub namespace: Option<String>,
    pub size: f32,
    pub foreground: Option<Rgba>,
    pub palette: Option<CodeBlockPalette>,
    pub hide_title: bool,
    pub anchors: bool,
    pub role_prefix: String,
}
impl Markdown {
    pub fn new(source: &str) -> Self {
        Self::from_document(&TextDocument::markdown(source).declaration())
    }
    pub fn from_document(document: &TextDocument) -> Self {
        Self {
            document: document.clone(),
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
    /// Search and accessibility text without building a widget tree.
    pub fn plain_text(&self) -> String {
        let mut text = String::new();
        for event in Self::events(&self.document.text()) {
            match event {
                Event::Text(s) | Event::Code(s) | Event::InlineMath(s) | Event::DisplayMath(s) => {
                    text.push_str(&s)
                }
                Event::SoftBreak => text.push(' '),
                Event::End(TagEnd::TableCell) => text.push('\t'),
                Event::HardBreak
                | Event::End(
                    TagEnd::Paragraph
                    | TagEnd::Item
                    | TagEnd::Heading(_)
                    | TagEnd::TableRow
                    | TagEnd::TableHead
                    | TagEnd::CodeBlock,
                ) => text.push('\n'),
                _ => {}
            }
        }
        text
    }
    pub fn view(&self, width: f32) -> N {
        let mut binding = MarkdownView {
            markdown: self.clone(),
            revision: self.document.revision(),
            width,
            restarts: Default::default(),
        };
        binding.update().1.view().with_component(binding)
    }
    fn role(&self, name: &str) -> String {
        format!("{}{name}", self.role_prefix)
    }
    fn events(source: &str) -> Parser<'_> {
        Parser::new_ext(
            source,
            Options::ENABLE_TABLES
                | Options::ENABLE_STRIKETHROUGH
                | Options::ENABLE_TASKLISTS
                | Options::ENABLE_MATH,
        )
    }
    pub fn destination(&self, index: usize) -> Option<String> {
        Self::events(&self.document.text())
            .filter_map(|e| match e {
                Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.to_string()),
                _ => None,
            })
            .nth(index)
    }
    pub fn render(&self, width: f32, embed: impl FnMut(Embed<'_>) -> Option<N>) -> Document {
        self.parse(
            width,
            embed,
            &self.document.text(),
            &Restart::default(),
            &mut Default::default(),
        )
    }
    fn parse(
        &self,
        width: f32,
        mut embed: impl FnMut(Embed<'_>) -> Option<N>,
        input: &str,
        start: &Restart,
        restarts: &mut imbl::Vector<Restart>,
    ) -> Document {
        let width = width.max(1.);
        let mut doc = Document {
            blocks: vec![],
            headings: vec![],
        };
        let mut rich = RichText::new();
        let mut attrs = TextSpan::default();
        let mut link_label = None::<String>;
        let mut link_range = None::<std::ops::Range<usize>>;
        let mut list = Vec::new();
        let mut quote = 0usize;
        let mut heading = 0;
        let mut ordinal = start.ordinal;
        let mut code = None::<(String, String)>;
        let mut image = None::<(String, String)>;
        let mut rows = Vec::new();
        let mut cells = Vec::new();
        let mut columns = 0;
        let mut ids = start.headings.clone();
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
        let mut depth = 0usize;
        let base = start.byte(&self.document);
        // A subsequent edit may extend a preceding list or container.
        let mut independent = true;

        for (event, local) in Self::events(input).into_offset_iter() {
            let range = local.start + base..local.end + base;
            match &event {
                Event::Start(tag) => {
                    if depth == 0
                        && independent
                        && matches!(
                            tag,
                            Tag::Paragraph
                                | Tag::Heading { .. }
                                | Tag::CodeBlock(_)
                                | Tag::Table(_)
                        )
                        && (local.start == 0 || input[..local.start].ends_with("\n\n"))
                        && rich.spans.is_empty()
                    {
                        restarts.push_back(Restart {
                            origin: Some(
                                self.document
                                    .create_anchor(range.start, bbui_text::AnchorBias::Before),
                            ),
                            block: start.block + doc.blocks.len(),
                            ordinal,
                            headings: ids.clone(),
                            paragraph: matches!(tag, Tag::Paragraph),
                        });
                    }
                    depth += 1;
                }
                Event::End(end) => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        independent = matches!(end, TagEnd::Paragraph | TagEnd::Heading(_));
                    }
                }
                _ if depth == 0 => independent = false,
                _ => {}
            }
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
                    if let Some(r) = link_range.take() {
                        rich.offsets.push((rich.spans.len(), r));
                    }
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
                        while ids.insert(id.clone()).is_some() {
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
                        if let Some(r) = &mut link_range {
                            r.end = range.end
                        } else {
                            link_range = Some(range)
                        }
                        label.push_str(value);
                    } else {
                        let mut source_range = range;
                        if matches!(event, Event::Code(_)) {
                            let backticks = input[local.clone()]
                                .bytes()
                                .take_while(|b| *b == 96)
                                .count();
                            source_range.start += backticks;
                            source_range.end = source_range.end.saturating_sub(backticks);
                        }
                        rich.offsets.push((rich.spans.len(), source_range));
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
            .map(|(index, node)| node.with_component(DocumentBlock(start.block + index)))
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
    fn widget_only_editors_follow_external_updates() {
        let mut app = bevy_app::App::new();
        app.add_plugins(crate::WidgetPlugin);
        let entity = crate::WidgetTree::new(N::text_field("Name", "before"))
            .spawn(app.world_mut(), None)
            .unwrap();
        app.update();
        app.world()
            .get::<TextDocument>(entity)
            .unwrap()
            .set_text("after");
        app.update();
        assert_eq!(
            app.world()
                .get::<bbui_text_internal::TextBuffer>(entity)
                .unwrap()
                .as_str(),
            "after"
        );
    }
    #[test]
    fn streaming_matches_a_fresh_parse_at_every_boundary() {
        let source = TextDocument::markdown("");
        let markdown = Markdown::from_document(&source)
            .with_heading_anchors(true)
            .with_namespace("test");
        let mut view = markdown
            .view(450.)
            .component::<MarkdownView>()
            .unwrap()
            .clone();
        let mut blocks = Vec::new();
        fn flattened(nodes: &[N], out: &mut Vec<String>) {
            for node in nodes {
                out.push(format!(
                    "{:?} {:?} {:?}",
                    node.spec,
                    node.key,
                    node.component::<Hyperlink>()
                ));
                if let Some(map) = node.component::<SourceMap>() {
                    for (text, _) in &map.spans {
                        out.push(format!(
                            "{:?} {:?}",
                            map.source_byte(text.start, true),
                            map.source_byte(text.end, false)
                        ));
                    }
                }
                flattened(&node.children, out);
            }
        }
        for token in [
            "1. first\n\n1",
            ". second\n\n",
            "# Same\n\n",
            "one **two",
            "** and `cat`",
            "\n\n",
            "[label](url)",
            "\n\n# Same\n\n",
            "\x60\x60\x60rust\n",
            "let a = 1;\n\n",
            "not a paragraph\n",
            "\x60\x60\x60\n\n",
            "- one\n\n  - nested\n\n",
            "[later][id]\n\n",
            "[id]",
            ": https://example.org",
        ] {
            source.append(token);
            let (first, doc, isolated) = view.update();
            let end = if isolated { first + 1 } else { blocks.len() };
            blocks.splice(first..end, doc.blocks);
            let mut actual = vec![];
            let mut expected = vec![];
            flattened(&blocks, &mut actual);
            flattened(&markdown.render(450., |_| None).blocks, &mut expected);
            assert_eq!(actual, expected, "after {token:?}");
        }
        let mut seed = 73usize;
        for i in 0..400 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let len = source.text().len();
            let at = seed % (len + 1);
            let token = [
                "\n\n", "1. ", "# ", "~~~", "x", "[id]", "> ", "", "**", "\n",
            ][i % 10];
            source
                .apply_edits(&[bbui_text::TextEdit::new(
                    bbui_text::TextRange::new(at, (at + (seed >> 8) % 6).min(len)),
                    token,
                )])
                .unwrap();
            let (first, doc, isolated) = view.update();
            let end = if isolated { first + 1 } else { blocks.len() };
            blocks.splice(first..end, doc.blocks);
            let (mut actual, mut expected) = (vec![], vec![]);
            flattened(&blocks, &mut actual);
            flattened(&markdown.render(450., |_| None).blocks, &mut expected);
            assert_eq!(actual, expected, "edit {i} {:?}", source.text());
        }
    }
    #[test]
    fn middle_edits_preserve_both_siblings_and_shift_source_coordinates() {
        use bbui_text::{TextEdit, TextRange};
        let doc = TextDocument::markdown("alpha\n\nbravo\n\ncharlie");
        let mut world = World::new();
        let root = crate::WidgetTree::new(N::document(&doc))
            .spawn(&mut world, None)
            .unwrap();
        let ids = world.get::<bbui_core::UiChildren>(root).unwrap().0.clone();
        use bevy_ecs::change_detection::DetectChanges;
        let layout_tick = |world: &World| {
            world
                .entity(ids[2])
                .get_ref::<bbui_text::UiTextLayout>()
                .unwrap()
                .last_changed()
        };
        let tick = layout_tick(&world);
        world.increment_change_tick();
        let original = world.get::<SourceMap>(ids[2]).unwrap().clone();
        doc.apply_edits(&[TextEdit::new(TextRange::new(9, 10), "ZZZ")])
            .unwrap();
        sync_documents(&mut world);
        assert_eq!(world.get::<bbui_core::UiChildren>(root).unwrap().0, ids);
        assert_eq!(world.get::<SourceMap>(ids[2]), Some(&original));
        assert_eq!(layout_tick(&world), tick);
        assert_eq!(original.source_byte(0, true), Some(16));
        assert_eq!(original.display_byte(19), Some(3));
        assert_eq!(world.get::<crate::Label>(ids[1]).unwrap().text, "brZZZvo");
        doc.append("!");
        sync_documents(&mut world);
        assert_eq!(world.get::<crate::Label>(ids[2]).unwrap().text, "charlie!");
    }
    #[test]
    fn large_stream_only_rebuilds_the_open_paragraph() {
        let doc = TextDocument::markdown(("word ".repeat(99) + "last\n\n").repeat(1000));
        let mut view = N::document(&doc)
            .component::<MarkdownView>()
            .unwrap()
            .clone();
        doc.append("more");
        let (first, patch, _) = view.update();
        assert_eq!((first, patch.blocks.len()), (999, 2));
        doc.append(" words");
        let (first, patch, _) = view.update();
        assert_eq!((first, patch.blocks.len()), (1000, 1));
    }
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
    fn markdown_retains_nested_runs_and_unicode_boundaries() {
        let doc = Markdown::new("**Bold *β***, ~~old~~ and `code`.\n\n[Next](page)");
        let text = doc.plain_text();
        assert_eq!(text, "Bold β, old and code.\nNext\n");
        let node = doc.view(500.);
        let runs = node.children[0]
            .component::<bbui_text::UiTextRuns>()
            .unwrap();
        assert!(runs.valid_for("Bold β, old and code."));
        assert!(
            runs.0
                .iter()
                .any(|r| r.font.weight.0 == 700 && r.font.style == bevy_text::FontStyle::Italic)
        );
        assert!(runs.0.iter().any(|r| r.strike));
        let mut buffer = bbui_text_internal::TextBuffer::new(text.clone());
        buffer.set_selection(text.len() - 1, text.find('β').unwrap());
        assert_eq!(buffer.copy().as_deref(), Some("β, old and code.\nNext"));
    }
    #[test]
    fn standalone_link_reconciles_its_targets_without_replacing_the_surface() {
        use crate::WidgetTree;
        use bbui_text::{TextEdit, TextRange};
        let mut world = World::new();
        let node = Hyperlink::new("β", "guide").view();
        let root = WidgetTree::new(node).spawn(&mut world, None).unwrap();
        let ids = world.get::<bbui_core::UiChildren>(root).unwrap().0.clone();
        let doc = world.get::<TextDocument>(ids[0]).unwrap().clone();
        doc.append("eta");
        sync_documents(&mut world);
        assert_eq!(world.get::<Hyperlink>(ids[1]).unwrap().label, "βeta");
        doc.apply_edits(&[TextEdit::new(TextRange::new(0, 5), "")])
            .unwrap();
        sync_documents(&mut world);
        assert_eq!(
            world.get::<bbui_core::UiChildren>(root).unwrap().0,
            vec![ids[0]]
        );
        assert!(world.get_entity(ids[1]).is_err());
    }
    #[test]
    fn links_and_selection_keep_original_text() {
        let text = RichText::new()
            .text("See ")
            .link("β", "guide")
            .strong(" now");
        assert_eq!(text.plain_text(), "See β now");
        let surface = N::document(&text.to_document());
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
