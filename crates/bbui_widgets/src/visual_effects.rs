//! Optional paint effects for any declarative or ECS-managed BBUI node.

use bbui_core::UiDirtyDomain;
use bbui_motion::{MotionBinding, MotionCurve};
use bbui_style::{Rgba, Theme, ThemeColorToken};
use bevy_ecs::prelude::{Component, Resource, World};
use std::collections::HashMap;
use std::time::Duration;

/// Optional timing for one native switch's thumb and track transition.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SwitchMotion {
    pub duration: Duration,
    pub curve: MotionCurve,
}

impl SwitchMotion {
    pub const fn new(duration: Duration, curve: MotionCurve) -> Self {
        Self { duration, curve }
    }
}

/// Source or theme packages register timing under a namespaced switch role.
#[derive(Resource, Debug, Clone, Default)]
pub struct SwitchRoleRegistry(HashMap<String, SwitchMotion>);

impl SwitchRoleRegistry {
    pub fn register(&mut self, role: impl Into<String>, motion: SwitchMotion) {
        self.0.insert(role.into(), motion);
    }

    pub fn get(&self, role: &str) -> Option<SwitchMotion> {
        self.0.get(role).copied()
    }
}

/// Recognize a built-in switch shape with an optional package suffix after `/`.
pub(crate) fn switch_role_shape(role: &str) -> Option<(bool, bool)> {
    let suffix = role.strip_prefix("switch")?;
    let shape = suffix.split_once('/').map_or(suffix, |(shape, _)| shape);
    match shape {
        "" => Some((false, false)),
        "-square" => Some((false, true)),
        "-row" => Some((true, false)),
        "-row-square" => Some((true, true)),
        _ => None,
    }
}

/// A fixed color or a color resolved from the current theme when painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiEffectColor {
    Fixed(Rgba),
    Theme(ThemeColorToken),
}

impl UiEffectColor {
    pub fn resolve(self, theme: &Theme) -> Rgba {
        match self {
            Self::Fixed(color) => color,
            Self::Theme(token) => theme.color(token),
        }
    }
}

impl From<Rgba> for UiEffectColor {
    fn from(color: Rgba) -> Self {
        Self::Fixed(color)
    }
}

impl From<ThemeColorToken> for UiEffectColor {
    fn from(token: ThemeColorToken) -> Self {
        Self::Theme(token)
    }
}

/// A rounded border with one color or an evenly spaced palette.
#[derive(Debug, Clone, PartialEq)]
pub struct UiBorderEffect {
    pub colors: Vec<UiEffectColor>,
    pub width: f32,
    pub radius: f32,
    /// Rotation of a multicolor palette, measured in turns.
    pub phase: f32,
    /// Multiplier for every color's alpha.
    pub strength: f32,
}

impl UiBorderEffect {
    pub fn solid(color: impl Into<UiEffectColor>, width: f32, radius: f32) -> Self {
        Self::gradient([color], width, radius)
    }

    pub fn gradient(
        colors: impl IntoIterator<Item = impl Into<UiEffectColor>>,
        width: f32,
        radius: f32,
    ) -> Self {
        Self {
            colors: colors.into_iter().map(Into::into).collect(),
            width,
            radius,
            phase: 0.0,
            strength: 1.0,
        }
    }

    pub fn with_phase(mut self, phase: f32) -> Self {
        self.phase = phase;
        self
    }

    pub fn with_strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }
}

/// Colored light following a node's silhouette.
#[derive(Debug, Clone, PartialEq)]
pub struct UiEdgeGlow {
    pub colors: Vec<UiEffectColor>,
    pub blur: f32,
    pub spread: f32,
    pub strength: f32,
    /// Rotation of a multicolor palette, measured in turns.
    pub phase: f32,
}

impl UiEdgeGlow {
    pub fn solid(color: impl Into<UiEffectColor>, blur: f32, spread: f32) -> Self {
        Self::gradient([color], blur, spread)
    }

