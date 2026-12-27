//! Independently packaged Eva visual compositions.

mod theme;
pub use theme::*;

mod content;
pub use content::EvaContent;

pub mod cards;
pub mod charts;
pub mod connectors;
pub mod controls;
pub mod disclosures;
pub mod display;
pub mod flow;
pub mod system_map;
pub mod telemetry;
pub mod topography;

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
pub mod intrusion;
pub mod signals;
pub mod solenoid;
pub mod waveform;

pub(crate) use theme::themed_for_entity;

pub mod accessibility;
mod gpu;
pub mod gpu_paint;
mod gpu_values;
mod input;
mod paint;
mod runtime;
mod view_sync;
pub use input::{ChartRangeChanged, HexFieldClicked};
pub use runtime::EvaPlugin;

#[cfg(test)]
mod theme_swap_tests {
    use super::*;
    use bbui_style::{Rgba, ThemeKind};
    use std::sync::Arc;

    #[test]
    fn map_flow_and_connectors_retain_explicit_colors_on_theme_change() {
        let old = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let new = EvaTheme::new(EvaPreset::Modern, ThemeKind::Light);
        let custom = Rgba(0.17, 0.31, 0.53, 1.0);

        let (topology, _) =
            system_map::system_map_triad(system_map::MapAlert::Standby, &[]).unwrap();
        let mut map = system_map::EvaSystemMap::new(
            old.clone(),
            topology,
            system_map::MapLayout::Auto,
            false,
        );
        map.colors.text = custom;
        map.set_theme(new.clone());
        assert_eq!(map.colors.text, custom);
        assert_eq!(
            map.colors.background,
            system_map::MapColors::from_theme(&new).background
        );

        let graph = Arc::new(flow::FlowGraph::new(vec![], vec![]).unwrap());
        let mut flow = flow::EvaLogicFlow::new(old.clone(), graph);
        flow.colors.text = custom;
        flow.set_theme(new.clone());
        assert_eq!(flow.colors.text, custom);
        assert_eq!(
            flow.colors.background,
            flow::FlowColors::from_theme(&new).background
        );

        let mut connectors = connectors::EvaConnectors::new(old);
        connectors.colors.text = custom;
        connectors.set_theme(new.clone());
        assert_eq!(connectors.colors.text, custom);
        assert_eq!(
            connectors.colors.background,
            connectors::ConnectorColors::from_theme(&new).background
        );
    }
}
