//! Read-only, syntax-colored code samples composed from ordinary BBUI nodes.
use crate::WidgetNode as N;
use bbui_layout::{
    UiEdges,
    UiLength::{Fill, Px},
};
use bbui_style::{
    Rgba, ThemeColorToken as Token, UiInlineStyle, UiStyleProperty as P, UiStyleValue as V,
};
use bbui_text::UiFontFace;
use bevy_ecs::component::Component;

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct CopySource(pub String);

/// Colors for a code block, including the header, divider and syntax runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeBlockPalette {
    pub fg: Rgba,
    pub panel: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub selected: Rgba,
    pub line: Rgba,
    pub keyword: Rgba,
    pub literal: Rgba,
    pub ty: Rgba,
}

impl CodeBlockPalette {
    pub fn dark() -> Self {
        Self::from_rgb([
            0xe9f1f5, 0x151d27, 0x9aafbf, 0x79e5cf, 0x173735, 0x293744, 0xcba6ff, 0x84e2bb,
            0x86caff,
        ])
    }
    pub fn light() -> Self {
        Self::from_rgb([
            0x172434, 0xeff4f5, 0x425d6b, 0x006c60, 0xd5eee9, 0xc7d7da, 0x8037a5, 0x006e50,
            0x165f9b,
        ])
    }
    fn from_rgb(values: [u32; 9]) -> Self {
        let [
            fg,
            panel,
            muted,
            accent,
            selected,
            line,
            keyword,
            literal,
            ty,
        ] = values.map(rgb);
        Self {
            fg,
            panel,
            muted,
            accent,
            selected,
            line,
            keyword,
            literal,
            ty,
        }
    }
}

/// A short transition between corresponding lines of a live code example.
/// Retargets during a drag share the same fade instead of restarting it.
#[derive(Default)]
pub struct CodeFade {
    old: String,
    latest: String,
    elapsed: f32,
}

impl CodeFade {
    pub fn set(&mut self, source: String, reduced: bool) {
        if reduced || self.latest.is_empty() {
            self.old.clear();
        } else if self.latest != source && self.old.is_empty() {
            self.old = std::mem::take(&mut self.latest);
            self.elapsed = 0.;
        }
        self.latest = source;
    }
    /// Returns true through the last frame, so callers repaint at full opacity.
    pub fn advance(&mut self, seconds: f32) -> bool {
        if self.old.is_empty() {
            return false;
        }
        self.elapsed += seconds.max(0.);
        if self.elapsed >= 0.2 {
            self.old.clear();
        }
        true
    }
    fn frame(&self) -> (&str, &str, f32) {
        let t = self.elapsed / 0.2;
        if t < 0.4 {
            (
                &self.old,
                &self.latest,
                1. - bbui_motion::MotionCurve::EaseIn.sample(t / 0.4),
            )
        } else {
            (
                &self.latest,
                &self.old,
                bbui_motion::MotionCurve::EaseOut.sample((t - 0.4) / 0.6),
            )
        }
    }
}

// Preserve matching prefix and suffix, including punctuation and indentation.
// Expand partial edits to their full identifier or numeric value.
fn changed_segment(line: &str, other: &str) -> std::ops::Range<usize> {
    if line == other {
        return 0..0;
    }
    let mut start = line
        .chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = line
        .chars()
        .rev()
        .zip(other.chars().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let chars: Vec<_> = line.chars().collect();
    let mut end = (chars.len() - suffix).max(start);
    let word = |c: char| c.is_alphanumeric() || c == '_';
    while start > 0 && word(chars[start - 1]) {
        start -= 1;
    }
    while end < chars.len() && word(chars[end]) {
        end += 1;
    }
    start..end
}

/// A read-only snippet. Use responsive() to follow the parent content box.
#[derive(Debug, Clone)]
pub struct CodeBlock {
    pub language: String,
    pub source: String,
    pub palette: Option<CodeBlockPalette>,
    /// Use None to show numbers automatically on wide samples of five or more lines.
    pub line_numbers: Option<bool>,
    pub copy_button: bool,
}
impl CodeBlock {
    pub fn new(language: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            language: language.into(),
            source: source.into(),
            palette: None,
            line_numbers: None,
            copy_button: true,
        }
    }
    pub fn with_palette(mut self, palette: CodeBlockPalette) -> Self {
        self.palette = Some(palette);
        self
    }
    pub fn with_line_numbers(mut self, visible: bool) -> Self {
        self.line_numbers = Some(visible);
        self
    }
    pub fn with_copy_button(mut self, visible: bool) -> Self {
        self.copy_button = visible;
        self
    }
    /// Build the subtree. Copy sends the original source through BBUI's clipboard bridge.
    pub fn view(&self, width: f32) -> N {
        code(self, width.max(1.), false, Presentation::Panel)
    }
    /// Use native inline layout to wrap syntax runs in the parent content box.
    pub fn responsive(&self) -> N {
        self.responsive_with_hint(None)
    }
    /// Render inside a parent surface without an extra frame or language heading.
    pub fn embedded(&self) -> N {
        code(self, 0., true, Presentation::Embedded)
    }
    /// Compact, numbered source for a parent panel with an inline file heading.
    /// Reserve a stable line height as edited lines change. Width includes the gutter.
    pub fn file(&self, name: &str, width: f32, size: f32) -> N {
        self.file_transition(name, width, size, None)
    }
    /// Show only changed segments fading out and in. Copy always gets the latest source.
    pub fn file_transition(&self, name: &str, width: f32, size: f32, fade: Option<&CodeFade>) -> N {
        code(
            self,
            width.max(1.),
            false,
            Presentation::File {
                name,
                size: size.clamp(10., 22.),
                fade,
            },
        )
    }
    pub(crate) fn responsive_with_hint(&self, width: Option<f32>) -> N {
        code(self, width.unwrap_or(0.), true, Presentation::Panel)
    }
}
impl N {
    /// Build a themed code block. For customization use [CodeBlock].
    pub fn code_block(language: impl Into<String>, source: impl Into<String>, width: f32) -> Self {
        CodeBlock::new(language, source).view(width)
    }
}

