//! Project logical selection endpoints onto the currently mounted text buffers.
mod navigation;
#[cfg(test)]
mod tests;
mod topology;
use super::*;
use crate::document::{CodeBody, CodeLine, DocumentBlock, SelectableText};
use bbui_core::UiChildren;
use bbui_layout::UiScroll;
pub(super) use topology::refresh;
use unicode_segmentation::UnicodeSegmentation;

use crate::document::{SelectionPart, SelectionScope};
use crate::virtual_list::RevealRow;
use crate::virtual_list::{Row, RowSource};
use bevy_ecs::change_detection::Tick;

// Row, text leaf within the row, UTF-8 byte offset. The first two
// coordinates remain valid across changes to the mounted viewport.
type Point = (usize, usize, usize);
#[derive(Debug, PartialEq, Clone, Copy)]
struct Leaf {
    row: usize,
    index: usize,
    entity: Entity,
    part: Option<(u64, usize)>,
}
impl Leaf {
    fn point(self, byte: usize) -> Point {
        (self.row, self.index, byte)
    }
}

#[derive(Debug)]
pub(super) struct SelectionModel {
    owner: Entity,
    scope: Option<Entity>,
    leaves: Vec<Leaf>,
    anchor: Point,
    end: Point,
    pointer: Option<[f32; 2]>,

    cache: bbui_core::UiComponentSummaryCache,
    last: Tick,
    reveal: bool,
    awaiting_edges: bool,
    bookmarks: [Option<topology::Bookmark>; 2],
    columns: [bevy_ecs::component::ComponentId; 8],
}

fn scope(world: &World, mut e: Entity) -> Option<Entity> {
    for _ in 0..world.entities().len() {
        if world.get::<SelectionScope>(e).is_some() {
            return Some(e);
        }
        e = world.get::<UiParent>(e)?.0;
    }
    None
}

fn mounted(world: &World, root: Entity) -> Vec<Leaf> {
    let mut out = Vec::new();
    let mut stack = vec![(root, 0, None)];
    let mut index = 0;
    let mut local = 0;
    while let Some((e, mut row, mut part)) = stack.pop() {
        if e != root && world.get::<SelectionScope>(e).is_some() {
            continue;
        }
        if let Some(SelectionPart(id)) = world.get::<SelectionPart>(e) {
            part = Some(*id);
            local = 0;
        }
        if let Some(Row(i)) = world.get::<Row>(e) {
            row = *i;
            index = 0;
        }
        if world.get::<SelectableText>(e).is_some() {
            out.push(Leaf {
                row,
                index,
                entity: e,
                part: part.map(|id| (id, local)),
            });
            index += 1;
            local += 1;
        } else if let Some(children) = world.get::<UiChildren>(e) {
            stack.extend(children.0.iter().rev().map(|&child| (child, row, part)));
        }
    }
    out
}

fn leaves(world: &World, target: Entity) -> Vec<Entity> {
    let mut node = target;
    let mut code = None;
    let mut roots = vec![];
    for _ in 0..world.entities().len() {
        if world.get::<CodeBody>(node).is_some() {
            code = Some(node);
        }
        if let Some(DocumentBlock(index)) = world.get::<DocumentBlock>(node) {
            if let Some(siblings) = world
                .get::<UiParent>(node)
                .and_then(|p| world.get::<UiChildren>(p.0))
                && let Some(at) = siblings.0.iter().position(|&e| e == node)
            {
                let start = at.saturating_sub(*index);
                for (i, &e) in siblings.0[start..].iter().enumerate() {
                    if world.get::<DocumentBlock>(e) != Some(&DocumentBlock(i)) {
                        break;
                    }
                    roots.push(e);
                }
            }
            if !roots.contains(&node) {
                roots = vec![node];
            }
            break;
        }
        let Some(p) = world.get::<UiParent>(node) else {
            break;
        };
        node = p.0;
    }
    if roots.is_empty() {
        roots.push(code.unwrap_or(target));
    }
    let mut out = vec![];
    for root in roots {
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if world.get::<SelectionScope>(e).is_some()
                || (e != root && world.get::<DocumentBlock>(e).is_some())
            {
                continue;
            }
            if world.get::<SelectableText>(e).is_some() {
                out.push(e);
            } else if let Some(children) = world.get::<UiChildren>(e) {
                stack.extend(children.0.iter().rev().copied());
            }
        }
    }
    out
}

