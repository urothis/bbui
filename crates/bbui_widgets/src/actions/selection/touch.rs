//! Touch endpoints reuse the document selection and its edit-aware bookmarks.
use super::*;

#[derive(Default, Resource)]
struct Active(HashMap<Entity, Touch>);
#[derive(Clone, Copy)]
struct Touch {
    target: Entity,
    field: bool,
    offset: [f32; 2],
    dragging: bool,
}
fn dirty(world: &mut World, e: Entity) {
    world
        .resource_mut::<bbui_core::UiDirty>()
        .mark(bbui_core::UiDirtyDomain::Paint, e);
}
pub fn touch_select(world: &mut World, w: Entity, e: Entity, p: [f32; 2]) -> bool {
    if !world.contains_resource::<WidgetInteractionState>() {
        return false;
    }
    let field = world.get::<TextField>(e).is_some() || world.get::<TextArea>(e).is_some();
    if field {
        let at = hit(world, e, p);
        let Some(mut b) = world.get_mut::<TextBuffer>(e) else {
            return false;
        };
        b.collapse_to(at);
    } else if !begin(world, w, e, p, false) {
        return false;
    }
    if !multi_click(world, w, e, p, 2)
        || world
            .get::<TextBuffer>(e)
            .is_none_or(|b| b.selection().is_empty())
    {
        return false;
    }
    world.get_resource_or_init::<Active>().0.insert(
        w,
        Touch {
            target: e,
            field,
            offset: [0.; 2],
            dragging: true,
        },
    );
    dirty(world, e);
    true
}

fn ends(world: &World, w: Entity, t: Touch) -> [Option<Entity>; 2] {
    if t.field {
        return [Some(t.target); 2];
    }
    let Some(s) = world
        .resource::<WidgetInteractionState>()
        .selections
        .get(&w)
    else {
        return [None; 2];
    };
    [s.anchor.min(s.end), s.anchor.max(s.end)].map(|p| {
        s.leaves
            .iter()
            .find(|l| (l.row, l.index) == (p.0, p.1))
            .map(|l| l.entity)
    })
}
/// First and last handle, followed by the clipboard action.
pub(in crate::actions) fn touch_marks(world: &World, w: Entity, e: Entity) -> [Option<Rect>; 3] {
    let Some(t) = world.get_resource::<Active>().and_then(|s| s.0.get(&w)) else {
        return [None; 3];
    };
    let Some(b) = world
        .get::<TextBuffer>(e)
        .filter(|b| !b.selection().is_empty())
    else {
        return [None; 3];
    };
    let Some(l) = world.get::<UiTextLayout>(e) else {
        return [None; 3];
    };
    let rects = l.selection_rects(b.selection());
    let (Some(a), Some(z)) = (rects.first(), rects.last()) else {
        return [None; 3];
    };
    let [first, last] = ends(world, w, *t);
    let mut marks = [None; 3];
    if first == Some(e) {
        marks[0] = Some(Rect::new(a.x - 8., a.y - 14., 16., 16.));
        let Some(bounds) = world.get::<UiLayoutResult>(e) else {
            return marks;
        };
        let left = bounds.clip.map_or(0., |r| r.x);
        let right = bounds.clip.unwrap_or(bounds.rect);
        let x = (a.x - 28.).clamp(left, (right.x + right.width - 64.).max(left));
        let y = if a.y - 58. >= bounds.clip.map_or(0., |r| r.y) {
            a.y - 58.
        } else {
            z.y + z.height + 18.
        };
        marks[2] = Some(Rect::new(x, y, 64., 38.));
    }
    if last == Some(e) {
        marks[1] = Some(Rect::new(z.x + z.width - 8., z.y + z.height - 2., 16., 16.));
    }
    marks
}
pub fn touch_handle(world: &mut World, w: Entity, p: [f32; 2]) -> bool {
    let Some(mut t) = world
        .get_resource::<Active>()
        .and_then(|s| s.0.get(&w))
        .copied()
    else {
        return false;
    };
    for e in ends(world, w, t).into_iter().flatten() {
        if !bbui_core::is_interactable_in_window(world, e, w)
            || world
                .get::<UiLayoutResult>(e)
                .is_none_or(|l| l.clip.is_some_and(|c| !c.contains(p[0], p[1])))
        {
            continue;
        }
        for (i, r) in touch_marks(world, w, e).into_iter().enumerate() {
            let Some(r) = r else { continue };
            let dx = p[0] - r.x - r.width * 0.5;
            let dy = p[1] - r.y - r.height * 0.5;
            if i == 2 && r.contains(p[0], p[1]) {
                if t.field {
                    if let Some(text) = world
                        .get::<TextBuffer>(e)
                        .and_then(|b| b.selected_text())
                        .map(str::to_owned)
                    {
                        world
                            .resource_mut::<ClipboardRequestQueue>()
                            .push(ClipboardRequest::Write(text));
                    }
                } else {
                    let mut out = Vec::new();
                    shortcut(
                        world,
                        w,
                        e,
                        UiKeyCode::C,
                        UiModifiers {
                            control: true,
                            ..Default::default()
                        },
                        &mut out,
                    );
                    for ev in out {
                        if let WidgetEvent::ClipboardWrite { text, .. } = ev {
                            world
                                .resource_mut::<ClipboardRequestQueue>()
                                .push(ClipboardRequest::Write(text));
                        }
                    }
                }
                return true;
            }
            if i == 2 || dx.hypot(dy) > 21. {
                continue;
            }
            t.offset = [-dx, if i == 0 { 14. } else { -14. } - dy];
            t.dragging = true;
            if t.field {
                let Some(mut b) = world.get_mut::<TextBuffer>(e) else {
                    return false;
                };
                let range = b.selection();
                if i == 0 {
                    b.set_selection(range.end, range.start)
                } else {
                    b.set_selection(range.start, range.end)
                }
            } else if let Some(mut s) = take(world, w) {
                if (s.anchor < s.end) == (i == 0) {
                    std::mem::swap(&mut s.anchor, &mut s.end);
                    s.bookmarks.swap(0, 1);
                }
                put(world, w, s);
            }
            world.resource_mut::<Active>().0.insert(w, t);
            return true;
        }
    }
    for e in ends(world, w, t).into_iter().flatten() {
        dirty(world, e);
    }
    world.resource_mut::<Active>().0.remove(&w);
    false
}
pub fn touch_drag(world: &mut World, w: Entity, p: [f32; 2]) {
    let Some(t) = world
        .get_resource::<Active>()
        .and_then(|s| s.0.get(&w))
        .filter(|t| t.dragging)
        .copied()
    else {
        return;
    };
    let p = [p[0] + t.offset[0], p[1] + t.offset[1]];
    if t.field {
        let end = hit(world, t.target, p);
        if let Some(mut b) = world.get_mut::<TextBuffer>(t.target) {
            let start = b.anchor();
            b.set_selection(start, end);
        }
    } else if let Some(mut s) = take(world, w) {
        s.pointer = Some(p);
        s.reveal = false;
        let end = s.at(world, p);
        s.extend(world, end);
        put(world, w, s);
    }
}
pub fn touch_release(world: &mut World, w: Entity) {
    if let Some(mut a) = world.get_resource_mut::<Active>()
        && let Some(t) = a.0.get_mut(&w)
    {
        t.dragging = false;
        release(world, w);
    }
}
