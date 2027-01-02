//! Bounded numeric sliders built on the shared numeric-field value semantics.

use crate::{NumericField, NumericFieldKind, NumericValue};
use bbui_text::UiFontFace;
use bevy_ecs::prelude::{Component, Entity, World};
use std::ops::{Deref, DerefMut};

/// A range control backed by the same normalization, defaults, units, and
/// stepping rules as [`NumericField`]. Sliders require finite bounds.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct Slider {
    /// Shared numeric state used by text fields, scrub gestures, and history.
    pub field: NumericField,
    /// Optional independent face for the value readout beside the slider label.
    pub value_face: Option<UiFontFace>,
}

impl Slider {
    /// Creates a floating point slider with a finite inclusive range.
    pub fn new(value: f64, min: f64, max: f64, step: f64) -> Result<Self, &'static str> {
        Self::with_kind(value, min, max, step, NumericFieldKind::Float)
    }

    /// Creates an integer or floating point slider with finite bounds.
    pub fn with_kind(
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        kind: NumericFieldKind,
    ) -> Result<Self, &'static str> {
        if !min.is_finite() || !max.is_finite() {
            return Err("slider bounds must be finite");
        }
        if !(max - min).is_finite() {
            return Err("slider range span must be finite");
        }
        let field = NumericField::new(value, Some(min), Some(max), step, kind)?;
        Ok(Self {
            field,
            value_face: None,
        })
    }

    /// Converts an existing bounded numeric field into a slider without
    /// changing its value, default, unit, precision, or edit settings.
    pub fn from_field(field: NumericField) -> Result<Self, &'static str> {
        if field.kind() != NumericFieldKind::Float {
            return match (field.typed_min(), field.typed_max()) {
                (Some(NumericValue::Integer(min)), Some(NumericValue::Integer(max)))
                    if min <= max =>
                {
                    Ok(Self {
                        field,
                        value_face: None,
                    })
                }
                (Some(NumericValue::Unsigned(min)), Some(NumericValue::Unsigned(max)))
                    if min <= max =>
                {
                    Ok(Self {
                        field,
                        value_face: None,
                    })
                }
                _ => Err("exact slider requires typed minimum and maximum bounds"),
            };
        }
        match (field.min_projection(), field.max_projection()) {
            (Some(min), Some(max)) if min.is_finite() && max.is_finite() => {
                if !(max - min).is_finite() {
                    return Err("slider range span must be finite");
                }
                Ok(Self {
                    field,
                    value_face: None,
                })
            }
            _ => Err("slider requires finite minimum and maximum bounds"),
        }
    }

    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        self.field.unit = Some(unit.into());
        self
    }

    pub fn with_default(mut self, value: f64) -> Result<Self, &'static str> {
        self.field.set_default(value)?;
        Ok(self)
    }

    pub fn range(&self) -> [f64; 2] {
        let min = self
            .field
            .min_projection()
            .unwrap_or(self.field.value_projection());
        let max = self.field.max_projection().unwrap_or(min);
        [min, max]
    }

    /// Returns the current position in the closed interval `[0, 1]`.
    /// A fixed-range slider is represented at its midpoint.
    pub fn normalized_value(&self) -> f64 {
        match (
            self.field.typed_value(),
            self.field.typed_min(),
            self.field.typed_max(),
        ) {
            (
                NumericValue::Integer(value),
                Some(NumericValue::Integer(min)),
                Some(NumericValue::Integer(max)),
            ) => {
                if min == max {
                    return 0.5;
                }
                return ((i128::from(value) - i128::from(min)) as f64
                    / (i128::from(max) - i128::from(min)) as f64)
                    .clamp(0.0, 1.0);
            }
            (
                NumericValue::Unsigned(value),
                Some(NumericValue::Unsigned(min)),
                Some(NumericValue::Unsigned(max)),
            ) => {
                if min == max {
                    return 0.5;
                }
                return ((u128::from(value) - u128::from(min)) as f64
                    / (u128::from(max) - u128::from(min)) as f64)
                    .clamp(0.0, 1.0);
            }
            _ => {}
        }
        let [min, max] = self.range();
        if min == max {
            0.5
        } else {
            ((self.field.value_projection() - min) / (max - min)).clamp(0.0, 1.0)
        }
    }

    /// Maps a normalized track position to the numeric range and applies the
    /// shared field rules (clamping, integer rounding, enabled/read-only).
    pub fn set_normalized_value(&mut self, position: f64) -> Result<bool, &'static str> {
        if !position.is_finite() {
            return Err("slider position must be finite");
        }
        let position = position.clamp(0.0, 1.0);
        match (self.field.typed_min(), self.field.typed_max()) {
            (Some(NumericValue::Integer(min)), Some(NumericValue::Integer(max))) => {
                let span = i128::from(max) - i128::from(min);
                let offset = if position == 1.0 {
                    span
                } else {
                    (span as f64 * position).round() as i128
                };
                let next =
                    (i128::from(min) + offset).clamp(i128::from(min), i128::from(max)) as i64;
                return self.field.set_typed_value(NumericValue::Integer(next));
            }
            (Some(NumericValue::Unsigned(min)), Some(NumericValue::Unsigned(max))) => {
                let span = u128::from(max) - u128::from(min);
                let offset = if position == 1.0 {
                    span
                } else {
                    (span as f64 * position).round() as u128
                };
                let next =
                    (u128::from(min) + offset).clamp(u128::from(min), u128::from(max)) as u64;
                return self.field.set_typed_value(NumericValue::Unsigned(next));
            }
            _ => {}
        }
        let [min, max] = self.range();
        self.field
            .set_value(min + (max - min) * position.clamp(0.0, 1.0))
    }

    pub fn set_value(&mut self, value: f64) -> Result<bool, &'static str> {
        self.field.set_value(value)
    }

    pub fn set_typed_value(&mut self, value: NumericValue) -> Result<bool, &'static str> {
        self.field.set_typed_value(value)
    }

    pub fn set_range(&mut self, min: f64, max: f64) -> Result<bool, &'static str> {
        if !min.is_finite() || !max.is_finite() {
            return Err("slider bounds must be finite");
        }
        if !(max - min).is_finite() {
            return Err("slider range span must be finite");
        }
        self.field.set_bounds(Some(min), Some(max))
    }
}

