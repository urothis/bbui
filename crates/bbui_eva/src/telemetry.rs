//! Host-fed telemetry readouts. Values change only when the host supplies a new snapshot.

use super::{EvaContent, EvaFontRole, EvaPalette, EvaTheme, EvaTone, EvaVisuals, plate};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLayoutNode, UiLength};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::WidgetDefinition;
use bbui_widgets::{
    LabelPaintColor, MeterValue, MeterValueText, ProgressCorners, ProgressFill, ProgressStyle,
    WidgetNode,
};
use bevy_ecs::prelude::{Component, Entity, World};
use smallvec::SmallVec;

#[path = "telemetry/countdown_console.rs"]
mod countdown_console;
#[path = "telemetry/gauges.rs"]
mod gauges;
#[path = "telemetry/level_bars_runtime.rs"]
mod level_bars_runtime;
pub use countdown_console::{
    CountdownConsoleLayout, CountdownConsoleOptions, CountdownTempo, countdown_console,
};
pub use gauges::{
    GaugeError, GaugeSize, MeterGaugeLevel, MeterGaugeOptions, ProgressGaugeOptions, meter_level,
    meter_tone, meter_with, progress_with,
};
pub use level_bars_runtime::{LevelBarsHandle, LevelBarsUpdateError};

fn text(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn rgb(hex: u32) -> Rgba {
    Rgba(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    )
}

/// Power source controls the countdown chassis and digit palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownPower {
    Internal,
    External,
    Off,
}

/// A caller-owned countdown snapshot. Centiseconds allow a visible 60 Hz cycle
/// without running a timer inside BBUI. The one-minute-digit display caps
/// readings above 9:59.99 at that visible maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountdownReading {
    pub remaining_centiseconds: u64,
    pub power: CountdownPower,
}

impl CountdownReading {
    /// Text exposed by the digit display to assistive technology.
    pub fn display_value(self) -> String {
        if self.power == CountdownPower::Off {
            return "powered off".into();
        }
        let centiseconds = self.remaining_centiseconds.min(59_999);
        format!(
            "{}:{:02}.{:02}",
            centiseconds / 6_000,
            centiseconds / 100 % 60,
            centiseconds % 100
        )
    }

    /// Advance a host snapshot by elapsed milliseconds at the chosen tempo.
    /// Call this only when the host clock advances; off pauses the reading.
    pub fn advanced(self, elapsed_millis: u64, tempo: f32) -> Self {
        if self.power == CountdownPower::Off || !tempo.is_finite() || tempo <= 0.0 {
            return self;
        }
        let consumed = ((elapsed_millis as f64 * f64::from(tempo)) / 10.0)
            .floor()
            .min(u64::MAX as f64) as u64;
        Self {
            remaining_centiseconds: self.remaining_centiseconds.saturating_sub(consumed),
            ..self
        }
    }
}

pub(crate) fn seven_segment_mask(digit: u8) -> u8 {
    // Bits: top, upper-right, lower-right, bottom, lower-left,
    // upper-left, middle. This is the same mapping as the source SVG.
    match digit {
        0 => 0b0111111,
        1 => 0b0000110,
        2 => 0b1011011,
        3 => 0b1001111,
        4 => 0b1100110,
        5 => 0b1101101,
        6 => 0b1111101,
        7 => 0b0000111,
        8 => 0b1111111,
        9 => 0b1101111,
        10 => 0b1000000,
        _ => 0,
    }
}

/// Five fixed digit masks and colors painted into one retained BBUI fragment.
/// Only a changed host reading invalidates its fragment; idle frames do no
/// digit layout or segment reconstruction.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(summary_tick)]
pub struct SevenSegmentReadout {
    pub masks: [u8; 5],
    pub on: Rgba,
    pub off: Rgba,
    /// Opt-in shape-following GPU glow around lit segments, in [0, 1].
    pub glow_strength: f32,
}

impl WidgetDefinition for SevenSegmentReadout {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(300.0), UiLength::Px(80.0))
    }

    fn owns_paint() -> bool {
        true
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert(*self);
    }
}

/// Published five-digit masks for a host-owned countdown snapshot. A host can
/// update the mounted `SevenSegmentReadout` directly on each clock tick.
pub fn seven_segment_masks(reading: CountdownReading) -> [u8; 5] {
    let visible_centiseconds = reading.remaining_centiseconds.min(59_999);
    let centis = visible_centiseconds % 100;
    let secs = visible_centiseconds / 100 % 60;
    let mins = visible_centiseconds / 6_000;
    let digits = if reading.power == CountdownPower::Off {
        [10; 5]
    } else {
        [
            mins as u8,
            (secs / 10) as u8,
            (secs % 10) as u8,
            (centis / 10) as u8,
            (centis % 10) as u8,
        ]
    };
    digits.map(seven_segment_mask)
}

fn countdown_digits(
    reading: CountdownReading,
    on: Rgba,
    off: Rgba,
    glow_strength: f32,
) -> SevenSegmentReadout {
    SevenSegmentReadout {
        masks: seven_segment_masks(reading),
        on,
        off,
        glow_strength: if glow_strength.is_finite() {
            glow_strength.clamp(0.0, 1.0)
        } else {
            0.0
        },
    }
}

