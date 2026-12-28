//! Leaf elements with automatic intrinsic measurement, event routing and fragment caching.
use crate::{WidgetDefinition, WidgetNode, WidgetPaintContext, WidgetRegistrationExt, actions};
use bbui_core::{UiFocusable, UiRoutedEvent, UiRoutedEvents, UiSystems};
use bbui_layout::{Rect, UiIntrinsicSize, UiLayoutNode, UiLength};
use bbui_render::{DisplayList, DrawItem, Primitive};
use bbui_style::Theme;
use bevy_app::{App, Update};
use bevy_ecs::prelude::*;

pub trait Element: Clone + std::fmt::Debug + PartialEq + Send + Sync + 'static {
    fn measure(&self) -> [f32; 2];
    fn focusable(&self) -> bool {
        false
    }
    /// Refine the drawing bounds inside the allocated box.
    fn layout(&self, bounds: Rect) -> Rect {
        bounds
    }
    fn event(&mut self, _event: &UiRoutedEvent) {}
    fn paint(&self, bounds: Rect, theme: &Theme) -> Vec<Primitive>;
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct ElementWidget<T: Element>(pub T);
impl<T: Element> WidgetDefinition for ElementWidget<T> {
    fn owns_paint() -> bool {
        true
    }
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Auto, UiLength::Auto)
    }
    fn insert(&self, world: &mut World, e: Entity) {
        let mut node = world.entity_mut(e);
        node.insert(self.clone());
        if self.0.focusable() {
            node.insert(UiFocusable);
        }
    }
}
impl WidgetNode {
    pub fn element<T: Element>(value: T) -> Self {
        Self::widget(ElementWidget(value))
    }
}
pub trait ElementRegistrationExt {
    fn register_element<T: Element>(&mut self) -> &mut Self;
}
impl ElementRegistrationExt for App {
    fn register_element<T: Element>(&mut self) -> &mut Self {
        self.register_widget::<ElementWidget<T>>()
            .add_systems(Update, measure::<T>.in_set(UiSystems::TextMeasure))
            .add_systems(
                Update,
                (events::<T>, paint::<T>)
                    .chain()
                    .after(actions::collect_widget_paint)
                    .in_set(UiSystems::Widgets),
            )
    }
}
fn measure<T: Element>(
    mut commands: Commands,
    nodes: Query<(Entity, &ElementWidget<T>), Changed<ElementWidget<T>>>,
) {
    for (e, value) in &nodes {
        commands
            .entity(e)
            .insert(UiIntrinsicSize(value.0.measure()));
    }
}
fn events<T: Element>(events: Res<UiRoutedEvents>, mut nodes: Query<&mut ElementWidget<T>>) {
    use UiRoutedEvent::*;
    for event in &events.events {
        let targets = match event {
            FocusChanged {
                previous, current, ..
            } => [*previous, *current],
            PointerEnter { target, .. }
            | PointerLeave { target, .. }
            | PointerMoved { target, .. }
            | PointerDown { target, .. }
            | PointerDownWithModifiers { target, .. }
            | PointerUp { target, .. }
            | PointerUpWithModifiers { target, .. }
            | Click { target, .. }
            | ClickWithModifiers { target, .. }
            | PointerCancel { target, .. }
            | Wheel { target, .. }
            | Key { target, .. }
            | Text { target, .. }
            | ImePreedit { target, .. }
            | ImeCommit { target, .. }
            | ImeDisabled { target, .. } => [Some(*target), None],
        };
        for e in targets.into_iter().flatten() {
            if let Ok(mut value) = nodes.get_mut(e) {
                let mut next = value.0.clone();
                next.event(event);
                if value.0 != next {
                    value.0 = next;
                }
            }
        }
    }
}
#[derive(Component)]
struct Painted<T: Element>(T, WidgetPaintContext, Theme);
fn paint<T: Element>(world: &mut World) {
    let entities: Vec<_> = world
        .query_filtered::<Entity, With<ElementWidget<T>>>()
        .iter(world)
        .collect();
    for e in entities {
        let Some(cx) = actions::widget_paint_context(world, e) else {
            world
                .resource_mut::<DisplayList>()
                .remove_widget_fragment(e);
            if world.get::<Painted<T>>(e).is_some() {
                world.entity_mut(e).remove::<Painted<T>>();
            }
            continue;
        };
        let Some(ElementWidget(value)) = world.get::<ElementWidget<T>>(e) else {
            continue;
        };
        let theme = actions::widget_paint_theme(world, e);
        if world
            .get::<Painted<T>>(e)
            .is_some_and(|p| p.0 == *value && p.1 == cx && p.2 == theme)
            && world
                .resource::<DisplayList>()
                .widget_fragments()
                .contains_key(&e)
        {
            continue;
        }
        let items = value
            .paint(value.layout(cx.rect), &theme)
            .into_iter()
            .map(|primitive| DrawItem {
                primitive,
                clip: cx.clip,
                z: cx.z,
            })
            .collect();
        let cache = Painted(value.clone(), cx, theme);
        world
            .resource_mut::<DisplayList>()
            .upsert_widget_fragment(cx.fragment(e, items));
        world.entity_mut(e).insert(cache);
    }
}
