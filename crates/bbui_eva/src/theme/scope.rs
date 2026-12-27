//! Inherited semantic and typed Eva theme resolution.

use crate::{EvaTheme, hex_field, signals, solenoid, topography, waveform};
use bevy_ecs::prelude::{Entity, World};

pub(crate) trait EvaThemed: Clone {
    fn eva_theme(&self) -> &EvaTheme;
    fn set_eva_theme(&mut self, theme: EvaTheme);
}

impl EvaThemed for hex_field::EvaHexField {
    fn eva_theme(&self) -> &EvaTheme {
        self.theme()
    }
    fn set_eva_theme(&mut self, theme: EvaTheme) {
        self.set_theme(theme);
    }
}

impl EvaThemed for solenoid::EvaSolenoidGraph {
    fn eva_theme(&self) -> &EvaTheme {
        self.theme()
    }
    fn set_eva_theme(&mut self, theme: EvaTheme) {
        self.set_theme(theme);
    }
}

impl EvaThemed for waveform::EvaWaveform {
    fn eva_theme(&self) -> &EvaTheme {
        self.theme()
    }
    fn set_eva_theme(&mut self, theme: EvaTheme) {
        self.set_theme(theme);
    }
}

impl EvaThemed for signals::EvaSyncView {
    fn eva_theme(&self) -> &EvaTheme {
        &self.theme
    }
    fn set_eva_theme(&mut self, theme: EvaTheme) {
        self.theme = theme;
    }
}

impl EvaThemed for topography::EvaTopoMap {
    fn eva_theme(&self) -> &EvaTheme {
        &self.theme
    }
    fn set_eva_theme(&mut self, theme: EvaTheme) {
        self.theme = theme;
    }
}

pub(crate) fn themed_for_entity<T: EvaThemed>(
    world: &World,
    entity: Entity,
    source: &T,
) -> Option<T> {
    let scoped_theme = bbui_style::theme_tokens_for_entity::<EvaTheme>(world, entity)
        .cloned()
        .or_else(|| {
            bbui_style::theme_override_for_entity(world, entity)
                .map(|semantic| EvaTheme::new(source.eva_theme().preset, semantic.kind))
        })?;
    if source.eva_theme() == &scoped_theme {
        return None;
    }
    let mut themed = source.clone();
    themed.set_eva_theme(scoped_theme);
    Some(themed)
}
