use super::*;
use crate::PressVisualScale;
use crate::WidgetStatus;
use bbui_render::UiVisualScale;

fn workspace_chrome(world: &World, entity: Entity) -> bool {
    world.get::<UiRole>(entity).is_some_and(|role| {
        matches!(
            role.0.as_str(),
            "workspace-tab"
                | "workspace-tab-close"
                | "workspace-pane-handle"
                | "workspace-splitter"
                | "split-handle"
        )
    })
}

fn button_status(world: &mut World, entity: Entity, status: WidgetStatus) {
    let next = if let Some(mut button) = world.get_mut::<Button>(entity) {
        let next = if button.enabled {
            status
        } else {
            WidgetStatus::Disabled
        };
        if button.status != next {
            button.status = next;
        }
        next
    } else {
        return;
    };
    let Some(scale) = world.get::<PressVisualScale>(entity).map(|scale| scale.0) else {
        return;
    };
    if next == WidgetStatus::Pressed && scale.is_finite() && scale > 0.0 {
        if world.get::<UiVisualScale>(entity) != Some(&UiVisualScale(scale)) {
            world.entity_mut(entity).insert(UiVisualScale(scale));
        }
    } else if world.get::<UiVisualScale>(entity).is_some() {
        world.entity_mut(entity).remove::<UiVisualScale>();
    }
}

fn release_pressed_button(world: &mut World, window: Entity) {
    if let Some(entity) = world
        .resource_mut::<WidgetInteractionState>()
        .pressed_buttons
        .remove(&window)
    {
        button_status(world, entity, WidgetStatus::Idle);
    }
}

fn hover_button_status(world: &mut World, window: Entity, target: Entity) {
    let status = if world
        .resource::<WidgetInteractionState>()
        .pressed_buttons
        .get(&window)
        == Some(&target)
    {
        WidgetStatus::Pressed
    } else {
        WidgetStatus::Hovered
    };
    button_status(world, target, status);
}

/// Keep pointer capture on the shaped text. Buttons supply only navigation and accessibility.
#[derive(Debug)]
pub(super) struct InlinePress {
    link: Entity,
    start: [f32; 2],
}
impl InlinePress {
    fn inside_slop(&self, point: [f32; 2]) -> bool {
        (self.start[0] - point[0]).hypot(self.start[1] - point[1]) < 4.
    }
}

