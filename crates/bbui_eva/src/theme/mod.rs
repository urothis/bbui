//! Package owned Eva theme, typography, and scoped resolution.

mod definitions;
mod fonts;
mod scope;

pub use definitions::*;
pub(crate) use scope::themed_for_entity;

pub(crate) fn install_fonts(world: &mut bevy_ecs::world::World) {
    fonts::install(world);
}
