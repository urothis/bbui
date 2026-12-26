//! LCARS presentation built on BBUI's native themes, controls and layout.
//! Add [LcarsPlugin] alongside BBUI to publish the default font. Construct a
//! subtree with one [LcarsTheme] and apply [LcarsTheme::scope] to its root.
//! Rebuild and reconcile the subtree when changing its layout or paint tokens.
mod geometry;
mod readouts;
mod telemetry;
mod theme;

pub use geometry::{Corner, Direction, LcarsGeometry, RAIL_WIDTH};
pub use theme::{ConsolePalette, LcarsTheme, LcarsTypography, TextRole};

/// Registers the bundled face lazily. Does not install systems or replace the global theme.
pub struct LcarsPlugin;

impl bevy_app::Plugin for LcarsPlugin {
    fn build(&self, app: &mut bevy_app::App) {
        bbui_text::register_embedded_ui_font(
            app.world_mut(),
            theme::FACE,
            include_bytes!("../../../assets/fonts/eva/barlow-condensed-medium.ttf"),
        );
    }
}