    pub fn gradient(
        colors: impl IntoIterator<Item = impl Into<UiEffectColor>>,
        blur: f32,
        spread: f32,
    ) -> Self {
        Self {
            colors: colors.into_iter().map(Into::into).collect(),
            blur,
            spread,
            strength: 1.0,
            phase: 0.0,
        }
    }

    pub fn with_strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }

    pub fn with_phase(mut self, phase: f32) -> Self {
        self.phase = phase;
        self
    }
}

/// A solid surface fill painted by the retained widget fragment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiFillEffect {
    pub color: UiEffectColor,
    pub radius: f32,
}

impl UiFillEffect {
    pub fn solid(color: impl Into<UiEffectColor>, radius: f32) -> Self {
        Self {
            color: color.into(),
            radius,
        }
    }
}

/// Decoration drawn behind and around a BBUI node without changing its layout or hit box.
#[derive(Component, Debug, Clone, Default, PartialEq)]
#[component(summary_tick)]
pub struct UiVisualEffects {
    pub fill: Option<UiFillEffect>,
    pub border: Option<UiBorderEffect>,
    pub edge_glow: Option<UiEdgeGlow>,
    pub text: Option<UiTextEffects>,
}

impl UiVisualEffects {
    pub fn with_fill(mut self, fill: UiFillEffect) -> Self {
        self.fill = Some(fill);
        self
    }
    pub fn with_border(mut self, border: UiBorderEffect) -> Self {
        self.border = Some(border);
        self
    }

    pub fn with_edge_glow(mut self, edge_glow: UiEdgeGlow) -> Self {
        self.edge_glow = Some(edge_glow);
        self
    }

    pub fn with_text(mut self, text: UiTextEffects) -> Self {
        self.text = Some(text);
        self
    }
}

/// An opt-in gradient that follows display text glyphs rather than the label bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct UiTextEffects {
    pub colors: [UiEffectColor; 4],
    pub fill: bool,
    pub outline_width: f32,
    pub glow_radius: f32,
    pub glow_strength: f32,
    pub cycle_seconds: f32,
}

impl UiTextEffects {
    pub fn gradient(colors: [impl Into<UiEffectColor>; 4]) -> Self {
        Self {
            colors: colors.map(Into::into),
            fill: true,
            outline_width: 0.0,
            glow_radius: 0.0,
            glow_strength: 0.0,
            cycle_seconds: 2.0,
        }
    }

    pub fn with_outline(mut self, width: f32) -> Self {
        self.outline_width = width.max(0.0);
        self
    }

    pub fn with_fill(mut self, enabled: bool) -> Self {
        self.fill = enabled;
        self
    }

    pub fn with_glow(mut self, radius: f32, strength: f32) -> Self {
        self.glow_radius = radius.max(0.0);
        self.glow_strength = strength.clamp(0.0, 1.0);
        self
    }

    pub fn with_cycle(mut self, seconds: f32) -> Self {
        self.cycle_seconds = seconds.max(0.0);
        self
    }
}

/// Colors for an off/on switch effect. A missing side fades to transparent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SwitchStateColors {
    pub off: Option<UiEffectColor>,
    pub on: Option<UiEffectColor>,
}

impl SwitchStateColors {
    pub fn on(color: impl Into<UiEffectColor>) -> Self {
        Self {
            on: Some(color.into()),
            ..Self::default()
        }
    }

    pub fn off(color: impl Into<UiEffectColor>) -> Self {
        Self {
            off: Some(color.into()),
            ..Self::default()
        }
    }

    pub fn both(off: impl Into<UiEffectColor>, on: impl Into<UiEffectColor>) -> Self {
        Self {
            off: Some(off.into()),
            on: Some(on.into()),
        }
    }

