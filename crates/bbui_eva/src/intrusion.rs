//! Film-guided five-partition subcomputer intrusion display.

use crate::{EvaPreset, EvaTheme};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::{Rgba, ThemeKind};
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::Component;

#[derive(Debug, Clone, PartialEq)]
pub struct PartitionColors {
    pub field: Rgba,
    pub strips: [[Rgba; 2]; 5],
    pub gutter: Rgba,
    pub warning: Rgba,
    pub breach: Rgba,
}

impl PartitionColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let p = theme.palette;
        if theme.preset == EvaPreset::Original && theme.kind == ThemeKind::Dark {
            Self {
                field: crate::rgb(0xc00914),
                strips: [
                    [crate::rgb(0x7255af), crate::rgb(0x292088)],
                    [crate::rgb(0x30268e), crate::rgb(0x080a57)],
                    [crate::rgb(0x386cad), crate::rgb(0x11295b)],
                    [crate::rgb(0x41793b), crate::rgb(0x26391e)],
                    [crate::rgb(0xb88539), crate::rgb(0x672a25)],
                ],
                gutter: crate::rgb(0x030207),
                warning: crate::rgb(0xff7615),
                breach: crate::rgb(0xed1236),
            }
        } else {
            Self {
                field: if theme.kind == ThemeKind::Light {
                    p.surface.mix(p.danger, 0.15)
                } else {
                    p.danger
                },
                strips: [
                    [p.secondary, p.background],
                    [p.secondary.mix(p.background, 0.5), p.background],
                    [p.live, p.background],
                    [p.nominal, p.background],
                    [p.caution, p.background],
                ],
                gutter: p.background,
                warning: if theme.kind == ThemeKind::Light {
                    p.text
                } else {
                    p.caution
                },
                breach: p.danger,
            }
        }
    }

    fn valid(&self) -> bool {
        [self.field, self.gutter, self.warning, self.breach]
            .into_iter()
            .chain(self.strips.into_iter().flatten())
            .all(Rgba::is_finite)
    }
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaPartitionDisplay {
    pub theme: EvaTheme,
    pub colors: PartitionColors,
    /// Host-owned fraction of the breach's travel across the partitions.
    pub breach_progress: f32,
    pub subcomputer: u8,
}

impl EvaPartitionDisplay {
    pub fn new(theme: EvaTheme) -> Self {
        Self {
            colors: PartitionColors::from_theme(&theme),
            theme,
            breach_progress: 0.0,
            subcomputer: 1,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.breach_progress.is_finite()
            || !(0.0..=1.0).contains(&self.breach_progress)
            || !(1..=5).contains(&self.subcomputer)
            || !self.colors.valid()
        {
            return Err("invalid partition display state".into());
        }
        Ok(())
    }

    pub fn view(self) -> WidgetNode {
        WidgetNode::widget(self)
            .with_role("img")
            .with_accessible_name("Five-partition subcomputer intrusion display")
    }
}

impl WidgetDefinition for EvaPartitionDisplay {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(900.0), UiLength::Px(620.0))
    }

    fn validate(&self) -> Result<(), String> {
        EvaPartitionDisplay::validate(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_breach_is_bounded() {
        let mut display =
            EvaPartitionDisplay::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        assert!(display.validate().is_ok());
        display.breach_progress = 0.5;
        assert!(display.validate().is_ok());
        display.breach_progress = f32::NAN;
        assert!(display.validate().is_err());
        display.breach_progress = 0.5;
        display.subcomputer = 6;
        assert!(display.validate().is_err());
    }
}
