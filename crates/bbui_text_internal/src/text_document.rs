//! Shared editable text. Mounted labels project snapshots, never own anchors.
use crate::{AnchorBias, InvalidTextEdit, TextAnchor, TextBuffer, TextEdit, UiTextRun, UiTextRuns};
use std::sync::{Arc, Mutex, MutexGuard};

/// A keyboard and pointer target in a styled paragraph, in UTF-8 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentLink {
    pub range: std::ops::Range<usize>,
    pub destination: String,
}

#[derive(Debug)]
struct Change {
    from: usize,
    splice: Option<(crate::TextRange, usize)>,
}
#[derive(Debug)]
struct State {
    readers: Vec<std::sync::Weak<Mutex<Vec<TextEdit>>>>,
    buffer: TextBuffer,
    runs: UiTextRuns,
    revision: u64,
    links: Vec<DocumentLink>,
    markdown: bool,
    // Last changed byte ranges, bounded independently of stream length.
    edits: std::collections::VecDeque<Change>,
    snapshot: Option<(usize, Arc<str>)>,
}
/// Cloning a document shares its identity, contents, styles and live anchors.
#[derive(Clone, Debug, bevy_ecs::component::Component)]
#[component(summary_tick)]
pub struct TextDocument(Arc<Mutex<State>>, bool);
impl PartialEq for TextDocument {
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.0, &other.0) {
            return true;
        }
        if !(self.1 && other.1) {
            return false;
        }
        // Declarative values are rebuilt on each render. Compare in address
        // order so concurrent comparisons cannot invert the lock order.
        let (first, second) = if Arc::as_ptr(&self.0) < Arc::as_ptr(&other.0) {
            (self, other)
        } else {
            (other, self)
        };
        let a = first.state();
        let b = second.state();
        a.markdown == b.markdown
            && a.revision == b.revision
            && a.buffer.as_str() == b.buffer.as_str()
            && a.runs == b.runs
            && a.links == b.links
    }
}
impl TextDocument {
    pub fn new(text: impl Into<String>) -> Self {
        Self(
            Arc::new(Mutex::new(State {
                readers: vec![],
                buffer: TextBuffer::new(text),
                runs: UiTextRuns::default(),
                revision: 0,
                links: Vec::new(),
                markdown: false,
                edits: Default::default(),
                snapshot: None,
            })),
            false,
        )
    }
    /// Value declarations can be regenerated on every host render. Explicit
    /// shared documents keep strict identity even when contents are identical.
    #[doc(hidden)]
    pub fn declaration(mut self) -> Self {
        self.1 = true;
        self
    }
    pub fn same_source(&self, other: &Self) -> bool {
        self == other || (self.1 && other.1 && self.text() == other.text())
    }
    pub fn has_links(&self) -> bool {
        !self.state().links.is_empty()
    }
    /// A source document parsed by the widget layer. Anchors address source bytes.
    pub fn markdown(source: impl Into<String>) -> Self {
        let doc = Self::new(source);
        doc.state().markdown = true;
        doc
    }
    pub fn is_markdown(&self) -> bool {
        self.state().markdown
    }
    pub fn links(&self) -> Vec<DocumentLink> {
        self.state().links.clone()
    }
    /// Link ranges are sorted, nonempty and non-overlapping.
    pub fn paragraph(
        text: impl Into<String>,
        runs: UiTextRuns,
        links: Vec<DocumentLink>,
    ) -> Option<Self> {
        let text = text.into();
        let mut end = 0;
        for link in &links {
            if link.range.is_empty()
                || link.range.start < end
                || text.get(link.range.clone()).is_none()
            {
                return None;
            }
            end = link.range.end;
        }
        let doc = if text.is_empty() && runs.0.is_empty() {
            Self::new(text)
        } else {
            Self::styled(text, runs)?
        };
        doc.state().links = links;
        Some(doc)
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
    /// Compare the complete contents without allocating a snapshot.
    pub fn text_equals(&self, text: &str) -> bool {
        self.state().buffer.as_str() == text
    }
    /// Earliest potentially affected byte since a projection's revision.
    /// A lagging reader can always recover with a full refresh.
    pub fn changed_from(&self, revision: u64) -> Option<usize> {
        let s = self.state();
        let count = s.revision.wrapping_sub(revision);
        if count > s.edits.len() as u64 {
            return Some(0);
        }
        s.edits
            .iter()
            .rev()
            .take(count as usize)
            .map(|change| change.from)
            .min()
    }
    /// Return the old range and replacement length for one precise splice.
    /// Compound edits and full replacements require the wider invalidation.
    pub fn splice_since(&self, revision: u64) -> Option<(crate::TextRange, usize)> {
        let s = self.state();
        if s.revision == revision.wrapping_add(1) {
            s.edits.back()?.splice
        } else {
            None
        }
    }
    /// Share an immutable UTF-8 suffix between projections of this revision.
    pub fn snapshot_from(&self, offset: usize, revision: u64) -> Option<Arc<str>> {
        let mut s = self.state();
        if s.revision != revision {
            return None;
        }
        if let Some((start, snapshot)) = &s.snapshot
            && *start == offset
        {
            return Some(snapshot.clone());
        }
        let snapshot: Arc<str> = s.buffer.as_str().get(offset..)?.into();
        s.snapshot = Some((offset, snapshot.clone()));
        Some(snapshot)
    }
    /// Read a bounded UTF-8 range of a specific revision.
    pub fn snapshot_range(&self, range: std::ops::Range<usize>, revision: u64) -> Option<Arc<str>> {
        let s = self.state();
        if s.revision != revision {
            return None;
        }
        Some(s.buffer.as_str().get(range)?.into())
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
            state.notify(edit.range, &edit.insert, None);
            state.apply_style_edit(edit);
        }
        let splice = match edits {
            [edit] => Some((edit.range, edit.insert.len())),
            _ => None,
        };
        state.changed(
            edits
                .iter()
                .map(|e| e.range.start)
                .min()
                .unwrap_or_default(),
            splice,
        );
        Ok(())
    }
    /// Append a streaming fragment without copying the existing text.
    pub fn append(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let mut state = self.state();
        let end = state.buffer.len_bytes();
        if let Some(last) = state.links.last_mut()
            && last.range.end == end
        {
            last.range.end += text.len();
        }
        state.buffer.append_presentation_text(text);
        if let Some(last) = state.runs.0.last_mut() {
            last.end += text.len();
        }
        state.notify(crate::TextRange::new(end, end), text, None);
        state.changed(end, Some((crate::TextRange::new(end, end), text.len())));
    }
}

