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

pub(super) fn page_demo(path: &str) -> Option<&str> {
    match path {
        "ornament" | "eva" | "lcars" | "node-graph" | "modal-dialog" | "exact-numbers"
        | "motion" | "toasts" | "assistant" | "terminal" | "commands" | "theme" | "chrome"
        | "shortcuts" | "accessibility" | "workspace" | "world-space" | "architecture"
        | "performance" | "invalidation" | "widget-packages" => Some(path),
        "feature-inventory" => Some("commands"),
        "widgets" => Some("buttons"),
        _ => None,
    }
}

pub fn render(p: &catalog::Page, s: &mut Site, c: &Skin, w: f32, toc: &mut Vec<Heading>) -> Vec<N> {
    let mut out = vec![
        text(p.section, 12., c.accent),
        text(p.title, if w < 490. { 27. } else { 38. }, c.fg),
    ];
    if let Some(id) = page_demo(p.path) {
        out.push(examples::preview(id, s, c, w));
    }
    let mut md = Markdown::new(p.source).with_heading_anchors(true);
    md.hide_title = true;
    md.foreground = Some(c.fg);
    md.size = 16.;
    let document = md.render(w, |embed| match embed {
        Embed::Fence {
            language: "bbui-example",
            source,
        } => Some(examples::preview(source.trim(), s, c, w)),
        _ => None,
    });
    *toc = document.headings;
    out.extend(document.blocks);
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