fn rgb(n: u32) -> Rgba {
    Rgba(
        ((n >> 16) & 255) as f32 / 255.,
        ((n >> 8) & 255) as f32 / 255.,
        (n & 255) as f32 / 255.,
        1.,
    )
}
fn style(fg: Rgba, bg: Rgba, size: f32, radius: f32) -> UiInlineStyle {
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
fn ink_color(c: CodeBlockPalette, ink: Ink) -> (Rgba, Token) {
    match ink {
        Ink::Plain => (c.fg, Token::Text),
        Ink::Comment => (c.muted, Token::MutedText),
        Ink::Keyword => (c.keyword, Token::CodeKeyword),
        Ink::Literal => (c.literal, Token::CodeLiteral),
        Ink::Type => (c.ty, Token::CodeType),
    }
}
fn ink_style(palette: Option<CodeBlockPalette>, ink: Ink, size: f32) -> UiInlineStyle {
    let c = palette.unwrap_or_else(CodeBlockPalette::dark);
    let (fg, token) = ink_color(c, ink);
    let mut s = style(fg, Rgba::TRANSPARENT, size, 0.);
    if palette.is_none() {
        s.set_color_token(P::Foreground, token);
    }
    s
}
fn panel(
    children: impl IntoIterator<Item = N>,
    palette: Option<CodeBlockPalette>,
    divider: bool,
) -> N {
    let c = palette.unwrap_or_else(CodeBlockPalette::dark);
    let mut s = style(
        c.fg,
        if divider { c.line } else { c.panel },
        14.,
        if divider { 0. } else { 8. },
    );
    if palette.is_none() {
        s.set_color_token(
            P::Background,
            if divider {
                Token::Border
            } else {
                Token::Surface
            },
        );
    }
    N::boxed(children)
        .with_style(s)
        .with_padding(UiEdges::all(if divider { 0. } else { 14. }))
}
fn row(children: impl IntoIterator<Item = N>) -> N {
    N::toolbar(children).with_gap(10.)
}
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    Plain,
    Keyword,
    Literal,
    Comment,
    Type,
}

// Keep colors alongside characters so a soft wrap can split a long literal.
fn highlight(line: &str, lang: &str) -> Vec<(char, Ink)> {
    use Ink::*;
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(ch) = rest.chars().next() {
        let mut end = ch.len_utf8();
        let ink = if rest.starts_with("//")
            || (matches!(lang, "sh" | "bash" | "shell" | "toml" | "yaml") && ch == '#')
        {
            end = rest.len();
            Comment
        } else if ch == '"' || (ch == '\'' && lang != "rust") {
            let mut escape = false;
            for c in rest[end..].chars() {
                end += c.len_utf8();
                if !escape && c == ch {
                    break;
                }
                escape = !escape && c == '\\';
            }
            Literal
        } else if ch.is_alphanumeric() || ch == '_' {
            end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            match &rest[..end] {
                "use" | "fn" | "pub" | "let" | "mut" | "struct" | "if" | "else" | "impl"
                | "return" | "enum" | "match" | "for" | "in" | "while" | "mod" | "const" | "as"
                | "self" | "async" | "await" | "move" | "trait" => Keyword,
                "true" | "false" => Literal,
                _ if ch.is_ascii_digit() => Literal,
                _ if ch.is_uppercase() || lang == "toml" => Type,
                _ => Plain,
            }
        } else {
            Plain
        };
        out.extend(rest[..end].chars().map(|c| (c, ink)));
        rest = &rest[end..];
    }
    out
}

