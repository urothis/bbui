//! Buffer-local anchors follow actual edits. Dropping a handle releases its slot
//! immediately. Copies of a buffer own independent anchors.
use super::{TextBuffer, TextRange, ceil_boundary, floor_boundary};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
};

/// Which side of text inserted at exactly this position the anchor follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorBias {
    Before,
    After,
}

/// A persistent position, resolved only against the buffer that created it.
#[derive(Clone, Debug)]
pub struct TextAnchor(Arc<Slot>);
impl PartialEq for TextAnchor {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
type Index = Mutex<HashMap<usize, (usize, AnchorBias)>>;
#[derive(Debug)]
struct Slot {
    owner: Weak<Index>,
    id: usize,
}
impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(owner) = self.owner.upgrade() {
            owner
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&self.id);
        }
    }
}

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
pub(super) struct Anchors {
    index: Option<Arc<Index>>,
    next: usize,
}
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

// Most splice positions are already valid. Check locally before walking
// the complete prefix, including on a long stream with many live anchors.
fn boundary(text: &str, at: usize) -> bool {
    text.is_char_boundary(at)
        && unicode_segmentation::GraphemeCursor::new(at, text.len(), true)
            .is_boundary(text, 0)
            .unwrap_or_else(|_| floor_boundary(text, at) == at)
}
fn transform(at: usize, bias: AnchorBias, range: TextRange, inserted: usize, text: &str) -> usize {
    if at < range.start {
        return at;
    }
    let pos = if at > range.end || (at == range.end && !range.is_empty()) {
        at - range.len() + inserted
    } else if bias == AnchorBias::Before {
        range.start
    } else {
        range.start + inserted
    };
    if boundary(text, pos) {
        return pos;
    }
    match bias {
        AnchorBias::Before => floor_boundary(text, pos),
        AnchorBias::After => ceil_boundary(text, pos),
    }
}

impl TextBuffer {
    pub fn create_anchor(&mut self, byte: usize, bias: AnchorBias) -> TextAnchor {
        let pos = if boundary(&self.text, byte) {
            byte
        } else {
            floor_boundary(&self.text, byte)
        };
        let owner = self.anchors.index.get_or_insert_with(Default::default);
        let id = self.anchors.next;
        self.anchors.next += 1;
        owner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, (pos, bias));
        TextAnchor(Arc::new(Slot {
            owner: Arc::downgrade(owner),
            id,
        }))
    }
    pub fn resolve_anchor(&self, anchor: &TextAnchor) -> Option<usize> {
        let owner = self.anchors.index.as_ref()?;
        if !anchor.0.owner.ptr_eq(&Arc::downgrade(owner)) {
            return None;
        }
        owner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&anchor.0.id)
            .map(|a| a.0)
    }
    pub(crate) fn splice(&mut self, range: TextRange, insert: &str) {
        self.binding.commit(range, insert);
        let reset = range.start == 0 && range.end == self.text.len() && !range.is_empty();
        self.text.replace_range(range.start..range.end, insert);
        if reset {
            self.anchors = Anchors::default();
            return;
        }
        if let Some(index) = &self.anchors.index {
            for (at, bias) in index.lock().unwrap_or_else(|e| e.into_inner()).values_mut() {
                *at = transform(*at, *bias, range, insert.len(), &self.text);
            }
        }
    }
    /// Apply external edits atomically without creating local undo records.
    /// Invalid ranges leave text, anchors and history untouched. A whole-buffer
    /// replacement invalidates existing anchors, even for identical text.
    pub fn apply_edits(&mut self, edits: &[TextEdit]) -> Result<(), InvalidTextEdit> {
        if edits.is_empty() {
            return Ok(());
        }
        let mut preview = std::borrow::Cow::Borrowed(self.text.as_str());
        for (index, edit) in edits.iter().enumerate() {
            let TextRange { start, end } = edit.range;
            if start > end
                || end > preview.len()
                || !boundary(&preview, start)
                || !boundary(&preview, end)
            {
                return Err(InvalidTextEdit { index });
            }
            if index + 1 < edits.len() {
                preview.to_mut().replace_range(start..end, &edit.insert);
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_index_releases_handles_and_resolves_without_replaying_history() {
        let mut buffer = TextBuffer::new("x".repeat(20_000));
        let mut anchors: Vec<_> = (0..20_000)
            .map(|i| buffer.create_anchor(i, AnchorBias::After))
            .collect();
        let last = anchors.pop().unwrap();
        let keep = last.clone();
        drop(last);
        buffer
            .apply_edits(&[TextEdit::new(TextRange::new(0, 0), "猫")])
            .unwrap();
        for (i, anchor) in anchors.iter().enumerate().rev() {
            assert_eq!(buffer.resolve_anchor(anchor), Some(i + 3));
        }
        drop(anchors);
        assert_eq!(buffer.resolve_anchor(&keep), Some(20_002));
        assert_eq!(
            buffer.anchors.index.as_ref().unwrap().lock().unwrap().len(),
            1
        );
        drop(keep);
        assert!(
            buffer
                .anchors
                .index
                .as_ref()
                .unwrap()
                .lock()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn fast_boundary_agrees_with_unicode_segmentation() {
        use unicode_segmentation::UnicodeSegmentation;
        for s in ["a\r\nb", "🇺🇸🇯🇵🇧🇷", "👨‍👩‍👧‍👦 café", "a\u{301}b", "नमस्ते"]
        {
            for i in 0..=s.len() {
                assert_eq!(
                    boundary(s, i),
                    i == s.len() || s.grapheme_indices(true).any(|(at, _)| at == i)
                );
            }
        }
    }
}