pub fn process_routed_widget_events(world: &mut World) {
    selection::refresh(world);
    let events = world
        .get_resource::<UiRoutedEvents>()
        .map(|events| events.events.clone())
        .unwrap_or_default();
    let mut released_links = HashMap::new();
    let mut suppress_checkbox_clicks = HashSet::new();
    let mut suppress_menu_clicks = HashSet::new();
    let mut suppress_color_ramp_clicks = HashSet::new();
    let mut suppress_hsv_color_clicks = HashSet::new();
    let mut suppress_collection_clicks = HashSet::new();
    let mut suppress_data_table_clicks = HashSet::new();
    let mut suppress_panel_clicks = HashSet::new();
    let mut emitted = Vec::new();

    let mut events = events.into_iter().peekable();
    while let Some(event) = events.next() {
        if process_node_graph_event(world, &event, &mut emitted) {
            continue;
        }
        match event {
            UiRoutedEvent::PointerEnter { window, target } => {
                hover_button_status(world, window, target);
                set_tooltip_hover(world, window, Some(target));
                let position = world
                    .get_resource::<UiFocus>()
                    .and_then(|focus| focus.state(window))
                    .and_then(|state| state.pointer_position)
                    .unwrap_or([0.0, 0.0]);
                update_menu_pointer(world, target, window, position, false);
                update_dropdown_pointer(world, target);
            }
            UiRoutedEvent::PointerMoved {
                window,
                target,
                position,
                dragging: false,
                ..
            } => {
                hover_button_status(world, window, target);
                set_tooltip_hover(world, window, Some(target));
                update_menu_pointer(world, target, window, position, false);
                update_dropdown_pointer(world, target);
            }
            UiRoutedEvent::PointerDown {
                window,
                target,
                button: UiPointerButton::Primary,
                position,
            } => {
                if world
                    .get::<Button>(target)
                    .is_some_and(|button| button.enabled)
                {
                    release_pressed_button(world, window);
                    world
                        .resource_mut::<WidgetInteractionState>()
                        .pressed_buttons
                        .insert(window, target);
                    button_status(world, target, WidgetStatus::Pressed);
                } else {
                    button_status(world, target, WidgetStatus::Disabled);
                }
                request_popover_close_outside(world, window, target, &mut emitted);
                let modifiers = world
                    .resource::<WidgetInteractionState>()
                    .modifiers
                    .get(&window)
                    .copied()
                    .unwrap_or_default();
                let modifiers = match events.peek() {
                    Some(UiRoutedEvent::PointerDownWithModifiers { modifiers, .. }) => *modifiers,
                    _ => modifiers,
                };
                let link = crate::document::link_at(world, target, position);
                let presses = &mut world.resource_mut::<WidgetInteractionState>().link_presses;
                presses.remove(&window);
                if let Some(link) = link.filter(|_| !modifiers.shift) {
                    presses.insert(
                        window,
                        InlinePress {
                            link,
                            start: position,
                        },
                    );
                }
                if !selection::begin(world, window, target, position, modifiers.shift) {
                    place_text_caret(world, target, position, modifiers.shift);
                }
                begin_color_ramp_pointer(world, window, target, position);
                begin_hsv_color_pointer(world, window, target, position);
                begin_curve_editor_pointer(world, window, target, position, modifiers);
                begin_collection_drag(world, window, target, position);
                begin_data_table_resize(world, window, target, position);
                begin_panel_reorder(world, window, target, position);
                if let Some(item) = world.get::<MenuItemControl>(target).cloned()
                    && let Some(mut menu) = world.get_mut::<MenuControl>(item.owner)
                {
                    menu.gesture.press(Some(item.index));
                    select_menu_item(&mut menu, &item);
                }
                if let Some(mut menu) = world.get_mut::<MenuControl>(target)
                    && menu.display != MenuDisplay::Context
                {
                    menu.press_position = Some(position);
                }
                let paint = if let Some(mut checkbox) = world.get_mut::<Checkbox>(target) {
                    PaintTransaction::begin(target, &mut checkbox)
                } else {
                    None
                };
                if let Some(transaction) = paint {
                    world
                        .resource_mut::<WidgetInteractionState>()
                        .checkbox_paints
                        .insert(window, transaction);
                }
                begin_numeric_scrub(world, window, target, position);
                begin_slider_drag(world, window, target, position, &mut emitted);
                begin_range_slider_drag(world, window, target, position, &mut emitted);
            }
            UiRoutedEvent::PointerDown {
                window,
                target,
                button: UiPointerButton::Secondary,
                position,
            } => {
                close_menus_outside(world, window, target);
                let focus_restore_key = world.get::<UiKey>(target).map(|key| key.0.clone());
                let opened = if let Some(mut menu) = world.get_mut::<MenuControl>(target)
                    && menu.display == MenuDisplay::Context
                {
                    menu.open_at(position, focus_restore_key);
                    menu.popup.open = true;
                    true
                } else {
                    false
                };
                if opened {
                    sync_menu_popups(world);
                }
            }
            UiRoutedEvent::PointerDown {
                window,
                target,
                button: UiPointerButton::Middle,
                position,
            } if world.get::<CurveEditor>(target).is_some() => {
                begin_curve_editor_pan(world, window, target, position);
            }
            UiRoutedEvent::PointerMoved {
                window,
                target,
                position,
                delta,
                dragging,
                ..
            } if dragging => {
                update_menu_pointer(world, target, window, position, true);
                // PointerDown positioned the selection anchor. A drag extends it even without Shift.
                // Once the core drag threshold is crossed, returning to the link cannot activate it.
                world
                    .resource_mut::<WidgetInteractionState>()
                    .link_presses
                    .remove(&window);
                if !selection::drag(world, window, target, position) {
                    place_text_caret(world, target, position, true);
                }
                update_color_ramp_drag(world, window, position);
                update_hsv_color_drag(world, window, position);
                update_curve_editor_drag(world, window, position, delta);
                update_collection_drag(world, window, position);
                update_data_table_resize(world, window, position);
                update_panel_reorder(world, window, position);
                apply_checkbox_paint_at(world, window, position);
                let modifiers = world
                    .resource::<WidgetInteractionState>()
                    .modifiers
                    .get(&window)
                    .copied()
                    .unwrap_or_default();
                update_numeric_scrub(world, window, position, delta[0], modifiers);
                update_slider_drag(world, window, position[0], &mut emitted);
                update_range_slider_drag(world, window, position[0], &mut emitted);
            }
            UiRoutedEvent::PointerUp {
                window,
                target,
                button: UiPointerButton::Primary,
                position,
                cancelled,
                ..
            } => {
                selection::release(world, window);
                if let Some(press) = world
                    .resource_mut::<WidgetInteractionState>()
                    .link_presses
                    .remove(&window)
                    && !cancelled
                {
                    if press.inside_slop(position) {
                        released_links.insert(window, press.link);
                    } else {
                        place_text_caret(world, target, position, true);
                    }
                }
                release_pressed_button(world, window);
                if !cancelled
                    && world
                        .get::<UiHitBox>(target)
                        .is_some_and(|hitbox| hitbox.contains(position))
                {
                    button_status(world, target, WidgetStatus::Hovered);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .color_ramp_drags
                    .remove(&window)
                {
                    suppress_color_ramp_clicks.insert(drag.target);
                    finish_color_ramp_drag(world, drag, cancelled, &mut emitted);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .hsv_color_drags
                    .remove(&window)
                {
                    suppress_hsv_color_clicks.insert(drag.target);
                    finish_hsv_color_drag(world, drag, cancelled, &mut emitted);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .curve_editor_drags
                    .remove(&window)
                {
                    finish_curve_editor_drag(world, drag, cancelled, &mut emitted);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .collection_drags
                    .remove(&window)
                {
                    if drag.dragging {
                        suppress_collection_clicks.insert(drag.source);
                    }
                    finish_collection_drag(world, drag, position, cancelled, &mut emitted);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .data_table_resize_drags
                    .remove(&window)
                {
                    if drag.changed {
                        suppress_data_table_clicks.insert(drag.source);
                        suppress_data_table_clicks.insert(target);
                    }
                    finish_data_table_resize(world, drag, cancelled, &mut emitted);
                }
                if let Some(gesture) = world
                    .resource_mut::<WidgetInteractionState>()
                    .panel_reorders
                    .remove(&window)
                {
                    let moved = gesture.current != gesture.before;
                    if moved {
                        suppress_panel_clicks.insert(gesture.source);
                    }
                    finish_panel_reorder(world, gesture, cancelled, &mut emitted);
                }
                if let Some(item) = world.get::<MenuItemControl>(target).cloned() {
                    if cancelled {
                        if let Some(mut menu) = world.get_mut::<MenuControl>(item.owner) {
                            menu.gesture.cancel();
                        }
                    } else {
                        let released = menu_item_at_position(world, item.owner, window, position);
                        if let Some(released) = released {
                            select_menu_item_for_release(world, &released, &mut emitted);
                            suppress_menu_clicks.insert(target);
                        }
                    }
                } else if world.get::<MenuControl>(target).is_some() {
                    let (opened_by_pointer, display) = {
                        let Some(mut menu) = world.get_mut::<MenuControl>(target) else {
                            continue;
                        };
                        let opened_by_pointer = menu.opened_by_pointer;
                        let display = menu.display;
                        menu.press_position = None;
                        menu.opened_by_pointer = false;
                        (opened_by_pointer, display)
                    };
                    if opened_by_pointer {
                        if cancelled {
                            close_menu_and_restore(world, target);
                        } else {
                            let released = if display == MenuDisplay::Pie {
                                update_pie_menu_pointer(world, target, position);
                                selected_menu_item(world, target)
                            } else {
                                menu_item_at_position(world, target, window, position)
                            };
                            if let Some(released) = released {
                                select_menu_item_for_release(world, &released, &mut emitted);
                            } else {
                                close_menu_and_restore(world, target);
                            }
                        }
                        suppress_menu_clicks.insert(target);
                    }
                }
                let paint = {
                    world
                        .resource_mut::<WidgetInteractionState>()
                        .checkbox_paints
                        .remove(&window)
                };
                if let Some(paint) = paint {
                    if cancelled {
                        restore_checkboxes(world, &paint.changes);
                        emitted.push(WidgetEvent::CheckboxPaintCancelled {
                            changes: paint.changes,
                        });
                    } else {
                        suppress_checkbox_clicks.insert(target);
                        if !paint.changes.is_empty() {
                            emitted.push(WidgetEvent::CheckboxPaintCommitted {
                                changes: paint.changes,
                            });
                        }
                    }
                }
                let scrub = {
                    world
                        .resource_mut::<WidgetInteractionState>()
                        .numeric_scrubs
                        .remove(&window)
                };
                if let Some(scrub) = scrub {
                    finish_numeric_scrub(world, window, scrub, cancelled, &mut emitted);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .slider_drags
                    .remove(&window)
                {
                    finish_slider_drag(world, drag, cancelled, &mut emitted);
                }
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .range_slider_drags
                    .remove(&window)
                {
                    finish_range_slider_drag(world, drag, cancelled, &mut emitted);
                }
            }
            UiRoutedEvent::PointerUp {
                window,
                button: UiPointerButton::Middle,
                cancelled,
                ..
            } => {
                if let Some(drag) = world
                    .resource_mut::<WidgetInteractionState>()
                    .curve_editor_drags
                    .remove(&window)
                {
                    finish_curve_editor_drag(world, drag, cancelled, &mut emitted);
                }
            }
            UiRoutedEvent::PointerCancel { window, .. } => {
                selection::release(world, window);
                world
                    .resource_mut::<WidgetInteractionState>()
                    .link_presses
                    .remove(&window);
                release_pressed_button(world, window);
                cancel_gestures(world, window, &mut emitted)
            }
            UiRoutedEvent::PointerLeave { window, target } => {
                button_status(world, target, WidgetStatus::Idle);
                clear_tooltip_hover(world, window, target);
            }
            UiRoutedEvent::Click {
                window,
                target,
                button: UiPointerButton::Primary,
                click_count,
                position,
            } => {
                let released = released_links.remove(&window);
                if released.is_none()
                    && selection::multi_click(world, window, target, position, click_count)
                {
                    continue;
                }
                let target = if let Some(link) = crate::document::link_at(world, target, position) {
                    if Some(link) != released {
                        continue;
                    }
                    link
                } else {
                    target
                };
                if let Some(owner) = popover_trigger_owner(world, target)
                    && let Some(panel) = world.get::<PopoverPanel>(owner)
                {
                    emitted.push(WidgetEvent::PopoverOpenRequested {
                        target: owner,
                        open: !panel.options.open,
                    });
                }
                if workspace_chrome(world, target) {
                    continue;
                }
                if suppress_checkbox_clicks.remove(&target) {
                    continue;
                }
                if suppress_menu_clicks.remove(&target) {
                    continue;
                }
                if suppress_color_ramp_clicks.remove(&target) {
                    continue;
                }
                if suppress_hsv_color_clicks.remove(&target) {
                    continue;
                }
                if suppress_collection_clicks.remove(&target) {
                    continue;
                }
                if suppress_data_table_clicks.remove(&target) {
                    continue;
                }
                if suppress_panel_clicks.remove(&target) {
                    continue;
                }
                close_dropdowns_outside(world, window, target);
                if let Some(header) = world.get::<DataTableHeaderControl>(target).cloned() {
                    edit_data_table(world, header.owner, &mut emitted, |table| {
                        let column_changed = table.set_active_column(header.column);
                        let sorted = table.toggle_sort(header.column);
                        column_changed || sorted
                    });
                } else if let Some(cell) = world.get::<DataTableCellControl>(target).cloned() {
                    let modifiers = world
                        .resource::<WidgetInteractionState>()
                        .modifiers
                        .get(&window)
                        .copied()
                        .unwrap_or_default();
                    select_data_table_cell(
                        world,
                        &cell,
                        modifiers.control || modifiers.super_key,
                        modifiers.shift,
                        click_count,
                        &mut emitted,
                    );
                } else if let Some(item) = world.get::<MenuItemControl>(target).cloned() {
                    select_menu_item_for_release(world, &item, &mut emitted);
                } else if let Some(option) = world.get::<DropdownOptionControl>(target).cloned() {
                    select_dropdown_option(world, option.owner, option.index, &mut emitted);
                } else if let Some(option) = world.get::<RadioOptionControl>(target).cloned() {
                    select_radio_option(world, option.owner, option.index, &mut emitted);
                } else if let Some(item) = world.get::<FileBrowserItem>(target).cloned() {
                    select_file_browser_item(world, &item, click_count, window, &mut emitted);
                } else if let Some(item) = world.get::<CollectionItemControl>(target).cloned() {
                    let modifiers = world
                        .resource::<WidgetInteractionState>()
                        .modifiers
                        .get(&window)
                        .copied()
                        .unwrap_or_default();
                    click_collection_item(
                        world,
                        &item,
                        position,
                        click_count,
                        modifiers,
                        &mut emitted,
                    );
                } else if world.get::<MenuControl>(target).is_some() {
                    close_menus_outside(world, window, target);
                    toggle_menu(world, target);
                } else if world.get::<FileBrowser>(target).is_some() {
                    close_menus_outside(world, window, target);
                    click_file_browser(world, target, position, click_count, window, &mut emitted);
                } else if world.get::<ColorRamp>(target).is_some() {
                    click_color_ramp(world, target, position, click_count, &mut emitted);
                } else if world.get::<HsvColorEditor>(target).is_some() {
                    click_hsv_color_editor(world, target, position);
                } else if world.get::<RadioGroup>(target).is_some() {
                    click_radio_group(world, target, position, &mut emitted);
                } else if world.get::<ChoiceTabs>(target).is_some() {
                    click_choice_tabs(world, target, position, &mut emitted);
                } else {
                    close_menus_outside(world, window, target);
                    if world.get::<Panel>(target).is_some() {
                        if panel_header_contains(world, target, position) {
                            let modifiers = world
                                .resource::<WidgetInteractionState>()
                                .modifiers
                                .get(&window)
                                .copied()
                                .unwrap_or_default();
                            if modifiers.control {
                                toggle_exclusive_panel(world, target, &mut emitted);
                            } else {
                                activate_target(world, target, click_count, &mut emitted);
                            }
                        }
                    } else {
                        activate_target(world, target, click_count, &mut emitted);
                    }
                }
            }
            UiRoutedEvent::Key {
                window,
                target,
                key,
                pressed,
                repeat,
                modifiers,
            } => {
                if workspace_chrome(world, target) {
                    continue;
                }
                world
                    .resource_mut::<WidgetInteractionState>()
                    .modifiers
                    .insert(window, modifiers);
                if pressed && !repeat {
                    if key == UiKeyCode::Escape
                        && let Some(owner) = popover_owner(world, target)
                        && world
                            .get::<PopoverPanel>(owner)
                            .is_some_and(|panel| panel.options.open)
                    {
                        emitted.push(WidgetEvent::PopoverOpenRequested {
                            target: owner,
                            open: false,
                        });
                    } else if matches!(key, UiKeyCode::Enter | UiKeyCode::Space)
                        && let Some(owner) = popover_trigger_owner(world, target)
                        && let Some(panel) = world.get::<PopoverPanel>(owner)
                    {
                        emitted.push(WidgetEvent::PopoverOpenRequested {
                            target: owner,
                            open: !panel.options.open,
                        });
                    }
                }
                if pressed
                    && key == UiKeyCode::Escape
                    && (cancel_panel_reorder(world, window, &mut emitted)
                        || cancel_numeric_scrub(world, window, &mut emitted)
                        || cancel_slider_drag(world, window, &mut emitted)
                        || cancel_range_slider_drag(world, window, &mut emitted))
                {
                    continue;
                }
                if pressed
                    && !handle_menu_key(world, target, key, modifiers, &mut emitted)
                    && !selection::shortcut(world, window, target, key, modifiers, &mut emitted)
                {
                    handle_key(world, target, key, modifiers, &mut emitted);
                }
                if pressed
                    && key == UiKeyCode::Enter
                    && world.get::<TextField>(target).is_some()
                    && world.get::<Combobox>(target).is_none()
                    && world.get::<TextArea>(target).is_none()
                {
                    finish_text_edit_on_focus_departure(world, target, &mut emitted);
                }
            }
            UiRoutedEvent::Wheel { target, delta, .. }
                if dropdown_owner(world, target).is_some() =>
            {
                let owner = dropdown_owner(world, target).unwrap_or(target);
                scroll_dropdown_options(world, owner, delta[1]);
            }
            UiRoutedEvent::Wheel {
                target,
                delta,
                unit,
                ..
            } if data_table_owner(world, target).is_some() => {
                scroll_data_table(world, target, delta, unit);
            }
            UiRoutedEvent::Wheel {
                target,
                position,
                delta,
                ..
            } if world.get::<CurveEditor>(target).is_some() => {
                zoom_curve_editor_at(world, target, position, delta[1], &mut emitted);
            }
            UiRoutedEvent::Wheel {
                target,
                delta,
                unit,
                ..
            } if collection_owner(world, target).is_some() => {
                scroll_collection(world, target, delta[1], unit);
            }
            UiRoutedEvent::Wheel {
                window,
                target,
                delta,
                modifiers,
                ..
            } if modifiers.control => {
                if let Some(mut slider) = world.get_mut::<Slider>(target) {
                    let before = slider.typed_value();
                    let steps = if delta[1] > 0.0 {
                        1
                    } else if delta[1] < 0.0 {
                        -1
                    } else {
                        0
                    };
                    slider.step_by(steps);
                    if before != slider.typed_value() {
                        emitted.push(WidgetEvent::ValueChanged {
                            target,
                            before: WidgetValue::from(before),
                            after: WidgetValue::from(slider.typed_value()),
                        });
                    }
                } else if let Some(mut field) = world.get_mut::<NumericField>(target) {
                    let before = field.typed_value();
                    let steps = if delta[1] > 0.0 {
                        1
                    } else if delta[1] < 0.0 {
                        -1
                    } else {
                        0
                    };
                    field.step_by(steps);
                    let after = field.typed_value();
                    if before != after {
                        emitted.push(WidgetEvent::ValueChanged {
                            target,
                            before: WidgetValue::from(before),
                            after: WidgetValue::from(after),
                        });
                    }
                }
                world
                    .resource_mut::<WidgetInteractionState>()
                    .modifiers
                    .insert(window, modifiers);
            }
            UiRoutedEvent::Wheel { target, delta, .. }
                if world.get::<FileBrowser>(target).is_some() =>
            {
                scroll_file_browser(world, target, delta[1]);
            }
            UiRoutedEvent::Wheel {
                target,
                delta,
                unit,
                ..
            } if world.get::<TextArea>(target).is_some() => {
                scroll_text_area(world, target, delta[1], unit);
            }
            UiRoutedEvent::Text { target, text, .. }
            | UiRoutedEvent::ImeCommit { target, text, .. } => {
                if let Some(owner) = collection_owner(world, target)
                    && collection_is_renaming(world, owner)
                {
                    collection_rename_text(world, owner, &text);
                } else if world.get::<HsvColorEditor>(target).is_some() {
                    hsv_color_text_input(world, target, &text);
                } else if world.get::<MenuControl>(target).is_some() {
                    if let Some(mut menu) = world.get_mut::<MenuControl>(target)
                        && menu.session.open
                    {
                        menu.query.push_str(&text);
                    }
                } else if world.get::<FileBrowser>(target).is_some() {
                    begin_file_browser_filter_edit(world, target);
                    if let Some(mut browser) = world.get_mut::<FileBrowser>(target) {
                        let mut filter = browser.filter().to_owned();
                        filter.push_str(&text);
                        browser.set_filter(filter);
                    }
                    if let Some(mut view) = world.get_mut::<FileBrowserViewState>(target) {
                        view.scroll_rows = 0;
                    }
                } else if let Some(buffer) = world.get::<TextBuffer>(target) {
                    emitted.push(WidgetEvent::TextChanged {
                        target,
                        text: buffer.as_str().to_owned(),
                    });
                } else {
                    insert_text(world, target, &text, &mut emitted);
                }
            }
            UiRoutedEvent::ImePreedit {
                target,
                text,
                cursor_range,
                ..
            } => emitted.push(WidgetEvent::ImePreedit {
                target,
                text,
                cursor_range,
            }),
            UiRoutedEvent::FocusChanged {
                window,
                previous,
                current,
            } => {
                if let Some(previous) = previous {
                    handle_widget_focus_departure(world, previous, &mut emitted);
                }
                let hovered = world
                    .get_resource::<UiFocus>()
                    .and_then(|focus| focus.state(window))
                    .and_then(|state| state.hovered)
                    .filter(|target| tooltip_host(world, *target).is_some());
                set_tooltip_hover(world, window, hovered.or(current));
                world
                    .resource_mut::<WidgetInteractionState>()
                    .modifiers
                    .entry(window)
                    .or_default();
            }
            _ => {}
        }
    }
    selection::advance_copy(world, &mut emitted);
    selection::tick(world);
    publish_events(world, emitted);
}

pub(super) fn publish_events(world: &mut World, emitted: Vec<WidgetEvent>) {
    {
        let mut requests = Vec::new();
        for event in &emitted {
            match event {
                WidgetEvent::ClipboardWrite { target, text }
                    if world
                        .get::<crate::code_block::CopySource>(*target)
                        .is_some() =>
                {
                    requests.push(ClipboardRequest::CopyCode {
                        target: *target,
                        text: text.clone(),
                    })
                }
                WidgetEvent::ClipboardWrite { text, .. } => {
                    requests.push(ClipboardRequest::Write(text.clone()))
                }
                WidgetEvent::ClipboardRead { target } => {
                    requests.push(ClipboardRequest::Read { target: *target })
                }
                _ => {}
            }
        }
        if !requests.is_empty() {
            world
                .resource_mut::<ClipboardRequestQueue>()
                .0
                .extend(requests);
        }
    }
    world.resource_mut::<WidgetEventQueue>().0.extend(emitted);
}

fn is_within(world: &World, target: Entity, ancestor: Entity) -> bool {
    let mut current = Some(target);
    let mut visited = HashSet::new();
    while let Some(entity) = current {
        if entity == ancestor {
            return true;
        }
        if !visited.insert(entity) {
            break;
        }
        current = world.get::<UiParent>(entity).map(|parent| parent.0);
    }
    false
}

fn popover_owner(world: &World, target: Entity) -> Option<Entity> {
    let mut current = Some(target);
    let mut visited = HashSet::new();
    while let Some(entity) = current {
        if !visited.insert(entity) {
            return None;
        }
        if world.get::<PopoverPanel>(entity).is_some() {
            return Some(entity);
        }
        current = world.get::<UiParent>(entity).map(|parent| parent.0);
    }
    None
}

fn popover_trigger_owner(world: &World, target: Entity) -> Option<Entity> {
    let owner = popover_owner(world, target)?;
    let trigger = *world.get::<UiChildren>(owner)?.0.first()?;
    is_within(world, target, trigger).then_some(owner)
}

fn request_popover_close_outside(
    world: &mut World,
    window: Entity,
    target: Entity,
    emitted: &mut Vec<WidgetEvent>,
) {
    let mut query = world.query::<(Entity, &PopoverPanel, &UiLayoutResult)>();
    let open_owners: Vec<_> = query
        .iter(world)
        .filter_map(|(owner, panel, layout)| {
            (layout.window == window && panel.options.open).then_some(owner)
        })
        .collect();
    for owner in open_owners {
        if !is_within(world, target, owner) {
            emitted.push(WidgetEvent::PopoverOpenRequested {
                target: owner,
                open: false,
            });
        }
    }
}

pub(super) fn tooltip_host(world: &World, target: Entity) -> Option<Entity> {
    let mut current = Some(target);
    let mut visited = HashSet::new();
    while let Some(entity) = current {
        if !visited.insert(entity) {
            return None;
        }
        if world.get::<Tooltip>(entity).is_some() {
            return Some(entity);
        }
        current = world.get::<UiParent>(entity).map(|parent| parent.0);
    }
    None
}

pub(super) fn set_tooltip_hover(world: &mut World, window: Entity, target: Option<Entity>) {
    let next = target.and_then(|trigger| {
        tooltip_host(world, trigger).map(|owner| TooltipHover {
            trigger,
            owner,
            elapsed_seconds: 0.0,
        })
    });
    let previous = world
        .get_resource::<WidgetTooltips>()
        .and_then(|tooltips| tooltips.0.get(&window).copied());
    if previous.is_some_and(|previous| {
        next.is_some_and(|next| previous.trigger == next.trigger && previous.owner == next.owner)
    }) {
        return;
    }
    if let Some(previous) = previous
        && let Some(mut tooltip) = world.get_mut::<Tooltip>(previous.owner)
    {
        tooltip.visible = false;
        tooltip.reveal_progress = 0;
    }
    if let Some(next) = next {
        if let Some(mut tooltip) = world.get_mut::<Tooltip>(next.owner) {
            tooltip.visible = false;
            tooltip.reveal_progress = 0;
        }
        world
            .resource_mut::<WidgetTooltips>()
            .0
            .insert(window, next);
    } else {
        world.resource_mut::<WidgetTooltips>().0.remove(&window);
    }
}

pub(super) fn clear_tooltip_hover(world: &mut World, window: Entity, target: Entity) {
    let hover = world
        .get_resource::<WidgetTooltips>()
        .and_then(|tooltips| tooltips.0.get(&window).copied());
    let Some(hover) = hover else {
        return;
    };
    if hover.trigger != target && hover.owner != target {
        return;
    }
    let focused = world
        .get_resource::<UiFocus>()
        .and_then(|focus| focus.state(window))
        .and_then(|state| state.focused)
        .filter(|focused| tooltip_host(world, *focused).is_some());
    if let Some(focused) = focused {
        set_tooltip_hover(world, window, Some(focused));
        return;
    }
    world.resource_mut::<WidgetTooltips>().0.remove(&window);
    if let Some(mut tooltip) = world.get_mut::<Tooltip>(hover.owner) {
        tooltip.visible = false;
        tooltip.reveal_progress = 0;
    }
}

/// Advance tooltip dwell timers using Bevy's frame delta.
pub fn advance_tooltips(world: &mut World) {
    let delta_seconds = world
        .get_resource::<bevy_time::Time>()
        .map_or(1.0 / 60.0, bevy_time::Time::delta_secs);
    advance_tooltips_by(world, delta_seconds);
}

pub(super) fn advance_tooltips_by(world: &mut World, delta_seconds: f32) {
    if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return;
    }
    let pending: Vec<_> = world
        .resource::<WidgetTooltips>()
        .0
        .iter()
        .filter_map(|(window, hover)| {
            world
                .get::<Tooltip>(hover.owner)
                .is_some_and(|tooltip| !tooltip.visible || tooltip.reveal_progress < 1000)
                .then_some(*window)
        })
        .collect();
    if pending.is_empty() {
        return;
    }
    let hovers = {
        let mut tooltips = world.resource_mut::<WidgetTooltips>();
        pending
            .into_iter()
            .filter_map(|window| {
                let hover = tooltips.0.get_mut(&window)?;
                hover.elapsed_seconds += delta_seconds;
                Some(*hover)
            })
            .collect::<Vec<_>>()
    };
    for hover in hovers {
        if let Some(mut tooltip) = world.get_mut::<Tooltip>(hover.owner) {
            let reveal_elapsed = hover.elapsed_seconds * 1000.0 - tooltip.delay_millis as f32;
            if reveal_elapsed < 0.0 {
                continue;
            }
            let progress = if tooltip.reveal_millis == 0 {
                1000
            } else {
                ((reveal_elapsed / tooltip.reveal_millis as f32).clamp(0.0, 1.0) * 1000.0).round()
                    as u16
            };
            if !tooltip.visible || tooltip.reveal_progress != progress {
                tooltip.visible = true;
                tooltip.reveal_progress = progress;
            }
        }
    }
}