/// The two independently addressable handles of a bounded range slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RangeThumb {
    #[default]
    Lower,
    Upper,
}

/// A two-thumb range using the same numeric normalization as [`Slider`].
/// Values stay ordered, including when either handle is dragged into the other.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct RangeSlider {
    lower: Slider,
    upper: Slider,
    pub label: String,
    pub enabled: bool,
    pub read_only: bool,
    pub active_thumb: RangeThumb,
    pub value_face: Option<UiFontFace>,
}

impl RangeSlider {
    pub fn new(values: [f64; 2], min: f64, max: f64, step: f64) -> Result<Self, &'static str> {
        if !values.iter().all(|value| value.is_finite()) || values[0] > values[1] {
            return Err("range slider values must be finite and ordered");
        }
        let lower = Slider::new(values[0], min, max, step)?;
        let upper = Slider::new(values[1], min, max, step)?;
        if lower.value_projection() > upper.value_projection() {
            return Err("range slider values must remain ordered after normalization");
        }
        Ok(Self {
            lower,
            upper,
            label: String::new(),
            enabled: true,
            read_only: false,
            active_thumb: RangeThumb::Lower,
            value_face: None,
        })
    }

    pub fn values(&self) -> [f64; 2] {
        [self.lower.value_projection(), self.upper.value_projection()]
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn normalized_values(&self) -> [f64; 2] {
        [self.lower.normalized_value(), self.upper.normalized_value()]
    }

    pub fn bounds(&self) -> [f64; 2] {
        self.lower.range()
    }

    pub fn step(&self) -> f64 {
        self.lower.step_projection()
    }

    pub fn active_value(&self) -> f64 {
        match self.active_thumb {
            RangeThumb::Lower => self.lower.value_projection(),
            RangeThumb::Upper => self.upper.value_projection(),
        }
    }

    pub fn active_bounds(&self) -> [f64; 2] {
        match self.active_thumb {
            RangeThumb::Lower => [self.bounds()[0], self.upper.value_projection()],
            RangeThumb::Upper => [self.lower.value_projection(), self.bounds()[1]],
        }
    }

    pub fn set_active_value(&mut self, value: f64) -> Result<bool, &'static str> {
        if !value.is_finite() {
            return Err("range slider value must be finite");
        }
        let [min, max] = self.bounds();
        let position = if max > min {
            (value.clamp(min, max) - min) / (max - min)
        } else {
            0.5
        };
        self.set_thumb_normalized(self.active_thumb, position)
    }

    pub fn nearest_thumb(&self, position: f64) -> RangeThumb {
        let [lower, upper] = self.normalized_values();
        let lower_distance = (position - lower).abs();
        let upper_distance = (position - upper).abs();
        if lower_distance < upper_distance {
            RangeThumb::Lower
        } else if upper_distance < lower_distance {
            RangeThumb::Upper
        } else {
            self.active_thumb
        }
    }

    pub fn set_thumb_normalized(
        &mut self,
        thumb: RangeThumb,
        position: f64,
    ) -> Result<bool, &'static str> {
        if !position.is_finite() {
            return Err("range slider position must be finite");
        }
        if !self.enabled || self.read_only {
            return Ok(false);
        }
        let [lower, upper] = self.normalized_values();
        let position = match thumb {
            RangeThumb::Lower => position.clamp(0.0, upper),
            RangeThumb::Upper => position.clamp(lower, 1.0),
        };
        let [min, max] = self.bounds();
        let step = self.step();
        let raw = min + (max - min) * position;
        let steps = (raw - min) / step;
        let snapped = if position == 1.0 {
            max
        } else if position == 0.0 {
            min
        } else if steps.is_finite() {
            (min + steps.round() * step).clamp(min, max)
        } else {
            raw
        };
        let changed = match thumb {
            RangeThumb::Lower => self
                .lower
                .set_value(snapped.min(self.upper.value_projection()))?,
            RangeThumb::Upper => self
                .upper
                .set_value(snapped.max(self.lower.value_projection()))?,
        };
        self.active_thumb = thumb;
        Ok(changed)
    }

    pub fn set_values(&mut self, values: [f64; 2]) -> Result<bool, &'static str> {
        if !values.iter().all(|value| value.is_finite()) || values[0] > values[1] {
            return Err("range slider values must be finite and ordered");
        }
        // Both fields share the same finite bounds. Clamping is monotone, so
        // an ordered input remains ordered without copying either field.
        let lower_changed = self.lower.field.restore_value(values[0])?;
        let upper_changed = self.upper.field.restore_value(values[1])?;
        Ok(lower_changed || upper_changed)
    }
}