    pub(crate) fn resolve(self, theme: &Theme, progress: f32, opacity: f32) -> Option<Rgba> {
        let resolve = |color: UiEffectColor| match color {
            UiEffectColor::Fixed(value) => value.with_alpha(value.3 * opacity),
            UiEffectColor::Theme(token) => theme.color(token),
        };
        let (off, on) = match (self.off, self.on) {
            (Some(off), Some(on)) => (resolve(off), resolve(on)),
            (Some(off), None) => {
                let off = resolve(off);
                (off, off.with_alpha(0.0))
            }
            (None, Some(on)) => {
                let on = resolve(on);
                (on.with_alpha(0.0), on)
            }
            (None, None) => return None,
        };
        let color = off.mix(on, progress);
        (color.is_finite() && color.3 > 0.0).then_some(color)
    }
}

/// A switch palette for a horizontal fill or a perimeter outline/glow.
/// A missing state fades an outline or glow, or uses the switch's normal fill.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SwitchGradient {
    pub off: Vec<UiEffectColor>,
    pub on: Vec<UiEffectColor>,
}

impl SwitchGradient {
    pub fn on(colors: impl IntoIterator<Item = impl Into<UiEffectColor>>) -> Self {
        Self {
            on: colors.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    pub fn off(colors: impl IntoIterator<Item = impl Into<UiEffectColor>>) -> Self {
        Self {
            off: colors.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    pub fn both(
        off: impl IntoIterator<Item = impl Into<UiEffectColor>>,
        on: impl IntoIterator<Item = impl Into<UiEffectColor>>,
    ) -> Self {
        Self {
            off: off.into_iter().map(Into::into).collect(),
            on: on.into_iter().map(Into::into).collect(),
        }
    }

    pub(crate) fn resolve(
        &self,
        theme: &Theme,
        progress: f32,
        opacity: f32,
        fallback_off: Option<Rgba>,
        fallback_on: Option<Rgba>,
    ) -> Option<Vec<Rgba>> {
        if self.off.is_empty() && self.on.is_empty() {
            return None;
        }
        let resolve = |palette: &[UiEffectColor]| {
            palette
                .iter()
                .map(|color| {
                    let color = color.resolve(theme);
                    color.with_alpha(color.3 * opacity)
                })
                .collect::<Vec<_>>()
        };
        let mut off = resolve(&self.off);
        let mut on = resolve(&self.on);
        if off.is_empty() {
            off = fallback_off.map_or_else(
                || on.iter().map(|color| color.with_alpha(0.0)).collect(),
                |color| vec![color],
            );
        }
        if on.is_empty() {
            on = fallback_on.map_or_else(
                || off.iter().map(|color| color.with_alpha(0.0)).collect(),
                |color| vec![color],
            );
        }
        let count = off.len().max(on.len()).max(2);
        let colors = (0..count)
            .map(|index| {
                let position = index as f32 / (count - 1) as f32;
                sample_switch_palette(&off, position)
                    .mix(sample_switch_palette(&on, position), progress)
            })
            .collect::<Vec<_>>();
        (colors.iter().all(|color| color.is_finite()) && colors.iter().any(|color| color.3 > 0.0))
            .then_some(colors)
    }
}

fn sample_switch_palette(colors: &[Rgba], position: f32) -> Rgba {
    if colors.len() == 1 {
        return colors[0];
    }
    let coordinate = position.clamp(0.0, 1.0) * (colors.len() - 1) as f32;
    let index = (coordinate.floor() as usize).min(colors.len() - 2);
    colors[index].mix(colors[index + 1], coordinate - index as f32)
}

/// An outline painted on a switch track or thumb, following its exact shape.
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchOutline {
    pub colors: SwitchStateColors,
    pub gradient: Option<SwitchGradient>,
    pub width: f32,
}

impl SwitchOutline {
    pub fn new(colors: SwitchStateColors, width: f32) -> Self {
        Self {
            colors,
            gradient: None,
            width,
        }
    }

    pub fn gradient(gradient: SwitchGradient, width: f32) -> Self {
        Self {
            colors: SwitchStateColors::default(),
            gradient: Some(gradient),
            width,
        }
    }
}

/// A glow beneath the switch track, varying with its off/on state.
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchGlow {
    pub colors: SwitchStateColors,
    pub gradient: Option<SwitchGradient>,
    pub blur: f32,
    pub spread: f32,
    pub strength: f32,
}

impl SwitchGlow {
    pub fn new(colors: SwitchStateColors, blur: f32, spread: f32) -> Self {
        Self {
            colors,
            gradient: None,
            blur,
            spread,
            strength: 1.0,
        }
    }

    pub fn gradient(gradient: SwitchGradient, blur: f32, spread: f32) -> Self {
        Self {
            colors: SwitchStateColors::default(),
            gradient: Some(gradient),
            blur,
            spread,
            strength: 1.0,
        }
    }

    pub fn with_strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }
}

/// Optional switch effects; each can be configured independently for off and on.
#[derive(Component, Debug, Clone, Default, PartialEq)]
#[component(summary_tick)]
pub struct SwitchVisuals {
    pub track_gradient: Option<SwitchGradient>,
    pub thumb_gradient: Option<SwitchGradient>,
    pub track_outline: Option<SwitchOutline>,
    pub thumb_outline: Option<SwitchOutline>,
    pub track_glow: Option<SwitchGlow>,
    /// Palette rotation in turns; animate with `switch_gradient_phase_binding`.
    pub gradient_phase: f32,
}

impl SwitchVisuals {
    pub fn with_track_gradient(mut self, gradient: SwitchGradient) -> Self {
        self.track_gradient = Some(gradient);
        self
    }

    pub fn with_thumb_gradient(mut self, gradient: SwitchGradient) -> Self {
        self.thumb_gradient = Some(gradient);
        self
    }

    pub fn with_track_outline(mut self, outline: SwitchOutline) -> Self {
        self.track_outline = Some(outline);
        self
    }

    pub fn with_thumb_outline(mut self, outline: SwitchOutline) -> Self {
        self.thumb_outline = Some(outline);
        self
    }

    pub fn with_track_glow(mut self, glow: SwitchGlow) -> Self {
        self.track_glow = Some(glow);
        self
    }

    pub fn with_gradient_phase(mut self, phase: f32) -> Self {
        self.gradient_phase = phase;
        self
    }
}

/// Bind a `MotionClip` to all gradient palettes on a switch.
pub fn switch_gradient_phase_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        0x4242_5549_0011,
        |world, entity| Some(world.get::<SwitchVisuals>(entity)?.gradient_phase),
        |world: &mut World, entity, phase| {
            if phase.is_finite()
                && let Some(mut visuals) = world.get_mut::<SwitchVisuals>(entity)
            {
                visuals.gradient_phase = phase;
            }
        },
    )
    .dirty_domains([UiDirtyDomain::Paint])
}

/// Bind a `MotionClip` to a multicolor border's rotation.
pub fn border_phase_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        0x4242_5549_0001,
        |world, entity| {
            world
                .get::<UiVisualEffects>(entity)?
                .border
                .as_ref()
                .map(|border| border.phase)
        },
        |world: &mut World, entity, phase| {
            if let Some(mut effects) = world.get_mut::<UiVisualEffects>(entity)
                && let Some(border) = &mut effects.border
            {
                border.phase = phase;
            }
        },
    )
    .dirty_domains([UiDirtyDomain::Paint])
}

