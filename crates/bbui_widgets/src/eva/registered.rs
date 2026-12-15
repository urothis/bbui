//! Declarative adapters live with the themed widget types, so the core tree
//! does not need another enum branch for each graphical display.

use crate::WidgetDefinition;
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bevy_ecs::prelude::{Entity, World};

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