impl State {
    fn notify(
        &mut self,
        range: crate::TextRange,
        insert: &str,
        writer: Option<&Arc<Mutex<Vec<TextEdit>>>>,
    ) {
        self.readers.retain(|weak| {
            let Some(reader) = weak.upgrade() else {
                return false;
            };
            if !writer.is_some_and(|w| Arc::ptr_eq(w, &reader)) {
                reader
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(TextEdit::new(range, insert));
            }
            true
        });
    }
    fn changed(&mut self, from: usize, splice: Option<(crate::TextRange, usize)>) {
        self.revision = self.revision.wrapping_add(1);
        self.snapshot = None;
        if self.edits.len() == 32 {
            self.edits.pop_front();
        }
        self.edits.push_back(Change { from, splice });
    }
    fn apply_style_edit(&mut self, edit: &TextEdit) {
        splice_runs(&mut self.runs, edit);
        // At a boundary, follow the same right-hand style as the runs.
        let start = edit.range.start;
        let end = edit.range.end;
        let added = edit.insert.len();
        let shift = |at: usize| {
            if at <= start {
                at
            } else {
                at.max(end) - (end - start) + added
            }
        };
        self.links.retain_mut(|link| {
            let r = &mut link.range;
            r.start = shift(r.start);
            r.end = if r.end == start
                && start == end
                && self
                    .runs
                    .0
                    .last()
                    .is_some_and(|run| run.end == start + added)
            {
                start + added
            } else {
                shift(r.end)
            };
            r.start < r.end
        });
    }
}
// A mounted editor owns its caret, IME state and undo stack. The document
// owns committed content. Copying a buffer never creates a second writer.
#[derive(Default, Debug)]
pub(crate) struct EditorBinding(Option<Box<Reader>>);
#[derive(Debug)]
struct Reader {
    doc: TextDocument,
    revision: u64,
    inbox: Arc<Mutex<Vec<TextEdit>>>,
}
impl Clone for EditorBinding {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl PartialEq for EditorBinding {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for EditorBinding {}
impl EditorBinding {
    pub(crate) fn commit(&mut self, range: crate::TextRange, insert: &str) {
        let Some(Reader {
            doc,
            revision,
            inbox,
        }) = self.0.as_deref_mut()
        else {
            return;
        };
        let mut state = doc.state();
        // An external replacement wins over input using stale byte offsets.
        if state.revision != *revision {
            drop(state);
            // Local bytes no longer match the replay base. Rebind on sync.
            self.0 = None;
            return;
        }
        state.buffer.splice(range, insert);
        state.notify(range, insert, Some(inbox));
        if !state.runs.0.is_empty() {
            let edit = TextEdit::new(range, insert);
            state.apply_style_edit(&edit);
        }
        state.changed(range.start, Some((range, insert.len())));
        *revision = state.revision;
    }
}
impl TextDocument {
    /// Replace existing contents and invalidate all anchors, even for equal text.
    pub fn set_text(&self, text: impl Into<String>) {
        let mut s = self.state();
        s.readers.clear();
        s.buffer = TextBuffer::new(text);
        s.links.clear();
        s.runs.0.clear();
        s.changed(0, None);
    }
    fn editor(&self) -> TextBuffer {
        let mut state = self.state();
        let mut buffer = TextBuffer::new(state.buffer.as_str());
        let inbox = Arc::new(Mutex::new(Vec::new()));
        state.readers.retain(|r| r.strong_count() > 0);
        state.readers.push(Arc::downgrade(&inbox));
        buffer.binding.0 = Some(Box::new(Reader {
            doc: self.clone(),
            revision: state.revision,
            inbox,
        }));
        buffer
    }
    fn refresh(&self, buffer: &mut TextBuffer) {
        let state = self.state();
        if let Some(mut reader) = buffer.binding.0.take()
            && Arc::ptr_eq(&reader.doc.0, &self.0)
            && state
                .readers
                .iter()
                .any(|r| r.as_ptr() == Arc::as_ptr(&reader.inbox))
        {
            let edits =
                std::mem::take(&mut *reader.inbox.lock().unwrap_or_else(|e| e.into_inner()));
            reader.revision = state.revision;
            drop(state);
            for edit in edits {
                buffer.external(&edit);
            }
            buffer.binding.0 = Some(reader);
        } else {
            drop(state);
            *buffer = self.editor();
        }
    }
    /// Mount an editor with independent selection and undo history.
    pub fn editor_bundle(text: impl Into<String>) -> impl bevy_ecs::bundle::Bundle {
        Self::new(text).bind_editor()
    }
    pub fn bind_editor(&self) -> impl bevy_ecs::bundle::Bundle + use<> {
        (self.clone(), self.editor(), EditorProjection)
    }
    /// Read caret geometry and selection from a mounted editor.
    pub fn editor_state(
        world: &bevy_ecs::world::World,
        entity: bevy_ecs::entity::Entity,
    ) -> Option<EditorState> {
        world.get::<EditorProjection>(entity)?;
        let buffer = world.get::<TextBuffer>(entity)?;
        Some(EditorState {
            caret: crate::TextCaretPosition {
                byte_index: buffer.caret(),
                affinity: buffer.caret_affinity(),
            },
            composition: buffer.composition().cloned(),
            selection: buffer.selection(),
            rect: world
                .get::<crate::UiTextLayout>(entity)
                .and_then(|layout| layout.caret_rect(buffer)),
        })
    }
    /// Place the anchor and active endpoint using UTF-8 byte offsets.
    pub fn select(
        world: &mut bevy_ecs::world::World,
        entity: bevy_ecs::entity::Entity,
        anchor: usize,
        caret: usize,
    ) -> bool {
        if world.get::<EditorProjection>(entity).is_none() {
            return false;
        }
        let Some(mut buffer) = world.get_mut::<TextBuffer>(entity) else {
            return false;
        };
        buffer.set_selection(anchor, caret);
        true
    }
    fn editor_current(&self, editor: &TextBuffer) -> bool {
        editor
            .binding
            .0
            .as_ref()
            .is_some_and(|r| Arc::ptr_eq(&r.doc.0, &self.0) && r.revision == self.revision())
    }
}

#[derive(bevy_ecs::component::Component)]
pub(crate) struct EditorProjection;
pub struct EditorState {
    pub composition: Option<crate::ImeComposition>,
    pub caret: crate::TextCaretPosition,
    pub selection: crate::TextRange,
    pub rect: Option<crate::TextRect>,
}
pub(crate) fn sync_editors(
    mut editors: bevy_ecs::prelude::Query<
        (&TextDocument, &mut TextBuffer),
        bevy_ecs::prelude::With<EditorProjection>,
    >,
) {
    for (doc, mut buffer) in &mut editors {
        if !doc.editor_current(&buffer) {
            doc.refresh(&mut buffer);
        }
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
    fn independent_readers_share_revision_snapshots_and_bound_edit_history() {
        let doc = TextDocument::markdown("abcdef");
        let old = doc.snapshot_from(2, 0).unwrap();
        assert!(Arc::ptr_eq(&old, &doc.snapshot_from(2, 0).unwrap()));
        doc.append("!");
        assert_eq!(doc.changed_from(0), Some(6));
        doc.apply_edits(&[TextEdit::new(TextRange::new(3, 4), "X")])
            .unwrap();
        assert_eq!(doc.changed_from(0), Some(3));
        assert_eq!(&*old, "cdef");
        assert!(doc.snapshot_from(2, 0).is_none());
        for _ in 0..40 {
            doc.append("!");
        }
        assert_eq!(doc.changed_from(0), Some(0));
        assert_eq!(doc.changed_from(doc.revision()), None);
    }
    #[test]
    fn shared_editors_replay_past_projection_history_and_keep_direction() {
        let doc = TextDocument::new("left right");
        let mut writer = doc.editor();
        let mut reader = doc.editor();
        reader.set_selection(10, 5);
        writer.set_selection(0, 0);
        assert!(writer.insert_text("猫"));
        for _ in 0..40 {
            doc.append(".");
        }
        doc.refresh(&mut reader);
        assert_eq!(reader.selected_text(), Some("right"));
        assert_eq!((reader.anchor(), reader.caret()), (13, 8));
        assert_eq!(reader.as_str(), doc.text());
        reader.set_composition("R", None);
        doc.apply_edits(&[TextEdit::new(TextRange::new(9, 10), "I")])
            .unwrap();
        doc.refresh(&mut reader);
        assert!(reader.composition().is_none());
    }
    #[test]
    fn external_edits_preserve_local_history_and_composition() {
        let doc = TextDocument::new("cat");
        let mut b = doc.editor();
        b.insert_text("!");
        b.set_composition("x", None);
        doc.apply_edits(&[TextEdit::new(TextRange::new(0, 0), "猫")])
            .unwrap();
        doc.refresh(&mut b);
        assert!(b.composition().is_some());
        assert_eq!(b.caret(), 7);
        assert!(b.undo());
        assert_eq!(doc.text(), "猫cat");
        doc.append("?");
        doc.refresh(&mut b);
        assert!(b.redo());
        assert_eq!(doc.text(), "猫cat!?");
        doc.apply_edits(&[TextEdit::new(TextRange::new(6, 7), "X")])
            .unwrap();
        doc.refresh(&mut b);
        assert!(!b.undo());
    }
    #[test]
    fn editors_commit_undo_and_reject_stale_writes() {
        let doc = TextDocument::new("");
        let mut editor = doc.editor();
        let mut stale = doc.editor();
        assert!(editor.insert_text("猫"));
        assert_eq!(doc.text(), "猫");
        assert!(editor.undo());
        assert_eq!(doc.text(), "");
        assert!(editor.redo());
        editor.clone().insert_text("copy");
        stale.insert_text("old");
        assert_eq!(doc.text(), "猫");
        assert!(!doc.editor_current(&stale));
        doc.refresh(&mut stale);
        assert_eq!(stale.as_str(), "猫");
        doc.set_text("external");
        assert!(!doc.editor_current(&editor));
        assert_eq!(doc.editor().as_str(), "external");
    }

    #[test]
    fn links_follow_styles_at_boundaries_and_disappear_on_deletion() {
        let run = UiTextRun {
            end: 4,
            strike: false,
            font: Default::default(),
            color: None,
            token: None,
        };
        let doc = TextDocument::paragraph(
            "aabc",
            UiTextRuns(vec![run]),
            vec![DocumentLink {
                range: 1..4,
                destination: "url".into(),
            }],
        )
        .unwrap();
        let edit = |a, b, s: &str| {
            doc.apply_edits(&[TextEdit::new(TextRange::new(a, b), s)])
                .unwrap()
        };
        edit(4, 4, "猫");
        assert_eq!(doc.links()[0].range, 1..7);
        edit(0, 2, "xy");
        assert_eq!(doc.links()[0].range, 2..7);
        edit(2, 7, "");
        assert!(doc.links().is_empty());
    }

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