/// Bind a `MotionClip` to a border's alpha multiplier.
pub fn border_strength_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        0x4242_5549_0003,
        |world, entity| {
            world
                .get::<UiVisualEffects>(entity)?
                .border
                .as_ref()
                .map(|border| border.strength)
        },
        |world: &mut World, entity, strength| {
            if let Some(mut effects) = world.get_mut::<UiVisualEffects>(entity)
                && let Some(border) = &mut effects.border
            {
                border.strength = strength;
            }
        },
    )
    .dirty_domains([UiDirtyDomain::Paint])
}

/// Bind a `MotionClip` to the edge glow intensity of an existing node.
pub fn edge_glow_strength_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        0x4242_5549_0002,
        |world, entity| {
            world
                .get::<UiVisualEffects>(entity)?
                .edge_glow
                .as_ref()
                .map(|glow| glow.strength)
        },
        |world: &mut World, entity, strength| {
            if let Some(mut effects) = world.get_mut::<UiVisualEffects>(entity)
                && let Some(glow) = &mut effects.edge_glow
            {
                glow.strength = strength;
            }
        },
    )
    .dirty_domains([UiDirtyDomain::Paint])
}

/// Bind a `MotionClip` to a multicolor glow's rotation.
pub fn edge_glow_phase_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        0x4242_5549_0004,
        |world, entity| {
            world
                .get::<UiVisualEffects>(entity)?
                .edge_glow
                .as_ref()
                .map(|glow| glow.phase)
        },
        |world: &mut World, entity, phase| {
            if let Some(mut effects) = world.get_mut::<UiVisualEffects>(entity)
                && let Some(glow) = &mut effects.edge_glow
            {
                glow.phase = phase;
            }
        },
    )
    .dirty_domains([UiDirtyDomain::Paint])
}

