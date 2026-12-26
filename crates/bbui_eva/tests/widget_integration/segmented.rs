use super::*;

struct TabLayout {
    cells: Vec<Rect>,
    frame: Rect,
    natural_height: f32,
}

// Observe the laid-out options instead of reading the painter's private cache.
fn geometry_for(world: &World, owner: Entity) -> Option<TabLayout> {
    let bounds = world.get::<UiLayoutResult>(owner)?.rect;
    let cells: Vec<_> = option_entities(world, owner)
        .into_iter()
        .map(|e| world.get::<UiLayoutResult>(e).map(|layout| layout.rect))
        .collect::<Option<_>>()?;
    let inset = cells.first()?.x - bounds.x;
    let right = cells
        .iter()
        .map(|cell| cell.x + cell.width)
        .fold(bounds.x, f32::max);
    let bottom = cells.last()?;
    Some(TabLayout {
        frame: Rect {
            width: right + inset - bounds.x,
            ..bounds
        },
        natural_height: bottom.y + bottom.height + inset - bounds.y,
        cells,
    })
}

#[test]
fn eva_fui_segmented_selection_is_a_subtle_tinted_surface() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = bbui_eva::EvaTheme::new(bbui_eva::EvaPreset::Modern, bbui_style::ThemeKind::Dark);
    let owner = WidgetTree::new(bbui_eva::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        1,
        &bbui_eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(owner).remove::<UiRole>();
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect: UiRect::new(10.0, 20.0, 300.0, 36.0),
        clip: None,
        z: 1,
        content_size: [300.0, 36.0],
        dpi_scale: 1.0,
    });
    app.update();
    let selected = geometry_for(app.world(), owner).unwrap().cells[1];
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, color, .. }
            if *rect == ClipRect::from(selected) && color.3 > 0.0 && color.3 < 0.2
    )));
    assert!(
        items
            .iter()
            .any(|item| matches!(&item.primitive, Primitive::RoundedBorder { width: 1.0, .. }))
    );
}

