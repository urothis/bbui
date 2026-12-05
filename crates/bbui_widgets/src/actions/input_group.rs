use super::*;

pub(super) fn sync_input_group_layout(world: &mut World) {
    let mut query = world.query::<(
        Entity,
        &InputGroup,
        &TextField,
        &TextBuffer,
        Option<&UiChildren>,
    )>();
    let groups: Vec<_> = query
        .iter(world)
        .map(|(entity, group, field, buffer, children)| {
            (
                entity,
                group.clone(),
                field.enabled && !field.read_only && !buffer.is_empty(),
                children.map_or_else(Vec::new, |children| children.0.clone()),
            )
        })
        .collect();
    let theme = world.resource::<Theme>().clone();
    for (entity, group, can_clear, children) in groups {
        let hint_width = group
            .shortcut_hint
            .as_deref()
            .map_or(0.0, |hint| measured_text_width(world, entity, hint, &theme));
        let right_padding = if group.shortcut_hint.is_some() {
            10.0 + hint_width + 24.0
        } else {
            10.0
        };
        if let Some(mut node) = world.get_mut::<UiLayoutNode>(entity)
            && (node.padding.right - right_padding).abs() > 0.01
        {
            node.padding.right = right_padding;
        }
        let trailing = if group.clearable { 24.0 } else { 4.0 };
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
                && visible.0 != (group.clearable && can_clear)
            {
                visible.0 = group.clearable && can_clear;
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
}