#[cfg(test)]
mod switch_gradient_tests {
    use super::*;
    use bbui_style::ThemeKind;

    #[test]
    fn palettes_interpolate_states_and_resolve_theme_tokens() {
        let theme = Theme::new(ThemeKind::Dark);
        let gradient = SwitchGradient::both(
            [Rgba(1.0, 0.0, 0.0, 1.0), Rgba(0.0, 1.0, 0.0, 1.0)],
            [Rgba(0.0, 0.0, 1.0, 1.0), Rgba(1.0, 1.0, 0.0, 1.0)],
        );
        let middle = gradient.resolve(&theme, 0.5, 1.0, None, None).unwrap();
        assert_eq!(middle[0], Rgba(0.5, 0.0, 0.5, 1.0));
        assert_eq!(middle[1], Rgba(0.5, 1.0, 0.0, 1.0));

        let themed =
            SwitchGradient::on([ThemeColorToken::Accent, ThemeColorToken::EditorObjectAccent]);
        let on = themed.resolve(&theme, 1.0, 1.0, None, None).unwrap();
        for (actual, expected) in on.into_iter().zip([
            theme.color(ThemeColorToken::Accent),
            theme.color(ThemeColorToken::EditorObjectAccent),
        ]) {
            assert!((actual.0 - expected.0).abs() < 1e-6);
            assert!((actual.1 - expected.1).abs() < 1e-6);
            assert!((actual.2 - expected.2).abs() < 1e-6);
            assert!((actual.3 - expected.3).abs() < 1e-6);
        }
        let off_color = Rgba(0.2, 0.2, 0.2, 1.0);
        let off = themed
            .resolve(&theme, 0.0, 1.0, Some(off_color), None)
            .unwrap();
        assert_eq!(off, vec![off_color, off_color]);
    }
}

/// Interactive surfaces reveal a themed border while hovered or focused.
/// A featured surface keeps it visible. Neither mode changes the hit box.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(BorderMotion)]
pub struct PlaygroundBorder {
    pub radius: f32,
    pub featured: bool,
}

impl crate::WidgetNode {
    pub fn playground(self, radius: f32) -> Self {
        self.playground_frame(radius, false)
    }
    pub fn featured_playground(self, radius: f32) -> Self {
        self.playground_frame(radius, true)
    }
    fn playground_frame(mut self, radius: f32, featured: bool) -> Self {
        self.visual_effects.get_or_insert_default();
        self.with_component(PlaygroundBorder { radius, featured })
    }
}

#[derive(Component, Default)]
pub(crate) struct BorderMotion {
    pub phase: f32,
    pub opacity: f32,
}

