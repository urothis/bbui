//! Source disclosure metadata layered over BBUI's native Panel state and reveal path.

use super::{EvaTheme, EvaVisuals};
use crate::{Panel, WidgetElement};
use bevy_ecs::lifecycle::Insert;
use bevy_ecs::observer::On;
use bevy_ecs::prelude::{Commands, Component, Entity, World};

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
    if let Some(mut panel) = world.get_mut::<Panel>(entity) {
        panel.exclusive = disclosure.exclusive;
        panel.persistence_key = key;
    }
}

fn queue_sync(entity: Entity, commands: &mut Commands) {
    commands.queue(move |world: &mut World| sync_disclosure_metadata(world, entity));
}

pub(crate) fn on_disclosure_insert(on: On<Insert<EvaDisclosure>>, mut commands: Commands) {
    queue_sync(on.entity, &mut commands);
}

pub(crate) fn on_panel_insert(on: On<Insert<Panel>>, mut commands: Commands) {
    queue_sync(on.entity, &mut commands);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WidgetNode, WidgetPlugin, WidgetTree};
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_text::TextPlugin;
    use bevy_app::App;

    #[test]
    fn attached_disclosure_updates_panel_metadata_on_mount_and_key_change() {
        let mut app = App::new();
        app.add_plugins((CorePlugin, LayoutPlugin, TextPlugin, WidgetPlugin));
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
