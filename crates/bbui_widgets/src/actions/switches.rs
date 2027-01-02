use super::*;

#[derive(Component, Debug, Clone, Copy)]
pub(super) struct SwitchAnimation {
    pub progress: f32,
    from: f32,
    target: f32,
    elapsed: f32,
}

#[derive(Component)]
pub(super) struct SwitchAnimating;

type ChangedSwitchFilter = (
    With<Checkbox>,
    Or<(Changed<Checkbox>, Changed<UiRole>, With<SwitchAnimating>)>,
);

fn changed_switch_entities(changed: Query<Entity, ChangedSwitchFilter>) -> Vec<Entity> {
    changed.iter().collect()
}

pub(super) fn switch_work_items(world: &mut World) -> Vec<(Entity, f32, Option<SwitchMotion>)> {
    let Ok(targets) = world.run_system_cached(changed_switch_entities) else {
        return Vec::new();
    };
    targets
        .into_iter()
        .filter_map(|entity| {
            let role = world.get::<UiRole>(entity).map(|role| role.0.as_str());
            if !role.is_some_and(|role| switch_role_shape(role).is_some()) {
                world.entity_mut(entity).remove::<SwitchAnimating>();
                return None;
            }
            let motion = role.and_then(|role| {
                world
                    .get_resource::<SwitchRoleRegistry>()
                    .and_then(|registry| registry.get(role))
            });
            world.get::<Checkbox>(entity).map(|checkbox| {
                (
                    entity,
                    f32::from(checkbox.is_checked()),
                    world.get::<SwitchMotion>(entity).copied().or(motion),
                )
            })
        })
        .collect()
}

/// Advance the thumb and track together after a switch's checked value changes.
pub(super) fn sync_switch_animations(world: &mut World) {
    let switches = switch_work_items(world);
    if switches.is_empty() {
        return;
    }
    let theme = world.get_resource::<Theme>().cloned().unwrap_or_default();

    let reduced_motion = world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|reduced| reduced.0);
    let delta = world
        .get_resource::<bevy_time::Time>()
        .map(bevy_time::Time::delta_secs)
        .unwrap_or(1.0 / 60.0);
    for (entity, target, motion) in switches {
        let theme = bbui_style::theme_override_for_entity(world, entity).unwrap_or(&theme);
        let spec = theme.motion.switch;
        let duration = motion
            .map_or(spec.duration, |motion| motion.duration)
            .as_secs_f32()
            * theme.motion_scale;
        let curve = motion.map_or(spec.curve, |motion| motion.curve);
        let snap = duration <= 0.0 || reduced_motion;
        let (changed, animating) = {
            let Some(mut state) = world.get_mut::<SwitchAnimation>(entity) else {
                world.entity_mut(entity).insert(SwitchAnimation {
                    progress: target,
                    from: target,
                    target,
                    elapsed: 0.0,
                });
                continue;
            };
            let before = state.progress;
            if state.target != target {
                state.from = state.progress;
                state.target = target;
                state.elapsed = 0.0;
            }
            if snap {
                state.progress = target;
            } else if state.progress != target {
                state.elapsed += delta;
                let fraction = (state.elapsed / duration).clamp(0.0, 1.0);
                state.progress = state.from + (target - state.from) * curve.sample(fraction);
            }
            (before != state.progress, state.progress != target)
        };
        if animating {
            if world.get::<SwitchAnimating>(entity).is_none() {
                world.entity_mut(entity).insert(SwitchAnimating);
            }
        } else if world.get::<SwitchAnimating>(entity).is_some() {
            world.entity_mut(entity).remove::<SwitchAnimating>();
        }
        if changed {
            world
                .resource_mut::<UiDirty>()
                .mark(UiDirtyDomain::Paint, entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SwitchMotion;
    use std::time::Duration;

    #[test]
    fn source_motion_override_finishes_in_120_ms_and_idle_switches_do_no_work() {
        assert_eq!(
            switch_role_shape("switch-row-square/eva"),
            Some((true, true))
        );
        assert_eq!(
            switch_role_shape("switch-square/lcars"),
            Some((false, true))
        );
        assert_eq!(switch_role_shape("unknown/eva"), None);
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<UiDirty>();
        world.init_resource::<SwitchRoleRegistry>();
        world.insert_resource(bevy_time::Time::<()>::default());
        let motion = SwitchMotion::new(
            Duration::from_millis(120),
            bbui_motion::MotionCurve::cubic_bezier(0.23, 1.0, 0.32, 1.0).unwrap(),
        );
        world
            .resource_mut::<SwitchRoleRegistry>()
            .register("switch/source", motion);
        let entity = world
            .spawn((
                Checkbox::new("POWER", false),
                UiRole("switch/source".into()),
            ))
            .id();
        sync_switch_animations(&mut world);
        assert_eq!(world.get::<SwitchAnimation>(entity).unwrap().progress, 0.0);
        assert!(world.get::<SwitchAnimating>(entity).is_none());
        assert!(world.get_mut::<Checkbox>(entity).unwrap().toggle());
        world
            .resource_mut::<bevy_time::Time>()
            .advance_by(Duration::from_millis(60));
        sync_switch_animations(&mut world);
        let halfway = world.get::<SwitchAnimation>(entity).unwrap().progress;
        assert!(halfway > 0.5 && halfway < 1.0);
        assert!(world.get::<SwitchAnimating>(entity).is_some());
        world
            .resource_mut::<bevy_time::Time>()
            .advance_by(Duration::from_millis(60));
        sync_switch_animations(&mut world);
        assert_eq!(world.get::<SwitchAnimation>(entity).unwrap().progress, 1.0);
        assert!(world.get::<SwitchAnimating>(entity).is_none());
        assert!(switch_work_items(&mut world).is_empty());
        world.entity_mut(entity).insert(SwitchMotion::new(
            Duration::from_millis(240),
            bbui_motion::MotionCurve::Linear,
        ));
        assert!(world.get_mut::<Checkbox>(entity).unwrap().toggle());
        world
            .resource_mut::<bevy_time::Time>()
            .advance_by(Duration::from_millis(60));
        sync_switch_animations(&mut world);
        let overridden = world.get::<SwitchAnimation>(entity).unwrap().progress;
        assert!((overridden - 0.75).abs() < 0.001);
    }
}
