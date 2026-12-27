//! Exercise EVA through the public widget plugin, layout and input APIs.
use bbui_core::*;
use bbui_layout::{Rect, UiLayoutResult, UiLayoutRoot, UiWrapRowsIntrinsic};
use bbui_render::{ClipRect, DisplayList, Primitive};
use bbui_style::*;
use bbui_text::UiTextLayout;
use bbui_widgets::{actions::measured_text_width_with_font, *};
use bevy_app::App;
use bevy_ecs::prelude::*;

fn option_entities(world: &World, owner: Entity) -> Vec<Entity> {
    let mut rows: Vec<_> = world
        .iter_entities()
        .filter_map(|e| {
            let row = e.get::<RadioOptionControl>()?;
            (row.owner == owner).then_some((row.index, e.id()))
        })
        .collect();
    rows.sort_unstable_by_key(|r| r.0);
    rows.into_iter().map(|r| r.1).collect()
}

fn send(app: &mut App, event: UiRoutedEvent, events: &mut Vec<WidgetEvent>) {
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![event];
    app.update();
    events.extend(app.world_mut().resource_mut::<WidgetEventQueue>().take());
    app.world_mut()
        .resource_mut::<UiRoutedEvents>()
        .events
        .clear();
}

#[path = "widget_integration/editors.rs"]
mod editors;
#[path = "widget_integration/segmented.rs"]
mod segmented;
#[path = "widget_integration/selection.rs"]
mod selection;
#[path = "widget_integration/table.rs"]
mod table;