#[test]
fn eva_fui_segmented_selected_states_follow_published_tones() {
    for preset in [bbui_eva::EvaPreset::Modern, bbui_eva::EvaPreset::Mono] {
        for kind in [bbui_style::ThemeKind::Dark, bbui_style::ThemeKind::Light] {
            let theme = bbui_eva::EvaTheme::new(preset, kind);
            for selected in 0..3 {
                let mut app = App::new();
                app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
                let window = app.world_mut().spawn_empty().id();
                let owner = WidgetTree::new(bbui_eva::controls::segmented_control_with_tones(
                    &theme,
                    [
                        ("STANDBY".into(), bbui_eva::EvaTone::Live),
                        ("SYNC".into(), bbui_eva::EvaTone::Nominal),
                        ("CRITICAL".into(), bbui_eva::EvaTone::Danger),
                    ],
                    selected,
                    &bbui_eva::EvaVisuals::default(),
                ))
                .spawn(app.world_mut(), None)
                .unwrap();
                app.world_mut().entity_mut(owner).insert(UiLayoutResult {
                    window,
                    rect: UiRect::new(10.0, 20.0, 400.0, 34.0),
                    clip: None,
                    z: 1,
                    content_size: [400.0, 34.0],
                    dpi_scale: 1.0,
                });
                app.update();
                let layout = geometry_for(app.world(), owner).unwrap();
                let cell = layout.cells[selected];
                let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
                let expected_frame = match (preset, kind) {
                    (bbui_eva::EvaPreset::Modern, bbui_style::ThemeKind::Dark) => {
                        bbui_style::Rgba(39.0 / 255.0, 39.0 / 255.0, 42.0 / 255.0, 1.0)
                    }
                    (bbui_eva::EvaPreset::Mono, bbui_style::ThemeKind::Dark) => {
                        bbui_style::Rgba(33.0 / 255.0, 33.0 / 255.0, 33.0 / 255.0, 1.0)
                    }
                    _ => theme.palette.raised,
                };
                assert!(items.iter().any(|item| matches!(
                    &item.primitive,
                    Primitive::RoundedRect { rect, color, .. }
                        if *rect == ClipRect::from(layout.frame)
                            && *color == expected_frame
                )));
                assert!(items.iter().any(|item| matches!(
                    &item.primitive,
                    Primitive::RoundedBorder { rect, color, .. }
                        if *rect == ClipRect::from(cell) && *color == theme.palette.border
                )));
                let expected_fill = match selected {
                    0 => theme.palette.text.with_alpha(0.045),
                    1 => theme.palette.muted.with_alpha(0.08),
                    _ => theme.palette.danger.with_alpha(0.26),
                };
                assert!(
                    items.iter().any(|item| matches!(
                        &item.primitive,
                        Primitive::RoundedRect { rect, color, .. }
                            if *rect == ClipRect::from(cell) && *color == expected_fill
                    )),
                    "{preset:?} {kind:?} selected {selected} fill"
                );
                let label = ["STANDBY", "SYNC", "CRITICAL"][selected];
                let expected_ink = if selected == 2 {
                    theme.palette.danger
                } else {
                    theme.palette.text
                };
                assert!(
                    items.iter().any(|item| matches!(
                        &item.primitive,
                        Primitive::TextWrapped { text, color, .. }
                            if text == label && *color == expected_ink
                    )),
                    "{preset:?} {kind:?} selected {selected} ink, cells {:?}, intrinsic {:?}: {:?}",
                    layout.cells,
                    app.world().get::<UiWrapRowsIntrinsic>(owner),
                    items
                        .iter()
                        .filter_map(|item| match &item.primitive {
                            Primitive::TextWrapped { text, color, .. } => Some((text, color)),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                );
                let has_tone_line = items.iter().any(|item| {
                    matches!(
                        &item.primitive,
                        Primitive::Line { from, to, width: 1.0, .. }
                            if from[1] == cell.y + cell.height - 1.0
                                && to[1] == from[1]
                                && from[0] == cell.x
                                && to[0] == cell.x + cell.width
                    )
                });
                assert_eq!(has_tone_line, selected != 0);
            }
        }
    }
}

#[test]
fn eva_original_segmented_uses_full_cells_and_source_dividers() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = bbui_eva::EvaTheme::new(bbui_eva::EvaPreset::Original, bbui_style::ThemeKind::Dark);
    let owner = WidgetTree::new(bbui_eva::controls::segmented_control_with_tones(
        &theme,
        [
            ("STANDBY".into(), bbui_eva::EvaTone::Live),
            ("SYNC".into(), bbui_eva::EvaTone::Nominal),
            ("CRITICAL".into(), bbui_eva::EvaTone::Danger),
        ],
        1,
        &bbui_eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect: UiRect::new(10.0, 20.0, 300.0, 36.0),
        clip: None,
        z: 1,
        content_size: [300.0, 36.0],
        dpi_scale: 1.0,
    });
    app.update();
    let geometry = geometry_for(app.world(), owner).unwrap();
    assert!(geometry.cells[0].width > geometry.cells[1].width);
    assert!(geometry.cells[2].width > geometry.cells[1].width);

    let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, color, .. }
            if rect.x == geometry.cells[1].x && rect.y == geometry.cells[1].y
                && rect.width == geometry.cells[1].width
                && rect.height == geometry.cells[1].height && *color == theme.palette.nominal
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { text, color, .. }
            if text == "SYNC" && *color == bbui_style::Rgba(5.0 / 255.0, 10.0 / 255.0, 7.0 / 255.0, 1.0)
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedBorder { rect, width, .. }
            if rect.x == geometry.frame.x && rect.width == geometry.frame.width && *width == 1.5
    )));
    for cell in geometry.cells.iter().take(2) {
        let x = cell.x + cell.width;
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::Line { from, to, .. }
                if from[0] == x && to[0] == x
                    && from[1] == cell.y && to[1] == cell.y + cell.height
        )));
    }
    let default_owner = WidgetTree::new(bbui_eva::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        1,
        &bbui_eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut()
        .entity_mut(default_owner)
        .insert(UiLayoutResult {
            window,
            rect: UiRect::new(10.0, 70.0, 300.0, 36.0),
            clip: None,
            z: 1,
            content_size: [300.0, 36.0],
            dpi_scale: 1.0,
        });
    app.update();
    let default_geometry = geometry_for(app.world(), default_owner).unwrap();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&default_owner].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, color, .. }
            if rect.x == default_geometry.cells[1].x && rect.y == default_geometry.cells[1].y
                && rect.width == default_geometry.cells[1].width
                && rect.height == default_geometry.cells[1].height && *color == theme.palette.live
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { text, color, .. }
            if text == "SYNC" && *color == theme.palette.background
    )));
    let mut emitted = Vec::new();
    send(
        &mut app,
        UiRoutedEvent::Click {
            window,
            target: owner,
            button: UiPointerButton::Primary,
            click_count: 1,
            position: [geometry.cells[2].x + 2.0, 30.0],
        },
        &mut emitted,
    );
    assert_eq!(
        app.world()
            .get::<ChoiceTabs>(owner)
            .map(|tabs| tabs.selected),
        Some(2)
    );
    assert_eq!(emitted.len(), 1);
    send(
        &mut app,
        UiRoutedEvent::Click {
            window,
            target: owner,
            button: UiPointerButton::Primary,
            click_count: 1,
            position: [geometry.frame.x + geometry.frame.width + 2.0, 30.0],
        },
        &mut emitted,
    );
    assert_eq!(
        app.world()
            .get::<ChoiceTabs>(owner)
            .map(|tabs| tabs.selected),
        Some(2)
    );
    assert_eq!(emitted.len(), 1);
}

