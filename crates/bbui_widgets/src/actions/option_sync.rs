use super::*;
use bevy_ecs::query::QueryState;

type OptionLayoutOwners = Or<(With<Dropdown>, With<RadioGroup>, With<ChoiceTabs>)>;

#[derive(Resource, Default)]
pub(super) struct OptionSyncGate {
    components: Vec<ComponentId>,
    layout_changes: Option<QueryState<Entity, OptionLayoutOwners>>,
    role_owners: Option<QueryState<Entity, OptionLayoutOwners>>,
    last: Tick,
    initialized: bool,
    pub(super) removed: bool,
    pub(super) scans: u64,
}

fn option_views_need_scan(world: &mut World) -> bool {
    world.init_resource::<OptionSyncGate>();
    let changed = world.resource_scope(|world, mut gate: Mut<OptionSyncGate>| {
        if !gate.initialized {
            gate.components = vec![
                world.register_component::<Dropdown>(),
                world.register_component::<RadioGroup>(),
                world.register_component::<ChoiceTabs>(),
                world.register_component::<UiLayoutRoot>(),
                world.register_component::<DropdownPopupState>(),
                world.register_component::<UiEnabled>(),
                world.register_component::<UiVisible>(),
                world.register_component::<UiParent>(),
                world.register_component::<UiComputedStyle>(),
                world.register_component::<UiTextLayout>(),
                world.register_component::<UiFontFace>(),
            ];
            gate.layout_changes = Some(world.query_filtered::<Entity, OptionLayoutOwners>());
            gate.role_owners = Some(world.query_filtered::<Entity, OptionLayoutOwners>());
            gate.initialized = true;
            gate.removed = false;
            gate.last = world.read_change_tick();
            return true;
        }
        let now = world.read_change_tick();
        let removed_owner = {
            // Root and ancestor removals can change visibility or placement;
            // other removals matter only for a mounted option owner.
            let cache = world.resource::<WidgetControlOptionItems>();
            let global_removals = [
                world.components().component_id::<UiLayoutRoot>(),
                world.components().component_id::<UiParent>(),
                world.components().component_id::<UiVisible>(),
            ];
            gate.components.iter().any(|component| {
                if global_removals.contains(&Some(*component)) {
                    world.removed_with_id(*component).next().is_some()
                } else {
                    world.removed_with_id(*component).any(|entity| {
                        cache.dropdown_stamps.contains_key(&entity)
                            || cache.radio_stamps.contains_key(&entity)
                            || cache.choice_tab_stamps.contains_key(&entity)
                    })
                }
            })
        };
        let removed = std::mem::take(&mut gate.removed);
        let last = gate.last;
        let layout_changed = gate
            .layout_changes
            .as_mut()
            .is_some_and(|query| widget_owner_layout_changed(world, query, last));
        let role_changed = world
            .components()
            .component_id::<UiRole>()
            .is_some_and(|id| ui_components_changed_since(world, &[id], last))
            && gate.role_owners.as_mut().is_some_and(|owners| {
                owners.iter(world).any(|entity| {
                    world
                        .get_entity(entity)
                        .ok()
                        .and_then(|entry| entry.get_change_ticks::<UiRole>())
                        .is_some_and(|ticks| ticks.changed.is_newer_than(last, now))
                })
            });
        let changed = ui_components_changed_since(world, &gate.components, gate.last)
            || layout_changed
            || role_changed
            || removed_owner
            || removed
            || world
                .get_resource_change_ticks::<Theme>()
                .is_some_and(|ticks| ticks.is_changed(gate.last, now));
        gate.last = now;
        changed
    });
    let needs_scan = changed;
    if needs_scan {
        world.resource_mut::<OptionSyncGate>().scans += 1;
    }
    world.increment_change_tick();
    needs_scan
}

