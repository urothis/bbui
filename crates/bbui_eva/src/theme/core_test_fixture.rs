//! Shared source fixture for generic widget integration unit tests.

#[path = "definitions.rs"]
mod definitions;
pub use definitions::*;

#[path = "fonts.rs"]
mod fonts;

#[path = "../content.rs"]
mod content;
pub use content::EvaContent;

#[path = "../controls.rs"]
pub mod controls;

#[path = "../telemetry.rs"]
pub mod telemetry;

#[path = "../gpu_paint.rs"]
pub mod gpu_paint;

fn rgb(hex: u32) -> bbui_style::Rgba {
    bbui_style::Rgba(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    )
}
