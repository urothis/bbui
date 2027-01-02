//! Split layouts shared by standalone panes and docked workspaces.
use crate::{SplitAxis, WidgetNode as N};
use bbui_core::{
    UiChildren, UiKeyCode, UiParent, UiPointerButton, UiRoutedEvent as Event, UiRoutedEvents,
};
use bbui_layout::{
    UiLayoutResult,
    UiLength::{Fill, Px},
};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy_ecs::prelude::*;

/// A pair of panes with a centered divider. Fixed by default. Resize gestures
/// retain their fraction across reconciliations of the same keyed split.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Position)]
pub struct SplitPane {
    axis: SplitAxis,
    color: Rgba,
    resizable: bool,
}
#[derive(Component, Default)]
pub(crate) struct Position {
    offset: f32,
    drag: Option<(Entity, [f32; 2], f32)>,
}
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Handle;

impl SplitPane {
    pub fn new(axis: SplitAxis, divider: Rgba) -> Self {
        Self {
            axis,
            color: divider,
            resizable: false,
        }
    }
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }
    pub fn view(self, first: N, second: N) -> N {
        let node = track(
            self.axis,
            [(first, 1.), (second, 1.)],
            if self.resizable { 8. } else { 1. },
            |_| {
                if self.resizable {
                    N::button("")
                        .with_role("split-handle")
                        .with_accessible_name("Resize panes")
                        .with_component(Handle)
                        .with_rect_fill(self.color, 0.)
                } else {
                    N::column([])
                        .with_rect_fill(self.color, 0.)
                        .with_hit_test_excluded()
                }
            },
        );
        if self.resizable {
            node.with_component(self)
        } else {
            node
        }
    }
}

/// Alternate weighted children and fixed-width dividers along the split axis.
/// Docking supplies its own divider keys and accessibility metadata.
pub fn track(
    axis: SplitAxis,
    panes: impl IntoIterator<Item = (N, f32)>,
    thickness: f32,
    divider: impl Fn(usize) -> N,
) -> N {
    let mut parts = Vec::new();
    for (i, (pane, weight)) in panes.into_iter().enumerate() {
        if i > 0 {
            let bar = divider(i - 1);
            parts.push(match axis {
                SplitAxis::Horizontal => bar.with_width(Px(thickness)).with_height(Fill(1.)),
                SplitAxis::Vertical => bar.with_height(Px(thickness)).with_width(Fill(1.)),
            });
        }
        parts.push(match axis {
            SplitAxis::Horizontal => pane.with_width(Fill(weight)),
            SplitAxis::Vertical => pane.with_height(Fill(weight)),
        });
    }
    match axis {
        SplitAxis::Horizontal => N::row(parts),
        SplitAxis::Vertical => N::column(parts),
    }
    .with_gap(0.)
}

/// Move only the shares adjacent to the divider, preserving their sum.
pub fn resize(
    axis: SplitAxis,
    shares: &mut [f32],
    index: usize,
    length: f32,
    start: [f32; 2],
    end: [f32; 2],
) {
    if length <= 0. || index >= shares.len().saturating_sub(1) {
        return;
    }
    let d = usize::from(axis == SplitAxis::Vertical);
    let delta = (end[d] - start[d]) * shares.iter().sum::<f32>() / length;
    let (a, b) = (shares[index], shares[index + 1]);
    let min = 0.1_f32.min(a).min(b);
    let change = delta.clamp(min - a, b - min);
    shares[index] += change;
    shares[index + 1] -= change;
}

/// Apply a live resize without remounting either pane.
pub fn set_share(style: &mut Mut<UiInlineStyle>, axis: SplitAxis, share: f32) {
    let prop = match axis {
        SplitAxis::Horizontal => UiStyleProperty::Width,
        SplitAxis::Vertical => UiStyleProperty::Height,
    };
    let value = UiStyleValue::Length(Fill(share));
    if style.0.get(&prop) != Some(&value) {
        style.set(prop, value);
    }
}