fn option_owner_ancestors(world: &World, items: &WidgetControlOptionItems) -> HashSet<Entity> {
    let mut ancestors = HashSet::new();
    for owner in items
        .dropdown_stamps
        .keys()
        .chain(items.radio_stamps.keys())
        .chain(items.choice_tab_stamps.keys())
    {
        let mut current = Some(*owner);
        while let Some(entity) = current {
            if !ancestors.insert(entity) {
                break;
            }
            current = world.get::<UiParent>(entity).map(|parent| parent.0);
        }
    }
    ancestors
}

/// Materialize stable option rows for dropdowns, radio groups, and choice tabs.
pub fn sync_control_option_views(world: &mut World) {
    world.init_resource::<WidgetControlOptionItems>();
    if !option_views_need_scan(world) {
        return;
    }
    let (row_height, popup_margin, control_height) = world.get_resource::<Theme>().map_or_else(
        || {
            let theme = Theme::default();
            (
                theme.spacing.menu.item_height.max(1.0),
                theme.spacing.menu.popup_padding.max(0.0),
                theme.control_height.max(1.0),
            )
        },
        |theme| {
            (
                theme.spacing.menu.item_height.max(1.0),
                theme.spacing.menu.popup_padding.max(0.0),
                theme.control_height.max(1.0),
            )
        },
    );
    let theme_changed = world
        .get_resource_change_ticks::<Theme>()
        .map(|ticks| ticks.changed.get());
    let mut root_query = world.query::<(Entity, &UiLayoutRoot)>();
    let mut viewports = HashMap::new();
    for (root_entity, root) in root_query.iter(world) {
        viewports.entry(root.window).or_insert((
            root.viewport,
            entity_component_changed_tick::<UiLayoutRoot>(world, root_entity),
        ));
    }

    let mut dropdown_query = world.query::<(Entity, &Dropdown, &UiLayoutResult)>();
    let mut dropdown_views = Vec::new();
    for (owner, dropdown, layout) in dropdown_query.iter(world) {
        let (viewport, viewport_changed) = viewports.get(&layout.window).copied().unwrap_or((
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0,
            },
            None,
        ));
        let Some(stamp) = control_option_stamp::<Dropdown>(
            world,
            owner,
            0,
            viewport,
            viewport_changed,
            theme_changed,
        ) else {
            continue;
        };
        let dirty = world
            .resource::<WidgetControlOptionItems>()
            .dropdown_stamps
            .get(&owner)
            != Some(&stamp);
        if dirty {
            dropdown_views.push((
                owner,
                dropdown.clone(),
                *layout,
                world
                    .get::<UiEnabled>(owner)
                    .is_none_or(|enabled| enabled.0),
                is_visible(world, owner),
                viewport,
                viewport_changed,
            ));
        }
    }
    let mut radio_query = world.query::<(Entity, &RadioGroup, &UiLayoutResult)>();
    let mut radio_views = Vec::new();
    for (owner, group, layout) in radio_query.iter(world) {
        let (viewport, viewport_changed) = viewports.get(&layout.window).copied().unwrap_or((
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0,
            },
            None,
        ));
        let Some(stamp) = control_option_stamp::<RadioGroup>(
            world,
            owner,
            1,
            viewport,
            viewport_changed,
            theme_changed,
        ) else {
            continue;
        };
        let dirty = world
            .resource::<WidgetControlOptionItems>()
            .radio_stamps
            .get(&owner)
            != Some(&stamp);
        if dirty {
            radio_views.push((
                owner,
                group.clone(),
                *layout,
                world
                    .get::<UiEnabled>(owner)
                    .is_none_or(|enabled| enabled.0),
                is_visible(world, owner),
                viewport,
                viewport_changed,
            ));
        }
    }

    let mut tab_query = world.query::<(Entity, &ChoiceTabs, &UiLayoutResult)>();
    let mut tab_views = Vec::new();
    for (owner, tabs, layout) in tab_query.iter(world) {
        let model_changed = entity_component_changed_tick::<ChoiceTabs>(world, owner);
        let owner_enabled = world
            .get::<UiEnabled>(owner)
            .is_none_or(|enabled| enabled.0);
        let owner_visible = is_visible(world, owner);
        let dirty = world
            .resource::<WidgetControlOptionItems>()
            .choice_tab_stamps
            .get(&owner)
            .is_none_or(|stamp| {
                stamp.model_changed != model_changed
                    || stamp.font_face_changed
                        != entity_component_changed_tick::<UiFontFace>(world, owner)
                    || stamp.text_layout_changed
                        != entity_component_changed_tick::<UiTextLayout>(world, owner)
                    || stamp.computed_style_changed
                        != entity_component_changed_tick::<UiComputedStyle>(world, owner)
                    || stamp.role_changed != entity_component_changed_tick::<UiRole>(world, owner)
                    || stamp.theme_changed != theme_changed
                    || stamp.options_len != tabs.options.len()
                    || stamp.selected != tabs.selected
                    || stamp.enabled != tabs.enabled
                    || stamp.owner_enabled != owner_enabled
                    || stamp.owner_visible != owner_visible
                    || stamp.layout != *layout
            });
        if dirty {
            tab_views.push((owner, tabs.clone(), *layout, owner_enabled, owner_visible));
        }
    }

    let stale_dropdowns: Vec<_> = {
        let cache = world.resource::<WidgetControlOptionItems>();
        cache
            .dropdowns
            .keys()
            .chain(cache.dropdown_stamps.keys())
            .copied()
            .filter(|owner| {
                world.get::<Dropdown>(*owner).is_none()
                    || world.get::<UiLayoutResult>(*owner).is_none()
            })
            .collect()
    };
    let stale_radios: Vec<_> = {
        let cache = world.resource::<WidgetControlOptionItems>();
        cache
            .radios
            .keys()
            .chain(cache.radio_stamps.keys())
            .copied()
            .filter(|owner| {
                world.get::<RadioGroup>(*owner).is_none()
                    || world.get::<UiLayoutResult>(*owner).is_none()
            })
            .collect()
    };
    let stale_tabs: Vec<_> = {
        let cache = world.resource::<WidgetControlOptionItems>();
        cache
            .choice_tabs
            .keys()
            .chain(cache.choice_tab_stamps.keys())
            .copied()
            .filter(|owner| {
                world.get::<ChoiceTabs>(*owner).is_none()
                    || world.get::<UiLayoutResult>(*owner).is_none()
            })
            .collect()
    };
    if dropdown_views.is_empty()
        && radio_views.is_empty()
        && tab_views.is_empty()
        && stale_dropdowns.is_empty()
        && stale_radios.is_empty()
        && stale_tabs.is_empty()
    {
        let ancestors = option_owner_ancestors(world, world.resource::<WidgetControlOptionItems>());
        world.resource_mut::<WidgetControlOptionItems>().ancestors = ancestors;
        return;
    }
    let mut items = world
        .remove_resource::<WidgetControlOptionItems>()
        .unwrap_or_default();
    for owner in stale_dropdowns {
        if let Some(entities) = items.dropdowns.remove(&owner) {
            despawn_option_entities(world, owner, entities);
        }
        items.dropdown_stamps.remove(&owner);
        if world.get_entity(owner).is_ok() {
            world.entity_mut(owner).remove::<DropdownPopupState>();
        }
    }
    for owner in stale_radios {
        if let Some(entities) = items.radios.remove(&owner) {
            despawn_option_entities(world, owner, entities);
        }
        items.radio_stamps.remove(&owner);
    }
    for owner in stale_tabs {
        if let Some(entities) = items.choice_tabs.remove(&owner) {
            despawn_option_entities(world, owner, entities);
        }
        items.choice_tab_stamps.remove(&owner);
    }

    for (owner, dropdown, layout, owner_enabled, owner_visible, viewport, viewport_changed) in
        dropdown_views
    {
        let source_select = world.get::<UiRole>(owner).is_some_and(|role| {
            matches!(
                role.0.as_str(),
                "evangelion-select" | "evangelion-select-fui"
            )
        });
        let row_height = if source_select { 30.0 } else { row_height };
        let row_gap = if source_select { 2.0 } else { 0.0 };
        let list_padding = if source_select { 4.0 } else { 0.0 };
        let popup_height = |rows: usize| {
            row_height * rows as f32 + row_gap * rows.saturating_sub(1) as f32 + 2.0 * list_padding
        };
        let entities = items.dropdowns.entry(owner).or_default();
        resize_dropdown_option_entities(world, owner, entities, dropdown.options.len());
        let max_rows = ((viewport.height - 2.0 * list_padding + row_gap) / (row_height + row_gap))
            .floor()
            .max(1.0) as usize;
        let mut visible_count = dropdown.options.len().min(8).min(max_rows);
        let mut popup_state =
            world
                .get::<DropdownPopupState>(owner)
                .copied()
                .unwrap_or(DropdownPopupState {
                    popup: PopupState::new(layout.rect),
                    viewport,
                    first_visible: 0,
                    visible_count,
                });
        popup_state.popup.anchor = layout.rect;
        popup_state.popup.open = dropdown.open;
        popup_state.viewport = viewport;
        if dropdown.open && visible_count > 0 {
            let requested_height = popup_height(visible_count);
            let below_space = (viewport.y + viewport.height
                - (layout.rect.y + layout.rect.height)
                - popup_margin)
                .max(0.0);
            let above_space = (layout.rect.y - viewport.y - popup_margin).max(0.0);
            let side = if below_space >= requested_height {
                PopupSide::Below
            } else if above_space >= requested_height {
                PopupSide::Above
            } else if below_space >= above_space {
                PopupSide::Below
            } else {
                PopupSide::Above
            };
            let available = match side {
                PopupSide::Below => below_space,
                PopupSide::Above => above_space,
                PopupSide::Left | PopupSide::Right => viewport.height,
            };
            visible_count = dropdown
                .options
                .len()
                .min(8)
                .min(
                    ((available - 2.0 * list_padding + row_gap) / (row_height + row_gap)).floor()
                        as usize,
                )
                .max(1);
            let requested_height = popup_height(visible_count);
            popup_state.visible_count = visible_count;
            popup_state.popup.place(
                viewport,
                [
                    layout
                        .rect
                        .width
                        .max(if source_select { 230.0 } else { 160.0 }),
                    requested_height,
                ],
                side,
                popup_margin,
            );
        } else {
            popup_state.visible_count = visible_count;
            popup_state.popup.bounds = Rect::default();
        }
        let max_first = dropdown.options.len().saturating_sub(visible_count);
        popup_state.first_visible = popup_state.first_visible.min(max_first);
        if dropdown.open
            && let Some(highlighted) = dropdown.highlighted
        {
            if highlighted < popup_state.first_visible {
                popup_state.first_visible = highlighted;
            } else if visible_count > 0 && highlighted >= popup_state.first_visible + visible_count
            {
                popup_state.first_visible =
                    highlighted.saturating_add(1).saturating_sub(visible_count);
            }
        }
        set_dropdown_popup_state(world, owner, popup_state);
        // Keep the trigger hitbox on the trigger. Popup rows have their own hitboxes
        // above it; stretching the owner across the popup makes the header untargetable
        // while open and lets the trigger steal clicks intended for an option.
        set_hitbox(
            world,
            owner,
            UiHitBox {
                window: Some(layout.window),
                rect: to_ui_rect(layout.rect),
                clip: layout.clip.map(to_ui_rect),
                z_index: layout.z,
            },
        );
        for (index, entity) in entities.iter().copied().enumerate() {
            let enabled = owner_enabled
                && dropdown.enabled
                && !world
                    .get::<Combobox>(owner)
                    .is_some_and(|combo| combo.filtered_indices.is_empty());
            let control = DropdownOptionControl {
                owner,
                index,
                label: dropdown.options[index].clone(),
                selected: dropdown.selected == Some(index)
                    || world.get::<Combobox>(owner).is_some_and(|combo| {
                        combo
                            .filtered_indices
                            .get(index)
                            .is_some_and(|source| combo.selected.contains(source))
                    }),
                highlighted: dropdown.highlighted == Some(index),
                enabled,
            };
            set_dropdown_option_control(world, entity, control);
            let visible = owner_visible
                && dropdown.open
                && index >= popup_state.first_visible
                && index < popup_state.first_visible.saturating_add(visible_count);
            set_visible(world, entity, visible);
            set_enabled(world, entity, enabled);
            if visible {
                let row = Rect {
                    x: popup_state.popup.bounds.x + list_padding,
                    y: popup_state.popup.bounds.y
                        + list_padding
                        + (index - popup_state.first_visible) as f32 * (row_height + row_gap),
                    width: popup_state.popup.bounds.width - 2.0 * list_padding,
                    height: row_height,
                };
                let z = layout.z.saturating_add(81);
                set_layout_result(
                    world,
                    entity,
                    UiLayoutResult {
                        window: layout.window,
                        rect: row,
                        clip: Some(popup_state.popup.bounds),
                        z,
                        content_size: [row.width, row.height],
                        dpi_scale: layout.dpi_scale,
                    },
                );
                set_hitbox(
                    world,
                    entity,
                    UiHitBox {
                        window: Some(layout.window),
                        rect: to_ui_rect(row),
                        clip: Some(to_ui_rect(popup_state.popup.bounds)),
                        z_index: z,
                    },
                );
            }
        }
        if let Some(stamp) = control_option_stamp::<Dropdown>(
            world,
            owner,
            0,
            viewport,
            viewport_changed,
            theme_changed,
        ) {
            items.dropdown_stamps.insert(owner, stamp);
        }
    }

    for (owner, group, layout, owner_enabled, owner_visible, viewport, viewport_changed) in
        radio_views
    {
        let source_rows = world
            .get::<UiRole>(owner)
            .is_some_and(|role| role.0 == "evangelion-radio-group");
        let entities = items.radios.entry(owner).or_default();
        resize_radio_option_entities(world, owner, entities, group.options.len());
        let clip = layout
            .clip
            .and_then(|parent| layout.rect.intersection(parent))
            .unwrap_or(layout.rect);
        for (index, entity) in entities.iter().copied().enumerate() {
            let option = &group.options[index];
            let enabled = owner_enabled && group.enabled && option.enabled;
            let control = RadioOptionControl {
                owner,
                index,
                label: option.trailing_label.as_ref().map_or_else(
                    || option.label.clone(),
                    |mark| format!("{} {mark}", option.label),
                ),
                enabled,
                selected: group.selected == Some(index),
            };
            set_radio_option_control(world, entity, control);
            let row = if source_rows {
                crate::evangelion::controls::source_radio_row(
                    layout.rect,
                    index,
                    group.options.len(),
                )
            } else {
                Rect {
                    x: layout.rect.x,
                    y: layout.rect.y + control_height * (index as f32 + 1.0),
                    width: layout.rect.width,
                    height: control_height,
                }
            };
            let visible = owner_visible
                && row.y < layout.rect.y + layout.rect.height
                && row.intersection(clip).is_some();
            set_visible(world, entity, visible);
            set_enabled(world, entity, enabled);
            if visible {
                let z = layout.z.saturating_add(1 + index as i32 * 2);
                set_layout_result(
                    world,
                    entity,
                    UiLayoutResult {
                        window: layout.window,
                        rect: row,
                        clip: Some(clip),
                        z,
                        content_size: [row.width, row.height],
                        dpi_scale: layout.dpi_scale,
                    },
                );
                set_hitbox(
                    world,
                    entity,
                    UiHitBox {
                        window: Some(layout.window),
                        rect: to_ui_rect(row),
                        clip: Some(to_ui_rect(clip)),
                        z_index: z,
                    },
                );
            }
        }
        if let Some(stamp) = control_option_stamp::<RadioGroup>(
            world,
            owner,
            1,
            viewport,
            viewport_changed,
            theme_changed,
        ) {
            items.radio_stamps.insert(owner, stamp);
        }
    }
    for (owner, tabs, layout, owner_enabled, owner_visible) in tab_views {
        let source_tabs = world.get::<UiRole>(owner).is_some_and(|role| {
            matches!(role.0.as_str(), "evangelion-tabs" | "evangelion-tabs-fui")
        });
        let theme = styled_theme(
            world,
            owner,
            &world.get_resource::<Theme>().cloned().unwrap_or_default(),
        );
        let geometry = source_segmented_geometry(world, owner, &tabs, layout.rect, &theme);
        if world.get::<ChoiceTabGeometry>(owner) != geometry.as_ref() {
            if let Some(cells) = geometry.as_ref() {
                world.entity_mut(owner).insert(cells.clone());
            } else {
                world.entity_mut(owner).remove::<ChoiceTabGeometry>();
            }
        }
        let entities = items.choice_tabs.entry(owner).or_default();
        resize_radio_option_entities(world, owner, entities, tabs.options.len());
        let clip = layout
            .clip
            .and_then(|parent| layout.rect.intersection(parent))
            .unwrap_or(layout.rect);
        let cell_width = layout.rect.width / tabs.options.len().max(1) as f32;
        for (index, entity) in entities.iter().copied().enumerate() {
            if source_tabs {
                let selected = tabs.selected == index;
                if world
                    .get::<UiTab>(entity)
                    .is_none_or(|tab| tab.selected != selected)
                {
                    world.entity_mut(entity).insert(UiTab { selected });
                }
            } else if world.get::<UiTab>(entity).is_some() {
                world.entity_mut(entity).remove::<UiTab>();
            }
            let enabled = owner_enabled && tabs.enabled;
            set_radio_option_control(
                world,
                entity,
                RadioOptionControl {
                    owner,
                    index,
                    label: tabs.options[index].clone(),
                    enabled,
                    selected: tabs.selected == index,
                },
            );
            let rect = geometry
                .as_ref()
                .and_then(|geometry| geometry.cells.get(index))
                .copied()
                .unwrap_or(Rect {
                    x: layout.rect.x + cell_width * index as f32,
                    y: layout.rect.y,
                    width: cell_width,
                    height: layout.rect.height,
                });
            let visible = owner_visible && rect.intersection(clip).is_some();
            set_visible(world, entity, visible);
            set_enabled(world, entity, enabled);
            if visible {
                let z = layout.z.saturating_add(1);
                set_layout_result(
                    world,
                    entity,
                    UiLayoutResult {
                        window: layout.window,
                        rect,
                        clip: Some(clip),
                        z,
                        content_size: [rect.width, rect.height],
                        dpi_scale: layout.dpi_scale,
                    },
                );
                set_hitbox(
                    world,
                    entity,
                    UiHitBox {
                        window: Some(layout.window),
                        rect: to_ui_rect(rect),
                        clip: Some(to_ui_rect(clip)),
                        z_index: z,
                    },
                );
            }
        }
        items.choice_tab_stamps.insert(
            owner,
            ChoiceTabOptionStamp {
                model_changed: entity_component_changed_tick::<ChoiceTabs>(world, owner),
                font_face_changed: entity_component_changed_tick::<UiFontFace>(world, owner),
                text_layout_changed: entity_component_changed_tick::<UiTextLayout>(world, owner),
                computed_style_changed: entity_component_changed_tick::<UiComputedStyle>(
                    world, owner,
                ),
                role_changed: entity_component_changed_tick::<UiRole>(world, owner),
                theme_changed,
                options_len: tabs.options.len(),
                selected: tabs.selected,
                enabled: tabs.enabled,
                owner_enabled,
                owner_visible,
                layout,
            },
        );
    }
    items.ancestors = option_owner_ancestors(world, &items);
    world.insert_resource(items);
}

