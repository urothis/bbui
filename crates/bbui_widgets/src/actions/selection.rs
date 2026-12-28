//! A selection spans existing shaped buffers. No second document or offscreen editor.
use super::*;
use crate::document::{CodeBody, CodeLine, DocumentBlock, SelectableText};
use bbui_core::UiChildren;
use bbui_layout::UiScroll;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug)]
pub(super) struct Selection {
    owner: Entity,
    leaves: Vec<Entity>,
    anchor: (usize, usize),
    end: (usize, usize),
    pointer: Option<[f32; 2]>,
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
            if e != root && world.get::<DocumentBlock>(e).is_some() {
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

fn hit(world: &World, e: Entity, p: [f32; 2]) -> usize {
    world
        .get::<UiTextLayout>(e)
        .and_then(|l| l.hit_test(p))
        .unwrap_or_default()
}

impl Selection {
    fn range(&self) -> std::ops::RangeInclusive<usize> {
        self.anchor.0.min(self.end.0)..=self.anchor.0.max(self.end.0)
    }
    fn clear(&self, world: &mut World) {
        for i in self.range() {
            if let Some(mut b) = world.get_mut::<TextBuffer>(self.leaves[i])
                && b.selected_text().is_some()
            {
                let at = b.caret();
                b.collapse_to(at);
            }
        }
    }
    fn extend(&mut self, world: &mut World, end: (usize, usize)) {
        let previous = self.range();
        self.end = end;
        let (lo, hi) = (self.anchor.min(end), self.anchor.max(end));
        for i in lo.0.min(*previous.start())..=hi.0.max(*previous.end()) {
            let Some(mut buf) = world.get_mut::<TextBuffer>(self.leaves[i]) else {
                continue;
            };
            let (a, b) = if i < lo.0 || i > hi.0 {
                (0, 0)
            } else {
                (
                    if i == lo.0 { lo.1 } else { 0 },
                    if i == hi.0 { hi.1 } else { buf.len_bytes() },
                )
            };
            let (a, b) = if end < self.anchor { (b, a) } else { (a, b) };
            if (buf.anchor(), buf.caret()) != (a, b) {
                buf.set_selection(a, b);
            }
        }
    }
    fn at(&self, world: &World, p: [f32; 2]) -> (usize, usize) {
        let mut best = (f32::INFINITY, self.anchor);
        for (i, &e) in self.leaves.iter().enumerate() {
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
                best = (d, (i, offset));
                if d == 0. {
                    break;
                }
            }
        }
        best.1
    }
    fn copy(&self, world: &World) -> String {
        let mut text = String::new();
        let mut previous = None;
        for i in self.range() {
            let e = self.leaves[i];
            let Some(s) = world
                .get::<TextBuffer>(e)
                .and_then(TextBuffer::selected_text)
            else {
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

fn take(world: &mut World, w: Entity) -> Option<Selection> {
    world
        .resource_mut::<WidgetInteractionState>()
        .selections
        .remove(&w)
}
fn put(world: &mut World, w: Entity, s: Selection) {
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
    let leaves = leaves(world, target);
    let Some(index) = leaves.iter().position(|&e| e == target) else {
        return false;
    };
    let point = (index, hit(world, target, p));
    let anchor = old
        .filter(|prev| shift && prev.leaves == leaves)
        .map_or(point, |prev| prev.anchor);
    let mut s = Selection {
        owner: target,
        leaves,
        anchor,
        end: anchor,
        pointer: None,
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
            s.anchor.1 = range.start;
            s.extend(world, (s.anchor.0, range.end));
        }
    }
    put(world, w, s);
    true
}

pub(super) fn shortcut(
    world: &mut World,
    w: Entity,
    e: Entity,
    key: UiKeyCode,
    m: UiModifiers,
    out: &mut Vec<WidgetEvent>,
) -> bool {
    if world.get::<SelectableText>(e).is_none() {
        return false;
    }
    let Some(mut s) = take(world, w) else {
        return false;
    };
    let mut handled = false;
    if m.control || m.super_key {
        if key == UiKeyCode::C && s.anchor.0 != s.end.0 {
            let text = s.copy(world);
            if !text.is_empty() {
                out.push(WidgetEvent::ClipboardWrite { target: e, text });
            }
            handled = true;
        } else if key == UiKeyCode::A {
            let i = s.leaves.len() - 1;
            let len = world
                .get::<TextBuffer>(s.leaves[i])
                .map_or(0, TextBuffer::len_bytes);
            s.anchor = (0, 0);
            s.extend(world, (i, len));
            handled = true;
        }
    }
    put(world, w, s);
    handled
}

// Keep extending during stationary capture as the scroll viewport moves.
pub(super) fn tick(world: &mut World) {
    let windows: Vec<_> = world
        .resource::<WidgetInteractionState>()
        .selections
        .keys()
        .copied()
        .collect();
    for w in windows {
        let Some(mut s) = take(world, w) else {
            continue;
        };
        if world.get::<SelectableText>(s.owner).is_none() {
            s.clear(world);
            continue;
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
