//! Source disclosure metadata layered over BBUI's native Panel state and reveal path.

use super::{EvaTheme, EvaVisuals};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_widgets::{Panel, PanelHeaderAction, PanelHeaderLayout, WidgetDefinition, WidgetElement};
use bevy_ecs::lifecycle::{Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::prelude::{Changed, Commands, Component, Entity, With, World};

#[derive(Debug, Clone, PartialEq)]
pub enum DisclosureKind {
    Accordion {
        number: String,
        japanese: String,
        last: bool,
    },
    Collapsible {
        japanese: String,
        reveal_label: String,
        conceal_label: String,
    },
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaDisclosure {
    pub theme: EvaTheme,
    pub visuals: EvaVisuals,
    pub kind: DisclosureKind,
    /// A regular activation closes sibling sections when true.
    pub exclusive: bool,
}

impl EvaDisclosure {
    pub fn header_height(&self) -> f32 {
        match self.kind {
            DisclosureKind::Accordion { .. } => 42.0 * self.theme.density,
            DisclosureKind::Collapsible { .. } => 64.0 * self.theme.density,
        }
    }
}

impl WidgetDefinition for EvaDisclosure {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(400.0), UiLength::Px(self.header_height()))
    }

    fn owns_paint() -> bool {
        true
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        if world.get::<Panel>(entity).is_none() {
            world.entity_mut(entity).insert(Panel::new("", false));
        }
        world
            .entity_mut(entity)
            .insert((self.clone(), UiFocusable, UiTabIndex(0)));
    }
}

fn sync_disclosure_metadata(world: &mut World, entity: Entity) {
    let Some(disclosure) = world.get::<EvaDisclosure>(entity).cloned() else {
        return;
    };
    for face in [
        &disclosure.theme.typography.action,
        &disclosure.theme.typography.mono,
        &disclosure.theme.typography.mincho,
    ] {
        bbui_text::register_ui_font_face_if_used(world, face);
    }
    let key = world
        .get::<WidgetElement>(entity)
        .and_then(|element| element.key.clone());
    let action = matches!(disclosure.kind, DisclosureKind::Collapsible { .. }).then(|| {
        let scale = disclosure.theme.density;
        PanelHeaderAction {
            right: 14.0 * scale,
            top: 17.0 * scale,
            width: 92.0 * scale,
            height: 30.0 * scale,
        }
    });
    let header = PanelHeaderLayout {
        height: disclosure.header_height(),
        action,
    };
    if world.get::<PanelHeaderLayout>(entity) != Some(&header) {
        world.entity_mut(entity).insert(header);
    }
    if world.get::<Panel>(entity).is_some_and(|panel| {
        panel.exclusive != disclosure.exclusive || panel.persistence_key != key
    }) && let Some(mut panel) = world.get_mut::<Panel>(entity)
    {
        panel.exclusive = disclosure.exclusive;
        panel.persistence_key = key;
    }
}

pub(crate) fn sync_changed_disclosures(world: &mut World) {
    let mut changed =
        world.query_filtered::<Entity, (With<EvaDisclosure>, Changed<EvaDisclosure>)>();
    let entities: Vec<_> = changed.iter(world).collect();
    for entity in entities {
        sync_disclosure_metadata(world, entity);
    }
}

fn queue_sync(entity: Entity, commands: &mut Commands) {
    commands.queue(move |world: &mut World| sync_disclosure_metadata(world, entity));
}

pub(crate) fn on_disclosure_insert(on: On<Insert<EvaDisclosure>>, mut commands: Commands) {
    queue_sync(on.entity, &mut commands);
}

pub(crate) fn on_disclosure_remove(on: On<Remove<EvaDisclosure>>, mut commands: Commands) {
    let entity = on.entity;
    commands.queue(move |world: &mut World| {
        if world.get_entity(entity).is_ok() && world.get::<EvaDisclosure>(entity).is_none() {
            world.entity_mut(entity).remove::<PanelHeaderLayout>();
        }
    });
}

pub(crate) fn on_panel_insert(on: On<Insert<Panel>>, mut commands: Commands) {
    queue_sync(on.entity, &mut commands);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_text::TextPlugin;
    use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
    use bevy::app::App;

    #[test]
    fn attached_disclosure_updates_panel_metadata_on_mount_and_key_change() {
        let mut app = App::new();
        app.add_plugins((
            CorePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
            crate::EvaPlugin,
        ));
        let disclosure = EvaDisclosure {
            theme: EvaTheme::default(),
            visuals: EvaVisuals::default(),
            kind: DisclosureKind::Collapsible {
                japanese: "状態".into(),
                reveal_label: "OPEN".into(),
                conceal_label: "CLOSE".into(),
            },
            exclusive: true,
        };
        let declaration = |key: &str| {
            WidgetTree::new(
                WidgetNode::panel("Status", false, [])
                    .with_key(key)
                    .with_component(disclosure.clone()),
            )
        };
        let entity = declaration("first").spawn(app.world_mut(), None).unwrap();
        app.update();
        let panel = app.world().get::<Panel>(entity).unwrap();
        assert!(panel.exclusive);
        assert_eq!(panel.persistence_key.as_deref(), Some("first"));
        declaration("second")
            .reconcile(app.world_mut(), entity)
            .unwrap();
        app.update();
        assert_eq!(
            app.world()
                .get::<Panel>(entity)
                .unwrap()
                .persistence_key
                .as_deref(),
            Some("second")
        );
    }
}