fn collect(world: &World, scope: Option<Entity>, target: Entity) -> Vec<Leaf> {
    if let Some(root) = scope {
        mounted(world, root)
    } else {
        leaves(world, target)
            .into_iter()
            .enumerate()
            .map(|(index, entity)| Leaf {
                row: 0,
                index,
                entity,
                part: None,
            })
            .collect()
    }
}

fn hit(world: &World, e: Entity, p: [f32; 2]) -> usize {
    world
        .get::<UiTextLayout>(e)
        .and_then(|l| l.hit_test(p))
        .unwrap_or_default()
}

impl SelectionModel {
    fn clear(&self, world: &mut World) {
        for leaf in &self.leaves {
            if let Some(mut buf) = world.get_mut::<TextBuffer>(leaf.entity)
                && buf.selected_text().is_some()
            {
                let at = buf.caret();
                buf.collapse_to(at);
            }
        }
    }
    fn extend(&mut self, world: &mut World, end: Point) {
        self.awaiting_edges = false;
        self.end = end;
        let lo = self.anchor.min(end);
        self.bookmarks = [self.anchor, end].map(|p| {
            topology::Bookmark::capture(
                world,
                self.scope,
                &self.leaves,
                p,
                p == lo && self.anchor != end,
            )
        });
        let (lo, hi) = (self.anchor.min(end), self.anchor.max(end));
        for leaf in &self.leaves {
            let Some(mut buf) = world.get_mut::<TextBuffer>(leaf.entity) else {
                continue;
            };
            let key = (leaf.row, leaf.index);
            let (a, b) = if key < (lo.0, lo.1) || key > (hi.0, hi.1) {
                (0, 0)
            } else {
                (
                    if key == (lo.0, lo.1) { lo.2 } else { 0 },
                    if key == (hi.0, hi.1) {
                        hi.2
                    } else {
                        buf.len_bytes()
                    },
                )
            };
            let (a, b) = if end < self.anchor { (b, a) } else { (a, b) };
            if (buf.anchor(), buf.caret()) != (a, b) {
                buf.set_selection(a, b);
            }
        }
    }
    fn at(&self, world: &World, p: [f32; 2]) -> Point {
        let mut best = (f32::INFINITY, self.anchor);
        for leaf in &self.leaves {
            let e = leaf.entity;
            let Some(l) = world.get::<UiLayoutResult>(e) else {
                continue;
            };
            let r = l.rect;
            let dx = (r.x - p[0]).max(p[0] - r.x - r.width).max(0.);
            let dy = (r.y - p[1]).max(p[1] - r.y - r.height).max(0.);
            let d = dx * dx + dy * dy;
            if d < best.0 {
                let offset = if p[1] < r.y {
                    0
                } else if p[1] > r.y + r.height {
                    world.get::<TextBuffer>(e).map_or(0, TextBuffer::len_bytes)
                } else {
                    hit(world, e, p)
                };
                best = (d, leaf.point(offset));
                if d == 0. {
                    break;
                }
            }
        }
        best.1
    }
    fn virtual_copy(&self, world: &World) -> Option<CopyJob> {
        let root = self.scope?;
        let source = world.get::<RowSource>(root)?.clone();
        let (start, end) = if self.awaiting_edges {
            (
                (0, 0, 0),
                (source.count.saturating_sub(1), usize::MAX, usize::MAX),
            )
        } else {
            (self.anchor.min(self.end), self.anchor.max(self.end))
        };
        Some(CopyJob {
            source,
            root,
            start,
            end,
            cursor: start.0,
            text: String::new(),
        })
    }
    fn mounted_copy(&self, world: &World) -> String {
        let mut text = String::new();
        let mut previous = None;
        for leaf in &self.leaves {
            let e = leaf.entity;
            let (lo, hi) = (self.anchor.min(self.end), self.anchor.max(self.end));
            let Some(buf) = world.get::<TextBuffer>(e) else {
                continue;
            };
            let start = leaf.point(0).max(lo);
            let end = leaf.point(buf.len_bytes()).min(hi);
            if start >= end {
                continue;
            }
            let Some(s) = buf.as_str().get(start.2..end.2) else {
                continue;
            };
            let line = world.get::<CodeLine>(e).and_then(|c| {
                let row = world.get::<UiParent>(e)?.0;
                Some((world.get::<UiParent>(row)?.0, c.0))
            });
            if !text.is_empty() {
                let breaks = match (previous, line) {
                    (Some((ga, a)), Some((gb, b))) if ga == gb && b >= a => b - a,
                    _ => 1,
                };
                text.extend(std::iter::repeat_n('\n', breaks));
            }
            text.push_str(s);
            previous = line;
        }
        text
    }
}

