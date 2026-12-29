//! Source typefaces are registered only when an Eva face is mounted.

use bevy_ecs::world::World;

pub(super) const BARLOW_BOLD: &str = "BBUI Eva Barlow Condensed Bold";
pub(super) const MINCHO: &str = "BBUI Eva Shippori Mincho";
pub(super) const NEWSREADER: &str = "BBUI Eva Newsreader";
pub(super) const LEAGUE_GOTHIC: &str = "BBUI Eva League Gothic";
pub(super) const SHARE_TECH_MONO: &str = "BBUI Eva Share Tech Mono";
pub(super) const ARCHIVO: &str = "BBUI Eva Archivo";
pub(super) const COURIER_REGULAR: &str = "BBUI Eva Courier Prime Regular";
pub(super) const COURIER_BOLD: &str = "BBUI Eva Courier Prime Bold";
pub(super) const GEIST: &str = "BBUI Eva Geist";
pub(super) const GEIST_MONO: &str = "BBUI Eva Geist Mono";

const FONTS: &[(&str, &[u8])] = &[
    (
        BARLOW_BOLD,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/barlow/barlow-condensed-bold.ttf"
        )),
    ),
    (
        MINCHO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/shippori-mincho-extra-bold.ttf"
        )),
    ),
    #[cfg(feature = "full-fonts")]
    (
        NEWSREADER,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/newsreader.ttf"
        )),
    ),
    #[cfg(feature = "full-fonts")]
    (
        LEAGUE_GOTHIC,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/league-gothic.ttf"
        )),
    ),
    #[cfg(feature = "instrument-fonts")]
    (
        SHARE_TECH_MONO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/share-tech-mono.ttf"
        )),
    ),
    #[cfg(feature = "instrument-fonts")]
    (
        ARCHIVO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/archivo.ttf"
        )),
    ),
    #[cfg(feature = "full-fonts")]
    (
        COURIER_REGULAR,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/courier-prime-regular.ttf"
        )),
    ),
    #[cfg(feature = "full-fonts")]
    (
        COURIER_BOLD,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/courier-prime-bold.ttf"
        )),
    ),
    (
        GEIST,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/geist.ttf"
        )),
    ),
    #[cfg(feature = "instrument-fonts")]
    (
        GEIST_MONO,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/eva/geist-mono.ttf"
        )),
    ),
];

pub(crate) fn install(world: &mut World) {
    bbui_text::register_barlow_condensed_medium(world);
    for &(family, bytes) in FONTS {
        bbui_text::register_embedded_ui_font(world, family, bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_style::StylePlugin;
    use bbui_text::TextPlugin;
    use bbui_text::UiFontFace;
    use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
    use bevy_app::App;
    use bevy_text::FontCx;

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
        install(app.world_mut());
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
