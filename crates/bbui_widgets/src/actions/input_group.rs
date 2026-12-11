use super::*;
use bevy_ecs::query::QueryState;

#[derive(Resource, Default)]
struct InputGroupSyncCache {
    theme_tick: Option<u32>,
    all: Option<QueryState<Entity, InputGroupFilter>>,
    dirty: Option<QueryState<Entity, InputGroupDirtyFilter>>,
}

type InputGroupFilter = (With<InputGroup>, With<TextField>, With<TextBuffer>);
type InputGroupDirtyFilter = (
    With<InputGroup>,
    With<TextField>,
    With<TextBuffer>,
    Or<(
        Changed<InputGroup>,
        Changed<TextField>,
        Changed<TextBuffer>,
        Changed<UiChildren>,
        Changed<UiLayoutNode>,
        Changed<UiTextLayout>,
    )>,
);

fn dirty_input_groups(world: &mut World) -> Vec<Entity> {
    world.init_resource::<InputGroupSyncCache>();
    if world.resource::<InputGroupSyncCache>().all.is_none() {
        let all = world.query_filtered::<Entity, InputGroupFilter>();
        let dirty = world.query_filtered::<Entity, InputGroupDirtyFilter>();
        let mut cache = world.resource_mut::<InputGroupSyncCache>();
        cache.all = Some(all);
        cache.dirty = Some(dirty);
    }
    let theme_tick = world
        .get_resource_change_ticks::<Theme>()
        .map(|ticks| ticks.changed.get());
    let theme_changed = world.resource::<InputGroupSyncCache>().theme_tick != theme_tick;
    if theme_changed {
        world.resource_mut::<InputGroupSyncCache>().theme_tick = theme_tick;
    }
    world.resource_scope(|world, mut cache: Mut<InputGroupSyncCache>| {
        if theme_changed {
            cache
                .all
                .as_mut()
                .map_or_else(Vec::new, |query| query.iter(world).collect())
        } else {
            cache
                .dirty
                .as_mut()
                .map_or_else(Vec::new, |query| query.iter(world).collect())
        }
    })
}

pub(super) fn sync_input_group_layout(world: &mut World) {
    let targets = dirty_input_groups(world);
    if targets.is_empty() {
        return;
    }
    let theme = world.resource::<Theme>().clone();
    for entity in targets {
        let Some((hint, clearable, clear_label, can_clear, children)) = world
            .get::<InputGroup>(entity)
            .zip(world.get::<TextField>(entity))
            .zip(world.get::<TextBuffer>(entity))
            .map(|((group, field), buffer)| {
                (
                    group.shortcut_hint.clone(),
                    group.clearable,
                    group.clear_label.is_some(),
                    field.enabled && !field.read_only && !buffer.is_empty(),
                    world
                        .get::<UiChildren>(entity)
                        .map(|children| children.0.clone())
                        .unwrap_or_default(),
                )
            })
        else {
            continue;
        };
        let hint_width = hint
            .as_deref()
            .map_or(0.0, |hint| measured_text_width(world, entity, hint, &theme));
        let right_padding = if hint.is_some() {
            10.0 + hint_width + 24.0
        } else {
            10.0
        };
        if let Some(mut node) = world.get_mut::<UiLayoutNode>(entity)
            && (node.padding.right - right_padding).abs() > 0.01
        {
            node.padding.right = right_padding;
        }
        let trailing = if clearable {
            if clear_label { 44.0 } else { 24.0 }
        } else {
            4.0
        };
        if let Some(mut layout) = world.get_mut::<UiTextLayout>(entity)
            && layout.trailing_inset != Some(trailing)
        {
            layout.trailing_inset = Some(trailing);
        }
        for child in children {
            if !world
                .get::<UiRole>(child)
                .is_some_and(|role| role.0 == "input-group-clear")
            {
                continue;
            }
            if let Some(mut visible) = world.get_mut::<UiVisible>(child)
                && visible.0 != (clearable && can_clear)
            {
                visible.0 = clearable && can_clear;
            }
        }
    }
}

