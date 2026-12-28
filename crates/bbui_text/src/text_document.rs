//! Shared editable text. Mounted labels project snapshots, never own anchors.
use crate::{AnchorBias, InvalidTextEdit, TextAnchor, TextBuffer, TextEdit, UiTextRun, UiTextRuns};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Debug)]
struct State {
    buffer: TextBuffer,
    runs: UiTextRuns,
    revision: u64,
}
/// Cloning a document shares its identity, contents, styles and live anchors.
#[derive(Clone, Debug, bevy_ecs::component::Component)]
#[component(summary_tick)]
pub struct TextDocument(Arc<Mutex<State>>);
impl PartialEq for TextDocument {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl TextDocument {
    pub fn new(text: impl Into<String>) -> Self {
        Self(Arc::new(Mutex::new(State {
            buffer: TextBuffer::new(text),
            runs: UiTextRuns::default(),
            revision: 0,
        })))
    }
    /// Styled runs must cover the complete string in increasing byte order.
    pub fn styled(text: impl Into<String>, runs: UiTextRuns) -> Option<Self> {
        let text = text.into();
        if !runs.valid_for(&text) {
            return None;
        }
        let doc = Self::new(text);
        doc.state().runs = runs;
        Some(doc)
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn revision(&self) -> u64 {
        self.state().revision
    }
    pub fn text(&self) -> String {
        self.state().buffer.as_str().to_owned()
    }
    pub fn snapshot(&self) -> (String, UiTextRuns, u64) {
        let s = self.state();
        (s.buffer.as_str().to_owned(), s.runs.clone(), s.revision)
    }
    pub fn create_anchor(&self, byte: usize, bias: AnchorBias) -> TextAnchor {
        self.state().buffer.create_anchor(byte, bias)
    }
    pub fn resolve_anchor(&self, anchor: &TextAnchor) -> Option<usize> {
        self.state().buffer.resolve_anchor(anchor)
    }
    /// Insertions inherit the following run at a boundary, or the last run at EOF.
    pub fn apply_edits(&self, edits: &[TextEdit]) -> Result<(), InvalidTextEdit> {
        if edits.is_empty() {
            return Ok(());
        }
        let mut state = self.state();
        state.buffer.apply_edits(edits)?;
        for edit in edits {
            splice_runs(&mut state.runs, edit);
        }
        state.revision = state.revision.wrapping_add(1);
        Ok(())
    }
    /// Append a streaming fragment without copying the existing text.
    pub fn append(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let mut state = self.state();
        state.buffer.append_presentation_text(text);
        if let Some(last) = state.runs.0.last_mut() {
            last.end += text.len();
        }
        state.revision = state.revision.wrapping_add(1);
    }
}

fn splice_runs(runs: &mut UiTextRuns, edit: &TextEdit) {
    let Some(last) = runs.0.last() else { return };
    let start = edit.range.start;
    let end = edit.range.end;
    let inserted = edit.insert.len();
    let style = runs
        .0
        .iter()
        .find(|run| run.end > start)
        .unwrap_or(last)
        .clone();
    let mut result: Vec<UiTextRun> = Vec::new();
    let mut push = |mut run: UiTextRun, to: usize| {
        if to > result.last().map_or(0, |r| r.end) {
            run.end = to;
            if let Some(prev) = result.last_mut() {
                let old = prev.end;
                prev.end = to;
                if *prev == run {
                    return;
                }
                prev.end = old;
            }
            result.push(run);
        }
    };
    for run in &runs.0 {
        push(run.clone(), run.end.min(start));
        if run.end >= start {
            break;
        }
    }
    push(style, start + inserted);
    for run in &runs.0 {
        if run.end > end {
            push(run.clone(), run.end - (end - start) + inserted);
        }
    }
    runs.0 = result;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TextRange;
    #[test]
    fn styled_edits_keep_valid_runs_and_reject_invalid_batches() {
        let run = |end, strike| UiTextRun {
            end,
            strike,
            font: Default::default(),
            color: None,
            token: None,
        };
        let doc =
            TextDocument::styled("a猫cd", UiTextRuns(vec![run(4, false), run(6, true)])).unwrap();
        let shared = doc.clone();
        let anchor = doc.create_anchor(4, AnchorBias::After);
        let previous = doc.snapshot();
        assert!(
            shared
                .apply_edits(&[
                    TextEdit::new(TextRange::new(0, 0), "x"),
                    TextEdit::new(TextRange::new(3, 4), "")
                ])
                .is_err()
        );
        assert_eq!(previous, doc.snapshot());
        shared
            .apply_edits(&[TextEdit::new(TextRange::new(4, 4), "🎨")])
            .unwrap();
        assert_eq!(doc.resolve_anchor(&anchor), Some(8));
        let (text, runs, _) = doc.snapshot();
        assert_eq!(text, "a猫🎨cd");
        assert_eq!(runs.0, vec![run(4, false), run(10, true)]);
        shared
            .apply_edits(&[TextEdit::new(TextRange::new(1, 9), "X")])
            .unwrap();
        let (text, runs, _) = doc.snapshot();
        assert_eq!(text, "aXd");
        assert!(runs.valid_for(&text));
        assert_eq!(runs.0, vec![run(2, false), run(3, true)]);
    }
    #[test]
    fn randomized_splices_follow_live_anchors_across_shared_views() {
        let doc = TextDocument::new("prefix|suffix");
        let a = doc.create_anchor(6, AnchorBias::After);
        let mut expected = 6;
        let mut seed = 37_u32;
        for _ in 0..500 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let i = seed as usize % (expected + 1);
            let (end, insert) = if i < expected && seed & 1 == 0 {
                (i + 1, "")
            } else {
                (i, "a")
            };
            doc.apply_edits(&[TextEdit::new(TextRange::new(i, end), insert)])
                .unwrap();
            expected = expected - (end - i) + insert.len();
            assert_eq!(doc.resolve_anchor(&a), Some(expected));
            assert_eq!(doc.text().find('|'), Some(expected));
        }
        let len = doc.text().len();
        doc.apply_edits(&[TextEdit::new(TextRange::new(0, len), doc.text())])
            .unwrap();
        assert_eq!(doc.resolve_anchor(&a), None);
    }
}