impl crate::WidgetDefinition for RangeSlider {
    fn default_layout(&self) -> bbui_layout::UiLayoutNode {
        bbui_layout::UiLayoutNode::leaf(
            bbui_layout::UiLength::Px(260.0),
            bbui_layout::UiLength::Px(48.0),
        )
    }

    fn validate(&self) -> Result<(), String> {
        let [lower, upper] = self.values();
        if !lower.is_finite() || !upper.is_finite() || lower > upper {
            return Err("range slider values must be finite and ordered".into());
        }
        Ok(())
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        let mut range = self.clone();
        if let Some(previous) = world.get::<Self>(entity) {
            range.active_thumb = previous.active_thumb;
        }
        world.entity_mut(entity).insert((
            range,
            crate::Label::new(self.label.clone()),
            bbui_core::UiFocusable,
            bbui_core::UiTabIndex(0),
            bbui_style::UiRole::new("range-slider"),
        ));
    }
}

impl Deref for Slider {
    type Target = NumericField;

    fn deref(&self) -> &Self::Target {
        &self.field
    }
}

impl DerefMut for Slider {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.field
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_slider_keeps_ordered_values_at_crossing_and_step_boundaries() {
        let mut range = RangeSlider::new([20.0, 80.0], 0.0, 100.0, 5.0).unwrap();
        assert_eq!(range.values(), [20.0, 80.0]);
        assert_eq!(range.nearest_thumb(0.9), RangeThumb::Upper);
        assert!(range.set_thumb_normalized(RangeThumb::Lower, 0.95).unwrap());
        assert_eq!(range.values(), [80.0, 80.0]);
        assert!(!range.set_thumb_normalized(RangeThumb::Upper, 0.35).unwrap());
        assert_eq!(range.values(), [80.0, 80.0]);
        assert!(range.set_thumb_normalized(RangeThumb::Upper, 1.0).unwrap());
        assert_eq!(range.values(), [80.0, 100.0]);
    }