/// Native seven-segment countdown with host-owned centiseconds and power.
pub fn countdown_reading(
    theme: &EvaTheme,
    label: impl Into<String>,
    reading: CountdownReading,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    let value = reading.display_value();
    let tone = match reading.power {
        CountdownPower::Internal => EvaTone::Danger,
        CountdownPower::External => EvaTone::Nominal,
        CountdownPower::Off => EvaTone::Neutral,
    };
    let source_color = match reading.power {
        CountdownPower::Internal => theme.palette.danger,
        CountdownPower::External => theme.palette.nominal,
        CountdownPower::Off => theme.palette.muted,
    };
    let on = visuals.accent.unwrap_or(source_color);
    let heading_ink = visuals.foreground.unwrap_or(on);
    // Keep dormant bars opaque. Transparent UI primitives darken on some
    // renderer backends, which made the light preset resemble solid eights.
    let off = visuals
        .background
        .unwrap_or(theme.palette.surface)
        .mix(on, 0.09);
    let mut row = WidgetNode::row([])
        .with_key("seven-segment-digits")
        .with_width(UiLength::Px(205.0 * theme.density))
        .with_height(UiLength::Px(205.0 * 104.0 / 338.0 * theme.density));
    row = row.with_component(countdown_digits(
        reading,
        on,
        off,
        visuals.glow_strength.unwrap_or(theme.glow_strength),
    ));
    let mut heading_style = text(heading_ink, 13.0 * theme.font_scale);
    heading_style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.0));
    let mut power_style = text(heading_ink, 13.0 * theme.font_scale);
    power_style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.0));
    plate(
        theme,
        tone,
        [
            WidgetNode::row([
                WidgetNode::label(label.clone())
                    .with_style(heading_style)
                    .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
                    .with_letter_spacing(1.04 * theme.font_scale),
                WidgetNode::label(
                    if reading.power != CountdownPower::Off
                        && reading.remaining_centiseconds < 1_000
                    {
                        "FINAL SECONDS"
                    } else {
                        match reading.power {
                            CountdownPower::Internal => "INTERNAL",
                            CountdownPower::External => "EXTERNAL",
                            CountdownPower::Off => "POWER OFF",
                        }
                    },
                )
                .with_style(power_style)
                .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
                .with_letter_spacing(1.56 * theme.font_scale),
            ])
            .with_gap(12.0),
            row,
        ],
        visuals,
    )
    .with_accessible_name(format!("{label}: {value}"))
}

/// A host-clock countdown. `remaining_seconds` is a snapshot; BBUI does not run a timer.
pub fn countdown(
    theme: &EvaTheme,
    label: impl Into<String>,
    remaining_seconds: u64,
    powered: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    countdown_reading(
        theme,
        label,
        CountdownReading {
            remaining_centiseconds: remaining_seconds.saturating_mul(100),
            power: if powered {
                CountdownPower::Internal
            } else {
                CountdownPower::Off
            },
        },
        visuals,
    )
}

/// Meter thresholds follow the native HTML meter meaning: a value outside the
/// optimum interval is caution, and a value outside the low/high interval is danger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterReading {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub low: f32,
    pub high: f32,
    pub optimum_low: f32,
    pub optimum_high: f32,
}

impl MeterReading {
    pub fn normalized(self) -> f32 {
        if !self.value.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || self.max <= self.min
        {
            return 0.0;
        }
        ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    pub fn tone(self) -> EvaTone {
        if !self.value.is_finite() || self.value < self.low || self.value > self.high {
            EvaTone::Danger
        } else if self.value < self.optimum_low || self.value > self.optimum_high {
            EvaTone::Caution
        } else {
            EvaTone::Nominal
        }
    }
}

/// Segmented meter with visible numeric and status labels. BBUI paints all 16
/// active segments in one retained progress fragment.
pub fn meter(
    theme: &EvaTheme,
    label: impl Into<String>,
    reading: MeterReading,
    unit: &str,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    let tone = reading.tone();
    let color = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let track = theme.palette.surface.with_alpha(0.0);
    let style = ProgressStyle {
        fill: ProgressFill::Solid(color.into()),
        track: Some(track.into()),
        corners: ProgressCorners::Radius(theme.corner_radius.min(2.0)),
        segments: Some(16),
        fill_border: None,
        fill_glow: None,
        ..Default::default()
    };
    let value = if reading.value.is_finite() {
        format!("{:.1} {unit}", reading.value)
    } else {
        "INVALID".into()
    };
    plate(
        theme,
        tone,
        [
            WidgetNode::row([
                WidgetNode::label(label.clone())
                    .with_style(text(theme.palette.muted, 11.0 * theme.font_scale)),
                WidgetNode::label(value.clone()).with_style(text(color, 14.0 * theme.font_scale)),
            ])
            .with_gap(12.0 * theme.density),
            WidgetNode::overlay([
                WidgetNode::progress(1.0)
                    .with_progress_style(ProgressStyle {
                        fill: ProgressFill::Solid(theme.palette.raised.into()),
                        ..style.clone()
                    })
                    .with_key("meter-track")
                    .with_width(UiLength::Px(270.0 * theme.density))
                    .with_height(UiLength::Px(13.0 * theme.density)),
                WidgetNode::progress(reading.normalized())
                    .with_progress_style(style)
                    .with_key("meter-fill")
                    .with_width(UiLength::Px(270.0 * theme.density))
                    .with_height(UiLength::Px(13.0 * theme.density)),
            ])
            .with_width(UiLength::Px(270.0 * theme.density))
            .with_height(UiLength::Px(13.0 * theme.density)),
        ],
        visuals,
    )
    .with_accessible_name(format!("{label}: {value}, {tone:?}"))
    .with_live_region(UiLiveRegion::polite().atomic())
}

/// One channel of a bounded, host-fed level display.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelChannel {
    pub id: String,
    pub label: String,
    pub level: f32,
}

