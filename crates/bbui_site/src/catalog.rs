//! The sidebar, router and search all use the same index.
pub struct Page {
    pub section: &'static str,
    pub path: &'static str,
    pub title: &'static str,
    pub source: &'static str,
}
pub const HOME: [(&str, &str); 4] = [
    ("signal", "Shape a waveform"),
    ("buttons", "Build a counter"),
    ("split", "Divide the available space"),
    ("meter", "Report progress"),
];

impl Page {
    pub fn examples(&self) -> impl Iterator<Item = &'static str> {
        self.named_examples().map(|(id, _)| id)
    }
    pub fn named_examples(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let home = if self.path.is_empty() { &HOME[..] } else { &[] };
        home.iter()
            .copied()
            .chain(crate::playground::named_examples(self.source, self.title))
    }
}
macro_rules! pages {
 ($($section:literal => [$(($path:literal,$title:literal,$source:expr)),* $(,)?]),* $(,)?)=>{
 pub const PAGES:&[Page]=&[$($(Page{section:$section,path:$path,title:$title,source:$source},)*)*];
 }
}
macro_rules! lesson {
    ($path:literal) => {
        include_str!(concat!("../lessons/", $path, ".md"))
    };
}
pages! {
"01   GET STARTED"=>[
 ("","Overview",""),
 ("getting-started","Getting started",lesson!("getting-started")),
 ("buttons","Buttons",lesson!("buttons")),
 ("widgets","Events and state",lesson!("widgets")),
 ("layout","Rows and columns",lesson!("layout")),
 ("live-layout","Responsive layout",lesson!("live-layout")),
],
"02   COLLECT INPUT"=>[
 ("inputs","Text inputs",lesson!("inputs")),
 ("selection","Selection",lesson!("selection")),
 ("sliders","Sliders",lesson!("sliders")),
 ("exact-numbers","Exact numbers",lesson!("exact-numbers")),
 ("accessibility","Accessible controls",lesson!("accessibility")),
 ("shortcuts","Keyboard shortcuts",lesson!("shortcuts")),
],
"03   GIVE FEEDBACK"=>[
 ("theme","Themes",lesson!("theme")),
 ("colors","Color controls",lesson!("colors")),
 ("motion","Motion",lesson!("motion")),
 ("effects","Text effects",lesson!("effects")),
 ("toasts","Toasts",lesson!("toasts")),
 ("modal-dialog","Dialogs",lesson!("modal-dialog")),
],
"04   BUILD A SCREEN"=>[
 ("collections","Tables and trees",lesson!("collections")),
 ("markdown","Markdown",lesson!("markdown")),
 ("commands","Commands",lesson!("commands")),
 ("chrome","Window chrome",lesson!("chrome")),
 ("workspace","Workspace",lesson!("workspace")),
 ("assistant","Assistant",lesson!("assistant")),
 ("terminal","Terminal",lesson!("terminal")),
],
"05   GO DEEPER"=>[
 ("architecture","Frame lifecycle",lesson!("architecture")),
 ("foundations","Application primitives",lesson!("foundations")),
 ("invalidation","Invalidation",lesson!("invalidation")),
 ("performance","Virtualization",lesson!("performance")),
 ("widget-packages","Custom widgets",lesson!("widget-packages")),
 ("curves","Curves",lesson!("curves")),
 ("node-graph","Node graph",lesson!("node-graph")),
 ("world-space","World space",lesson!("world-space")),
],
"REFERENCE"=>[
 ("feature-inventory","Component gallery",lesson!("feature-inventory")),
],
"SHOWCASE"=>[
 ("ornament","Ornaments",lesson!("ornament")),
 ("eva","EVA",lesson!("eva")),
 ("lcars","LCARS",lesson!("lcars")),
],
}
pub fn page(path: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.path == path)
}
#[cfg(test)]
use bbui::widgets::document::slug;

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