fn take(world: &mut World, w: Entity) -> Option<SelectionModel> {
    world
        .resource_mut::<WidgetInteractionState>()
        .selections
        .remove(&w)
}
fn put(world: &mut World, w: Entity, s: SelectionModel) {
    world
        .resource_mut::<WidgetInteractionState>()
        .selections
        .insert(w, s);
}
pub(super) fn begin(
    world: &mut World,
    w: Entity,
    target: Entity,
    p: [f32; 2],
    shift: bool,
) -> bool {
    let old = take(world, w);
    if let Some(prev) = &old {
        prev.clear(world);
    }
    if world.get::<SelectableText>(target).is_none() {
        return false;
    }
    let scope = scope(world, target);
    let leaves = collect(world, scope, target);
    let Some(leaf) = leaves.iter().find(|leaf| leaf.entity == target) else {
        return false;
    };
    let point = leaf.point(hit(world, target, p));
    let anchor = old
        .filter(|prev| shift && prev.scope == scope && (scope.is_some() || prev.leaves == leaves))
        .map_or(point, |prev| prev.anchor);
    let mut s = SelectionModel {
        owner: target,
        scope,
        leaves,
        anchor,
        end: anchor,
        pointer: None,
        cache: Default::default(),
        last: world.read_change_tick(),
        reveal: false,
        awaiting_edges: false,
        bookmarks: [None, None],
        columns: [
            world.register_component::<UiChildren>(),
            world.register_component::<SelectableText>(),
            world.register_component::<RowSource>(),
            world.register_component::<SelectionPart>(),
            world.register_component::<crate::Label>(),
            world.register_component::<TextBuffer>(),
            world.register_component::<bbui_text::TextDocument>(),
            world.register_component::<crate::document::SourceMap>(),
        ],
    };
    s.extend(world, point);
    put(world, w, s);
    true
}
pub(super) fn drag(world: &mut World, w: Entity, target: Entity, p: [f32; 2]) -> bool {
    if world.get::<SelectableText>(target).is_none() {
        return false;
    }
    let Some(mut s) = take(world, w) else {
        return false;
    };
    s.pointer = Some(p);
    s.reveal = false;
    let end = s.at(world, p);
    s.extend(world, end);
    put(world, w, s);
    true
}
pub(super) fn release(world: &mut World, w: Entity) {
    if let Some(s) = world
        .resource_mut::<WidgetInteractionState>()
        .selections
        .get_mut(&w)
    {
        s.pointer = None;
    }
}

fn click_range(text: &str, offset: usize, count: u32) -> Option<std::ops::Range<usize>> {
    if count == 2 {
        text.split_word_bound_indices()
            .find(|(i, word)| {
                offset < *i + word.len() || offset == text.len() && *i + word.len() == offset
            })
            .map(|(i, word)| i..i + word.len())
    } else {
        let start = text.get(..offset)?.rfind('\n').map_or(0, |n| n + 1);
        let end = text
            .get(offset..)?
            .find('\n')
            .map_or(text.len(), |n| n + offset);
        Some(start..end)
    }
}

pub(super) fn multi_click(
    world: &mut World,
    w: Entity,
    e: Entity,
    p: [f32; 2],
    count: u32,
) -> bool {
    if count < 2 {
        return false;
    }
    if world.get::<SelectableText>(e).is_none() {
        if world.get::<TextField>(e).is_none() && world.get::<TextArea>(e).is_none() {
            return false;
        }
        let Some(mut b) = world.get_mut::<TextBuffer>(e) else {
            return false;
        };
        let offset = b.caret();
        if let Some(range) = click_range(b.as_str(), offset, count) {
            b.set_selection(range.start, range.end);
        }
        return true;
    }
    let Some(mut s) = take(world, w) else {
        return false;
    };
    if s.anchor == s.end
        && let Some(b) = world.get::<TextBuffer>(e)
    {
        let offset = hit(world, e, p);
        let text = b.as_str();
        let range = click_range(text, offset, count);
        if let Some(range) = range {
            s.anchor.2 = range.start;
            s.extend(world, (s.anchor.0, s.anchor.1, range.end));
        }
    }
    put(world, w, s);
    true
}