/// One source-style level column. Values use `max`, or the group maximum when
/// omitted; unlike the legacy normalized adapter, they are not percentages.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelBarColumn {
    pub id: String,
    pub label: Option<EvaContent>,
    pub value: f32,
    pub max: Option<f32>,
    pub tone: Option<EvaTone>,
    pub color: Option<Rgba>,
}

/// Source variants share one host-owned drawing path.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelBarsOptions {
    pub segments: u16,
    pub max: f32,
    pub threshold: Option<f32>,
    pub threshold_line: bool,
    pub threshold_label: Option<EvaContent>,
    pub label: Option<EvaContent>,
    pub labels: bool,
    /// BBUI extension: show numeric values above cells. The source default is off.
    pub show_values: bool,
    pub box_frame: bool,
    pub accessible_name: Option<String>,
}

impl Default for LevelBarsOptions {
    fn default() -> Self {
        Self {
            segments: 8,
            max: 100.0,
            threshold: None,
            threshold_line: true,
            threshold_label: None,
            label: None,
            labels: true,
            show_values: false,
            box_frame: false,
            accessible_name: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelBarsError {
    Empty,
    InvalidSegments,
    InvalidMax,
    InvalidThreshold,
    InvalidColumn(usize),
    DuplicateId(usize),
}

/// One paint component avoids allocating or reconciling a widget per cell.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct LevelBarsPaint {
    pub count: usize,
    pub segments: u16,
    pub active: SmallVec<[u16; 16]>,
    pub colors: SmallVec<[Rgba; 16]>,
    pub states: SmallVec<[LevelBarCellState; 16]>,
    pub track: Rgba,
    pub threshold: Option<f32>,
    pub threshold_color: Rgba,
    pub gradient: Option<[Rgba; 2]>,
    pub fui: Option<LevelBarsFuiPaint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LevelBarCellState(u8);

impl LevelBarCellState {
    /// Per-column paint flags stored in one byte for wide retained groups.
    pub fn new(gradient_allowed: bool, bad: bool, custom_color: bool) -> Self {
        Self(u8::from(gradient_allowed) | u8::from(bad) << 1 | u8::from(custom_color) << 2)
    }

    pub fn gradient_allowed(self) -> bool {
        self.0 & 1 != 0
    }
    pub fn bad(self) -> bool {
        self.0 & 2 != 0
    }
    pub fn custom_color(self) -> bool {
        self.0 & 4 != 0
    }
}

/// Source Modern/Mono cell inks. Kept on the retained fragment, so idle views
/// do not allocate or recalculate cell colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelBarsFuiPaint {
    pub alternate: Rgba,
    pub inactive_border: Rgba,
    pub alert_fill: Rgba,
    pub center_mark: Rgba,
}

impl WidgetDefinition for LevelBarsPaint {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(326.0), UiLength::Px(106.0))
    }

    fn owns_paint() -> bool {
        true
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert(self.clone());
    }
}

#[derive(Debug, Clone, Copy)]
struct ResolvedLevelBar {
    active: u16,
    color: Rgba,
    gradient_allowed: bool,
    below_threshold: bool,
    bad: bool,
    custom_color: bool,
}

#[derive(Debug, Clone, Copy)]
struct LevelBarResolution {
    segments: u16,
    max: f32,
    threshold: Option<f32>,
    accent: Option<Rgba>,
    palette: EvaPalette,
    fui: bool,
}

impl LevelBarResolution {
    fn new(theme: &EvaTheme, options: &LevelBarsOptions, visuals: &EvaVisuals) -> Self {
        Self {
            segments: options.segments,
            max: options.max,
            threshold: options.threshold,
            accent: visuals.accent,
            palette: theme.palette,
            fui: theme.preset != super::EvaPreset::Original,
        }
    }
}

fn level_meter_text(value: f32, max: f32, below_threshold: bool) -> String {
    let percentage = ((value / max).clamp(0.0, 1.0) * 100.0).round();
    if below_threshold {
        format!("{percentage:.0}%, below threshold")
    } else {
        format!("{percentage:.0}%")
    }
}

fn resolve_level_bar(
    config: &LevelBarResolution,
    value: f32,
    tone: Option<EvaTone>,
    color: Option<Rgba>,
    max: f32,
) -> ResolvedLevelBar {
    let fraction = (value / max).clamp(0.0, 1.0);
    let below_threshold = config
        .threshold
        .is_some_and(|threshold| fraction < threshold / config.max);
    let resolved_tone = tone.unwrap_or(if below_threshold {
        EvaTone::Danger
    } else {
        EvaTone::Nominal
    });
    let custom_color = (tone.is_some() && resolved_tone != EvaTone::Danger)
        || color.is_some()
        || config.accent.is_some();
    let bad = resolved_tone == EvaTone::Danger && !custom_color;
    ResolvedLevelBar {
        active: if value <= 0.0 {
            0
        } else {
            (fraction * f32::from(config.segments)).round().max(1.0) as u16
        },
        color: color.or(config.accent).unwrap_or(
            if config.fui && tone.is_none() && !below_threshold {
                config.palette.secondary
            } else {
                config.palette.tone(resolved_tone)
            },
        ),
        gradient_allowed: !below_threshold
            && tone.is_none()
            && color.is_none()
            && config.accent.is_none(),
        below_threshold,
        bad,
        custom_color,
    }
}

