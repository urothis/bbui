//! A retained hex field with host-owned progress and pointer state.

use super::{EvaPalette, EvaPreset, EvaTheme};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_motion::MotionCurve;
use bbui_style::Rgba;
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::{Component, Entity, World};

pub(crate) const TOP_BAND_HEIGHT: f32 = 32.0;
pub(crate) const BOTTOM_BAND_HEIGHT: f32 = 28.0;
pub const HEX_SPREAD_HOLD_SECONDS: f32 = 1.6;

/// Geometry-only source spread thresholds. Build once per rendered size;
/// sampling a host-owned progress value is constant time.
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct HexSpreadTable {
    pub size: [u32; 2],
    sorted: Vec<f32>,
}

impl HexSpreadTable {
    pub fn new(size: [u32; 2]) -> Self {
        let [width, height] = size;
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        let cols = (w / 10.0).round().clamp(26.0, 64.0) as usize;
        let dx = w / cols as f32;
        let dy = dx / 3.0_f32.sqrt() * 1.5;
        let last_row = (h / dy).floor() as usize;
        // Source-exact for normal views; sample rows for pathological aspect
        // ratios so a huge host layout cannot allocate an unbounded table.
        let rows = last_row.saturating_add(1);
        let stride = rows.saturating_mul(cols + 1).div_ceil(16_384).max(1);
        let mut sorted = Vec::with_capacity((rows / stride + 1) * (cols + 1));
        for row in (0..=last_row).step_by(stride) {
            let x_offset = if row % 2 == 0 { 0.0 } else { dx * 0.5 };
            for col in 0..=((w - x_offset) / dx).floor() as usize {
                let nx = (col as f32 * dx + x_offset) / w;
                let ny = row as f32 * dy / h;
                let distance = ((nx - 0.62) * 1.2).hypot((ny - 0.34) * 0.9);
                sorted.push(distance * 1.35 - (source_fbm(nx * 5.0, ny * 4.0) - 0.5) * 0.9);
            }
        }
        sorted.sort_by(f32::total_cmp);
        Self { size, sorted }
    }

    pub fn reach(&self, progress: f32) -> f32 {
        let progress = progress.clamp(0.0, 1.0);
        let last = self.sorted.len().saturating_sub(1);
        let cover = 0.006 + 0.994 * progress;
        let index = ((cover * last as f32).floor() as usize).min(last);
        self.sorted.get(index).copied().unwrap_or(0.0) + 0.0001 + 0.3 * progress.powi(4)
    }
}

fn source_hash2(x: i32, y: i32) -> f32 {
    let mut hash = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    hash = (hash ^ (hash >> 13)).wrapping_mul(1_274_126_177);
    (hash ^ (hash >> 16)) as f32 / u32::MAX as f32
}