pub(crate) fn advance_borders(
    time: Option<bevy_ecs::prelude::Res<bevy_time::Time>>,
    theme: bevy_ecs::prelude::Res<Theme>,
    reduced: Option<bevy_ecs::prelude::Res<bbui_style::UiReducedMotion>>,
    focus: Option<bevy_ecs::prelude::Res<bbui_core::UiFocus>>,
    mut dirty: bevy_ecs::prelude::ResMut<bbui_core::UiDirty>,
    mut frames: bevy_ecs::prelude::Query<(
        bevy_ecs::entity::Entity,
        &PlaygroundBorder,
        &bbui_layout::UiLayoutResult,
        &mut BorderMotion,
    )>,
    scopes: crate::MotionThemes,
) {
    for (entity, frame, layout, mut state) in &mut frames {
        let theme = scopes.get(entity).unwrap_or(&theme);
        let still =
            reduced.as_ref().is_some_and(|r| r.0) || theme.motion_scale <= 0. || time.is_none();
        let dt =
            time.as_ref().map_or(0., |t| t.delta_secs()) / theme.motion_scale.max(f32::EPSILON);
        let cycle = theme.motion.border_cycle.as_secs_f32();

        let visible = layout
            .clip
            .map_or(Some(layout.rect), |clip| clip.intersection(layout.rect));
        let Some(rect) = visible else { continue };
        let inside = |mut target: Option<bevy_ecs::entity::Entity>| {
            while let Some(e) = target {
                if e == entity {
                    return true;
                }
                target = scopes.parents.get(e).ok().map(|p| p.0);
            }
            false
        };
        let active = frame.featured
            || focus
                .as_ref()
                .and_then(|f| f.state(layout.window))
                .is_some_and(|s| {
                    inside(s.focused)
                        || inside(s.captured)
                        || s.pointer_position.is_some_and(|[x, y]| {
                            x >= rect.x
                                && y >= rect.y
                                && x < rect.x + rect.width
                                && y < rect.y + rect.height
                        })
                });
        let before = (state.phase, state.opacity);
        let fade = theme.motion.fast.as_secs_f32();
        let opacity = if still || frame.featured || fade <= 0. {
            f32::from(active)
        } else {
            (state.opacity + if active { dt / fade } else { -dt / fade }).clamp(0., 1.)
        };
        let phase = if still || cycle <= 0. {
            0.
        } else if opacity > 0. {
            (state.phase + dt / cycle).fract()
        } else {
            state.phase
        };
        if before != (phase, opacity) {
            state.phase = phase;
            state.opacity = opacity;
            dirty.mark(UiDirtyDomain::Paint, entity);
        }
    }
}

#[cfg(test)]
mod border_tests {
    use super::*;
    use bbui_core::{UiDirty, UiFocus, UiParent};
    use bbui_layout::{Rect, UiLayoutResult};
    use bevy_ecs::system::RunSystemOnce;
    #[test]
    fn descendant_focus_activates_border_and_reduced_motion_stops_rotation() {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<UiDirty>();
        world.init_resource::<UiFocus>();
        let mut clock = bevy_time::Time::<()>::default();
        clock.advance_by(Duration::from_millis(100));
        world.insert_resource(clock);
        let window = world.spawn_empty().id();
        let frame = world
            .spawn((
                PlaygroundBorder {
                    radius: 8.,
                    featured: false,
                },
                UiLayoutResult {
                    window,
                    rect: Rect::new(0., 0., 300., 100.),
                    clip: None,
                    z: 1,
                    content_size: [300., 100.],
                    dpi_scale: 1.,
                },
            ))
            .id();
        let child = world.spawn(UiParent(frame)).id();
        world.run_system_once(advance_borders).unwrap();
        assert_eq!(world.get::<BorderMotion>(frame).unwrap().opacity, 0.);
        world.resource_mut::<UiFocus>().state_mut(window).focused = Some(child);
        world.run_system_once(advance_borders).unwrap();
        assert!(world.get::<BorderMotion>(frame).unwrap().phase > 0.);
        world.insert_resource(bbui_style::UiReducedMotion(true));
        world.run_system_once(advance_borders).unwrap();
        let still = world.get::<BorderMotion>(frame).unwrap();
        assert_eq!((still.opacity, still.phase), (1., 0.));
        world.resource_mut::<UiFocus>().state_mut(window).focused = None;
        world.run_system_once(advance_borders).unwrap();
        assert_eq!(world.get::<BorderMotion>(frame).unwrap().opacity, 0.);
    }
}
