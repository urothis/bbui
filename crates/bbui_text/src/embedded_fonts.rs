//! Package-provided embedded font families, loaded only when a face is used.

use std::collections::{HashMap, HashSet};

use bevy_ecs::prelude::*;
use bevy_ecs::{lifecycle::Insert, observer::On};
use bevy_text::{Font, FontCx};

use crate::UiFontFace;

#[derive(Resource, Default)]
pub struct UiEmbeddedFontCatalog {
    sources: HashMap<&'static str, &'static [u8]>,
    registered: HashSet<&'static str>,
}

/// Publish a font from an external widget or theme package. The bytes are
/// retained statically and copied into Bevy's font database only on first use.
pub fn register_embedded_ui_font(world: &mut World, family: &'static str, bytes: &'static [u8]) {
    world
        .get_resource_or_init::<UiEmbeddedFontCatalog>()
        .sources
        .insert(family, bytes);
}

pub fn register_ui_font_face_if_used(world: &mut World, face: &UiFontFace) {
    let Some((family, bytes)) = world
        .get_resource::<UiEmbeddedFontCatalog>()
        .and_then(|catalog| catalog.sources.get_key_value(face.family.as_str()))
        .map(|(family, bytes)| (*family, *bytes))
    else {
        return;
    };
    if world
        .get_resource::<UiEmbeddedFontCatalog>()
        .is_some_and(|catalog| catalog.registered.contains(family))
    {
        return;
    }
    world.init_resource::<FontCx>();
    let mut font_cx = world.resource_mut::<FontCx>();
    if font_cx.collection.family_id(family).is_none() {
        let font = Font::from_bytes(bytes.to_vec());
        font_cx.collection.register_fonts(
            font.data,
            Some(parley::fontique::FontInfoOverride {
                family_name: Some(family),
                ..Default::default()
            }),
        );
    }
    world
        .resource_mut::<UiEmbeddedFontCatalog>()
        .registered
        .insert(family);
}

pub(crate) fn register_ui_font_face_on_insert(
    on: On<Insert<UiFontFace>>,
    faces: Query<&UiFontFace>,
    mut commands: Commands,
) {
    if let Ok(face) = faces.get(on.entity) {
        let face = face.clone();
        commands.queue(move |world: &mut World| register_ui_font_face_if_used(world, &face));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TextPlugin, UI_DEFAULT_FONT_DATA};
    use bevy_app::App;

    #[test]
    fn package_font_loads_only_when_its_face_is_inserted() {
        let mut app = App::new();
        app.add_plugins(TextPlugin);
        register_embedded_ui_font(
            app.world_mut(),
            "External Fixture Font",
            UI_DEFAULT_FONT_DATA,
        );
        assert!(
            app.world_mut()
                .resource_mut::<FontCx>()
                .collection
                .family_id("External Fixture Font")
                .is_none()
        );
        app.world_mut()
            .spawn(UiFontFace::new("External Fixture Font", 400));
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<FontCx>()
                .collection
                .family_id("External Fixture Font")
                .is_some()
        );
    }
}