fn level_bar_label_color(config: &LevelBarResolution, resolved: ResolvedLevelBar) -> Rgba {
    if resolved.bad || resolved.custom_color {
        resolved.color
    } else {
        config.palette.muted
    }
}

/// Build the bare, threshold, or framed Level Bars variants from typed data.
/// Low values below `threshold` receive the danger tone unless overridden.
pub fn level_bars_with(
    theme: &EvaTheme,
    columns: &[LevelBarColumn],
    options: &LevelBarsOptions,
    visuals: &EvaVisuals,
) -> Result<WidgetNode, LevelBarsError> {
    if columns.is_empty() {
        return Err(LevelBarsError::Empty);
    }
    if options.segments == 0 {
        return Err(LevelBarsError::InvalidSegments);
    }
    if !options.max.is_finite() || options.max <= 0.0 {
        return Err(LevelBarsError::InvalidMax);
    }
    if options.threshold.is_some_and(|threshold| {
        !threshold.is_finite() || threshold < 0.0 || threshold > options.max
    }) {
        return Err(LevelBarsError::InvalidThreshold);
    }
    let mut paint = LevelBarsPaint {
        count: columns.len(),
        segments: options.segments,
        active: SmallVec::from_elem(0, columns.len()),
        colors: SmallVec::from_elem(theme.palette.nominal, columns.len()),
        states: SmallVec::from_elem(LevelBarCellState::default(), columns.len()),
        track: theme.palette.raised,
        threshold: options
            .threshold
            .filter(|_| options.threshold_line)
            .map(|value| value / options.max),
        threshold_color: if theme.preset == super::EvaPreset::Original {
            theme.palette.danger
        } else {
            theme.palette.text.with_alpha(0.7)
        },
        gradient: visuals
            .gradient
            .first()
            .copied()
            .zip(visuals.gradient.last().copied())
            .map(|(start, end)| [start, end]),
        fui: (theme.preset != super::EvaPreset::Original).then(|| LevelBarsFuiPaint {
            alternate: match (theme.preset, theme.kind) {
                (super::EvaPreset::Modern, bbui_style::ThemeKind::Dark) => rgb(0x8f9bdc),
                (super::EvaPreset::Mono, bbui_style::ThemeKind::Dark) => rgb(0xb4b4b4),
                _ => theme.palette.secondary.mix(theme.palette.text, 0.35),
            },
            inactive_border: theme.palette.grid,
            alert_fill: match (theme.preset, theme.kind) {
                (super::EvaPreset::Modern, bbui_style::ThemeKind::Dark) => rgb(0x7e1f10),
                (super::EvaPreset::Mono, bbui_style::ThemeKind::Dark) => rgb(0x8c8c8c),
                _ => theme.palette.danger.with_alpha(0.35),
            },
            center_mark: theme.palette.live,
        }),
    };
    let mut values = Vec::with_capacity(columns.len());
    let show_labels = options.labels && columns.iter().any(|column| column.label.is_some());
    let mut labels = Vec::with_capacity(if show_labels { columns.len() } else { 0 });
    // Small source groups avoid a hash allocation; large host groups must not
    // spend quadratic time validating stable IDs.
    let mut seen =
        (columns.len() > 16).then(|| std::collections::HashSet::with_capacity(columns.len()));
    let resolution = LevelBarResolution::new(theme, options, visuals);
    let fui = theme.preset != super::EvaPreset::Original;
    let label_face = theme
        .typography
        .face(if fui {
            EvaFontRole::Wide
        } else {
            EvaFontRole::Action
        })
        .clone();
    let label_tracking = if fui { 0.55 } else { 0.0 } * theme.font_scale;
    let column_width = if columns.len() <= 16 {
        UiLength::Fill(1.0)
    } else {
        UiLength::Px(30.0 * theme.density)
    };
    for (index, column) in columns.iter().enumerate() {
        if column.id.is_empty() || !column.value.is_finite() {
            return Err(LevelBarsError::InvalidColumn(index));
        }
        let duplicate = if let Some(seen) = &mut seen {
            !seen.insert(column.id.as_str())
        } else {
            columns[..index].iter().any(|prior| prior.id == column.id)
        };
        if duplicate {
            return Err(LevelBarsError::DuplicateId(index));
        }
        let max = column.max.unwrap_or(options.max);
        if !max.is_finite() || max <= 0.0 {
            return Err(LevelBarsError::InvalidColumn(index));
        }
        let resolved = resolve_level_bar(&resolution, column.value, column.tone, column.color, max);
        paint.active[index] = resolved.active;
        paint.colors[index] = resolved.color;
        paint.states[index] = LevelBarCellState::new(
            resolved.gradient_allowed,
            resolved.bad,
            resolved.custom_color,
        );
        let name = column
            .label
            .as_ref()
            .and_then(EvaContent::as_text)
            .unwrap_or(&column.id);
        let value_node = if options.show_values {
            WidgetNode::label(format!("{:.0}", column.value))
                .with_style(text(theme.palette.muted, 11.0 * theme.font_scale))
                .with_component(LabelPaintColor(resolved.color))
                .with_width(column_width)
                .with_height(UiLength::Px(16.0 * theme.density))
        } else {
            WidgetNode::row([])
                .with_width(UiLength::Px(0.0))
                .with_height(UiLength::Px(0.0))
        };
        values.push(
            value_node
                .with_key(format!("{}:value", column.id))
                .with_meter_value(MeterValue {
                    value: column.value.clamp(0.0, max),
                    min: 0.0,
                    max,
                })
                .with_component(MeterValueText(level_meter_text(
                    column.value,
                    max,
                    resolved.below_threshold,
                )))
                .with_accessible_name(name),
        );
        if show_labels {
            let key = format!("{}:label", column.id);
            let label_color = level_bar_label_color(&resolution, resolved);
            let label = match &column.label {
                Some(EvaContent::Node(node)) => WidgetNode::row([(**node).clone()]).with_key(key),
                text_content => {
                    let label_text = text_content
                        .as_ref()
                        .and_then(EvaContent::as_text)
                        .unwrap_or_default();
                    let mut label = WidgetNode::label(label_text)
                        .with_key(key)
                        .with_style(text(theme.palette.muted, 11.0 * theme.font_scale))
                        .with_component(LabelPaintColor(label_color));
                    if fui {
                        label = label.with_letter_spacing(label_tracking);
                    }
                    label
                }
            };
            labels.push(
                label
                    .with_width(column_width)
                    .with_height(UiLength::Px(16.0 * theme.density)),
            );
        }
    }
    let width = (columns.len() as f32 * 30.0 + (columns.len() - 1) as f32 * 10.0) * theme.density;
    let cells_height = (f32::from(options.segments) * 13.0 - 3.0) * theme.density;
    let mut bars = WidgetNode::row([])
        .with_key("level-cells")
        .with_width(if columns.len() <= 16 {
            UiLength::Fill(1.0)
        } else {
            UiLength::Px(width)
        })
        .with_height(UiLength::Px(cells_height));
    bars = bars.with_component(paint);
    let value_row = if options.show_values {
        Some(
            WidgetNode::row(values)
                .with_gap(10.0 * theme.density)
                .with_width(UiLength::Fill(1.0)),
        )
    } else {
        bars.children = values;
        None
    };
    let mut content = Vec::with_capacity(4);
    if options.label.is_some() || options.threshold_label.is_some() {
        content.push(
            WidgetNode::row([
                options.label.as_ref().map_or_else(
                    || WidgetNode::label(""),
                    |content| {
                        content.styled_node(|text_value| {
                            WidgetNode::label(text_value)
                                .with_style(text(
                                    theme.palette.live,
                                    if fui { 11.0 } else { 12.0 } * theme.font_scale,
                                ))
                                .with_font_face(label_face.clone())
                                .with_letter_spacing(
                                    if fui { 0.55 } else { 0.96 } * theme.font_scale,
                                )
                        })
                    },
                ),
                options.threshold_label.as_ref().map_or_else(
                    || WidgetNode::label(""),
                    |content| {
                        content.styled_node(|text_value| {
                            WidgetNode::label(text_value)
                                .with_style(text(
                                    theme.palette.danger,
                                    if fui { 11.0 } else { 12.0 } * theme.font_scale,
                                ))
                                .with_font_face(label_face.clone())
                                .with_letter_spacing(
                                    if fui { 0.55 } else { 0.96 } * theme.font_scale,
                                )
                        })
                    },
                ),
            ])
            .with_gap(12.0 * theme.density),
        );
    }
    if let Some(row) = value_row {
        content.push(row);
    }
    content.push(bars);
    if show_labels {
        content.push(
            WidgetNode::row(labels)
                .with_gap(10.0 * theme.density)
                .with_width(UiLength::Fill(1.0))
                .with_font_face(label_face),
        );
    }
    let root = if options.box_frame {
        plate(theme, EvaTone::Nominal, content, visuals)
            .with_padding(UiEdges::all(10.0 * theme.density))
    } else {
        WidgetNode::column(content).with_gap(5.0 * theme.density)
    };
    Ok(root.with_accessible_name(
        options
            .accessible_name
            .as_deref()
            .or(options.label.as_ref().and_then(EvaContent::as_text))
            .unwrap_or("Level bars"),
    ))
}