pub(super) fn clear_input_group(
    world: &mut World,
    target: Entity,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    if !world
        .get::<UiRole>(target)
        .is_some_and(|role| role.0 == "input-group-clear")
    {
        return false;
    }
    let Some(owner) = world.get::<UiParent>(target).map(|parent| parent.0) else {
        return true;
    };
    if !world
        .get::<TextField>(owner)
        .is_some_and(|field| field.enabled && !field.read_only)
    {
        return true;
    }
    if let Some(mut buffer) = world.get_mut::<TextBuffer>(owner)
        && !buffer.is_empty()
    {
        buffer.select_all();
        buffer.insert_text("");
        emitted.push(WidgetEvent::TextChanged {
            target: owner,
            text: String::new(),
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_control_is_a_separate_action_and_reserves_text_space() {
        let mut world = World::new();
        world.insert_resource(Theme::default());
        let owner = world
            .spawn((
                InputGroup::search().with_shortcut("Ctrl+K"),
                TextField::new("query"),
                TextBuffer::new("query"),
                UiTextLayout::text_field(""),
                UiLayoutNode::row(0.0),
            ))
            .id();
        let clear = world
            .spawn((
                UiRole::new("input-group-clear"),
                UiParent(owner),
                UiVisible(true),
                Button::new("Clear text"),
            ))
            .id();
        world.entity_mut(owner).insert(UiChildren(vec![clear]));
        sync_input_group_layout(&mut world);
        assert!(world.get::<UiLayoutNode>(owner).unwrap().padding.right > 34.0);
        assert_eq!(
            world.get::<UiTextLayout>(owner).unwrap().right_inset(),
            24.0
        );
        let mut events = Vec::new();
        activate_target(&mut world, clear, 1, &mut events);
        assert!(world.get::<TextBuffer>(owner).unwrap().is_empty());
        assert!(matches!(
            events.as_slice(),
            [WidgetEvent::TextChanged { target, text }] if *target == owner && text.is_empty()
        ));
        sync_input_group_layout(&mut world);
        assert!(!world.get::<UiVisible>(clear).unwrap().0);
    }

    #[test]
    fn clear_label_reserves_room_for_text_and_keeps_clear_action() {
        let mut world = World::new();
        world.insert_resource(Theme::default());
        let owner = world
            .spawn((
                InputGroup::search().with_clear_label("CLR"),
                TextField::new("query"),
                TextBuffer::new("query"),
                UiTextLayout::text_field(""),
                UiLayoutNode::row(0.0),
            ))
            .id();
        let clear = world
            .spawn((
                UiRole::new("input-group-clear"),
                UiParent(owner),
                UiVisible(true),
                Button::new("CLR"),
            ))
            .id();
        world.entity_mut(owner).insert(UiChildren(vec![clear]));
        sync_input_group_layout(&mut world);
        assert_eq!(
            world.get::<UiTextLayout>(owner).unwrap().right_inset(),
            44.0
        );
        let mut events = Vec::new();
        activate_target(&mut world, clear, 1, &mut events);
        assert!(world.get::<TextBuffer>(owner).unwrap().is_empty());
        assert!(
            matches!(events.as_slice(), [WidgetEvent::TextChanged { target, .. }] if *target == owner)
        );
    }

    #[test]
    fn idle_input_group_has_no_sync_work() {
        let mut world = World::new();
        world.insert_resource(Theme::default());
        let owner = world
            .spawn((
                InputGroup::search().with_shortcut("Ctrl+K"),
                TextField::new("query"),
                TextBuffer::new("query"),
                UiTextLayout::text_field(""),
                UiLayoutNode::row(0.0),
            ))
            .id();
        sync_input_group_layout(&mut world);
        world.clear_trackers();
        assert!(dirty_input_groups(&mut world).is_empty());
        world
            .get_mut::<TextBuffer>(owner)
            .unwrap()
            .insert_text("more");
        assert_eq!(dirty_input_groups(&mut world), vec![owner]);
        world.clear_trackers();
        world.resource_mut::<Theme>().font_size += 1.0;
        assert_eq!(dirty_input_groups(&mut world), vec![owner]);
    }
}
