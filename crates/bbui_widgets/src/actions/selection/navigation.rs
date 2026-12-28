//! Move the logical caret. Mounted leaves supply shaping, detached rows supply text.
use super::*;

impl SelectionModel {
    fn source<'a>(&self, world: &'a World) -> Option<&'a RowSource> {
        world.get::<RowSource>(self.scope?)
    }
    fn leaf(&self, p: Point) -> Option<Entity> {
        self.leaves
            .iter()
            .find(|l| (l.row, l.index) == (p.0, p.1))
            .map(|l| l.entity)
    }
    fn text(&self, world: &World, p: Point) -> Option<String> {
        if let Some(e) = self.leaf(p) {
            return Some(world.get::<TextBuffer>(e)?.as_str().to_owned());
        }
        self.source(world)?
            .fragments(p.0)
            .into_iter()
            .nth(p.1)
            .map(|f| f.0)
    }
    fn row_edge(&self, world: &World, mut row: usize, forward: bool) -> Option<Point> {
        let source = self.source(world)?;
        while row < source.count {
            let fragments = source.fragments(row);
            if let Some((last, _)) = fragments.last() {
                return Some(if forward {
                    (row, 0, 0)
                } else {
                    (row, fragments.len() - 1, last.len())
                });
            }
            row = if forward {
                row + 1
            } else {
                row.checked_sub(1)?
            };
        }
        None
    }
    pub(super) fn edge(&self, world: &World, last: bool) -> Option<Point> {
        if let Some(source) = self.source(world) {
            return self.row_edge(
                world,
                if last {
                    source.count.checked_sub(1)?
                } else {
                    0
                },
                !last,
            );
        }
        if last {
            let leaf = self.leaves.last()?;
            Some(leaf.point(world.get::<TextBuffer>(leaf.entity)?.len_bytes()))
        } else {
            Some(self.leaves.first()?.point(0))
        }
    }
    fn adjacent(&self, world: &World, forward: bool) -> Option<Point> {
        let (row, index, _) = self.end;
        if let Some(i) = if forward {
            index.checked_add(1)
        } else {
            index.checked_sub(1)
        } && let Some(text) = self.text(world, (row, i, 0))
        {
            return Some((row, i, if forward { 0 } else { text.len() }));
        }
        self.row_edge(
            world,
            if forward {
                row + 1
            } else {
                row.checked_sub(1)?
            },
            forward,
        )
    }

    fn destination(&self, world: &World, key: UiKeyCode, m: UiModifiers) -> Option<Point> {
        use UiKeyCode::*;
        let primary = m.control || m.super_key;
        let forward = matches!(key, ArrowRight | ArrowDown | End);
        let vertical = matches!(key, ArrowUp | ArrowDown);
        let edge = matches!(key, Home | End);
        if primary && edge {
            return self.edge(world, forward);
        }
        if !m.shift && !edge && !vertical && self.anchor != self.end {
            return Some(if forward {
                self.anchor.max(self.end)
            } else {
                self.anchor.min(self.end)
            });
        }
        let p = self.end;
        let mut buffer = TextBuffer::new(self.text(world, p)?);
        buffer.collapse_to(p.2);
        let column = buffer.as_str()[..buffer.caret()].graphemes(true).count();
        let mut layout = self
            .leaf(p)
            .and_then(|e| world.get::<UiTextLayout>(e))
            .cloned();
        if edge {
            if layout
                .as_mut()
                .and_then(|l| l.move_caret_visual_line_edge(&mut buffer, forward, false))
                .is_none()
            {
                if forward {
                    buffer.move_end(false)
                } else {
                    buffer.move_home(false)
                }
            }
        } else if vertical {
            if layout
                .as_mut()
                .and_then(|l| l.move_caret_visual_line(&mut buffer, forward, false))
                .is_none()
            {
                buffer.move_vertical(forward, false);
            }
        } else if primary {
            if forward {
                buffer.move_word_right(false)
            } else {
                buffer.move_word_left(false)
            }
        } else if forward {
            buffer.move_right(false)
        } else {
            buffer.move_left(false)
        }
        if edge || buffer.caret() != p.2 {
            return Some((p.0, p.1, buffer.caret()));
        }
        let mut next = self.adjacent(world, forward)?;
        if vertical {
            if let Some(current) = layout.as_ref().and_then(|l| l.caret_rect(&buffer))
                && let Some(e) = self.leaf(next)
                && let Some(other) = world.get::<UiTextLayout>(e)
                && let Some(bounds) = world.get::<UiLayoutResult>(e)
                && let Some(offset) = other.hit_test([
                    current.x,
                    if forward {
                        bounds.rect.y + 1.
                    } else {
                        bounds.rect.y + bounds.rect.height - 1.
                    },
                ])
            {
                next.2 = offset;
                return Some(next);
            }
            let text = self.text(world, next)?;
            next.2 = text
                .grapheme_indices(true)
                .nth(column)
                .map_or(text.len(), |v| v.0);
        } else if primary {
            let mut b = TextBuffer::new(self.text(world, next)?);
            b.collapse_to(next.2);
            if forward {
                b.move_word_right(false)
            } else {
                b.move_word_left(false)
            }
            next.2 = b.caret();
        }
        Some(next)
    }

    pub(super) fn navigate(&mut self, world: &mut World, key: UiKeyCode, m: UiModifiers) -> bool {
        use UiKeyCode::*;
        if key == Escape {
            self.pointer = None;
            self.anchor = self.end;
            self.extend(world, self.end);
            return true;
        }
        if !matches!(
            key,
            ArrowLeft | ArrowRight | ArrowUp | ArrowDown | Home | End
        ) {
            return false;
        }
        if let Some(next) = self.destination(world, key, m) {
            if !m.shift {
                self.anchor = next;
            }
            self.extend(world, next);
            self.reveal = true;
        }
        true
    }

    pub(super) fn reveal_end(&mut self, world: &mut World) {
        let Some(mut node) = self.leaf(self.end) else {
            if let Some(root) = self.scope
                && world.get::<RowSource>(root).is_some()
            {
                let key = world
                    .get::<RowSource>(root)
                    .and_then(|s| s.key_at(self.end.0));
                world
                    .entity_mut(root)
                    .insert(RevealRow::new(self.end.0, key));
            }
            return;
        };
        let Some(bounds) = world.get::<UiLayoutResult>(node) else {
            return;
        };
        let rect = bounds.rect;
        let caret = world
            .get::<UiTextLayout>(node)
            .and_then(|layout| layout.caret_rect(world.get::<TextBuffer>(node)?));
        let (top, height) = caret.map_or((rect.y, rect.height), |c| (c.y, c.height));
        self.reveal = false;
        for _ in 0..world.entities().len() {
            let Some(parent) = world.get::<UiParent>(node) else {
                break;
            };
            node = parent.0;
            if let Some(l) = world.get::<UiLayoutResult>(node).copied()
                && let Some(mut scroll) = world.get_mut::<UiScroll>(node)
            {
                let r = l.rect;
                let dy = (top - r.y).min(0.) + (top + height - r.y - r.height).max(0.);
                if dy != 0. {
                    scroll.offset[1] =
                        (scroll.offset[1] + dy).clamp(0., (l.content_size[1] - r.height).max(0.));
                }
                break;
            }
        }
    }
}