pub(crate) fn input(
    events: Option<Res<UiRoutedEvents>>,
    handles: Query<&UiParent, With<Handle>>,
    mut panes: Query<(&SplitPane, &UiLayoutResult, &mut Position)>,
) {
    let Some(events) = events else { return };
    if panes.is_empty() {
        return;
    }
    for event in &events.events {
        match *event {
            Event::PointerDown {
                target,
                window,
                position,
                button: UiPointerButton::Primary,
            } => {
                if let Ok(parent) = handles.get(target)
                    && let Ok((_, _, mut state)) = panes.get_mut(parent.0)
                {
                    state.drag = Some((window, position, state.offset));
                }
            }
            Event::Key {
                target,
                key,
                pressed: true,
                ..
            } => {
                if let Ok(parent) = handles.get(target)
                    && let Ok((config, _, mut state)) = panes.get_mut(parent.0)
                {
                    use UiKeyCode::*;
                    state.offset = match (config.axis, key) {
                        (SplitAxis::Horizontal, ArrowLeft) | (SplitAxis::Vertical, ArrowUp) => {
                            state.offset - 0.05
                        }
                        (SplitAxis::Horizontal, ArrowRight) | (SplitAxis::Vertical, ArrowDown) => {
                            state.offset + 0.05
                        }
                        (_, Home) => 0.,
                        _ => continue,
                    }
                    .clamp(-0.4, 0.4);
                }
            }
            Event::PointerMoved { window, .. }
            | Event::PointerCancel { window, .. }
            | Event::PointerUp {
                window,
                button: UiPointerButton::Primary,
                ..
            } => {
                for (config, layout, mut state) in &mut panes {
                    let Some((owner, start, initial)) = state.drag else {
                        continue;
                    };
                    if owner != window {
                        continue;
                    }
                    match *event {
                        Event::PointerCancel { .. }
                        | Event::PointerUp {
                            cancelled: true, ..
                        } => state.offset = initial,
                        Event::PointerMoved { position, .. }
                        | Event::PointerUp { position, .. } => {
                            let length = if config.axis == SplitAxis::Horizontal {
                                layout.rect.width
                            } else {
                                layout.rect.height
                            };
                            let mut shares = [0.5 + initial, 0.5 - initial];
                            resize(config.axis, &mut shares, 0, length - 8., start, position);
                            state.offset = shares[0] - 0.5;
                        }
                        _ => continue,
                    }
                    if !matches!(event, Event::PointerMoved { .. }) {
                        state.drag = None;
                    }
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn sync(
    panes: Query<(&SplitPane, &Position, &UiChildren)>,
    mut styles: Query<&mut UiInlineStyle>,
) {
    for (config, state, children) in &panes {
        if let [first, _, second] = children.0.as_slice() {
            for (id, weight) in [(*first, 0.5 + state.offset), (*second, 0.5 - state.offset)] {
                if let Ok(mut style) = styles.get_mut(id) {
                    set_share(&mut style, config.axis, weight);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WidgetTree;
    use bbui_core::{UiFocusable, UiHitTestExclude};
    use bbui_layout::Rect;

    fn split() -> SplitPane {
        SplitPane::new(SplitAxis::Horizontal, Rgba(1., 1., 1., 1.))
    }

    #[test]
    fn fixed_panes_have_equal_weight_and_no_interactive_divider() {
        let mut world = World::new();
        let root = WidgetTree::new(split().view(N::label("a"), N::label("longer pane")))
            .spawn(&mut world, None)
            .unwrap();
        let children = &world.get::<UiChildren>(root).unwrap().0;
        assert_eq!(children.len(), 3);
        assert!(world.get::<UiHitTestExclude>(children[1]).is_some());
        assert!(world.get::<UiFocusable>(children[1]).is_none());
        assert!(world.get::<Handle>(children[1]).is_none());
        for &pane in &[children[0], children[2]] {
            assert_eq!(
                world
                    .get::<UiInlineStyle>(pane)
                    .unwrap()
                    .0
                    .get(&UiStyleProperty::Width),
                Some(&UiStyleValue::Length(Fill(1.)))
            );
        }
    }

    #[test]
    fn standalone_drag_survives_reconcile_and_cancel_restores_previous_fraction() {
        let mut world = World::new();
        let tree = || WidgetTree::new(split().resizable().view(N::label("a"), N::label("b")));
        let root = tree().spawn(&mut world, None).unwrap();
        let target = world.get::<UiChildren>(root).unwrap().0[1];
        let window = Entity::PLACEHOLDER;
        world.entity_mut(root).insert(UiLayoutResult {
            window,
            rect: Rect::new(0., 0., 408., 200.),
            clip: None,
            z: 0,
            content_size: [408., 200.],
            dpi_scale: 1.,
        });
        let mut schedule = Schedule::default();
        schedule.add_systems((input, sync).chain());
        let down = Event::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [204., 0.],
        };
        let movement = Event::PointerMoved {
            window,
            target,
            position: [304., 0.],
            delta: [100., 0.],
            dragging: true,
        };
        let up = Event::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [304., 0.],
            cancelled: false,
        };
        world.insert_resource(UiRoutedEvents {
            events: vec![down.clone(), movement.clone(), up],
        });
        schedule.run(&mut world);
        tree().reconcile(&mut world, root).unwrap();
        world.insert_resource(UiRoutedEvents {
            events: vec![down, movement, Event::PointerCancel { window, target }],
        });
        schedule.run(&mut world);
        let left = world.get::<UiChildren>(root).unwrap().0[0];
        assert_eq!(
            world
                .get::<UiInlineStyle>(left)
                .unwrap()
                .0
                .get(&UiStyleProperty::Width),
            Some(&UiStyleValue::Length(Fill(0.75)))
        );
    }
}
