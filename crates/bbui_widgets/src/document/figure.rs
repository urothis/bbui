use super::*;
/// Host-registered image with its native dimensions for Markdown image embeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentImage {
    pub asset_id: u64,
    pub width: u32,
    pub height: u32,
}
impl DocumentImage {
    pub fn size(self, available: f32, expanded: bool) -> [f32; 2] {
        let w = available.max(1.).min(self.width.max(1) as f32);
        let w = if expanded { w } else { w.min(440.) };
        [w, w * self.height.max(1) as f32 / self.width.max(1) as f32]
    }
    /// Route the toggle button by key, then supply the current expansion state.
    pub fn view(self, caption: &str, key: &str, width: f32, expanded: bool) -> N {
        let [w, h] = self.size(width, expanded);
        let mut nodes = vec![
            N::image(self.asset_id, w, h)
                .with_width(Px(w))
                .with_height(Px(h))
                .with_accessible_name(caption),
        ];
        if !caption.is_empty() {
            nodes.push(N::wrapped_label(caption).muted().with_width(Fill(1.)));
        }
        if self.size(width, false) != self.size(width, true) {
            nodes.push(
                N::button(if expanded {
                    "Show thumbnail"
                } else {
                    "Enlarge image"
                })
                .with_key(key),
            );
        }
        N::column(nodes).with_gap(8.).with_width(Fill(1.))
    }
}
/// Build the child only while the section is open. Hosts own disclosure state.
pub fn disclosure(title: &str, key: &str, open: bool, content: impl FnOnce() -> N) -> N {
    let label = if open { "Hide" } else { "Show" };
    let mut nodes = vec![
        N::button(format!("{}   {title}", if open { "−" } else { "+" }))
            .with_key(key)
            .with_accessible_name(format!("{label} {title}"))
            .with_height(Px(38.))
            .with_width(Fill(1.)),
    ];
    if open {
        nodes.push(content());
    }
    N::column(nodes).with_gap(10.).with_width(Fill(1.))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aspect_and_lazy_content() {
        let img = DocumentImage {
            asset_id: 1,
            width: 1200,
            height: 600,
        };
        assert_eq!(img.size(320., false), [320., 160.]);
        assert_eq!(img.size(900., true), [900., 450.]);
        let mut calls = 0;
        for open in [false, true] {
            let _ = disclosure("More", "toggle", open, || {
                calls += 1;
                N::label("Detail")
            });
        }
        assert_eq!(calls, 1);
    }
}