fn mono(value: String, size: f32, palette: Option<CodeBlockPalette>, ink: Ink, width: f32) -> N {
    N::label(value)
        .with_style(ink_style(palette, ink, size))
        .with_font_face(UiFontFace::new("DejaVu Sans Mono", 400))
        .with_width(Px(width))
        .with_height(Px(22.))
}

enum Presentation<'a> {
    Panel,
    Embedded,
    File {
        name: &'a str,
        size: f32,
        fade: Option<&'a CodeFade>,
    },
}

fn code(block: &CodeBlock, w: f32, responsive: bool, presentation: Presentation<'_>) -> N {
    let embedded = !matches!(presentation, Presentation::Panel);
    let file = match presentation {
        Presentation::File { name, .. } => Some(name),
        _ => None,
    };
    let lang = block.language.as_str();
    let source = &block.source;
    let c = block.palette.unwrap_or_else(CodeBlockPalette::dark);
    let size = if let Presentation::File { size, .. } = presentation {
        size
    } else if w < 500. {
        13.
    } else {
        14.
    };
    // DejaVu Sans Mono has a 1233-unit advance on a 2048-unit em.
    let cell = size * 1233. / 2048.;
    let gutter = if block
        .line_numbers
        .unwrap_or_else(|| file.is_some() || source.lines().count() >= 5 && w > 550.)
    {
        if file.is_some() { 25. } else { 42. }
    } else {
        0.
    };
    let columns = if responsive {
        usize::MAX
    } else {
        (((w - if file.is_some() { 20. } else { 44. } - gutter) / cell) as usize).max(8)
    };
    let title = match lang {
        "rust" => "Rust",
        "toml" => "TOML",
        "sh" | "bash" => "Shell",
        "" => "Text",
        other => other,
    };
    let mut header = vec![
        N::label(file.unwrap_or(if embedded { "" } else { title }))
            .with_style(ink_style(
                block.palette,
                Ink::Comment,
                if file.is_some() { 12. } else { 14. },
            ))
            .with_width(Fill(1.)),
    ];
    if block.copy_button {
        let mut copy_style = if file.is_some() {
            style(c.muted, Rgba::TRANSPARENT, 11., 4.)
        } else {
            style(c.accent, c.selected, 14., 6.)
        };
        if block.palette.is_none() {
            copy_style.set_color_token(P::Foreground, Token::Text);
            copy_style.set_color_token(P::Background, Token::SelectedSurface);
        }
        header.push(
            N::button("Copy")
                .with_accessible_name("Copy code")
                .with_component(CopySource(source.clone()))
                .with_style(copy_style),
        );
    }
    if file.is_some() {
        header.insert(
            0,
            N::column([])
                .with_rect_fill(c.accent, 5.)
                .with_width(Px(9.))
                .with_height(Px(9.)),
        );
    }
    let header = row(header).with_height(Px(if file.is_some() { 26. } else { 34. }));
    let mut lines = if embedded {
        if file.is_some() {
            vec![
                header,
                panel([], block.palette, true)
                    .with_height(Px(1.))
                    .with_width(Fill(1.)),
            ]
        } else if block.copy_button {
            vec![header]
        } else {
            vec![]
        }
    } else {
        vec![
            header,
            panel([], block.palette, true)
                .with_height(Px(1.))
                .with_width(Fill(1.)),
        ]
    };
    let line_height = if file.is_some() {
        (size * 1.5).ceil()
    } else {
        22.
    };
    let mut body = vec![];
    let transition = match presentation {
        Presentation::File { fade: Some(f), .. }
            if !f.old.is_empty() && f.latest == *source && block.palette.is_some() =>
        {
            Some(f.frame())
        }
        _ => None,
    };
    let (display, other, opacity) = transition.unwrap_or((source, "", 1.));
    let mut others = other.lines();
    for (n, line) in display.lines().enumerate() {
        let line = line.replace('\t', "    ");
        let change = if transition.is_some() {
            changed_segment(
                &line,
                &others.next().unwrap_or_default().replace('\t', "    "),
            )
        } else {
            0..0
        };
        let chars: Vec<_> = highlight(&line, lang)
            .into_iter()
            .enumerate()
            .map(|(i, (ch, ink))| (ch, ink, change.contains(&i)))
            .collect();
        let indent = chars.iter().take_while(|v| v.0 == ' ').count();
        let continuation = (indent + 2).min(columns / 4);
        let mut rest = chars.as_slice();
        let mut first = true;
        loop {
            let mut runs = vec![];
            if gutter > 0. {
                let number = if first {
                    format!("{:>3}", n + 1)
                } else {
                    String::new()
                };
                runs.push(
                    mono(number, size.min(12.), block.palette, Ink::Comment, gutter)
                        .with_height(Px(line_height)),
                );
            }
            let available = if first {
                columns
            } else {
                runs.push(mono(
                    String::new(),
                    size,
                    block.palette,
                    Ink::Plain,
                    cell * continuation as f32,
                ));
                columns - continuation
            };
            let limit = available.min(rest.len());
            let end = if limit < rest.len() {
                (limit / 3..=limit)
                    .rev()
                    .find(|&i| {
                        let prev = rest[i - 1].0;
                        let next = rest[i].0;
                        (prev.is_whitespace() && (!first || i > indent))
                            || matches!(prev, ',' | '(' | '[' | '<')
                            || (prev == ':' && rest[i - 2].0 == ':')
                            || (next == '.' && !prev.is_ascii_digit())
                    })
                    .unwrap_or(limit)
            } else {
                limit
            };
            if end > 0 {
                let mut text = String::new();
                let mut spans = bbui_text::UiTextRuns::default();
                let mut font = bbui_text::ui_default_text_font(size);
                font.font = bevy_text::FontSource::Family("DejaVu Sans Mono".into());
                for run in rest[..end].chunk_by(|a, b| a.1 == b.1 && a.2 == b.2) {
                    text.extend(run.iter().map(|v| v.0));
                    let (mut fg, token) = ink_color(c, run[0].1);
                    if run[0].2 {
                        fg.3 *= opacity;
                    }
                    spans.0.push(bbui_text::UiTextRun {
                        end: text.len(),
                        font: font.clone(),
                        color: block.palette.map(|_| fg),
                        token: block.palette.is_none().then_some(token),
                        strike: false,
                    });
                }
                let document = bbui_text::TextDocument::styled(&text, spans.clone())
                    .unwrap_or_else(|| bbui_text::TextDocument::new(&text))
                    .declaration();
                let label = if responsive {
                    N::wrapped_label(text).with_width(Fill(1.))
                } else {
                    N::label(text)
                        .with_width(if file.is_some() {
                            Fill(1.)
                        } else {
                            Px(cell * end as f32)
                        })
                        .with_height(Px(line_height))
                };
                runs.push(
                    crate::document::selectable_label(label)
                        .with_component(document)
                        .with_component(crate::document::CodeLine(n))
                        .with_component(spans)
                        .with_font_face(UiFontFace::new("DejaVu Sans Mono", 400))
                        .with_style(ink_style(block.palette, Ink::Plain, size)),
                );
            }
            let row = N::row(runs).with_gap(0.);
            body.push(if responsive && end > 0 {
                row.with_width(Fill(1.))
            } else {
                row.with_height(Px(line_height)).with_width(Fill(1.))
            });
            rest = &rest[end..];
            if rest.is_empty() {
                break;
            }
            first = false;
        }
    }
    lines.push(
        N::column(body)
            .with_gap(0.)
            .with_component(crate::document::CodeBody),
    );
    if embedded {
        N::column(lines)
    } else {
        panel(lines, block.palette, false)
    }
    .with_component(crate::document::CodePanel)
    .with_gap(if file.is_some() { 6. } else { 10. })
    .with_width(if responsive { Fill(1.) } else { Px(w) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_code_preserves_text_and_honors_explicit_palette() {
        let source = "let example = 42;";
        let build = |block: CodeBlock| block.responsive();
        let themed = build(CodeBlock::new("rust", source));
        let fixed = build(CodeBlock::new("rust", source).with_palette(CodeBlockPalette::light()));
        assert_eq!(themed.layout.unwrap().size.width, Fill(1.));
        assert_ne!(
            themed.children[2].children[0].children[0].component::<bbui_text::UiTextRuns>(),
            fixed.children[2].children[0].children[0].component::<bbui_text::UiTextRuns>()
        );
        let text: String = themed.children[2].children[0]
            .children
            .iter()
            .map(|run| match &run.spec {
                crate::declarative::WidgetSpec::Label { text, .. } => text.as_str(),
                _ => panic!("expected syntax run"),
            })
            .collect();
        assert_eq!(text, source);
    }

    #[test]
    fn compact_file_retains_numbered_rows_and_original_source() {
        let source = "let v = 3;\n\nlet result = v;";
        let node = CodeBlock::new("rust", source).file("main.rs", 300., 11.);
        let header = &node.children[0];
        assert_eq!(
            header.children[2].component::<CopySource>().unwrap().0,
            source
        );
        let body = &node.children[2];
        assert_eq!(body.children.len(), 3);
        for line in &body.children {
            assert_eq!(line.layout.unwrap().size.height, Px(17.));
        }
    }
    #[test]
    fn live_file_changes_only_the_edited_literal() {
        let mut fade = CodeFade::default();
        fade.set("let β = 72;".into(), false);
        fade.set("let β = 73;".into(), false);
        assert!(fade.advance(0.05));
        let block = CodeBlock::new("rust", "let β = 73;").with_palette(CodeBlockPalette::dark());
        let node = block.file_transition("main.rs", 300., 11., Some(&fade));
        assert_eq!(
            node.children[0].children[2]
                .component::<CopySource>()
                .unwrap()
                .0,
            block.source
        );
        let runs = node.children[2].children[0].children[1]
            .component::<bbui_text::UiTextRuns>()
            .unwrap();
        let mut start = 0;
        let mut faded = String::new();
        for span in &runs.0 {
            if span.color.unwrap().3 < 1. {
                faded.push_str(&fade.old[start..span.end]);
            }
            start = span.end;
        }
        assert_eq!(faded, "72");
        fade.set("let β = 84;".into(), false);
        assert!(fade.advance(0.06));
        assert_eq!(fade.frame().0, "let β = 84;");
        assert!(fade.advance(0.12));
        assert!(!fade.advance(0.1));
        fade.set("let β = 1;".into(), true);
        assert!(!fade.advance(0.01));
    }

    #[test]
    fn tokens_keep_spacing_and_quoted_comment_markers() {
        let line = r#"    let url = "https://β"; // note"#;
        let tokens = highlight(line, "rust");
        assert_eq!(tokens.iter().map(|v| v.0).collect::<String>(), line);
        assert!(tokens[4].1 == Ink::Keyword);
        assert!(
            tokens
                .iter()
                .any(|&(ch, ink)| ch == 'β' && ink == Ink::Literal)
        );
        assert!(tokens.last().unwrap().1 == Ink::Comment);
    }
}

#[cfg(test)]
mod widget_tests {
    use super::*;
    use crate::{
        ClipboardRequest, ClipboardRequestQueue, WidgetAction, WidgetActionKind, WidgetActionQueue,
        WidgetPlugin, WidgetTree,
    };
    use bevy_app::App;
    use bevy_ecs::prelude::*;
    use bevy_text::FontCx;

    #[test]
    fn mounting_registers_font_and_reconciled_copy_uses_new_source() {
        let mut app = App::new();
        app.add_plugins(WidgetPlugin).init_resource::<FontCx>();
        let world = app.world_mut();
        let tree = |source: &str| WidgetTree::new(N::code_block("rust", source, 210.));
        let root = tree("original").spawn(world, None).unwrap();
        assert!(
            world
                .resource_mut::<FontCx>()
                .collection
                .family_id("DejaVu Sans Mono")
                .is_some()
        );
        let source = "\tlet url = \"https://example.org/very/long/path\";\n\n";
        tree(source).reconcile(world, root).unwrap();
        let button = world
            .query_filtered::<Entity, With<CopySource>>()
            .single(world)
            .unwrap();
        world
            .resource_mut::<WidgetActionQueue>()
            .push(WidgetAction::new(button, WidgetActionKind::Activate));
        crate::actions::apply_widget_actions(world);
        assert_eq!(world.get::<crate::Button>(button).unwrap().label, "Copy");
        assert_eq!(
            world
                .resource_mut::<ClipboardRequestQueue>()
                .drain()
                .collect::<Vec<_>>(),
            vec![ClipboardRequest::CopyCode {
                target: button,
                text: source.into()
            }]
        );
    }

    #[test]
    fn read_only_without_copy_wraps_and_keeps_empty_rows() {
        let block = CodeBlock::new("rust", "let value = WidgetNode::label(\"example\");\n\nend")
            .with_copy_button(false)
            .with_line_numbers(false);
        let wide = block.view(700.);
        assert_eq!(wide.children[0].children.len(), 1);
        assert_eq!(wide.children[2].children.len(), 3);
        assert!(block.view(120.).children[2].children.len() > 3);
    }
}
