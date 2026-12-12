//! Source typefaces are registered only when an Evangelion face is mounted.

use bbui_text::UiFontFace;
use bevy_ecs::{prelude::Resource, world::World};
use bevy_text::{Font, FontCx};
use std::collections::HashSet;

pub(super) const BARLOW_MEDIUM: &str = "BBUI Evangelion Barlow Condensed Medium";
pub(super) const BARLOW_BOLD: &str = "BBUI Evangelion Barlow Condensed Bold";
pub(super) const MINCHO: &str = "BBUI Evangelion Shippori Mincho";
pub(super) const NEWSREADER: &str = "BBUI Evangelion Newsreader";
pub(super) const LEAGUE_GOTHIC: &str = "BBUI Evangelion League Gothic";
pub(super) const SHARE_TECH_MONO: &str = "BBUI Evangelion Share Tech Mono";
pub(super) const ARCHIVO: &str = "BBUI Evangelion Archivo";
pub(super) const COURIER_REGULAR: &str = "BBUI Evangelion Courier Prime Regular";
pub(super) const COURIER_BOLD: &str = "BBUI Evangelion Courier Prime Bold";
pub(super) const GEIST: &str = "BBUI Evangelion Geist";
pub(super) const GEIST_MONO: &str = "BBUI Evangelion Geist Mono";

const FONTS: [(&str, &[u8]); 11] = [
    (
        BARLOW_MEDIUM,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/barlow-condensed-medium.ttf"
        )),
    ),
    (
        BARLOW_BOLD,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/barlow-condensed-bold.ttf"
        )),
    ),
    (
        MINCHO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/shippori-mincho-extra-bold.ttf"
        )),
    ),
    (
        NEWSREADER,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/newsreader.ttf"
        )),
    ),
    (
        LEAGUE_GOTHIC,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/league-gothic.ttf"
        )),
    ),
    (
        SHARE_TECH_MONO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/share-tech-mono.ttf"
        )),
    ),
    (
        ARCHIVO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/archivo.ttf"
        )),
    ),
    (
        COURIER_REGULAR,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/courier-prime-regular.ttf"
        )),
    ),
    (
        COURIER_BOLD,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/courier-prime-bold.ttf"
        )),
    ),
    (
        GEIST,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/geist.ttf"
        )),
    ),
    (
        GEIST_MONO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/evangelion/geist-mono.ttf"
        )),
    ),
];

#[derive(Resource, Default)]
struct EvangelionFontsRegistered(HashSet<&'static str>);

pub(crate) fn register_if_used(world: &mut World, face: &UiFontFace) {
    let Some((family, bytes)) = FONTS
        .iter()
        .copied()
        .find(|(family, _)| *family == face.family)
    else {
        return;
    };
    if world
        .get_resource::<EvangelionFontsRegistered>()
        .is_some_and(|registered| registered.0.contains(family))
    {
        return;
    }
    let Some(mut font_cx) = world.get_resource_mut::<FontCx>() else {
        return;
    };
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
        .get_resource_or_init::<EvangelionFontsRegistered>()
        .0
        .insert(family);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WidgetNode, WidgetPlugin, WidgetTree};
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_style::StylePlugin;
    use bbui_text::TextPlugin;
    use bevy_app::App;

    #[test]
    fn source_faces_register_lazily_when_a_widget_uses_them() {
        let mut app = App::new();
        app.add_plugins((
            CorePlugin,
            StylePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
        ));
        assert!(
            app.world_mut()
                .resource_mut::<FontCx>()
                .collection
                .family_id(GEIST)
                .is_none()
        );
        assert!(
            WidgetTree::new(
                WidgetNode::label("STATUS").with_font_face(UiFontFace::new(GEIST, 600))
            )
            .spawn(app.world_mut(), None)
            .is_ok()
        );
        // Mount registration runs once and requires no idle-frame system.
        let mut font_cx = app.world_mut().resource_mut::<FontCx>();
        let fonts = &mut font_cx.collection;
        assert!(fonts.family_id(GEIST).is_some());
        assert!(fonts.family_id(BARLOW_BOLD).is_none());
        assert!(fonts.family_id(MINCHO).is_none());
        assert!(
            WidgetTree::new(
                WidgetNode::label("ALERT").with_font_face(UiFontFace::new(BARLOW_BOLD, 700))
            )
            .spawn(app.world_mut(), None)
            .is_ok()
        );
        assert!(
            app.world_mut()
                .resource_mut::<FontCx>()
                .collection
                .family_id(BARLOW_BOLD)
                .is_some()
        );
    }
}