    #[test]
    fn range_slider_rejects_invalid_host_snapshots_and_respects_read_only() {
        assert!(RangeSlider::new([80.0, 20.0], 0.0, 100.0, 1.0).is_err());
        let mut range = RangeSlider::new([20.0, 80.0], 0.0, 100.0, 1.0).unwrap();
        assert!(range.set_values([f64::NAN, 40.0]).is_err());
        assert_eq!(range.values(), [20.0, 80.0]);
        range.read_only = true;
        assert!(!range.set_thumb_normalized(RangeThumb::Lower, 0.5).unwrap());
        assert_eq!(range.values(), [20.0, 80.0]);
    }

    #[test]
    fn full_width_unsigned_slider_keeps_exact_endpoints() {
        let mut field = NumericField::unsigned(u64::MAX - 5);
        field
            .set_typed_bounds(
                Some(NumericValue::Unsigned(u64::MAX - 10)),
                Some(NumericValue::Unsigned(u64::MAX)),
            )
            .unwrap();
        let mut slider = Slider::from_field(field).unwrap();
        assert_eq!(slider.normalized_value(), 0.5);
        assert!(slider.set_normalized_value(1.0).unwrap());
        assert_eq!(slider.typed_value(), NumericValue::Unsigned(u64::MAX));
        assert!(slider.set_normalized_value(0.0).unwrap());
        assert_eq!(slider.typed_value(), NumericValue::Unsigned(u64::MAX - 10));
    }

    #[test]
    fn slider_maps_track_positions_and_reuses_numeric_field_normalization() {
        let mut slider = Slider::new(0.25, 0.0, 1.0, 0.1).unwrap().with_unit("m");
        assert_eq!(slider.normalized_value(), 0.25);
        assert!(slider.set_normalized_value(2.0).unwrap());
        assert_eq!(slider.value_projection(), 1.0);
        assert_eq!(slider.display(), "1 m");
        assert!(!slider.set_normalized_value(1.0).unwrap());
    }

    #[test]
    fn integer_slider_rounds_track_values_and_keyboard_steps_by_configured_unit() {
        let mut slider = Slider::with_kind(3.0, 0.0, 10.0, 2.0, NumericFieldKind::Integer)
            .unwrap()
            .with_unit("px");
        assert!(slider.set_normalized_value(0.51).unwrap());
        assert_eq!(slider.value_projection(), 5.0);
        assert!(slider.step_by(1));
        assert_eq!(slider.value_projection(), 7.0);
        assert_eq!(slider.display(), "7 px");
    }

