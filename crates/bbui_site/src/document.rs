use super::*;
use view::{N, Skin, text};

pub fn link(path: &str, url: &str) -> String {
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

pub fn render(p: &catalog::Page, s: &mut Site, c: &Skin, w: f32, toc: &mut Vec<Heading>) -> Vec<N> {
    let mut out = vec![
        text(p.section, 12., c.accent),
        text(p.title, if w < 490. { 27. } else { 38. }, c.fg),
    ];

    let mut md = Markdown::new(p.source).with_heading_anchors(true);
    md.hide_title = true;
    md.foreground = Some(c.fg);
    md.size = 16.;
    let document = md.render(w, |embed| match embed {
        Embed::Fence {
            language: "bbui-example",
            source,
        } => Some(examples::preview(source.trim(), s, c, w)),
        Embed::Fence {
            language: "bbui-detail",
            source,
        } => {
            let (label, body) = source.trim().split_once('|')?;
            let key = format!("detail:{}/{label}", p.path);
            Some(bbui::widgets::document::disclosure(
                label,
                &key,
                s.expanded.contains(&key),
                || view::prose(body, c.muted),
            ))
        }
        Embed::Fence {
            language: "bbui-source",
            source,
        } => {
            let key = format!("detail:{}/rust", p.path);
            Some(bbui::widgets::document::disclosure(
                "Rust reference",
                &key,
                s.expanded.contains(&key),
                || CodeBlock::new("rust", source).responsive(),
            ))
        }
        Embed::Fence {
            language: "bbui-program",
            ..
        } => {
            let key = format!("detail:{}/program", p.path);
            Some(bbui::widgets::document::disclosure(
                "complete counter program",
                &key,
                s.expanded.contains(&key),
                || CodeBlock::new("rust", include_str!("../examples/counter.rs")).responsive(),
            ))
        }
        _ => None,
    });
    *toc = document.headings;
    if p.path == "feature-inventory" {
        out.extend(learn::gallery(s, c, w));
    }
    out.extend(document.blocks);
    if let Some(variants) = examples::variants(p.path, c, w) {
        out.push(text("Compare variants", 20., c.fg).bold());
        out.push(variants);
    }
    if let Some(index) = PAGES.iter().position(|v| v.path == p.path) {
        let mut nav = vec![];
        if let Some(previous) = index.checked_sub(1).and_then(|i| PAGES.get(i)) {
            nav.push(c.link(&format!("Back   ·   {}", previous.title), previous.path));
        }
        if let Some(next) = PAGES.get(index + 1) {
            nav.push(
                c.link(&format!("Next   ·   {}", next.title), next.path)
                    .with_style(view::style(c.accent, c.selected, 14., 6.)),
            );
        }
        out.push(if w < 540. {
            N::column(nav).with_gap(8.)
        } else {
            view::row(nav)
        });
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
