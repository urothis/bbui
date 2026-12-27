//! Project map anchors during `Update`, before Bevy refreshes `Camera::computed`.
use bevy::prelude::{Mat4, Projection, Transform, Vec2, Vec3};

pub(crate) struct TopoProjector {
    clip_from_world: Mat4,
    size: Vec2,
}

impl TopoProjector {
    pub(crate) fn new(projection: &Projection, camera: &Transform, size: Vec2) -> Option<Self> {
        if !size.is_finite() || size.min_element() <= 0.0 {
            return None;
        }
        // Bevy updates the projection and Camera::computed in PostUpdate. A map
        // repaint and pointer event can happen earlier in the same frame.
        let mut projection = projection.clone();
        projection.update(size.x, size.y);
        Some(Self {
            clip_from_world: projection.get_clip_from_view() * camera.to_matrix().inverse(),
            size,
        })
    }

    pub(crate) fn project(&self, point: Vec3) -> Option<Vec2> {
        let clip = self.clip_from_world * point.extend(1.0);
        if !clip.is_finite() || clip.w <= 0.0 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if !(0.0..=1.0).contains(&ndc.z) {
            return None;
        }
        Some(Vec2::new(
            (ndc.x + 1.0) * 0.5 * self.size.x,
            (1.0 - ndc.y) * 0.5 * self.size.y,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_center_before_bevy_camera_update() {
        let camera = Transform::from_xyz(0.0, 4.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y);
        let projector =
            TopoProjector::new(&Projection::default(), &camera, Vec2::new(400.0, 300.0)).unwrap();
        let point = projector.project(Vec3::ZERO).unwrap();
        assert!((point - Vec2::new(200.0, 150.0)).length() < 0.01);
        assert!(projector.project(Vec3::new(0.0, 4.0, 20.0)).is_none());
    }
}
