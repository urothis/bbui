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
                [157, 120, 201],
                [200, 164, 236],
                [241, 156, 91],
                [255, 204, 145],
                [202, 170, 250],
                [255, 222, 180],
                [40, 25, 56],
            ],
            LcarsPreset::Ds9Federation => [
                [179, 103, 91],
                [238, 167, 126],
                [186, 145, 216],
                [255, 210, 141],
                [238, 179, 142],
                [233, 203, 255],
                [52, 30, 37],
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
        theme.palette.upper = hue.mix(self.palette.background, 0.18);
        theme.palette.lower = hue.mix(light, 0.25);
        theme.palette.accent = hue;
        theme.selected = hue;
        theme.readout = hue.mix(light, 0.36);
        theme.highlight = hue.mix(light, 0.68);
        theme.surface = self.palette.background.mix(hue, 0.16);
        theme
    }
}