fn source_vnoise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = source_hash2(xi, yi);
    let b = source_hash2(xi + 1, yi);
    let c = source_hash2(xi, yi + 1);
    let d = source_hash2(xi + 1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn source_fbm(x: f32, y: f32) -> f32 {
    0.55 * source_vnoise(x, y)
        + 0.3 * source_vnoise(x * 2.1 + 7.3, y * 2.1 - 3.1)
        + 0.15 * source_vnoise(x * 4.3 - 1.7, y * 4.3 + 5.9)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexFieldMode {
    Operation,
    Breach,
    Spread,
    /// Episode 13 protein-wall display: fine unfilled lattice with isolated
    /// active cells and a localized breach. `progress` grows the breach.
    Lattice,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HexSpreadCurve {
    Linear,
    Exponential,
    Logistic,
    EaseOut,
    Motion(MotionCurve),
}

impl HexSpreadCurve {
    pub fn sample(self, fraction: f32) -> Result<f32, HexFieldError> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(HexFieldError::InvalidProgress);
        }
        let value = match self {
            Self::Linear => fraction,
            Self::Exponential => (2.0_f32.powf(6.0 * fraction) - 1.0) / 63.0,
            Self::Logistic => {
                let logistic = |x: f32| 1.0 / (1.0 + (-10.0 * (x - 0.5)).exp());
                (logistic(fraction) - logistic(0.0)) / (logistic(1.0) - logistic(0.0))
            }
            Self::EaseOut => 1.0 - (1.0 - fraction).powi(3),
            Self::Motion(curve) => curve.sample(fraction),
        };
        Ok(value)
    }
}

/// Pure host-clock helper. A looping spread holds fully covered for the
/// published 1.6 seconds before restarting. The host only updates the widget
/// when it chooses to sample this clock.
pub fn spread_progress(
    elapsed_seconds: f32,
    duration_seconds: f32,
    looped: bool,
    curve: HexSpreadCurve,
) -> Result<f32, HexFieldError> {
    if !elapsed_seconds.is_finite()
        || elapsed_seconds < 0.0
        || !duration_seconds.is_finite()
        || duration_seconds <= 0.0
    {
        return Err(HexFieldError::InvalidProgress);
    }
    let fraction = if looped {
        let elapsed = elapsed_seconds.rem_euclid(duration_seconds + HEX_SPREAD_HOLD_SECONDS);
        (elapsed / duration_seconds).min(1.0)
    } else {
        (elapsed_seconds / duration_seconds).min(1.0)
    };
    curve.sample(fraction)
}

impl HexFieldMode {
    pub const fn shader_code(self) -> f32 {
        match self {
            Self::Operation => 0.0,
            Self::Breach => 1.0,
            Self::Spread => 2.0,
            Self::Lattice => 2.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexFieldBands {
    None,
    Top,
    Bottom,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexFieldColors {
    pub background: Rgba,
    pub grid: Rgba,
    pub active: Rgba,
    pub accent: Rgba,
    pub frame: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    /// Source phosphor grille strengths for vertical and horizontal lines.
    pub grille: [f32; 2],
}

impl HexFieldColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let palette = theme.palette;
        Self {
            background: palette.surface,
            grid: palette.grid,
            active: palette.caution,
            accent: palette.caution,
            frame: palette.border,
            text: palette.text,
            muted: palette.muted,
            grille: if theme.preset == super::EvaPreset::Original {
                [0.2, 0.1]
            } else {
                [0.0, 0.0]
            },
        }
    }

    fn valid(self) -> bool {
        [
            self.background,
            self.grid,
            self.active,
            self.accent,
            self.frame,
            self.text,
            self.muted,
        ]
        .into_iter()
        .all(|color| color.is_finite())
            && self
                .grille
                .into_iter()
                .all(|value| (0.0..=1.0).contains(&value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexFieldError {
    InvalidProgress,
    InvalidGeometry,
    InvalidPointer,
    InvalidText,
    InvalidColors,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HexFieldTag {
    pub code: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexRipple {
    pub origin: [f32; 2],
    /// Host-clocked ring position, 0..=1. Set to `None` when complete.
    pub progress: f32,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaHexField {
    pub(crate) theme: EvaTheme,
    pub mode: HexFieldMode,
    /// Operation density, or the host-supplied breach/spread front, in 0..=1.
    pub progress: f32,
    pub cell_radius: f32,
    pub line_width: f32,
    /// Pointer position normalized to the hex surface. `None` disables the glow.
    pub pointer: Option<[f32; 2]>,
    pub ripple: Option<HexRipple>,
    /// Host-sampled visual time in seconds; no internal clock.
    pub animation_seconds: f32,
    pub interactive: bool,
    /// Optional horizontal active-cell fill gradient. The outline uses `colors.accent`.
    pub active_gradient: Option<[Rgba; 2]>,
    /// Optional hot, medium, and low cell colors. Defaults to the source preset.
    pub fill_palette: Option<[Rgba; 3]>,
    /// Optional three-stop field bed, sampled diagonally from top-left to bottom-right.
    pub background_palette: Option<[Rgba; 3]>,
    /// Strength of the source radial phosphor bloom; zero keeps the field still.
    pub bloom_strength: f32,
    pub eyebrow: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub nameplate: Option<String>,
    pub tags: Vec<HexFieldTag>,
    pub alarm_line: Option<String>,
    pub alarm_word: Option<String>,
    pub bands: HexFieldBands,
    pub frame: bool,
    pub label: bool,
    pub accessible_name: Option<String>,
    pub colors: HexFieldColors,
}

impl EvaHexField {
    pub fn theme(&self) -> &EvaTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: EvaTheme) {
        if self.theme == theme {
            return;
        }
        self.colors = crate::rebase_theme_colors!(
            self.colors, HexFieldColors::from_theme(&self.theme), HexFieldColors::from_theme(&theme);
            background, grid, active, accent, frame, text, muted, grille
        );
        self.theme = theme;
    }

    pub(crate) fn bottom_band_height(&self) -> f32 {
        BOTTOM_BAND_HEIGHT
    }

    pub(crate) fn band_heights(&self, height: f32) -> (f32, f32) {
        let mut top = if matches!(self.bands, HexFieldBands::Top | HexFieldBands::Both) {
            if self.nameplate.is_some() {
                TOP_BAND_HEIGHT
            } else {
                BOTTOM_BAND_HEIGHT
            }
        } else {
            0.0
        };
        let mut bottom = if matches!(self.bands, HexFieldBands::Bottom | HexFieldBands::Both) {
            self.bottom_band_height()
        } else {
            0.0
        };
        if height < top + bottom + 24.0 {
            bottom = 0.0;
        }
        if height < top + 24.0 {
            top = 0.0;
        }
        (top, bottom)
    }

    pub fn new(theme: EvaTheme) -> Self {
        let colors = HexFieldColors::from_theme(&theme);
        Self {
            theme,
            mode: HexFieldMode::Operation,
            progress: 0.74,
            cell_radius: 13.0,
            line_width: 1.2,
            pointer: None,
            ripple: None,
            animation_seconds: 0.0,
            interactive: true,
            active_gradient: None,
            fill_palette: None,
            background_palette: None,
            bloom_strength: 0.0,
            eyebrow: None,
            title: Some("FIELD ACTIVE".into()),
            subtitle: None,
            nameplate: None,
            tags: Vec::new(),
            alarm_line: None,
            alarm_word: None,
            bands: HexFieldBands::Both,
            frame: true,
            label: true,
            accessible_name: None,
            colors,
        }
    }

    pub(crate) fn cell_palette(&self) -> ([Rgba; 3], bool) {
        if let Some([first, last]) = self.active_gradient {
            return ([first, first.mix(last, 0.5), last], true);
        }
        if let Some(colors) = self.fill_palette {
            return (colors, false);
        }
        let default = HexFieldColors::from_theme(&self.theme);
        let custom_theme = self.theme.kind != bbui_style::ThemeKind::Dark
            || self.theme.palette != EvaPalette::preset(self.theme.preset, self.theme.kind);
        if self.colors.active != default.active || custom_theme {
            let hot = self.colors.active;
            return (
                [
                    hot,
                    hot.mix(self.colors.background, 0.35),
                    hot.mix(self.colors.background, 0.68),
                ],
                false,
            );
        }
        let source = match (self.theme.preset, self.mode) {
            (EvaPreset::Original, HexFieldMode::Lattice) => {
                [(240, 35, 48, 0.94), (190, 26, 53, 0.74), (96, 14, 45, 0.44)]
            }
            (EvaPreset::Original, HexFieldMode::Operation) => [
                (244, 102, 42, 0.94),
                (186, 58, 30, 0.72),
                (96, 28, 18, 0.44),
            ],
            (EvaPreset::Original, _) => {
                [(242, 50, 44, 0.95), (164, 30, 26, 0.76), (76, 17, 17, 0.5)]
            }
            (EvaPreset::Modern, HexFieldMode::Operation) => [
                (213, 180, 101, 0.96),
                (224, 54, 28, 0.78),
                (126, 31, 16, 0.55),
            ],
            (EvaPreset::Modern, _) => [(224, 54, 28, 0.96), (150, 38, 19, 0.82), (84, 24, 12, 0.7)],
            (EvaPreset::Mono, HexFieldMode::Operation) => [
                (240, 240, 240, 0.96),
                (150, 150, 150, 0.78),
                (78, 78, 78, 0.6),
            ],
            (EvaPreset::Mono, _) => [
                (255, 255, 255, 0.98),
                (170, 170, 170, 0.84),
                (88, 88, 88, 0.7),
            ],
        };
        (
            source
                .map(|(r, g, b, a)| Rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)),
            false,
        )
    }

    pub(crate) fn bed_palette(&self) -> [Rgba; 3] {
        if let Some(colors) = self.background_palette {
            return colors;
        }
        let default = HexFieldColors::from_theme(&self.theme);
        if self.theme.kind != bbui_style::ThemeKind::Dark
            || self.theme.palette != EvaPalette::preset(self.theme.preset, self.theme.kind)
            || self.colors.background != default.background
        {
            return [self.colors.background; 3];
        }
        match (self.theme.preset, self.mode) {
            (EvaPreset::Original, HexFieldMode::Spread) => {
                [Rgba(5.0 / 255.0, 5.0 / 255.0, 6.0 / 255.0, 1.0); 3]
            }
            (EvaPreset::Original, _) => [
                Rgba(8.0 / 255.0, 5.0 / 255.0, 26.0 / 255.0, 1.0),
                Rgba(4.0 / 255.0, 8.0 / 255.0, 11.0 / 255.0, 1.0),
                Rgba(5.0 / 255.0, 20.0 / 255.0, 8.0 / 255.0, 1.0),
            ],
            (EvaPreset::Modern, _) => [Rgba(24.0 / 255.0, 24.0 / 255.0, 27.0 / 255.0, 1.0); 3],
            (EvaPreset::Mono, _) => [Rgba(23.0 / 255.0, 23.0 / 255.0, 23.0 / 255.0, 1.0); 3],
        }
    }

    pub(crate) fn bloom_alpha(&self) -> f32 {
        let source_peak = match (self.theme.preset, self.mode) {
            (_, HexFieldMode::Spread) => 0.0,
            (_, HexFieldMode::Lattice) => 0.42,
            (EvaPreset::Original, HexFieldMode::Operation) => 0.22,
            (EvaPreset::Original, HexFieldMode::Breach) => 0.24,
            (EvaPreset::Modern, HexFieldMode::Operation) => 0.08,
            (EvaPreset::Modern, HexFieldMode::Breach) => 0.12,
            (EvaPreset::Mono, HexFieldMode::Operation) => 0.05,
            (EvaPreset::Mono, HexFieldMode::Breach) => 0.08,
        };
        source_peak * self.bloom_strength
    }

    pub fn validate(&self) -> Result<(), HexFieldError> {
        if !self.animation_seconds.is_finite() || self.animation_seconds < 0.0 {
            return Err(HexFieldError::InvalidProgress);
        }
        if !self.bloom_strength.is_finite() || !(0.0..=1.0).contains(&self.bloom_strength) {
            return Err(HexFieldError::InvalidColors);
        }
        if !self.progress.is_finite() || !(0.0..=1.0).contains(&self.progress) {
            return Err(HexFieldError::InvalidProgress);
        }
        if !self.cell_radius.is_finite()
            || !(4.0..=64.0).contains(&self.cell_radius)
            || !self.line_width.is_finite()
            || !(0.25..=8.0).contains(&self.line_width)
        {
            return Err(HexFieldError::InvalidGeometry);
        }
        if self.pointer.is_some_and(|point| {
            point
                .into_iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
        }) {
            return Err(HexFieldError::InvalidPointer);
        }
        if self.ripple.is_some_and(|ripple| {
            ripple
                .origin
                .into_iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                || !ripple.progress.is_finite()
                || !(0.0..=1.0).contains(&ripple.progress)
        }) {
            return Err(HexFieldError::InvalidPointer);
        }
        if self
            .active_gradient
            .is_some_and(|colors| colors.into_iter().any(|color| !color.is_finite()))
            || self
                .fill_palette
                .is_some_and(|colors| colors.into_iter().any(|color| !color.is_finite()))
            || self
                .background_palette
                .is_some_and(|colors| colors.into_iter().any(|color| !color.is_finite()))
        {
            return Err(HexFieldError::InvalidColors);
        }
        if [
            (self.eyebrow.as_deref(), 28),
            (self.title.as_deref(), 24),
            (self.subtitle.as_deref(), 16),
            (self.nameplate.as_deref(), 20),
            (self.alarm_line.as_deref(), 40),
            (self.alarm_word.as_deref(), 24),
            (self.accessible_name.as_deref(), 64),
        ]
        .into_iter()
        .any(|(text, limit)| text.is_some_and(|text| text.chars().count() > limit))
            || self.tags.len() > 6
            || self.tags.iter().any(|tag| {
                tag.code.is_empty()
                    || tag.label.is_empty()
                    || tag.code.chars().count() > 8
                    || tag.label.chars().count() > 12
            })
        {
            return Err(HexFieldError::InvalidText);
        }
        if !self.colors.valid() {
            return Err(HexFieldError::InvalidColors);
        }
        Ok(())
    }

    /// Applies a host-provided spread fraction without scheduling idle work.
    pub fn set_progress(&mut self, progress: f32) -> Result<bool, HexFieldError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(HexFieldError::InvalidProgress);
        }
        if self.progress == progress {
            return Ok(false);
        }
        self.progress = progress;
        Ok(true)
    }

    pub fn view(self) -> WidgetNode {
        let name = self
            .accessible_name
            .clone()
            .or_else(|| self.title.clone())
            .unwrap_or_else(|| "Hex field".into());
        WidgetNode::widget(self)
            .with_role("img")
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaHexField {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
    }

    fn validate(&self) -> Result<(), String> {
        EvaHexField::validate(self).map_err(|error| format!("{error:?}"))
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        for face in [&self.theme.typography.action, &self.theme.typography.mincho] {
            bbui_text::register_ui_font_face_if_used(world, face);
        }
        world.entity_mut(entity).insert(self.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_text::FontCx;

    #[test]
    fn paint_only_field_registers_source_faces() {
        let mut world = World::new();
        crate::theme::install_fonts(&mut world);
        let field = EvaHexField::new(EvaTheme::new(
            crate::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        ));
        let entity = world.spawn_empty().id();
        <EvaHexField as WidgetDefinition>::insert(&field, &mut world, entity);
        let mut fonts = world.resource_mut::<FontCx>();
        let fonts = &mut fonts.collection;
        for family in [
            field.theme.typography.action.family.as_str(),
            field.theme.typography.mincho.family.as_str(),
        ] {
            assert!(fonts.family_id(family).is_some(), "missing {family}");
        }
    }

    #[test]
    fn source_heat_palette_and_overrides_are_mode_scoped() {
        let mut field = EvaHexField::new(EvaTheme::new(
            EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        ));
        let (operation, horizontal) = field.cell_palette();
        assert!(!horizontal);
        assert!((operation[0].0 - 244.0 / 255.0).abs() < 0.001);
        assert_eq!(operation[0].3, 0.94);
        field.mode = HexFieldMode::Breach;
        let (breach, horizontal) = field.cell_palette();
        assert!(!horizontal);
        assert!((breach[0].0 - 242.0 / 255.0).abs() < 0.001);
        assert_ne!(breach, operation);
        let custom = [Rgba(0.1, 0.2, 0.3, 1.0); 3];
        field.fill_palette = Some(custom);
        assert_eq!(field.cell_palette(), (custom, false));
        field.active_gradient = Some([Rgba(0.0, 0.0, 1.0, 1.0), Rgba(1.0, 0.0, 0.0, 1.0)]);
        assert!(field.cell_palette().1);
    }

    #[test]
    fn source_bed_has_three_stops_except_spread() {
        let mut field = EvaHexField::new(EvaTheme::new(
            EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        ));
        let operation = field.bed_palette();
        assert_ne!(operation[0], operation[1]);
        assert_ne!(operation[1], operation[2]);
        field.mode = HexFieldMode::Spread;
        let spread = field.bed_palette();
        assert_eq!(spread[0], spread[1]);
        let override_colors = [Rgba(0.1, 0.2, 0.3, 1.0); 3];
        field.background_palette = Some(override_colors);
        assert_eq!(field.bed_palette(), override_colors);
    }

    #[test]
    fn bloom_is_opt_in_and_source_scoped() {
        let mut field = EvaHexField::new(EvaTheme::new(
            EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        ));
        assert_eq!(field.bloom_alpha(), 0.0);
        field.bloom_strength = 1.0;
        assert_eq!(field.bloom_alpha(), 0.22);
        field.mode = HexFieldMode::Breach;
        assert_eq!(field.bloom_alpha(), 0.24);
        field.mode = HexFieldMode::Spread;
        assert_eq!(field.bloom_alpha(), 0.0);
        field.bloom_strength = 2.0;
        assert_eq!(field.validate(), Err(HexFieldError::InvalidColors));
    }

    #[test]
    fn spread_reach_matches_published_sorted_noise_fixture() {
        let table = HexSpreadTable::new([320, 180]);
        assert_eq!(table.sorted.len(), 683);
        for (progress, expected) in [(0.0, -0.135_439_25), (0.4, 0.523_157_06), (1.0, 1.684_258)] {
            assert!((table.reach(progress) - expected).abs() < 0.0002);
        }
        assert!(table.reach(0.2) < table.reach(0.8));
        let huge = HexSpreadTable::new([320, 1_000_000]);
        assert!(huge.sorted.len() <= 16_384 + 65);
        assert!(huge.reach(0.4).is_finite());
    }

    #[test]
    fn source_grille_is_scoped_to_original_preset() {
        for (preset, expected) in [
            (super::super::EvaPreset::Original, [0.2, 0.1]),
            (super::super::EvaPreset::Modern, [0.0, 0.0]),
            (super::super::EvaPreset::Mono, [0.0, 0.0]),
        ] {
            let theme = EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
            assert_eq!(HexFieldColors::from_theme(&theme).grille, expected);
        }
    }

    #[test]
    fn progress_is_bounded_and_host_owned() {
        let theme = EvaTheme::new(
            super::super::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let mut field = EvaHexField::new(theme);
        assert_eq!(field.band_heights(240.0), (28.0, 28.0));
        assert_eq!(field.band_heights(65.0), (28.0, 0.0));
        assert_eq!(field.set_progress(0.7), Ok(true));
        assert_eq!(field.set_progress(0.7), Ok(false));
        assert_eq!(
            field.set_progress(f32::NAN),
            Err(HexFieldError::InvalidProgress)
        );
        field.pointer = Some([1.2, 0.0]);
        assert_eq!(field.validate(), Err(HexFieldError::InvalidPointer));
        assert_eq!(
            spread_progress(1.0, 2.0, false, HexSpreadCurve::Linear),
            Ok(0.5)
        );
        assert_eq!(
            spread_progress(2.5, 2.0, true, HexSpreadCurve::Linear),
            Ok(1.0)
        );
        assert!(
            (spread_progress(3.8, 2.0, true, HexSpreadCurve::Linear).unwrap() - 0.1).abs() < 1e-5
        );
        assert!((HexSpreadCurve::Exponential.sample(0.5).unwrap() - 7.0 / 63.0).abs() < 1e-5);
        assert_eq!(HexSpreadCurve::EaseOut.sample(0.5), Ok(0.875));
        for curve in [
            HexSpreadCurve::Exponential,
            HexSpreadCurve::Logistic,
            HexSpreadCurve::EaseOut,
            HexSpreadCurve::Motion(MotionCurve::EaseIn),
        ] {
            assert_eq!(curve.sample(0.0), Ok(0.0));
            assert!((curve.sample(1.0).unwrap_or_default() - 1.0).abs() < 1e-5);
        }
    }
}
