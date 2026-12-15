//! Declarative adapters live with the themed widget types, so the core tree
//! does not need another enum branch for each graphical display.

use crate::{Button, WidgetDefinition};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bevy_ecs::prelude::{Entity, World};

macro_rules! register_display {
    ($widget:ty, $width:expr, $height:expr) => {
        impl WidgetDefinition for $widget {
            fn default_layout(&self) -> UiLayoutNode {
                UiLayoutNode::leaf(UiLength::Px($width), UiLength::Px($height))
            }

            fn validate(&self) -> Result<(), String> {
                <$widget>::validate(self).map_err(|error| format!("{error:?}"))
            }
        }
    };
}

register_display!(super::signals::EvaSyncView, 360.0, 240.0);
register_display!(super::waveform::EvaWaveform, 360.0, 240.0);
register_display!(super::solenoid::EvaSolenoidGraph, 440.0, 720.0);
register_display!(super::hex_field::EvaHexField, 360.0, 240.0);

macro_rules! register_interactive {
    ($widget:ty, $width:expr, $height:expr) => {
        impl WidgetDefinition for $widget {
            fn default_layout(&self) -> UiLayoutNode {
                UiLayoutNode::leaf(UiLength::Px($width), UiLength::Px($height))
            }

            fn validate(&self) -> Result<(), String> {
                <$widget>::validate(self).map_err(|error| format!("{error:?}"))
            }

            fn insert(&self, world: &mut World, entity: Entity) {
                world.entity_mut(entity).insert(self.clone());
                if self.interactive {
                    world
                        .entity_mut(entity)
                        .insert((UiFocusable, UiTabIndex(0)));
                } else {
                    world.entity_mut(entity).remove::<UiFocusable>();
                    world.entity_mut(entity).remove::<UiTabIndex>();
                }
            }
        }
    };
}

register_interactive!(super::connectors::EvaConnectors, 1060.0, 520.0);
register_interactive!(super::flow::EvaLogicFlow, 900.0, 560.0);
register_interactive!(super::system_map::EvaSystemMap, 900.0, 560.0);

impl WidgetDefinition for super::charts::EvaChart {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
    }

    fn validate(&self) -> Result<(), String> {
        super::charts::EvaChart::validate(self).map_err(|error| format!("{error:?}"))
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        for face in [
            &self.theme.typography.action,
            &self.theme.typography.mincho,
            &self.theme.typography.mono,
            &self.theme.typography.wide,
        ] {
            super::fonts::register_if_used(world, face);
        }
        world.entity_mut(entity).insert(self.clone());
        if self.range_options.is_empty() {
            world.entity_mut(entity).remove::<UiFocusable>();
            world.entity_mut(entity).remove::<UiTabIndex>();
        } else {
            world
                .entity_mut(entity)
                .insert((UiFocusable, UiTabIndex(0)));
        }
    }
}

impl WidgetDefinition for super::cards::EvaShowCard {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(220.0), UiLength::Px(196.0))
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        for face in [
            &self.theme.typography.action,
            &self.theme.typography.display,
            &self.theme.typography.mincho,
            &self.theme.typography.mono,
            &self.theme.typography.serif,
        ] {
            super::fonts::register_if_used(world, face);
        }
        if self.interactive() {
            world.entity_mut(entity).insert((
                Button::new(self.accessible_label()),
                UiFocusable,
                UiTabIndex(0),
            ));
        } else {
            world.entity_mut(entity).remove::<Button>();
            world.entity_mut(entity).remove::<UiFocusable>();
            world.entity_mut(entity).remove::<UiTabIndex>();
        }
        world.entity_mut(entity).insert(self.clone());
    }
}