/// Compatibility adapter for normalized host channels. Its threshold follows
/// source semantics: values below the limit are in danger.
pub fn level_bars(
    theme: &EvaTheme,
    channels: &[LevelChannel],
    threshold: f32,
    visuals: &EvaVisuals,
) -> WidgetNode {
    if channels.is_empty() {
        return plate(
            theme,
            EvaTone::Nominal,
            [WidgetNode::label("NO CHANNEL LEVELS")],
            visuals,
        )
        .with_accessible_name("No channel levels");
    }
    let columns = channels
        .iter()
        .enumerate()
        .map(|(index, channel)| LevelBarColumn {
            id: format!("{index}:{}", channel.id),
            label: Some(channel.label.clone().into()),
            value: if channel.level.is_finite() {
                channel.level.clamp(0.0, 1.0) * 100.0
            } else {
                0.0
            },
            max: None,
            tone: None,
            color: None,
        })
        .collect::<Vec<_>>();
    let normalized_threshold = if threshold.is_finite() {
        threshold.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    let options = LevelBarsOptions {
        segments: 12,
        threshold: Some(normalized_threshold),
        threshold_label: Some(format!("MIN {normalized_threshold:.0}%").into()),
        label: Some("CHANNEL LEVELS".into()),
        box_frame: true,
        show_values: true,
        ..Default::default()
    };
    match level_bars_with(theme, &columns, &options, visuals) {
        Ok(node) => node,
        Err(error) => {
            debug_assert!(false, "normalized level bars must be valid: {error:?}");
            WidgetNode::label("INVALID CHANNEL LEVELS")
        }
    }
}

#[cfg(test)]
mod countdown_tests {
    use super::*;

    #[test]
    fn digit_glow_is_opt_in_and_rejects_nonfinite_strength() {
        let reading = CountdownReading {
            remaining_centiseconds: 1_000,
            power: CountdownPower::Internal,
        };
        let on = Rgba(1.0, 0.1, 0.0, 1.0);
        let off = Rgba(0.1, 0.01, 0.0, 1.0);
        assert_eq!(countdown_digits(reading, on, off, 0.0).glow_strength, 0.0);
        assert_eq!(countdown_digits(reading, on, off, 2.0).glow_strength, 1.0);
        assert_eq!(
            countdown_digits(reading, on, off, f32::NAN).glow_strength,
            0.0
        );
    }

    #[test]
    fn host_clock_tempo_and_power_are_bounded() {
        let reading = CountdownReading {
            remaining_centiseconds: 150,
            power: CountdownPower::Internal,
        };
        assert_eq!(reading.advanced(500, 1.0).remaining_centiseconds, 100);
        assert_eq!(reading.advanced(500, 2.0).remaining_centiseconds, 50);
        assert_eq!(reading.advanced(5_000, 1.0).remaining_centiseconds, 0);
        assert_eq!(reading.advanced(500, f32::NAN), reading);
        assert_eq!(
            CountdownReading {
                power: CountdownPower::Off,
                ..reading
            }
            .advanced(500, 2.0)
            .remaining_centiseconds,
            150
        );
    }

    #[test]
    fn countdown_distinguishes_power_and_final_seconds() {
        let theme = EvaTheme::default();
        let visuals = EvaVisuals::default();
        let internal = countdown_reading(
            &theme,
            "LIMIT",
            CountdownReading {
                remaining_centiseconds: 9_500,
                power: CountdownPower::Internal,
            },
            &visuals,
        );
        let external = countdown_reading(
            &theme,
            "LIMIT",
            CountdownReading {
                remaining_centiseconds: 9_500,
                power: CountdownPower::External,
            },
            &visuals,
        );
        let final_seconds = countdown_reading(
            &theme,
            "LIMIT",
            CountdownReading {
                remaining_centiseconds: 900,
                power: CountdownPower::Internal,
            },
            &visuals,
        );
        assert_ne!(internal, external);
        assert_ne!(internal, final_seconds);
    }

    #[test]
    fn countdown_heading_uses_source_action_face_and_foreground_override() {
        let theme = EvaTheme::default();
        let ink = Rgba(0.21, 0.67, 0.49, 1.0);
        let node = countdown_reading(
            &theme,
            "ACTIVE TIME REMAINING",
            CountdownReading {
                remaining_centiseconds: 9_500,
                power: CountdownPower::Internal,
            },
            &EvaVisuals {
                foreground: Some(ink),
                ..Default::default()
            },
        );
        let heading = &node.children[0].children;
        assert_eq!(heading.len(), 2);
        for (label, spacing) in heading.iter().zip([1.04, 1.56]) {
            assert_eq!(
                label.font_face.as_ref(),
                Some(theme.typography.face(EvaFontRole::Action))
            );
            assert_eq!(label.letter_spacing, Some(spacing));
            let style = label.style.as_ref().unwrap();
            assert_eq!(
                style.0.get(&UiStyleProperty::Foreground),
                Some(&UiStyleValue::Color(ink))
            );
            assert_eq!(
                style.0.get(&UiStyleProperty::FontSize),
                Some(&UiStyleValue::Scalar(13.0))
            );
            assert_eq!(
                style.0.get(&UiStyleProperty::LineHeight),
                Some(&UiStyleValue::Scalar(1.0))
            );
        }
    }
}

#[cfg(test)]
mod level_bars_tests {
    use super::*;
    use bbui_widgets::WidgetTree;

    #[test]
    fn fui_level_bars_resolve_published_blue_alert_and_custom_cells() {
        for preset in [
            super::super::EvaPreset::Modern,
            super::super::EvaPreset::Mono,
        ] {
            let theme = EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
            let columns = [
                LevelBarColumn {
                    id: "normal".into(),
                    label: None,
                    value: 80.0,
                    max: None,
                    tone: None,
                    color: None,
                },
                LevelBarColumn {
                    id: "low".into(),
                    label: None,
                    value: 20.0,
                    max: None,
                    tone: None,
                    color: None,
                },
                LevelBarColumn {
                    id: "amber".into(),
                    label: None,
                    value: 20.0,
                    max: None,
                    tone: Some(EvaTone::Live),
                    color: None,
                },
            ];
            let node = level_bars_with(
                &theme,
                &columns,
                &LevelBarsOptions {
                    threshold: Some(55.0),
                    ..Default::default()
                },
                &EvaVisuals::default(),
            )
            .unwrap();
            let paint = node
                .children
                .iter()
                .find_map(|child| child.component::<LevelBarsPaint>())
                .unwrap();
            assert_eq!(
                paint.colors.as_slice(),
                &[
                    theme.palette.secondary,
                    theme.palette.danger,
                    theme.palette.live
                ]
            );
            assert_eq!(
                paint.states.iter().map(|s| s.bad()).collect::<Vec<_>>(),
                [false, true, false]
            );
            assert_eq!(
                paint
                    .states
                    .iter()
                    .map(|s| s.custom_color())
                    .collect::<Vec<_>>(),
                [false, false, true]
            );
            assert_eq!(paint.threshold_color, theme.palette.text.with_alpha(0.7));
            assert!(paint.fui.is_some());
        }
    }

    #[test]
    fn level_bars_headings_and_danger_labels_use_preset_source_type() {
        for preset in [
            super::super::EvaPreset::Original,
            super::super::EvaPreset::Modern,
            super::super::EvaPreset::Mono,
        ] {
            let theme = EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
            let node = level_bars_with(
                &theme,
                &[LevelBarColumn {
                    id: "disk".into(),
                    label: Some("DISK 1".into()),
                    value: 20.0,
                    max: None,
                    tone: None,
                    color: None,
                }],
                &LevelBarsOptions {
                    label: Some("FREE SPACE".into()),
                    threshold_label: Some("MIN 55%".into()),
                    threshold: Some(55.0),
                    ..Default::default()
                },
                &EvaVisuals::default(),
            )
            .unwrap();
            let fui = preset != super::super::EvaPreset::Original;
            let face = theme.typography.face(if fui {
                EvaFontRole::Wide
            } else {
                EvaFontRole::Action
            });
            let heading = &node.children[0].children[0];
            let labels = &node.children[2];
            let label = &labels.children[0];
            assert_eq!(heading.font_face.as_ref(), Some(face));
            assert_eq!(labels.font_face.as_ref(), Some(face));
            assert!(label.font_face.is_none());
            assert_eq!(label.letter_spacing, fui.then_some(0.55));
            assert_eq!(
                heading
                    .style
                    .as_ref()
                    .unwrap()
                    .0
                    .get(&UiStyleProperty::FontSize),
                Some(&UiStyleValue::Scalar(if fui { 11.0 } else { 12.0 }))
            );
            assert_eq!(
                label
                    .style
                    .as_ref()
                    .unwrap()
                    .0
                    .get(&UiStyleProperty::FontSize),
                Some(&UiStyleValue::Scalar(11.0))
            );
            assert_eq!(
                label.component::<LabelPaintColor>(),
                Some(&LabelPaintColor(theme.palette.danger))
            );
        }
    }

    #[test]
    fn composed_level_labels_keep_meter_names_and_native_child_actions() {
        let theme = EvaTheme::default();
        let columns = [LevelBarColumn {
            id: "main".into(),
            label: Some(
                WidgetNode::button("Inspect")
                    .with_key("inspect-main")
                    .into(),
            ),
            value: 34.0,
            max: None,
            tone: None,
            color: None,
        }];
        let options = LevelBarsOptions {
            label: Some(WidgetNode::label("POWER").into()),
            ..Default::default()
        };
        let node = level_bars_with(&theme, &columns, &options, &EvaVisuals::default()).unwrap();
        assert_eq!(node.accessible_name.as_deref(), Some("Level bars"));
        let mut world = World::new();
        let root = WidgetTree::new(node).spawn(&mut world, None).unwrap();
        let handle = LevelBarsHandle::bind(
            &world,
            root,
            &columns,
            &options,
            &theme,
            &EvaVisuals::default(),
        );
        assert!(handle.is_ok());
        assert!(world.iter_entities().any(|entity| {
            entity
                .get::<bbui_core::UiKey>()
                .is_some_and(|key| key.0 == "inspect-main")
                && entity.get::<bbui_widgets::Button>().is_some()
        }));
        assert!(world.iter_entities().any(|entity| {
            entity
                .get::<bbui_core::UiAccessibleName>()
                .is_some_and(|name| name.0 == "main")
                && entity.get::<MeterValue>().is_some()
        }));
    }

    fn columns() -> Vec<LevelBarColumn> {
        [
            ("low", 34.0, None),
            ("scaled-low", 86.0, Some(200.0)),
            ("safe", 120.0, Some(200.0)),
            ("tiny", 0.1, None),
        ]
        .into_iter()
        .map(|(id, value, max)| LevelBarColumn {
            id: id.to_owned(),
            label: Some(id.to_owned().into()),
            value,
            max,
            tone: None,
            color: None,
        })
        .collect()
    }

    #[test]
    fn low_threshold_and_column_max_follow_source_semantics() {
        let theme = EvaTheme::default();
        let options = LevelBarsOptions {
            threshold: Some(55.0),
            threshold_line: false,
            ..Default::default()
        };
        let node = level_bars_with(&theme, &columns(), &options, &EvaVisuals::default()).unwrap();
        let paint = node
            .children
            .iter()
            .find_map(|child| child.component::<LevelBarsPaint>().cloned())
            .unwrap();
        assert_eq!(paint.colors[0], theme.palette.danger);
        assert_eq!(paint.colors[1], theme.palette.danger);
        assert_eq!(paint.colors[2], theme.palette.nominal);
        assert_eq!(paint.active[0], 3);
        assert_eq!(paint.active[1], 3, "per-column max scales the value");
        assert_eq!(paint.active[2], 5);
        assert_eq!(paint.active[3], 1, "positive readings light one cell");
        assert_eq!(paint.threshold, None);
        let visuals = EvaVisuals {
            gradient: vec![theme.palette.live, theme.palette.secondary],
            ..Default::default()
        };
        let gradient_node = level_bars_with(&theme, &columns(), &options, &visuals).unwrap();
        let gradient_paint = gradient_node
            .children
            .iter()
            .find_map(|child| child.component::<LevelBarsPaint>().cloned())
            .unwrap();
        assert!(
            !gradient_paint.states[0].gradient_allowed(),
            "low status keeps danger color"
        );
        assert!(!gradient_paint.states[1].gradient_allowed());
        assert!(gradient_paint.states[2].gradient_allowed());
    }

    #[test]
    fn rejects_duplicate_ids_and_invalid_ranges() {
        let theme = EvaTheme::default();
        let mut duplicate = columns();
        duplicate[1].id = duplicate[0].id.clone();
        assert_eq!(
            level_bars_with(
                &theme,
                &duplicate,
                &LevelBarsOptions::default(),
                &EvaVisuals::default()
            ),
            Err(LevelBarsError::DuplicateId(1))
        );
        let invalid = LevelBarsOptions {
            segments: 0,
            ..Default::default()
        };
        assert_eq!(
            level_bars_with(&theme, &columns(), &invalid, &EvaVisuals::default()),
            Err(LevelBarsError::InvalidSegments)
        );
    }

    #[test]
    fn level_bars_accept_more_than_sixteen_columns_without_truncation() {
        let theme = EvaTheme::default();
        let columns = (0..40)
            .map(|index| LevelBarColumn {
                id: format!("channel-{index}"),
                label: None,
                value: index as f32,
                max: None,
                tone: None,
                color: None,
            })
            .collect::<Vec<_>>();
        let node = level_bars_with(
            &theme,
            &columns,
            &LevelBarsOptions::default(),
            &EvaVisuals::default(),
        )
        .unwrap();
        assert_eq!(
            node.children.len(),
            1,
            "unlabelled source view has no label row"
        );
        let cells = node
            .children
            .iter()
            .find(|child| child.component::<LevelBarsPaint>().is_some())
            .unwrap();
        let paint = cells.component::<LevelBarsPaint>().unwrap();
        assert_eq!(paint.count, 40);
        assert_eq!(paint.active.len(), 40);
        assert_eq!(paint.colors.len(), 40);
        assert_eq!(paint.active[39], 3);
        assert_eq!(cells.children.len(), 40);

        let many_segments = level_bars_with(
            &theme,
            &columns,
            &LevelBarsOptions {
                segments: 128,
                ..Default::default()
            },
            &EvaVisuals::default(),
        )
        .unwrap();
        let many_cells = many_segments
            .children
            .iter()
            .find(|child| child.component::<LevelBarsPaint>().is_some())
            .unwrap();
        let many_paint = many_cells.component::<LevelBarsPaint>().unwrap();
        assert_eq!(many_paint.segments, 128);
        assert_eq!(many_paint.active[39], 50);

        let legacy = (0..40)
            .map(|index| LevelChannel {
                id: index.to_string(),
                label: format!("C{index}"),
                level: index as f32 / 40.0,
            })
            .collect::<Vec<_>>();
        let adapted = level_bars(&theme, &legacy, 0.5, &EvaVisuals::default());
        let adapted_cells = adapted
            .children
            .iter()
            .find(|child| child.component::<LevelBarsPaint>().is_some())
            .unwrap();
        assert_eq!(
            adapted_cells.component::<LevelBarsPaint>().unwrap().count,
            40
        );

        let mut duplicate = columns;
        duplicate[39].id = duplicate[4].id.clone();
        assert_eq!(
            level_bars_with(
                &theme,
                &duplicate,
                &LevelBarsOptions::default(),
                &EvaVisuals::default(),
            ),
            Err(LevelBarsError::DuplicateId(39))
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_classifies_thresholds_and_handles_invalid_ranges() {
        let reading = MeterReading {
            value: 50.0,
            min: 0.0,
            max: 100.0,
            low: 20.0,
            high: 90.0,
            optimum_low: 40.0,
            optimum_high: 80.0,
        };
        assert_eq!(reading.normalized(), 0.5);
        assert_eq!(reading.tone(), EvaTone::Nominal);
        assert_eq!(
            MeterReading {
                value: 85.0,
                ..reading
            }
            .tone(),
            EvaTone::Caution
        );
        assert_eq!(
            MeterReading {
                value: 95.0,
                ..reading
            }
            .tone(),
            EvaTone::Danger
        );
        assert_eq!(
            MeterReading {
                value: f32::NAN,
                ..reading
            }
            .normalized(),
            0.0
        );
        assert_eq!(
            MeterReading {
                value: f32::NAN,
                ..reading
            }
            .tone(),
            EvaTone::Danger
        );
        assert_eq!(
            MeterReading {
                max: 0.0,
                ..reading
            }
            .normalized(),
            0.0
        );
    }
}
