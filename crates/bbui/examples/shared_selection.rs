//! Run with `cargo run -p bbui --example shared_selection`.
//! Two native controls with different labels and ordering share a host selection.
use bbui::prelude::*;
use bbui_eva::{EvaTheme, EvaVisuals, controls::radio_group_by_value};
use bbui_layout::{Rect, UiEdges};
use bbui_lcars::{LcarsPlugin, LcarsTheme, TextRole};
use bbui_style::{ThemeKind, UiThemeScope};
use bbui_widgets::{WidgetEvent, WidgetEventQueue, WidgetValue};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[derive(Resource)]
struct Console(Entity);

fn lcars_selector(theme: &LcarsTheme, page: &str) -> Result<WidgetNode, OptionError> {
    let pages = [("log", "LOG"), ("map", "NAVIGATION"), ("crew", "PERSONNEL")];
    Ok(theme
        .tabs("LCARS page", pages, page)?
        .with_width(UiLength::Px(430.)))
}

fn console(page: &str) -> Result<WidgetTree, OptionError> {
    let theme = LcarsTheme::default();
    let tabs = lcars_selector(&theme, page)?;
    let eva = EvaTheme::default();
    let radio = radio_group_by_value(
        &eva,
        "EVA page",
        [("crew", "ROSTER"), ("log", "RECORDS"), ("map", "POSITION")]
            .map(|(id, label)| (id.into(), label.into(), None)),
        Some(page),
        &EvaVisuals::default(),
    )?;
    let report = match page {
        "log" => "LOG  /  08:20     Survey started",
        "map" => "NAVIGATION  /  Sector 04     Course 127",
        _ => "PERSONNEL  /  12 on duty     4 in reserve",
    };
    Ok(WidgetTree::new(
        WidgetNode::column([
            WidgetNode::column([
                theme.label(TextRole::Readout, "LCARS   /   OPERATIONS"),
                tabs.with_key("lcars"),
                theme.label(TextRole::Readout, report.to_uppercase()),
            ])
            .with_gap(8.)
            .with_theme_scope(theme.scope()),
            WidgetNode::label("EVA   /   SYSTEM ACCESS"),
            radio
                .with_key("eva")
                .with_width(UiLength::Px(430.0))
                .with_theme_scope(UiThemeScope::default().with_tokens(eva)),
        ])
        .with_layout(UiLayoutNode::column(12.0))
        .with_theme_scope(UiThemeScope::new(Theme::new(ThemeKind::Dark))),
    ))
}

fn setup(world: &mut World) -> Result {
    world.spawn(Camera2d);
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)?;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(32.0),
                ..default()
            },
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 540.0, 420.0), 1.0),
        ))
        .id();
    let panel = console("log")?
        .spawn(world, Some(root))
        .map_err(|err| format!("{err:?}"))?;
    world.insert_resource(Console(panel));
    Ok(())
}

