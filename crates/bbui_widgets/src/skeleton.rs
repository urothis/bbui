//! Themed placeholders that keep content geometry stable while data loads.

use std::time::Duration;

use bbui_core::UiChildren;
use bbui_layout::{UiEdges, UiLength};
use bbui_motion::{
    Keyframe, KeyframeTrack, MotionClip, MotionError, MotionHandle, MotionPlayer, MotionPriority,
};
use bbui_style::{
    ThemeColorToken, UiInlineStyle, UiRole, UiStyleProperty, UiStyleValue, style_motion_binding,
};
use bevy_ecs::{entity::Entity, world::World};

use crate::WidgetNode;

#[derive(Debug, Clone, PartialEq)]
pub enum SkeletonShape {
    Rectangle { width: f32, height: f32 },
    Circle { diameter: f32 },
    Text { widths: Vec<f32>, line_height: f32 },
}

/// Presentational placeholder. Use `start_pulse` on the returned node's entity for motion.
#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    pub shape: SkeletonShape,
    pub secondary: bool,
    pub corner_radius: f32,
}

impl Skeleton {
    pub fn rectangle(width: f32, height: f32) -> Self {
        Self {
            shape: SkeletonShape::Rectangle { width, height },
            secondary: false,
            corner_radius: 5.0,
        }
    }

    pub fn circle(diameter: f32) -> Self {
        Self {
            shape: SkeletonShape::Circle { diameter },
            secondary: false,
            corner_radius: diameter.max(0.0) / 2.0,
        }
    }

    pub fn text(widths: impl IntoIterator<Item = f32>) -> Self {
        Self {
            shape: SkeletonShape::Text {
                widths: widths.into_iter().collect(),
                line_height: 12.0,
            },
            secondary: false,
            corner_radius: 5.0,
        }
    }

    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }

    pub fn corners(mut self, radius: f32) -> Self {
        self.corner_radius = radius.max(0.0);
        self
    }

    fn block(&self, width: f32, height: f32, radius: f32) -> WidgetNode {
        let mut style = UiInlineStyle::default();
        style.set_color_token(
            UiStyleProperty::Background,
            if self.secondary {
                ThemeColorToken::DisabledSurface
            } else {
                ThemeColorToken::HoverSurface
            },
        );
        style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
        style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(radius));
        style.set(UiStyleProperty::Opacity, UiStyleValue::Scalar(1.0));
        WidgetNode::column([])
            .with_role("skeleton")
            .with_style(style)
            .with_width(UiLength::Px(width.max(0.0)))
            .with_height(UiLength::Px(height.max(0.0)))
    }

    pub fn view(&self) -> WidgetNode {
        match &self.shape {
            SkeletonShape::Rectangle { width, height } => {
                self.block(*width, *height, self.corner_radius)
            }
            SkeletonShape::Circle { diameter } => {
                self.block(*diameter, *diameter, diameter.max(0.0) / 2.0)
            }
            SkeletonShape::Text {
                widths,
                line_height,
            } => WidgetNode::column(
                widths
                    .iter()
                    .map(|width| self.block(*width, *line_height, self.corner_radius)),
            )
            .with_role("skeleton-text")
            .with_gap(8.0)
            .with_padding(UiEdges::all(0.0)),
        }
    }

    /// A complete two-second pulse. Hosts repeat the returned clip until content arrives.
    /// BBUI's motion player snaps to its final, fully opaque frame under reduced motion.
    pub fn pulse_clip() -> Result<MotionClip, MotionError> {
        let track = KeyframeTrack::new([
            Keyframe::at(Duration::ZERO, UiStyleValue::Scalar(1.0)),
            Keyframe::at(Duration::from_secs(1), UiStyleValue::Scalar(0.48)),
            Keyframe::at(Duration::from_secs(2), UiStyleValue::Scalar(1.0)),
        ])?;
        Ok(MotionClip::new().track(style_motion_binding(UiStyleProperty::Opacity), track))
    }

    /// Repeat the pulse on every painted block below a mounted skeleton view.
    /// Returns handles so the host can cancel them when loading finishes.
    pub fn start_pulse(world: &mut World, root: Entity) -> Result<Vec<MotionHandle>, MotionError> {
        let mut targets = Vec::new();
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            if world
                .get::<UiRole>(entity)
                .is_some_and(|role| role.0 == "skeleton")
            {
                targets.push(entity);
            }
            if let Some(children) = world.get::<UiChildren>(entity) {
                pending.extend(children.0.iter().copied());
            }
        }
        let mut player = world.resource_mut::<MotionPlayer>();
        let mut handles = Vec::with_capacity(targets.len());
        for entity in targets {
            if let Some(handle) = player.play(entity, Self::pulse_clip()?, MotionPriority::Explicit)
            {
                player.set_repeats(handle, None);
                handles.push(handle);
            }
        }
        Ok(handles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_pulse_starts_on_every_painted_block() {
        let mut world = World::new();
        world.insert_resource(MotionPlayer::default());
        let first = world.spawn(UiRole::new("skeleton")).id();
        let second = world.spawn(UiRole::new("skeleton")).id();
        let root = world
            .spawn((
                UiRole::new("skeleton-text"),
                UiChildren(vec![first, second]),
            ))
            .id();
        assert_eq!(Skeleton::start_pulse(&mut world, root).unwrap().len(), 2);
    }
}