pub(super) fn resize_dropdown_option_entities(
    world: &mut World,
    owner: Entity,
    items: &mut Vec<Entity>,
    count: usize,
) {
    while items.len() > count {
        let Some(entity) = items.pop() else { break };
        if world.get_entity(entity).is_ok() {
            detach_from_parent(world, entity);
            world.despawn(entity);
        }
    }
    while items.len() < count {
        let entity = world
            .spawn((
                UiNode,
                UiVisible(false),
                UiEnabled(false),
                UiRole::new("listbox-option"),
                UiWheelHandled,
            ))
            .id();
        let _ = set_parent(world, entity, owner);
        items.push(entity);
    }
}

pub(super) fn resize_radio_option_entities(
    world: &mut World,
    owner: Entity,
    items: &mut Vec<Entity>,
    count: usize,
) {
    while items.len() > count {
        let Some(entity) = items.pop() else { break };
        if world.get_entity(entity).is_ok() {
            detach_from_parent(world, entity);
            world.despawn(entity);
        }
    }
    while items.len() < count {
        let entity = world
            .spawn((
                UiNode,
                UiVisible(true),
                UiEnabled(false),
                UiRole::new("radio-button"),
            ))
            .id();
        let _ = set_parent(world, entity, owner);
        items.push(entity);
    }
}