#[test]
fn eva_segmented_wraps_rows_with_matching_paint_and_option_bounds() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = bbui_eva::EvaTheme::new(bbui_eva::EvaPreset::Original, bbui_style::ThemeKind::Dark);
    let owner = WidgetTree::new(bbui_eva::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        2,
        &bbui_eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    let rect = UiRect::new(10.0, 20.0, 120.0, 96.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.update();
    let geometry = geometry_for(app.world(), owner).unwrap();
    assert!(geometry.natural_height > 34.0);
    assert!(geometry.cells[1].y > geometry.cells[0].y);
    assert!(geometry.cells[2].y > geometry.cells[1].y);

    let cells = geometry.cells.clone();
    let option_entities = option_entities(app.world(), owner);
    for (option, cell) in option_entities.iter().zip(&cells) {
        let result = app.world().get::<UiLayoutResult>(*option).unwrap();
        assert_eq!(result.rect, *cell);
        let hit = app.world().get::<UiHitBox>(*option).unwrap();
        assert_eq!(
            hit.rect,
            UiRect::new(cell.x, cell.y, cell.width, cell.height)
        );
    }
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
    assert!(
        !items
            .iter()
            .any(|item| matches!(&item.primitive, Primitive::Line { .. }))
    );
}

#[test]
fn eva_segmented_auto_height_matches_published_preset_metrics() {
    use bbui_core::{CorePlugin, UiNode};
    use bbui_layout::{LayoutPlugin, UiLayoutNode, UiLayoutRoot};
    use bbui_text::TextPlugin;

    for (preset, height, row_height, inset) in [
        (bbui_eva::EvaPreset::Original, 27.0, 24.0, 1.5),
        (bbui_eva::EvaPreset::Modern, 34.0, 26.0, 4.0),
        (bbui_eva::EvaPreset::Mono, 34.0, 26.0, 4.0),
    ] {
        let mut app = App::new();
        app.add_plugins((
            CorePlugin,
            bbui_style::StylePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
        ));
        let window = app.world_mut().spawn_empty().id();
        let root = app
            .world_mut()
            .spawn((
                UiNode,
                UiLayoutRoot::new(window, UiRect::new(0.0, 0.0, 400.0, 100.0), 1.0),
                UiLayoutNode::column(0.0),
            ))
            .id();
        let theme = bbui_eva::EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
        let owner = WidgetTree::new(bbui_eva::controls::segmented_control(
            &theme,
            ["STANDBY", "SYNC", "CRITICAL"],
            1,
            &bbui_eva::EvaVisuals::default(),
        ))
        .spawn(app.world_mut(), Some(root))
        .unwrap();
        app.update();
        let layout = app.world().get::<UiLayoutResult>(owner).unwrap();
        let wrap = app.world().get::<UiWrapRowsIntrinsic>(owner).unwrap();
        assert!((layout.rect.height - height).abs() < 0.01, "{preset:?}");
        assert!((wrap.row_height - row_height).abs() < 0.01, "{preset:?}");
        assert!((wrap.horizontal_inset - inset).abs() < 0.01, "{preset:?}");
    }
}

#[test]
fn eva_segmented_auto_height_moves_following_content_after_wrap() {
    use bbui_core::{CorePlugin, UiNode};
    use bbui_layout::{LayoutPlugin, UiLayoutNode, UiLayoutRoot, UiLength};
    use bbui_text::TextPlugin;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        bbui_style::StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, UiRect::new(0.0, 0.0, 400.0, 300.0), 1.0),
            UiLayoutNode::column(5.0),
        ))
        .id();
    let theme = bbui_eva::EvaTheme::new(bbui_eva::EvaPreset::Original, bbui_style::ThemeKind::Dark);
    let controls = WidgetNode::column([
        bbui_eva::controls::segmented_control(
            &theme,
            ["STANDBY", "SYNC", "CRITICAL"],
            0,
            &bbui_eva::EvaVisuals::default(),
        )
        .with_key("segmented")
        .with_width(UiLength::Px(120.0)),
        WidgetNode::label("FOLLOWING CONTENT").with_key("following"),
    ]);
    WidgetTree::new(controls)
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    app.update();
    let owner = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "segmented")
                .then_some(entry.id())
        })
        .unwrap();
    let following = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "following")
                .then_some(entry.id())
        })
        .unwrap();
    let bounds = app.world().get::<UiLayoutResult>(owner).unwrap().rect;
    let next = app.world().get::<UiLayoutResult>(following).unwrap().rect;
    let geometry = geometry_for(app.world(), owner).unwrap();
    assert!((bounds.height - geometry.natural_height).abs() < 0.5);
    assert!(geometry.cells[2].y > geometry.cells[1].y);
    assert!(next.y >= bounds.y + bounds.height + 5.0 - 0.5);
    app.update();
    let before = option_entities(app.world(), owner);
    app.update();
    assert_eq!(before, option_entities(app.world(), owner));
    app.world_mut()
        .get_mut::<UiLayoutNode>(owner)
        .unwrap()
        .size
        .width = UiLength::Px(300.0);
    app.world_mut()
        .get_mut::<bbui_style::UiInlineStyle>(owner)
        .unwrap()
        .set(
            bbui_style::UiStyleProperty::Width,
            bbui_style::UiStyleValue::Length(UiLength::Px(300.0)),
        );
    app.update();
    let wide = app.world().get::<UiLayoutResult>(owner).unwrap().rect;
    let wide_next = app.world().get::<UiLayoutResult>(following).unwrap().rect;
    let wide_cells = &geometry_for(app.world(), owner).unwrap().cells;
    assert!((wide.height - 27.0).abs() < 0.5);
    assert!((wide_cells[0].y - wide_cells[2].y).abs() < 0.5);
    assert!(wide_next.y < next.y);
    let before = option_entities(app.world(), owner);
    app.update();
    assert_eq!(before, option_entities(app.world(), owner));
    assert!(app.world().get::<UiWrapRowsIntrinsic>(owner).is_some());
    app.world_mut().entity_mut(owner).remove::<ChoiceTabs>();
    assert!(app.world().get::<UiWrapRowsIntrinsic>(owner).is_none());
}

