use super::*;

/// Reuse settled geometry when the only input change is one scroll offset.
/// Content sizes and relative positions are unchanged; only descendant
/// positions and clips move. A missing cached result falls back to layout.
pub(super) fn translate_scroll_only(world: &mut World, change: &LayoutInputChange) -> bool {
    let (Some(previous), Some(current)) = (&change.previous, &change.current) else {
        return false;
    };
    let (Some(before), Some(mut after)) = (previous.scroll, current.scroll) else {
        return false;
    };
    let mut old_inputs = previous.clone();
    let mut new_inputs = current.clone();
    old_inputs.scroll = None;
    new_inputs.scroll = None;
    if old_inputs != new_inputs {
        return false;
    }
    let cache = world.resource::<UiLayoutCache>();
    let Some(roots) = cache.entity_roots.get(&change.entity) else {
        return false;
    };
    if roots.len() != 1
        || roots.iter().any(|root| {
            cache
                .root_issues
                .get(root)
                .is_some_and(|issues| !issues.is_empty())
        })
    {
        return false;
    }
    let Some(scroll_layout) = world.get::<UiLayoutResult>(change.entity).copied() else {
        return false;
    };
    let requested = after;
    after.clamp_to(
        scroll_layout.content_size,
        [scroll_layout.rect.width, scroll_layout.rect.height],
    );
    let delta = [
        after.offset[0] - before.offset[0],
        after.offset[1] - before.offset[1],
    ];
    if delta == [0.0, 0.0] {
        commit_clamped_offset(world, change.entity, requested, after);
        let mut stats = world.resource_mut::<UiLayoutStats>();
        stats.roots_processed = 0;
        stats.nodes_processed = 0;
        stats.scroll_translated_nodes = 0;
        stats.frames += 1;
        stats.idle_frames += 1;
        return true;
    }
    let scroll_style = world
        .get::<UiLayoutNode>(change.entity)
        .copied()
        .unwrap_or_default()
        .sanitized();
    let own_clip = Some(scroll_layout.clip.map_or(scroll_layout.rect, |parent| {
        parent
            .intersection(scroll_layout.rect)
            .unwrap_or(Rect::ZERO)
    }));
    let mut stack = Vec::new();
    if scroll_style.mode != UiLayoutMode::Leaf
        && let Some(children) = world.get::<UiChildren>(change.entity)
    {
        stack.extend(
            children
                .0
                .iter()
                .rev()
                .copied()
                .map(|entity| (entity, own_clip)),
        );
    }
    let mut visited = HashSet::new();
    let mut updates = Vec::new();
    while let Some((entity, inherited_clip)) = stack.pop() {
        if world
            .get::<UiVisible>(entity)
            .is_some_and(|visible| !visible.0)
        {
            continue;
        }
        if !visited.insert(entity) || world.get::<UiNode>(entity).is_none() {
            return false;
        }
        let (Some(mut layout), Some(mut hit)) = (
            world.get::<UiLayoutResult>(entity).copied(),
            world.get::<UiHitBox>(entity).copied(),
        ) else {
            return false;
        };
        layout.rect.x -= delta[0];
        layout.rect.y -= delta[1];
        layout.clip = inherited_clip;
        hit.rect = layout.rect;
        hit.clip = inherited_clip;
        updates.push((entity, layout, hit));

        let style = world
            .get::<UiLayoutNode>(entity)
            .copied()
            .unwrap_or_default()
            .sanitized();
        if style.mode != UiLayoutMode::Leaf
            && let Some(children) = world.get::<UiChildren>(entity)
        {
            let child_clip = if style.clip_contents || world.get::<UiScroll>(entity).is_some() {
                Some(inherited_clip.map_or(layout.rect, |parent| {
                    parent.intersection(layout.rect).unwrap_or(Rect::ZERO)
                }))
            } else {
                inherited_clip
            };
            stack.extend(
                children
                    .0
                    .iter()
                    .rev()
                    .copied()
                    .map(|child| (child, child_clip)),
            );
        }
    }
    commit_clamped_offset(world, change.entity, requested, after);
    for (entity, layout, hit) in &updates {
        let mut entry = world.entity_mut(*entity);
        entry.insert((*layout, *hit));
    }
    let mut stats = world.resource_mut::<UiLayoutStats>();
    stats.roots_processed = 1;
    stats.nodes_processed = 0;
    stats.scroll_translated_nodes = updates.len();
    stats.frames += 1;
    stats.total_roots_processed += 1;
    true
}

fn commit_clamped_offset(
    world: &mut World,
    entity: Entity,
    requested: UiScroll,
    clamped: UiScroll,
) {
    if requested == clamped {
        return;
    }
    world.entity_mut(entity).insert(clamped);
    let snapshot = layout_inputs(world, entity);
    world
        .resource_mut::<UiLayoutCache>()
        .input_snapshots
        .insert(entity, snapshot);
}
