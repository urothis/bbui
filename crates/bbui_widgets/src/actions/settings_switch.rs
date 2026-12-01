use super::*;

#[derive(Component, Debug, Clone, Copy)]
pub(super) struct SettingsSwitchAnimation {
    pub progress: f32,
    from: f32,
    target: f32,
    elapsed: f32,
}

/// Advance the thumb and track together after a switch's checked value changes.
pub(super) fn sync_settings_switch_animations(world: &mut World) {
    let switches: Vec<_> = {
        let mut query = world.query::<(Entity, &Checkbox, &UiRole)>();
        query
            .iter(world)
            .filter(|(_, _, role)| {
                matches!(
                    role.0.as_str(),
                    "settings-switch" | "settings-switch-square"
                )
            })
            .map(|(entity, checkbox, _)| (entity, f32::from(checkbox.is_checked())))
            .collect()
    };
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
        let changed = {
            let Some(mut state) = world.get_mut::<SettingsSwitchAnimation>(entity) else {
                world.entity_mut(entity).insert(SettingsSwitchAnimation {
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
            before != state.progress
        };
        if changed {
            world
                .resource_mut::<UiDirty>()
                .mark(UiDirtyDomain::Paint, entity);
        }
    }
}