    #[test]
    fn slider_default_range_and_read_only_validation_share_field_behavior() {
        let slider = Slider::new(4.0, 0.0, 10.0, 0.5)
            .unwrap()
            .with_default(2.0)
            .unwrap();
        assert_eq!(slider.default_projection(), 2.0);
        assert_eq!(slider.range(), [0.0, 10.0]);
        assert!(Slider::new(0.0, f64::NEG_INFINITY, 1.0, 0.1).is_err());
        assert!(Slider::new(0.0, 1.0, 0.0, 0.1).is_err());
        assert!(Slider::new(0.0, 0.0, 1.0, 0.0).is_err());
        assert!(Slider::new(f64::NAN, 0.0, 1.0, 0.1).is_err());

        let mut readonly = slider;
        readonly.read_only = true;
        assert!(!readonly.set_normalized_value(0.9).unwrap());
        assert_eq!(readonly.value_projection(), 4.0);
    }

    #[test]
    fn slider_can_be_built_from_a_bounded_field_and_fixed_ranges_have_midpoint_handle() {
        let field =
            NumericField::new(2.0, Some(2.0), Some(2.0), 0.5, NumericFieldKind::Float).unwrap();
        let mut slider = Slider::from_field(field).unwrap();
        assert_eq!(slider.normalized_value(), 0.5);
        assert!(!slider.set_normalized_value(0.0).unwrap());
        assert!(Slider::from_field(NumericField::float(2.0).unwrap()).is_err());
    }

    #[test]
    fn slider_setters_keep_field_state_valid_and_reject_overflowing_ranges() {
        let mut field =
            NumericField::new(2.0, Some(0.0), Some(10.0), 1.0, NumericFieldKind::Float).unwrap();
        assert!(field.set_value(20.0).unwrap());
        field.set_default(-2.0).unwrap();
        let slider = Slider::from_field(field).unwrap();
        assert_eq!(slider.value_projection(), 10.0);
        assert_eq!(slider.default_projection(), 0.0);

        assert!(Slider::new(0.0, -1.0e308, 1.0e308, 1.0).is_err());
        assert!(Slider::new(0.0, -8.0e307, 8.0e307, 1.0).is_ok());
        let mut slider = Slider::new(0.0, -8.0e307, 8.0e307, 1.0).unwrap();
        assert!(slider.set_normalized_value(1.0).unwrap());
        assert_eq!(slider.value_projection(), 8.0e307);
        assert!(slider.set_range(-1.0e308, 1.0e308).is_err());
    }
}

/// Override the theme duration for scalar and range slider paint.
/// Use Duration::ZERO to snap. Input and accessible values are always immediate.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct SliderTween(pub std::time::Duration);

#[derive(Component)]
pub(crate) struct ThumbPosition {
    pub shown: [f32; 2],
    from: [f32; 2],
    target: [f32; 2],
}

type ThumbQuery<'w, 's> = bevy_ecs::prelude::Query<
    'w,
    's,
    (
        Entity,
        Option<&'static Slider>,
        Option<&'static RangeSlider>,
        Option<&'static SliderTween>,
        Option<&'static mut ThumbPosition>,
    ),
    (
        bevy_ecs::prelude::Or<(
            bevy_ecs::prelude::With<Slider>,
            bevy_ecs::prelude::With<RangeSlider>,
        )>,
        bevy_ecs::prelude::Without<crate::navigation::ScrollThumb>,
    ),
>;