fn sync_selection(world: &mut World) -> Result {
    if world.resource::<WidgetEventQueue>().is_empty() {
        return Ok(());
    }
    let events = ViewMount(world.resource::<Console>().0).events(world);
    let page = events.iter().rev().find_map(|event| {
        let WidgetEvent::ValueChanged {
            target,
            after: WidgetValue::Option(index),
            ..
        } = event
        else {
            return None;
        };
        world.get::<OptionValues>(*target)?.value_at(*index)
    });
    if let Some(page) = page {
        let root = world.resource::<Console>().0;
        console(page)?
            .reconcile(world, root)
            .map_err(|err| format!("{err:?}"))?;
    }
    Ok(())
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, BbuiPlugin, bbui_eva::EvaPlugin, LcarsPlugin))
        .add_systems(Startup, setup)
        .add_systems(Last, sync_selection)
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_core::UiFocus;
    use bbui_widgets::{
        RadioGroup, WidgetAction, WidgetActionKind, WidgetActionQueue,
        actions::apply_widget_actions,
    };

    #[test]
    fn lcars_choices_route_keyboard_and_keep_distinct_semantics() -> Result {
        use bbui_core::{UiKeyCode, UiRoutedEvent, UiRoutedEvents, UiTabList};
        let mut app = App::new();
        app.add_plugins(bbui_widgets::WidgetPlugin);
        let window = app.world_mut().spawn_empty().id();
        let t = LcarsTheme::default();
        let pairs = [("a", "ARRAY"), ("b", "ARRAY")];
        for (node, is_tab) in [
            (t.tabs("Page", pairs, "a")?, true),
            (t.segmented_control("Mode", pairs, "a")?, false),
            (t.radio_group("Channel", pairs, Some("a"))?, false),
        ] {
            let target = WidgetTree::new(node)
                .spawn(app.world_mut(), None)
                .map_err(|err| format!("{err:?}"))?;
            assert_eq!(app.world().get::<UiTabList>(target).is_some(), is_tab);
            app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
                window,
                target,
                key: UiKeyCode::ArrowRight,
                pressed: true,
                repeat: false,
                modifiers: default(),
            }];
            app.update();
            let events = app.world_mut().resource::<WidgetEventQueue>().snapshot();
            let value = events.iter().find_map(|event| match event {
                WidgetEvent::ValueChanged {
                    target: owner,
                    after: WidgetValue::Option(index),
                    ..
                } if *owner == target => app.world().get::<OptionValues>(target)?.value_at(*index),
                _ => None,
            });
            assert_eq!(value, Some("b"));
        }
        Ok(())
    }

    #[test]
    fn selections_follow_ids_in_both_directions() -> Result {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<WidgetActionQueue>();
        world.init_resource::<WidgetEventQueue>();
        world.init_resource::<UiFocus>();
        let root = console("log")?
            .spawn(&mut world, None)
            .map_err(|err| format!("{err:?}"))?;
        world.insert_resource(Console(root));
        let tabs = world
            .query_filtered::<Entity, With<ChoiceTabs>>()
            .single(&world)?;
        let radio = world
            .query_filtered::<Entity, With<RadioGroup>>()
            .single(&world)?;
        for (target, index, expected) in [(tabs, 1, "map"), (radio, 0, "crew"), (tabs, 0, "log")] {
            world.resource_mut::<UiFocus>().focused = Some(target);
            world
                .resource_mut::<WidgetActionQueue>()
                .push(WidgetAction::new(
                    target,
                    WidgetActionKind::ChooseOption(index),
                ));
            apply_widget_actions(&mut world);
            sync_selection(&mut world)?;
            assert_eq!(world.resource::<UiFocus>().focused, Some(target));
            use bbui_style::{theme_for_entity, theme_tokens_for_entity};
            let lcars = LcarsTheme::default();
            assert_eq!(lcars.typography.face, EvaTheme::default().typography.body);
            assert_eq!(
                theme_tokens_for_entity::<LcarsTheme>(&world, tabs),
                Some(&lcars)
            );
            assert_eq!(theme_for_entity(&world, tabs).accent, lcars.selected);
            assert!(theme_tokens_for_entity::<EvaTheme>(&world, tabs).is_none());
            assert!(theme_tokens_for_entity::<LcarsTheme>(&world, radio).is_none());
            assert_eq!(
                theme_tokens_for_entity::<EvaTheme>(&world, radio),
                Some(&EvaTheme::default())
            );
            assert_eq!(
                theme_for_entity(&world, radio),
                theme_for_entity(&world, root)
            );
            let tab_index = world.get::<ChoiceTabs>(tabs).map(|model| model.selected);
            let radio_index = world
                .get::<RadioGroup>(radio)
                .and_then(|model| model.selected);
            for (owner, selection) in [(tabs, tab_index), (radio, radio_index)] {
                assert_eq!(
                    world
                        .get::<OptionValues>(owner)
                        .and_then(|v| v.value_at(selection)),
                    Some(expected)
                );
            }
        }
        Ok(())
    }
}
