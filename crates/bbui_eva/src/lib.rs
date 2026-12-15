//! Independently packaged Eva visual compositions.

pub use bbui_widgets::eva::*;

pub mod cards;
pub mod charts;
pub mod connectors;
pub mod controls;
pub mod disclosures;
pub mod display;
pub mod flow;
pub mod telemetry;

fn rgb(hex: u32) -> bbui_style::Rgba {
    bbui_style::Rgba(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    )
}

pub mod overlays;

macro_rules! rebase_theme_colors {
    ($current:expr, $old:expr, $new:expr; $($field:ident),+ $(,)?) => {{
        let current = $current;
        let old = $old;
        let mut next = $new;
        $(if current.$field != old.$field { next.$field = current.$field; })+
        next
    }};
}
pub(crate) use rebase_theme_colors;

pub mod hex_field;
pub mod signals;
pub mod solenoid;
pub mod waveform;

mod theme;
pub(crate) use theme::themed_for_entity;

pub mod accessibility;
mod input;
mod paint;
mod runtime;
mod view_sync;
pub use input::{ChartRangeChanged, HexFieldClicked};
pub use runtime::EvaPlugin;
