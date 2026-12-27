use crate::LcarsTheme;
use bbui_style::Rgba;

/// Interpretations of Federation consoles, independent of alert condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LcarsPreset {
    Voyager,
    Ds9Federation,
    TngFilms,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertMode {
    #[default]
    Normal,
    Yellow,
    Red,
}

fn rgb([r, g, b]: [u8; 3]) -> Rgba {
    Rgba(r as f32 / 255., g as f32 / 255., b as f32 / 255., 1.)
}

impl LcarsTheme {
    pub fn preset(preset: LcarsPreset) -> Self {
        let mut theme = Self::default();
        let [upper, lower, accent, selected, readout, highlight, surface] = match preset {
            LcarsPreset::Voyager => [
                [115, 135, 205],
                [170, 190, 238],
                [195, 160, 226],
                [255, 204, 145],
                [156, 186, 250],
                [255, 222, 180],
                [40, 25, 56],
            ],
            LcarsPreset::Ds9Federation => [
                [150, 153, 91],
                [206, 208, 138],
                [134, 164, 211],
                [255, 210, 141],
                [166, 194, 236],
                [239, 235, 169],
                [30, 32, 43],
            ],
            LcarsPreset::TngFilms => [
                [80, 134, 181],
                [129, 191, 231],
                [149, 152, 209],
                [252, 188, 103],
                [147, 199, 240],
                [199, 229, 247],
                [19, 36, 55],
            ],
        }
        .map(rgb);
        theme.palette.upper = upper;
        theme.palette.lower = lower;
        theme.palette.accent = accent;
        theme.selected = selected;
        theme.readout = readout;
        theme.highlight = highlight;
        theme.surface = surface;
        theme
    }

    /// Derive each condition from the unmodified station theme.
    pub fn with_alert(&self, mode: AlertMode) -> Self {
        let mut theme = self.clone();
        let hue = match mode {
            AlertMode::Normal => return theme,
            AlertMode::Yellow => rgb([255, 193, 46]),
            AlertMode::Red => rgb([255, 89, 77]),
        };
        let light = Rgba(1., 1., 1., 1.);
        theme.palette.upper = hue.mix(self.palette.background, 0.10);
        theme.palette.lower = hue.mix(light, 0.25);
        theme.palette.accent = hue;
        theme.selected = hue;
        theme.readout = hue.mix(light, 0.36);
        theme.highlight = hue.mix(light, 0.68);
        theme.surface = self.palette.background.mix(hue, 0.16);
        theme
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn foreground_pairs_keep_text_contrast_in_every_condition() {
        for station in [
            LcarsTheme::default(),
            LcarsTheme::preset(LcarsPreset::Voyager),
            LcarsTheme::preset(LcarsPreset::Ds9Federation),
            LcarsTheme::preset(LcarsPreset::TngFilms),
        ] {
            for mode in [AlertMode::Normal, AlertMode::Yellow, AlertMode::Red] {
                let t = station.with_alert(mode);
                for ink in [t.readout, t.highlight, t.palette.lower, t.selected, t.error] {
                    assert!(ink.contrast_ratio(t.surface) >= 4.5, "{mode:?} {ink:?}");
                }
                for fill in [
                    t.palette.upper,
                    t.palette.lower,
                    t.palette.accent,
                    t.selected,
                    t.highlight,
                ] {
                    assert!(
                        fill.contrast_ratio(t.palette.background) >= 4.5,
                        "{mode:?} {fill:?}"
                    );
                }
            }
        }
    }
}