#[test]
fn eva_segmented_fits_labels_inside_narrow_cells() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = bbui_eva::EvaTheme::new(bbui_eva::EvaPreset::Original, bbui_style::ThemeKind::Dark);
    let owner = WidgetTree::new(bbui_eva::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        0,
        &bbui_eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .expect("segmented control");
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect: UiRect::new(10.0, 20.0, 120.0, 36.0),
        clip: None,
        z: 1,
        content_size: [120.0, 36.0],
        dpi_scale: 1.0,
    });
    app.update();
    let cells = geometry_for(app.world(), owner).unwrap().cells;
    let labels: Vec<_> = app.world().resource::<DisplayList>().widget_fragments()[&owner]
        .items
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::TextWrapped { origin, text, .. } => Some((*origin, text.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(labels.len(), 3);
    assert!(labels.iter().any(|(_, text)| text.ends_with('…')));
    for ((origin, text), cell) in labels.iter().zip(cells) {
        let width = {
            let size = app
                .world()
                .get::<UiComputedStyle>(owner)
                .and_then(|style| style.scalar(UiStyleProperty::FontSize))
                .unwrap_or(Theme::default().font_size);
            let font = bbui_text::resolve_text_font(
                app.world(),
                owner,
                bbui_text::ui_default_text_font(size),
            );
            let spacing = app
                .world()
                .get::<UiTextLayout>(owner)
                .map(|layout| layout.letter_spacing)
                .unwrap_or_default();
            measured_text_width_with_font(app.world_mut(), Some(owner), text, &font, spacing, size)
        };
        assert!(origin[0] >= cell.x + 11.5);
        assert!(origin[0] + width <= cell.x + cell.width - 11.5);
    }
}
