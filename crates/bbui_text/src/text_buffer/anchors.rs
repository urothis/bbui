//! Buffer-local anchors follow actual edits. Dropping a handle releases its slot
//! on the next registration or edit. Copies of a buffer own independent anchors.
use super::{TextBuffer, TextRange, ceil_boundary, floor_boundary};
use std::sync::{Arc, Weak};

/// Which side of text inserted at exactly this position the anchor follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorBias {
    Before,
    After,
}

/// A persistent position, resolved only against the buffer that created it.
#[derive(Clone, Debug)]
pub struct TextAnchor(Arc<()>);

/// A splice in UTF-8 bytes. Ranges in a transaction address the result of
/// the preceding splice, and must begin and end on grapheme boundaries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub range: TextRange,
    pub insert: String,
}
impl TextEdit {
    pub fn new(range: TextRange, insert: impl Into<String>) -> Self {
        Self {
            range,
            insert: insert.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTextEdit {
    pub index: usize,
}

#[derive(Debug, Default)]
pub(super) struct Anchors(Vec<(Weak<()>, usize, AnchorBias)>);
// Observers are neither content nor undo history.
impl Clone for Anchors {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl PartialEq for Anchors {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Anchors {}

fn transform(at: usize, bias: AnchorBias, range: TextRange, inserted: usize, text: &str) -> usize {
    let pos = if at < range.start {
        at
    } else if at > range.end || (at == range.end && !range.is_empty()) {
        at - range.len() + inserted
    } else if bias == AnchorBias::Before {
        range.start
    } else {
        range.start + inserted
    };
    match bias {
        AnchorBias::Before => floor_boundary(text, pos),
        AnchorBias::After => ceil_boundary(text, pos),
    }
}

impl TextBuffer {
    pub fn create_anchor(&mut self, byte: usize, bias: AnchorBias) -> TextAnchor {
        let anchor = TextAnchor(Arc::new(()));
        let pos = floor_boundary(&self.text, byte.min(self.text.len()));
        self.anchors.0.retain(|a| a.0.strong_count() != 0);
        self.anchors.0.push((Arc::downgrade(&anchor.0), pos, bias));
        anchor
    }
    pub fn resolve_anchor(&self, anchor: &TextAnchor) -> Option<usize> {
        let token = Arc::downgrade(&anchor.0);
        self.anchors
            .0
            .iter()
            .find(|a| a.0.ptr_eq(&token))
            .map(|a| a.1)
    }
    pub(super) fn splice(&mut self, range: TextRange, insert: &str) {
        let reset = range.start == 0 && range.end == self.text.len() && !range.is_empty();
        self.text.replace_range(range.start..range.end, insert);
        if reset {
            self.anchors.0.clear();
        }
        self.anchors.0.retain_mut(|(token, at, bias)| {
            if token.strong_count() == 0 {
                return false;
            }
            *at = transform(*at, *bias, range, insert.len(), &self.text);
            true
        });
    }
    /// Apply external edits atomically without creating local undo records.
    /// Invalid ranges leave text, anchors and history untouched. A whole-buffer
    /// replacement invalidates existing anchors, even for identical text.
    pub fn apply_edits(&mut self, edits: &[TextEdit]) -> Result<(), InvalidTextEdit> {
        if edits.is_empty() {
            return Ok(());
        }
        let mut preview = self.text.clone();
        for (index, edit) in edits.iter().enumerate() {
            let TextRange { start, end } = edit.range;
            if start > end
                || end > preview.len()
                || floor_boundary(&preview, start) != start
                || floor_boundary(&preview, end) != end
            {
                return Err(InvalidTextEdit { index });
            }
            preview.replace_range(start..end, &edit.insert);
        }
        for edit in edits {
            let (a, b) = self.transformed_selection(edit.range, &edit.insert);
            self.anchor = a;
            self.caret = b;
        }
        self.composition = None;
        self.preferred_column = None;
        self.clear_history();
        Ok(())
    }
    pub(super) fn transformed_selection(
        &mut self,
        range: TextRange,
        insert: &str,
    ) -> (usize, usize) {
        self.splice(range, insert);
        let map = |a, b| {
            transform(
                a,
                if a < b {
                    AnchorBias::After
                } else {
                    AnchorBias::Before
                },
                range,
                insert.len(),
                &self.text,
            )
        };
        (map(self.anchor, self.caret), map(self.caret, self.anchor))
    }
}