pub(super) fn despawn_option_entities(world: &mut World, owner: Entity, entities: Vec<Entity>) {
    for entity in entities {
        if world.get_entity(entity).is_ok() {
            detach_from_parent(world, entity);
            world.despawn(entity);
        }
    }
    if world.get_entity(owner).is_ok() {
        world.entity_mut(owner).remove::<DropdownPopupState>();
    }
}

pub(super) fn set_dropdown_popup_state(
    world: &mut World,
    entity: Entity,
    value: DropdownPopupState,
) {
    if world.get::<DropdownPopupState>(entity) != Some(&value) {
        world.entity_mut(entity).insert(value);
    }
}

pub(super) fn set_dropdown_option_control(
    world: &mut World,
    entity: Entity,
    value: DropdownOptionControl,
) {
    if world.get::<DropdownOptionControl>(entity) != Some(&value) {
        world.entity_mut(entity).insert(value);
    }
}

pub(super) fn set_radio_option_control(
    world: &mut World,
    entity: Entity,
    value: RadioOptionControl,
) {
    if world.get::<RadioOptionControl>(entity) != Some(&value) {
        world.entity_mut(entity).insert(value);
    }
}

pub(super) fn set_visible(world: &mut World, entity: Entity, visible: bool) {
    if let Some(mut current) = world.get_mut::<UiVisible>(entity) {
        if current.0 != visible {
            current.0 = visible;
        }
    } else {
        world.entity_mut(entity).insert(UiVisible(visible));
    }
}

pub(super) fn set_enabled(world: &mut World, entity: Entity, enabled: bool) {
    if let Some(mut current) = world.get_mut::<UiEnabled>(entity) {
        if current.0 != enabled {
            current.0 = enabled;
        }
    } else {
        world.entity_mut(entity).insert(UiEnabled(enabled));
    }
}

pub(super) fn set_layout_result(world: &mut World, entity: Entity, layout: UiLayoutResult) {
    if world.get::<UiLayoutResult>(entity) != Some(&layout) {
        world.entity_mut(entity).insert(layout);
    }
}

pub(super) fn set_hitbox(world: &mut World, entity: Entity, hitbox: UiHitBox) {
    if world.get::<UiHitBox>(entity) != Some(&hitbox) {
        world.entity_mut(entity).insert(hitbox);
    }
}

pub(super) fn to_ui_rect(rect: Rect) -> UiRect {
    UiRect::new(rect.x, rect.y, rect.width, rect.height)
}
