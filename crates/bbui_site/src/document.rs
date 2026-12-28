use super::*;
use UiLength::{Fill, Px};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use view::{N, Skin, box_of, prose, row, text};

fn link(path: &str, url: &str) -> String {
    if url.starts_with("https://") || url.starts_with("http://") {
        return format!("url:{url}");
    }
    if let Some(anchor) = url.strip_prefix('#') {
        return format!("go:{path}/{anchor}");
    }
    let (file, anchor) = url.split_once('#').unwrap_or((url, ""));
    if let Some(name) = file.trim_start_matches("./").strip_suffix(".md")
        && page(name).is_some()
    {
        return format!(
            "go:{name}{}",
            if anchor.is_empty() {
                String::new()
            } else {
                format!("/{anchor}")
            }
        );
    }
    let base = match path {
        "lcars" => "crates/bbui_lcars",
        "eva" => "docs/eva",
        _ => "docs",
    };
    let mut parts = base.split('/').collect::<Vec<_>>();
    for part in url.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." => {}
            v => parts.push(v),
        }
    }
    format!(
        "url:https://github.com/urothis/bbui/blob/main/{}",
        parts.join("/")
    )
}
fn code(lang: &str, source: &str, s: &mut Site, c: &Skin) -> N {
    let index = s.codes.len();
    s.codes.push(source.to_owned());
    let mut lines = vec![
        row([
            text(lang.to_uppercase(), 12., c.muted).with_width(Fill(1.)),
            c.button(
                if s.copied == Some(index) {
                    "Copied"
                } else {
                    "Copy"
                },
                &format!("copy:{index}"),
                true,
            )
            .with_width(Px(80.)),
        ])
        .with_height(Px(34.)),
    ];
    for line in source.lines() {
        let mut words = vec![];
        for word in line.split_inclusive(char::is_whitespace) {
            let ink = match word.trim() {
                "let" | "pub" | "mut" | "use" | "fn" | "struct" | "enum" | "if" | "else"
                | "impl" | "match" | "return" => c.accent,
                _ if line.trim().starts_with("//") => c.muted,
                _ if word.contains('"') => c.accent,
                _ => c.fg,
            };
            words.push(text(word, 14., ink));
        }
        lines.push(N::inline(words).with_width(Fill(1.)).with_gap(0.));
    }
    box_of(lines, c.panel, 14.).with_gap(2.)
}
pub fn render(
    p: &catalog::Page,
    s: &mut Site,
    c: &Skin,
    w: f32,
    toc: &mut Vec<(String, String)>,
) -> Vec<N> {
    let mut out = vec![
        text(p.section, 12., c.accent),
        text(p.title, if w < 490. { 27. } else { 38. }, c.fg),
    ];
    if matches!(
        p.path,
        "ornament"
            | "eva"
            | "lcars"
            | "node-graph"
            | "modal-dialog"
            | "exact-numbers"
            | "motion"
            | "toasts"
            | "assistant"
            | "terminal"
            | "commands"
    ) {
        out.push(examples::preview(p.path, s, c, w));
    }
    let mut buf = String::new();
    let mut lang = None;
    let mut links = Vec::new();
    let mut cells = Vec::new();
    let mut table = false;
    for event in Parser::new_ext(
        p.source,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
    ) {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                lang = Some(match kind {
                    CodeBlockKind::Fenced(tag) => tag.to_string(),
                    _ => String::new(),
                });
            }
            Event::End(TagEnd::CodeBlock) => {
                let tag = lang.take().unwrap_or_default();
                out.push(if tag == "bbui-example" {
                    examples::preview(buf.trim(), s, c, w)
                } else {
                    code(&tag, &buf, s, c)
                });
                buf.clear();
            }
            Event::Text(v) | Event::Code(v) => buf.push_str(&v),
            Event::SoftBreak | Event::HardBreak => buf.push(' '),
            Event::Start(Tag::Item) => buf.push_str("•  "),
            Event::TaskListMarker(v) => buf.push_str(if v { "[x] " } else { "[ ] " }),
            Event::Start(Tag::Link { dest_url, .. })
            | Event::Start(Tag::Image { dest_url, .. }) => {
                links.push((buf.len(), dest_url.to_string(), String::new()))
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                if let Some((a, _, title)) = links.last_mut() {
                    *title = buf.get(*a..).unwrap_or_default().to_string();
                }
            }
            Event::Start(Tag::Table(_)) => table = true,
            Event::End(TagEnd::Table) => table = false,
            Event::End(TagEnd::TableCell) => cells.push(prose(std::mem::take(&mut buf), c.fg)),
            Event::End(TagEnd::TableRow | TagEnd::TableHead) => {
                let group = std::mem::take(&mut cells);
                out.push(if w < 550. {
                    box_of(group, c.panel, 10.)
                } else {
                    N::row(group).with_gap(10.)
                });
            }
            Event::End(TagEnd::Heading(level)) => {
                if level != HeadingLevel::H1 {
                    let mut slug = catalog::slug(&buf);
                    if toc.iter().any(|(id, _)| id == &slug) {
                        slug.push_str(&format!("-{}", toc.len()));
                    }
                    toc.push((slug.clone(), buf.clone()));
                    out.push(
                        N::wrapped_label(&buf)
                            .with_key(format!("section:{slug}"))
                            .with_style(view::style(
                                c.fg,
                                c.bg,
                                if level == HeadingLevel::H2 { 24. } else { 19. },
                                0.,
                            ))
                            .with_width(Fill(1.)),
                    );
                }
                buf.clear();
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item) if !buf.is_empty() && !table => {
                out.push(prose(std::mem::take(&mut buf), c.fg))
            }
            _ => {}
        }
        if buf.is_empty() && !table {
            for (_, dest, label) in links.drain(..) {
                let title = if label.is_empty() { &dest } else { &label };
                out.push(c.button(
                    &title.chars().take(48).collect::<String>(),
                    &format!("{}|{}", out.len(), link(p.path, &dest)),
                    true,
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::link;

    #[test]
    fn documentation_links_keep_fragments() {
        assert_eq!(link("widgets", "#events"), "go:widgets/events");
        assert_eq!(link("buttons", "./widgets.md#events"), "go:widgets/events");
        assert_eq!(link("buttons", "https://bevy.org"), "url:https://bevy.org");
    }
}
