//! The sidebar, router and search all use the same index.
pub struct Page {
    pub section: &'static str,
    pub path: &'static str,
    pub title: &'static str,
    pub source: &'static str,
}
macro_rules! pages {
 ($($section:literal => [$(($path:literal,$title:literal,$source:expr)),* $(,)?]),* $(,)?)=>{
 pub const PAGES:&[Page]=&[$($(Page{section:$section,path:$path,title:$title,source:$source},)*)*];
 }
}
macro_rules! doc {
    ($path:literal) => {
        include_str!(concat!("../../../docs/", $path, ".md"))
    };
}
pages! {
"START HERE"=>[
 ("","Overview",""),
 ("getting-started","Getting started",doc!("getting-started")),
 ("architecture","Architecture",doc!("architecture")),
 ("widgets","Widget basics",doc!("widgets")),
],
"SHOWCASE"=>[
 ("ornament","Ornaments",doc!("ornament")),
 ("eva","EVA",doc!("eva/widget-namespace")),
 ("lcars","LCARS",include_str!("../../bbui_lcars/README.md")),
],
"COMPONENTS"=>[
 ("buttons","Buttons","Activate a command with a click, Space or Enter. Try the counter below.\n\n```bbui-example\nbuttons\n```\n\n## Usage\n\n```rust\nWidgetNode::button(\"Add one\").with_key(\"increment\")\n```\n\n## Events\n\nRead `WidgetEvent::Activated` after the widget systems run. Use the target entity to find its stable key. See [Widget basics](widgets.md)."),
 ("inputs","Text inputs","Edit the single-line and multiline values. Use Tab to move focus.\n\n```bbui-example\ninputs\n```\n\n## Usage\n\n```rust\nWidgetNode::text_field_with_placeholder(\"Search\", \"\")\n```"),
 ("selection","Selection","Choose a view, flip the switch or check an option.\n\n```bbui-example\nselection\n```\n\n## Usage\n\n```rust\nWidgetNode::switch(\"Notifications\", true)\n```"),
 ("sliders","Sliders","Drag the handle or adjust the numeric value.\n\n```bbui-example\nsliders\n```\n\n## Usage\n\n```rust\nWidgetNode::slider_range(\"Opacity\", 0.65, 0., 1., 0.01)\n```"),
 ("exact-numbers","Exact numbers",doc!("exact-numbers")),
 ("colors","Color controls","Adjust the hue and saturation or edit the gradient stops.\n\n```bbui-example\ncolors\n```\n\n## Usage\n\n```rust\nWidgetNode::color_ramp_default(\"Gradient\")\n```"),
 ("collections","Tables and trees","Browse the built-in sample models.\n\n```bbui-example\ncollections\n```\n\n## Usage\n\n```rust\nWidgetNode::data_table_default(\"Files\")\n```"),
 ("modal-dialog","Dialogs",doc!("modal-dialog")),
 ("toasts","Toasts",doc!("toasts")),
 ("commands","Commands",doc!("commands")),
],
"FOUNDATIONS"=>[
 ("effects","Text effects","A four-color GPU gradient moves across a shaped label. Reduced motion keeps the colors still.\n\n```bbui-example\neffects\n```\n\n## Usage\n\n```rust\nlet effect = UiTextEffects::gradient(colors).with_cycle(3.);\nWidgetNode::label(\"Chromatic\").with_text_effects(effect)\n```"),
 ("theme","Themes",doc!("theme")),
 ("motion","Motion",doc!("motion")),
 ("chrome","Window chrome",doc!("chrome")),
 ("shortcuts","Shortcuts",doc!("shortcuts")),
 ("accessibility","Accessibility",doc!("accessibility")),
],
"EXAMPLES"=>[
 ("node-graph","Node graph",doc!("node-graph")),
 ("curves","Curves","Drag a keyframe in the curve editor.\n\n```bbui-example\ncurves\n```\n\n## Usage\n\n```rust\nWidgetNode::curve_editor_default(\"Envelope\")\n```"),
 ("assistant","Assistant",doc!("assistant")),
 ("terminal","Terminal",doc!("terminal")),
 ("world-space","World space",doc!("world-space")),
 ("workspace","Workspace",doc!("workspace")),
],
"REFERENCE"=>[
 ("performance","Performance",doc!("performance")),
 ("invalidation","Invalidation",doc!("invalidation")),
 ("widget-packages","Widget packages",doc!("widget-packages")),
 ("feature-inventory","Feature inventory",doc!("feature-inventory")),
]
}
pub fn page(path: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.path == path)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_are_unique_and_linkable() {
        let mut paths = std::collections::HashSet::new();
        for entry in PAGES {
            assert!(paths.insert(entry.path));
            assert_eq!(slug(entry.path), entry.path);
            assert!(!entry.title.is_empty());
            assert!(entry.path.is_empty() || !entry.source.is_empty());
        }
        assert_eq!(
            slug(" Local silhouettes & folds "),
            "local-silhouettes-folds"
        );
    }
}