#[derive(bevy_ecs::resource::Resource)]
struct CopyJob {
    source: RowSource,
    root: Entity,
    start: Point,
    end: Point,
    cursor: usize,
    text: String,
}
impl CopyJob {
    fn advance(&mut self) -> bool {
        self.source
            .copy_chunk(self.start, self.end, &mut self.cursor, &mut self.text)
    }
}
pub(super) fn advance_copy(world: &mut World, out: &mut Vec<WidgetEvent>) {
    let Some(mut job) = world.remove_resource::<CopyJob>() else {
        return;
    };
    if world.get::<RowSource>(job.root).is_none() {
        return;
    }
    if job.advance() {
        if !job.text.is_empty() {
            out.push(WidgetEvent::ClipboardWrite {
                target: job.root,
                text: job.text,
            });
        }
    } else {
        world.insert_resource(job);
    }
}
pub(super) fn shortcut(
    world: &mut World,
    w: Entity,
    e: Entity,
    key: UiKeyCode,
    m: UiModifiers,
    out: &mut Vec<WidgetEvent>,
) -> bool {
    if world.get::<SelectableText>(e).is_none() && world.get::<RowSource>(e).is_none() {
        return false;
    }
    let Some(mut s) = take(world, w) else {
        return false;
    };
    let primary = m.control || m.super_key;
    let handled = if primary && key == UiKeyCode::C {
        world.remove_resource::<CopyJob>();
        if let Some(job) = s.virtual_copy(world) {
            world.insert_resource(job);
        } else {
            let text = s.mounted_copy(world);

            if !text.is_empty() {
                out.push(WidgetEvent::ClipboardWrite { target: e, text });
            }
        }
        true
    } else if primary && key == UiKeyCode::A {
        if let (Some(first), Some(last)) = (s.edge(world, false), s.edge(world, true)) {
            s.anchor = first;
            s.extend(world, last);
        } else {
            s.awaiting_edges = s.scope.is_some_and(|r| world.get::<RowSource>(r).is_some());
        }
        true
    } else {
        s.navigate(world, key, m)
    };
    put(world, w, s);
    handled
}

// Keep extending during stationary capture as the scroll viewport moves.
pub(super) fn tick(world: &mut World) {
    let windows: Vec<_> = world
        .resource::<WidgetInteractionState>()
        .selections
        .iter()
        .filter_map(|(&w, s)| (s.awaiting_edges || s.reveal || s.pointer.is_some()).then_some(w))
        .collect();
    for w in windows {
        let Some(mut s) = take(world, w) else {
            continue;
        };
        if s.awaiting_edges
            && let (Some(first), Some(last)) = (s.edge(world, false), s.edge(world, true))
        {
            s.anchor = first;
            s.extend(world, last);
        }
        if s.reveal {
            s.reveal_end(world);
        }
        if let Some(p) = s.pointer {
            let dt = world
                .get_resource::<bevy_time::Time>()
                .map_or(1. / 60., |t| t.delta_secs().min(0.05));
            let mut node = s.owner;
            for _ in 0..world.entities().len() {
                let Some(parent) = world.get::<UiParent>(node) else {
                    break;
                };
                node = parent.0;
                if let Some(l) = world.get::<UiLayoutResult>(node).copied()
                    && let Some(mut scroll) = world.get_mut::<UiScroll>(node)
                {
                    let r = l.rect;
                    let band = (r.height * 0.2).min(32.);
                    let rate = ((p[1] - r.y - r.height + band).max(0.)
                        - (r.y + band - p[1]).max(0.))
                    .clamp(-64., 64.);
                    let y = (scroll.offset[1] + rate * 14. * dt)
                        .clamp(0., (l.content_size[1] - r.height).max(0.));
                    if y != scroll.offset[1] {
                        scroll.offset[1] = y;
                        break;
                    }
                }
            }
            let end = s.at(world, p);
            if end != s.end {
                s.extend(world, end);
            }
        }
        put(world, w, s);
    }
}

#[test]
fn unicode_click_ranges_respect_paragraph_boundaries() {
    let text = "one\ncafé β\nthree";
    assert_eq!(&text[click_range(text, 6, 2).unwrap()], "café");
    assert_eq!(&text[click_range(text, 6, 3).unwrap()], "café β");
    assert_eq!(&text[click_range(text, text.len(), 2).unwrap()], "three");
}

mod touch;
pub(super) use touch::touch_marks;
pub use touch::{touch_drag, touch_handle, touch_release, touch_select};
