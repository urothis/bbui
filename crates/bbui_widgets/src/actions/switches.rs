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

pub(super) fn switch_work_items(world: &mut World) -> Vec<(Entity, f32)> {
    let Ok(targets) = world.run_system_cached(changed_switch_entities) else {
        return Vec::new();
    };
    targets
        .into_iter()
        .filter_map(|entity| {
            let is_switch = world.get::<UiRole>(entity).is_some_and(|role| {
                matches!(
                    role.0.as_str(),
                    "switch" | "switch-square" | "switch-row" | "switch-row-square"
                )
            });
            if !is_switch {
                world.entity_mut(entity).remove::<SwitchAnimating>();
                return None;
            }
            world
                .get::<Checkbox>(entity)
                .map(|checkbox| (entity, f32::from(checkbox.is_checked())))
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
    let spec = theme.motion.animation(ThemeMotionToken::Standard);
    let duration = spec.duration.as_secs_f32() * theme.motion_scale;
    let snap = duration <= 0.0
        || world
            .get_resource::<bbui_style::UiReducedMotion>()
            .is_some_and(|reduced| reduced.0);
    let delta = world
        .get_resource::<bevy_time::Time>()
        .map(bevy_time::Time::delta_secs)
        .unwrap_or(1.0 / 60.0);
    for (entity, target) in switches {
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
                state.progress = state.from + (target - state.from) * spec.curve.sample(fraction);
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
