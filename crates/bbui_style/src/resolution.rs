use super::*;

/// Resolve theme defaults, matching rules, inherited text values, and inline
/// values. Layout declarations are applied before the following layout phase.
pub fn resolve_ui_styles(world: &mut World) {
    world.init_resource::<UiDirty>();
    world.init_resource::<UiStyleResolutionCache>();
    world.init_resource::<UiThemeScopeChangeCache>();
    world.init_resource::<UiStyleCollectorCursor>();
    world.init_resource::<UiStyleResourceCursor>();
    world.init_resource::<Theme>();
    world.init_resource::<UiStyleSheet>();
    world.init_resource::<UiReducedMotion>();
    collect_style_component_changes_gated(world);
    if world
        .run_system_cached(collect_style_resource_changes)
        .is_err()
    {
        world
            .resource_mut::<UiDirty>()
            .mark_all(UiDirtyDomain::Style);
    }
    resolve_ui_styles_dirty(world);
}

pub(super) fn resolve_ui_styles_pass(world: &mut World, dirty: Option<UiDirtyBatch>) {
    let global_theme = world.get_resource::<Theme>().cloned().unwrap_or_default();
    let sheet = world
        .get_resource::<UiStyleSheet>()
        .cloned()
        .unwrap_or_default();
    let local = std::mem::take(
        &mut world
            .resource_mut::<UiStyleResolutionCache>()
            .local_focus_changes,
    );
    let mut nodes: Vec<Entity> = if let Some(batch) = dirty.filter(|batch| !batch.all) {
        let mut seen = std::collections::HashSet::new();
        let mut pending: Vec<_> = batch.entities.into_iter().collect();
        while let Some(entity) = pending.pop() {
            if !seen.insert(entity) {
                continue;
            }
            if let Some(children) = world.get::<UiChildren>(entity) {
                pending.extend(children.0.iter().copied());
            }
        }
        // Expand ordinary edits first. A simultaneous focus change must never
        // prevent an edited parent from invalidating its descendants.
        seen.extend(local);
        seen.into_iter()
            .filter(|entity| world.get::<UiNode>(*entity).is_some())
            .collect()
    } else {
        let mut query = world.query_filtered::<Entity, With<UiNode>>();
        query.iter(world).collect()
    };
    nodes.sort_by_cached_key(|entity| {
        (
            hierarchy_depth(world, *entity),
            hierarchy_order(world, *entity),
        )
    });

    for entity in nodes {
        let scoped_theme = theme_override_for_entity(world, entity).cloned();
        let theme = scoped_theme.as_ref().unwrap_or(&global_theme);
        let base_layout = capture_base_layout_node(world, entity);
        let mut target = cascade(world, entity, theme, &sheet, |_, _| {});
        add_base_layout_values(&mut target, base_layout);
        if world
            .get::<UiTargetStyle>(entity)
            .is_none_or(|old| old.0 != target)
        {
            world
                .entity_mut(entity)
                .insert(UiTargetStyle(target.clone()));
        }

        let default_current = UiComputedStyle::default();
        let current = world
            .get::<UiComputedStyle>(entity)
            .unwrap_or(&default_current);
        let animations = world
            .get::<UiAutoAnimations>(entity)
            .cloned()
            .unwrap_or_default();
        let reduced_motion = world
            .get_resource::<UiReducedMotion>()
            .is_some_and(|setting| setting.0)
            || !world.contains_resource::<Time>()
            || nonnegative(theme.motion_scale) == 0.0;
        let current = current.clone();
        let resolved = resolve_animated_style(
            world,
            entity,
            &current,
            &target,
            &animations,
            reduced_motion,
        );
        let changed = current != resolved;
        if changed {
            apply_box_shadow_style(world, entity, &resolved, theme);
            world.entity_mut(entity).insert(resolved.clone());
        }
        apply_layout_style(world, entity, &resolved);
    }

    let mut cache = world.resource_mut::<UiStyleResolutionCache>();
    cache.resolved_passes = cache.resolved_passes.saturating_add(1);
    let settled_tick = world.read_change_tick();
    if let Some(mut cursor) = world.get_resource_mut::<UiStyleCollectorCursor>() {
        cursor.0 = settled_tick;
        // Direct edits after this pass must be newer than its own outputs.
        world.increment_change_tick();
    }
}

fn cascade(
    world: &World,
    entity: Entity,
    theme: &Theme,
    sheet: &UiStyleSheet,
    mut record: impl FnMut(UiStyleProperty, StyleOrigin),
) -> UiComputedStyle {
    let role = world.get::<UiRole>(entity);
    let classes = world.get::<UiClasses>(entity);
    let mut state = world
        .get::<UiStyleState>(entity)
        .copied()
        .unwrap_or_default();
    if world
        .get::<UiEnabled>(entity)
        .is_some_and(|enabled| !enabled.0)
    {
        state = state.union(UiStyleState::DISABLED);
    }
    if let Some(focus) = world.get_resource::<UiFocus>() {
        for window_state in focus.windows.values() {
            if window_state.hovered == Some(entity) {
                state = state.union(UiStyleState::HOVERED);
            }
            if window_state.captured == Some(entity) {
                state = state.union(UiStyleState::PRESSED);
            }
            if window_state.focused == Some(entity) {
                state = state.union(UiStyleState::FOCUSED);
            }
        }
    }
    let default_inline = UiInlineStyle::default();
    let inline = world
        .get::<UiInlineStyle>(entity)
        .unwrap_or(&default_inline);
    let parent_style = if world
        .get::<UiThemeScope>(entity)
        .is_some_and(|scope| scope.semantic().is_some())
    {
        None
    } else {
        world.get::<UiParent>(entity).and_then(|parent| {
            world
                .get::<UiTargetStyle>(parent.0)
                .map(|style| &style.0)
                .or_else(|| world.get::<UiComputedStyle>(parent.0))
        })
    };
    let mut target = resolve::resolve_traced(
        theme,
        sheet,
        role,
        classes,
        state,
        parent_style,
        inline,
        &mut record,
    );
    if let Some(styles) = world.get::<UiStateStyles>(entity) {
        for (required, values) in &styles.0 {
            if state.contains(*required) {
                target.properties.extend(values.0.iter().map(|(k, v)| {
                    record(*k, StyleOrigin::Variant);
                    (*k, resolve::resolve_theme_color_token(theme, v.clone()))
                }));
            }
        }
    }
    target
}

/// Replay the same cascade only for a requested node, without recording every node each frame.
pub fn style_origins(world: &World, entity: Entity) -> HashMap<UiStyleProperty, StyleOrigin> {
    let mut origins = HashMap::new();
    if world.contains_resource::<Theme>()
        && let Some(sheet) = world.get_resource::<UiStyleSheet>()
    {
        cascade(
            world,
            entity,
            theme_for_entity(world, entity),
            sheet,
            |key, source| {
                origins.insert(key, source);
            },
        );
    }
    if let Some(computed) = world.get::<UiComputedStyle>(entity) {
        for k in computed.properties.keys() {
            origins.entry(*k).or_insert(StyleOrigin::Layout);
        }
    }
    origins
}