pub(crate) fn animate_thumbs(
    mut commands: bevy_ecs::prelude::Commands,
    mut player: bevy_ecs::prelude::ResMut<bbui_motion::MotionPlayer>,
    reduced: Option<bevy_ecs::prelude::Res<bbui_style::UiReducedMotion>>,
    theme: Option<bevy_ecs::prelude::Res<bbui_style::Theme>>,
    mut sliders: ThumbQuery,
    scopes: crate::MotionThemes,
) {
    use bbui_motion::{Keyframe, KeyframeTrack, MotionBinding, MotionClip, MotionPriority};
    for (entity, slider, range, tween, state) in &mut sliders {
        let theme = scopes.get(entity).or(theme.as_deref());
        let snap = reduced.as_ref().is_some_and(|r| r.0)
            || theme.as_ref().is_some_and(|t| t.motion_scale <= 0.);
        let spec = theme
            .map_or_else(bbui_style::ThemeMotion::default, |t| t.motion)
            .slider;

        let target = if let Some(range) = range {
            range.normalized_values().map(|v| v as f32)
        } else if let Some(slider) = slider {
            [slider.normalized_value() as f32; 2]
        } else {
            continue;
        };
        let Some(mut state) = state else {
            commands.entity(entity).insert(ThumbPosition {
                shown: target,
                from: target,
                target,
            });
            continue;
        };
        let duration = tween.map_or(spec.duration, |t| t.0);
        let instant = snap || duration.is_zero();
        if state.target == target && (!instant || state.shown == target) {
            continue;
        }
        let binding = MotionBinding::with_id(
            0x4242_5549_5354,
            |w, e| w.get::<ThumbPosition>(e).map(|_| 0.0f32),
            |w, e, x| {
                if let Some(mut pos) = w.get_mut::<ThumbPosition>(e) {
                    pos.shown = if x >= 1. {
                        pos.target
                    } else {
                        std::array::from_fn(|i| pos.from[i] + (pos.target[i] - pos.from[i]) * x)
                    };
                }
            },
        )
        .dirty_domains([bbui_core::UiDirtyDomain::Paint]);
        state.from = state.shown;
        state.target = target;
        if instant {
            player.cancel_binding(entity, binding.id());
            state.shown = target;
        } else if let Ok(track) = KeyframeTrack::new([
            Keyframe::at(std::time::Duration::ZERO, 0.).curve(spec.curve),
            Keyframe::at(duration, 1.),
        ]) {
            player.play(
                entity,
                MotionClip::new().track(binding, track),
                MotionPriority::Automatic,
            );
        }
    }
}

#[cfg(test)]
mod tween_tests {
    use super::*;
    use bevy_ecs::system::RunSystemOnce;
    use std::time::Duration;
    #[test]
    fn range_thumbs_tween_together_unless_overridden() {
        let mut world = World::new();
        world.init_resource::<bbui_motion::MotionPlayer>();
        let range = |v| RangeSlider::new(v, 0., 100., 1.).unwrap();
        let e = world.spawn(range([0., 50.])).id();
        world.run_system_once(animate_thumbs).unwrap();
        world.entity_mut(e).insert(range([50., 100.]));
        world.run_system_once(animate_thumbs).unwrap();
        bbui_motion::advance_motion_by(&mut world, Duration::from_millis(55));
        let [lo, hi] = world.get::<ThumbPosition>(e).unwrap().shown;
        assert!(lo > 0. && lo < 0.5 && hi > 0.5 && hi < 1.);
        world.entity_mut(e).insert(SliderTween(Duration::ZERO));
        world.run_system_once(animate_thumbs).unwrap();
        assert_eq!(world.get::<ThumbPosition>(e).unwrap().shown, [0.5, 1.]);
    }

    #[test]
    fn tween_retargets_from_display_and_respects_reduced_motion() {
        let mut world = World::new();
        world.init_resource::<bbui_motion::MotionPlayer>();
        let slider = |v| Slider::new(v, 0., 100., 1.).unwrap();
        let e = world.spawn(slider(0.)).id();
        world.run_system_once(animate_thumbs).unwrap();
        world.entity_mut(e).insert(slider(100.));
        world.run_system_once(animate_thumbs).unwrap();
        bbui_motion::advance_motion_by(&mut world, Duration::from_millis(55));
        let mid = world.get::<ThumbPosition>(e).unwrap().shown[0];
        assert!(mid > 0. && mid < 1.);
        assert_eq!(world.get::<Slider>(e).unwrap().normalized_value(), 1.);
        world.entity_mut(e).insert(slider(0.));
        world.run_system_once(animate_thumbs).unwrap();
        assert_eq!(world.get::<ThumbPosition>(e).unwrap().shown[0], mid);
        world.insert_resource(bbui_style::UiReducedMotion(true));
        world.run_system_once(animate_thumbs).unwrap();
        assert_eq!(world.get::<ThumbPosition>(e).unwrap().shown[0], 0.);
    }
}
