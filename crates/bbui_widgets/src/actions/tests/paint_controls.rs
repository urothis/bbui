use super::*;

#[test]
fn evangelion_chart_headings_use_source_faces_and_measured_spacing() {
    use crate::evangelion::{
        EvangelionFontRole, EvangelionPreset, EvangelionTheme, EvangelionTone,
        charts::{ChartKind, ChartSeries, EvangelionChart},
    };
    use bbui_style::ThemeKind;
    use bevy_text::FontSource;

    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let theme = EvangelionTheme::new(EvangelionPreset::Modern, ThemeKind::Dark);
    let Ok(mut chart) = EvangelionChart::new(
        ChartKind::Line,
        theme.clone(),
        vec!["A".into(), "B".into()],
        vec![ChartSeries::new(
            "CORE",
            vec![40.0, 60.0],
            EvangelionTone::Live,
        )],
    ) else {
        panic!("fixed chart fixture must be valid");
    };
    chart.annotations.title = Some("ENERGY OUTPUT".into());
    chart.annotations.title_jp = Some("出力".into());
    let owner = WidgetTree::new(chart.view())
        .spawn(app.world_mut(), None)
        .unwrap();
    let rect = UiRect::new(10.0, 20.0, 360.0, 240.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.update();
    let fragment = &app.world().resource::<DisplayList>().widget_fragments()[&owner];
    let (title_x, title_font) = fragment
        .items
        .iter()
        .find_map(|item| match &item.primitive {
            Primitive::TextWrapped {
                origin,
                text,
                style: Some(style),
                ..
            } if text == "ENERGY OUTPUT" => style.font.clone().map(|font| (origin[0], font)),
            _ => None,
        })
        .unwrap();
    let (japanese_x, japanese_font) = fragment
        .items
        .iter()
        .find_map(|item| match &item.primitive {
            Primitive::TextWrapped {
                origin,
                text,
                style: Some(style),
                ..
            } if text == "出力" => style.font.clone().map(|font| (origin[0], font)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        title_font.font,
        FontSource::list([
            FontSource::Family(
                theme
                    .typography
                    .face(EvangelionFontRole::Wide)
                    .family
                    .clone()
                    .into()
            ),
            FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
        ])
    );
    assert_eq!(
        japanese_font.font,
        FontSource::list([
            FontSource::Family(
                theme
                    .typography
                    .face(EvangelionFontRole::Mincho)
                    .family
                    .clone()
                    .into()
            ),
            FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
        ])
    );
    let width = measured_text_width_with_font(
        app.world_mut(),
        None,
        "ENERGY OUTPUT",
        &title_font,
        LetterSpacing::Px(0.9),
        18.0,
    );
    assert!((japanese_x - title_x - width - 10.0).abs() < 0.01);
}

#[test]
fn evangelion_slider_value_uses_its_mono_face_and_measured_alignment() {
    use crate::evangelion::{
        EvangelionFontRole, EvangelionPreset, EvangelionTheme, EvangelionVisuals, controls,
    };
    use bbui_style::ThemeKind;
    use bevy_text::FontSource;

    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let owner = WidgetTree::new(controls::slider(
        &theme,
        "A.T. FIELD",
        74.0,
        0.0,
        100.0,
        1.0,
        &EvangelionVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    let rect = UiRect::new(10.0, 20.0, 240.0, 64.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.update();
    let slider = app.world().get::<Slider>(owner).unwrap().clone();
    let mono = theme.typography.face(EvangelionFontRole::Mono);
    assert_eq!(slider.value_face.as_ref(), Some(mono));
    let (origin, font, text) = app.world().resource::<DisplayList>().widget_fragments()[&owner]
        .items
        .iter()
        .find_map(|item| match &item.primitive {
            Primitive::TextWrapped {
                origin,
                style: Some(style),
                text,
                ..
            } if text != "A.T. FIELD" => Some((*origin, style.font.clone().unwrap(), text.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        font.font,
        FontSource::list([
            FontSource::Family(mono.family.clone().into()),
            FontSource::Family(bbui_text::UI_DEFAULT_FONT_FAMILY.into()),
            FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
        ])
    );
    let width = slider_value_text_width(
        app.world_mut(),
        owner,
        &slider,
        &text,
        &Theme::new(ThemeKind::Dark),
    );
    assert!((origin[0] + width - (rect.x + rect.width - 4.0)).abs() < 0.01);
}

#[test]
pub(super) fn evangelion_show_cards_paint_source_archetypes_and_keep_vote_host_owned() {
    use crate::evangelion::{
        EvangelionPreset, EvangelionTheme, EvangelionVisuals,
        cards::{ChamberVote, EvangelionShowCard},
    };
    use bbui_style::ThemeKind;

    let mut app = App::new();
    app.add_plugins(WidgetPlugin).init_resource::<UiFocus>();
    let window = app.world_mut().spawn_empty().id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let cards = [
        EvangelionShowCard::episode(
            &theme,
            "EPISODE: 01",
            "使\n徒、襲来",
            "ANGEL ATTACK",
            &visuals,
        ),
        EvangelionShowCard::monolith(&theme, "COUNCIL // 01", "01", "SOUND ONLY", &visuals),
        EvangelionShowCard::chamber(
            &theme,
            "NODE-02",
            "CORTEX·2",
            ChamberVote::Approved,
            &visuals,
        ),
    ];
    let owners: Vec<_> = cards
        .into_iter()
        .enumerate()
        .map(|(at, card)| {
            let owner = WidgetTree::new(card.view())
                .spawn(app.world_mut(), None)
                .unwrap();
            let rect = UiRect::new(10.0 + at as f32 * 230.0, 20.0, 220.0, 196.0);
            app.world_mut().entity_mut(owner).insert(UiLayoutResult {
                window,
                rect,
                clip: None,
                z: 1,
                content_size: [rect.width, rect.height],
                dpi_scale: 1.0,
            });
            owner
        })
        .collect();
    app.update();
    assert!(app.world().get::<Button>(owners[0]).is_none());
    assert!(app.world().get::<Button>(owners[1]).is_none());
    assert!(app.world().get::<Button>(owners[2]).is_some());
    let list = app.world().resource::<DisplayList>();
    assert!(list.widget_fragments()[&owners[1]].items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { style: Some(style), text, .. }
            if text == "01" && style.effect.as_ref().is_some_and(|effect| !effect.fill && effect.outline_width == 2.0)
    )));
    assert!(
        list.widget_fragments()[&owners[2]]
            .items
            .iter()
            .any(|item| matches!(
                &item.primitive,
                Primitive::ChamferedRect { cut_x, cut_y, .. } if *cut_x == 0.16 && *cut_y == 0.2
            ))
    );

    app.world_mut()
        .resource_mut::<UiFocus>()
        .state_mut(window)
        .focused = Some(owners[2]);
    app.update();
    assert!(
        app.world().resource::<DisplayList>().widget_fragments()[&owners[2]]
            .items
            .iter()
            .any(|item| matches!(
                &item.primitive,
                Primitive::ChamferedRect { fill, border_width, .. }
                    if *fill == Rgba::TRANSPARENT && *border_width == 2.0
            ))
    );
    app.world_mut()
        .entity_mut(owners[2])
        .insert(UiEnabled(false));
    app.update();
    let chamber_shapes: Vec<_> = app.world().resource::<DisplayList>().widget_fragments()
        [&owners[2]]
        .items
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::ChamferedRect { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(chamber_shapes.len(), 1);
    assert!((chamber_shapes[0].3 - 0.36).abs() < 0.001);
    app.world_mut()
        .entity_mut(owners[2])
        .insert(UiEnabled(true));
    app.world_mut()
        .resource_mut::<UiFocus>()
        .state_mut(window)
        .focused = None;
    app.update();

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Click {
        window,
        target: owners[2],
        button: UiPointerButton::Primary,
        click_count: 1,
        position: [520.0, 80.0],
    }];
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| {
                matches!(event, WidgetEvent::Activated { target } if *target == owners[2])
            })
    );
    assert!(matches!(
        &app.world()
            .get::<EvangelionShowCard>(owners[2])
            .unwrap()
            .content,
        crate::evangelion::cards::ShowCardContent::Chamber {
            vote: ChamberVote::Approved,
            ..
        }
    ));

    let gradient = EvangelionVisuals {
        gradient: vec![
            theme.palette.live.with_alpha(0.6),
            theme.palette.danger,
            theme.palette.nominal,
        ],
        ..Default::default()
    };
    let updated = EvangelionShowCard::chamber(
        &theme,
        "NODE-02",
        "CORTEX·2",
        ChamberVote::Rejected,
        &gradient,
    )
    .with_gradient_phase(0.25)
    .view();
    assert_eq!(
        WidgetTree::new(updated)
            .reconcile(app.world_mut(), owners[2])
            .unwrap(),
        owners[2]
    );
    app.update();
    assert!(
        app.world().resource::<DisplayList>().widget_fragments()[&owners[2]]
            .items
            .iter()
            .any(|item| matches!(
                &item.primitive,
                Primitive::ChamferedRect { gradient: Some(_), gradient_phase, .. }
                    if *gradient_phase == 0.25
            ))
    );
    app.world_mut()
        .entity_mut(owners[2])
        .insert(UiEnabled(false));
    app.update();
    assert!(
        app.world().resource::<DisplayList>().widget_fragments()[&owners[2]]
            .items
            .iter()
            .any(|item| matches!(
                &item.primitive,
                Primitive::ChamferedRect { gradient: Some(colors), .. }
                    if (colors[0].3 - 0.216).abs() < 0.001
            ))
    );
}

#[test]
pub(super) fn evangelion_fields_keep_native_editing_with_preset_frames() {
    for (preset, underline) in [
        (crate::evangelion::EvangelionPreset::Original, false),
        (crate::evangelion::EvangelionPreset::Modern, true),
    ] {
        let mut app = App::new();
        app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
        let window = app.world_mut().spawn_empty().id();
        let theme = crate::evangelion::EvangelionTheme::new(preset, bbui_style::ThemeKind::Dark);
        let owner = WidgetTree::new(crate::evangelion::controls::input(
            &theme,
            "REPORT",
            "READY",
            &crate::evangelion::EvangelionVisuals::default(),
        ))
        .spawn(app.world_mut(), None)
        .unwrap();
        let editor = app.world().get::<UiChildren>(owner).unwrap().0[1];
        let rect = UiRect::new(10.0, 38.0, 220.0, 36.0);
        app.world_mut().entity_mut(owner).insert(UiLayoutResult {
            window,
            rect: UiRect::new(10.0, 20.0, 220.0, 54.0),
            clip: None,
            z: 1,
            content_size: [220.0, 54.0],
            dpi_scale: 1.0,
        });
        app.world_mut().entity_mut(editor).insert(UiLayoutResult {
            window,
            rect,
            clip: None,
            z: 2,
            content_size: [rect.width, rect.height],
            dpi_scale: 1.0,
        });
        app.update();
        assert_eq!(app.world().get::<TextField>(editor).unwrap().text, "READY");
        assert_eq!(
            app.world().get::<UiTextLayout>(editor).unwrap().inset,
            [10.0, 8.0]
        );
        assert_eq!(
            app.world()
                .get::<bbui_core::UiAccessibleName>(editor)
                .unwrap()
                .0,
            "REPORT"
        );
        let items = &app.world().resource::<DisplayList>().widget_fragments()[&editor].items;
        assert_eq!(
            items.iter().any(|item| matches!(
                &item.primitive,
                Primitive::RoundedBorder { rect: border, .. }
                    if border.y == rect.y && border.height == rect.height
            )),
            !underline
        );
        assert_eq!(
            items.iter().any(|item| matches!(
                &item.primitive,
                Primitive::RoundedRect { rect: line, radius: 0.0, .. }
                    if line.y > rect.y + 30.0 && line.height <= 2.0
            )),
            underline
        );
    }
}

#[test]
pub(super) fn evangelion_fui_segmented_selection_is_a_subtle_tinted_surface() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = crate::evangelion::EvangelionTheme::new(
        crate::evangelion::EvangelionPreset::Modern,
        bbui_style::ThemeKind::Dark,
    );
    let owner = WidgetTree::new(crate::evangelion::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        1,
        &crate::evangelion::EvangelionVisuals::default(),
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
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { color, .. } if color.3 > 0.0 && color.3 < 0.2
    )));
    assert!(
        items
            .iter()
            .any(|item| matches!(&item.primitive, Primitive::RoundedBorder { width: 1.0, .. }))
    );
}

#[test]
pub(super) fn evangelion_original_segmented_uses_full_cells_and_source_dividers() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = crate::evangelion::EvangelionTheme::new(
        crate::evangelion::EvangelionPreset::Original,
        bbui_style::ThemeKind::Dark,
    );
    let owner = WidgetTree::new(crate::evangelion::controls::segmented_control_with_tones(
        &theme,
        [
            ("STANDBY".into(), crate::evangelion::EvangelionTone::Live),
            ("SYNC".into(), crate::evangelion::EvangelionTone::Nominal),
            ("CRITICAL".into(), crate::evangelion::EvangelionTone::Danger),
        ],
        1,
        &crate::evangelion::EvangelionVisuals::default(),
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
    let geometry = app
        .world()
        .get::<ChoiceTabGeometry>(owner)
        .cloned()
        .expect("source segmented geometry");
    assert!(geometry.cells[0].width > geometry.cells[1].width);
    assert!(geometry.cells[2].width > geometry.cells[1].width);
    assert_eq!(geometry.hit([geometry.cells[1].x + 2.0, 30.0]), Some(1));
    assert_eq!(
        geometry.hit([geometry.frame.x + geometry.frame.width + 2.0, 30.0]),
        None
    );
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
    for x in [geometry.cells[1].x, geometry.cells[2].x] {
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::Line { from, to, .. }
                if from[0] == x && to[0] == x && from[1] == 20.0 && to[1] == 56.0
        )));
    }
    let default_owner = WidgetTree::new(crate::evangelion::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        1,
        &crate::evangelion::EvangelionVisuals::default(),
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
    let default_geometry = app
        .world()
        .get::<ChoiceTabGeometry>(default_owner)
        .cloned()
        .expect("source segmented geometry");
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
    click_choice_tabs(
        app.world_mut(),
        owner,
        [geometry.cells[2].x + 2.0, 30.0],
        &mut emitted,
    );
    assert_eq!(
        app.world()
            .get::<ChoiceTabs>(owner)
            .map(|tabs| tabs.selected),
        Some(2)
    );
    assert_eq!(emitted.len(), 1);
    click_choice_tabs(
        app.world_mut(),
        owner,
        [geometry.frame.x + geometry.frame.width + 2.0, 30.0],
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
fn evangelion_segmented_fits_labels_inside_narrow_cells() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    let theme = crate::evangelion::EvangelionTheme::new(
        crate::evangelion::EvangelionPreset::Original,
        bbui_style::ThemeKind::Dark,
    );
    let owner = WidgetTree::new(crate::evangelion::controls::segmented_control(
        &theme,
        ["STANDBY", "SYNC", "CRITICAL"],
        0,
        &crate::evangelion::EvangelionVisuals::default(),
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
    let cells = app
        .world()
        .get::<ChoiceTabGeometry>(owner)
        .expect("segmented geometry")
        .cells
        .clone();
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
        let width =
            measured_text_width(app.world_mut(), owner, text, &bbui_style::Theme::default());
        assert!(origin[0] >= cell.x + 5.5);
        assert!(origin[0] + width <= cell.x + cell.width - 5.5);
    }
}

#[test]
fn countdown_tempo_lamp_bars_scale_with_density() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let owner = WidgetTree::new(
        WidgetNode::choice_tabs(ChoiceTabs::new(
            ["STOP", "SLOW", "NORMAL", "RACING", "DANGER"],
            2,
        ))
        .with_role("evangelion-countdown-tempo"),
    )
    .spawn(app.world_mut(), None)
    .unwrap();
    let rect = UiRect::new(10.0, 20.0, 380.0, 86.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.update();
    let bars = app.world().resource::<DisplayList>().widget_fragments()[&owner]
        .items
        .iter()
        .filter_map(|item| match item.primitive {
            Primitive::RoundedRect { rect, .. } if (rect.height - 12.0).abs() < 0.01 => Some(rect),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(bars.len(), 5);
    assert!(bars.iter().all(|bar| bar.width > 40.0));
}

#[test]
pub(super) fn evangelion_slider_uses_source_track_and_rectangular_thumb() {
    for (preset, track_height, thumb_width) in [
        (crate::evangelion::EvangelionPreset::Original, 5.0, 11.0),
        (crate::evangelion::EvangelionPreset::Modern, 1.0, 6.0),
    ] {
        let mut app = App::new();
        app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
        let window = app.world_mut().spawn_empty().id();
        let theme = crate::evangelion::EvangelionTheme::new(preset, bbui_style::ThemeKind::Dark);
        let owner = WidgetTree::new(crate::evangelion::controls::slider(
            &theme,
            "SYNC RATIO",
            68.0,
            0.0,
            100.0,
            1.0,
            &crate::evangelion::EvangelionVisuals::default(),
        ))
        .spawn(app.world_mut(), None)
        .unwrap();
        app.world_mut().entity_mut(owner).insert(UiLayoutResult {
            window,
            rect: UiRect::new(10.0, 20.0, 300.0, 55.0),
            clip: None,
            z: 1,
            content_size: [300.0, 55.0],
            dpi_scale: 1.0,
        });
        app.update();
        let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::RoundedRect { rect, radius: 0.0, .. }
                if rect.height == track_height && rect.width > 200.0
        )));
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::RoundedRect { rect, radius: 0.0, .. }
                if rect.height == 18.0 && rect.width == thumb_width
        )));
        assert!(
            !items
                .iter()
                .any(|item| matches!(&item.primitive, Primitive::Ellipse { .. }))
        );
    }
}

#[test]
pub(super) fn plain_label_text_is_not_duplicated_as_an_editor_prefix() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let label = app
        .world_mut()
        .spawn((
            Label::new("SYNC RATIO"),
            TextBuffer::new("SYNC RATIO"),
            UiTextLayout::default(),
        ))
        .id();
    let field = app
        .world_mut()
        .spawn((
            Label::new("Name"),
            TextField::new("Ada"),
            TextBuffer::new("Ada"),
            UiTextLayout::text_field("Name"),
        ))
        .id();
    sync_text_controls(app.world_mut());
    assert_eq!(
        app.world()
            .get::<UiTextLayout>(label)
            .map(|layout| layout.prefix.as_str()),
        Some("")
    );
    assert_eq!(
        app.world()
            .get::<UiTextLayout>(field)
            .map(|layout| layout.prefix.as_str()),
        Some("Name: ")
    );
}

#[test]
pub(super) fn styled_label_paints_at_the_font_size_used_for_layout() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let mut style = UiComputedStyle::default();
    style.properties.insert(
        UiStyleProperty::FontSize,
        bbui_style::UiStyleValue::Scalar(32.0),
    );
    let mut text_layout = UiTextLayout::default();
    text_layout.line_break = Some(LineBreak::AnyCharacter);
    app.world_mut().spawn((
        UiNode,
        Label::new("READOUT"),
        text_layout,
        style,
        UiLayoutResult {
            window,
            rect: UiRect::new(0.0, 0.0, 240.0, 48.0),
            clip: None,
            z: 0,
            content_size: [240.0, 48.0],
            dpi_scale: 1.0,
        },
    ));
    app.update();
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .any(|item| {
                matches!(
                    &item.primitive,
                    Primitive::TextWrapped { style: Some(style), .. }
                        if style.font.as_ref().is_some_and(|font|
                            matches!(font.font_size, FontSize::Px(32.0)))
                            && style.line_break == LineBreak::AnyCharacter
                )
            })
    );
}

#[test]
pub(super) fn switch_shapes_keep_distinct_track_and_thumb_geometry() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let mut controls = Vec::new();
    for (index, role) in ["switch", "switch-square"].into_iter().enumerate() {
        let entity = app
            .world_mut()
            .spawn((
                UiNode,
                UiRole(role.into()),
                Checkbox::new("", true),
                UiLayoutResult {
                    window,
                    rect: UiRect::new(10.0, index as f32 * 30.0, 42.0, 24.0),
                    clip: None,
                    z: 1,
                    content_size: [42.0, 24.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        controls.push(entity);
    }
    app.update();
    let fragments = app.world().resource::<DisplayList>();
    let rounded = &fragments.widget_fragments()[&controls[0]].items;
    let square = &fragments.widget_fragments()[&controls[1]].items;
    assert!(matches!(
        rounded[0].primitive,
        Primitive::RoundedRect { radius: 11.0, .. }
    ));
    assert!(matches!(rounded[1].primitive, Primitive::Ellipse { .. }));
    assert!(matches!(
        square[0].primitive,
        Primitive::RoundedRect { radius: 4.0, .. }
    ));
    assert!(matches!(
        square[1].primitive,
        Primitive::RoundedRect { radius: 2.0, .. }
    ));
}

#[test]
pub(super) fn switch_row_paints_one_surface_label_and_right_aligned_track() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            UiRole("switch-row-square".into()),
            Checkbox::new("POWER", true),
            UiLayoutResult {
                window,
                rect: UiRect::new(10.0, 20.0, 240.0, 45.0),
                clip: None,
                z: 1,
                content_size: [240.0, 45.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, .. }
            if rect.x == 10.0 && rect.width == 240.0 && rect.height == 45.0
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, radius: 4.0, .. }
            if rect.x == 194.0 && rect.width == 44.0 && rect.height == 22.0
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::Text { text, .. } | Primitive::TextWrapped { text, .. }
            if text == "POWER"
    )));
}

#[test]
pub(super) fn evangelion_checkbox_row_paints_full_surface_and_source_box() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            UiRole("evangelion-checkbox-row".into()),
            Checkbox::new("ENGINE", true),
            UiLayoutResult {
                window,
                rect: UiRect::new(10.0, 20.0, 240.0, 41.0),
                clip: None,
                z: 1,
                content_size: [240.0, 41.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, .. }
            if rect.x == 10.0 && rect.width == 240.0 && rect.height == 41.0
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedBorder { rect, width: 1.5, .. }
            if rect.x == 22.0 && rect.width == 18.0 && rect.height == 18.0
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect, radius: 0.0, .. }
            if rect.x == 27.5 && rect.y == 37.0 && rect.width == 7.0 && rect.height == 7.0
    )));
    assert!(!items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::Text { text, .. } | Primitive::TextWrapped { text, .. }
            if text == "✓"
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::Text { text, .. } | Primitive::TextWrapped { text, .. }
            if text == "ENGINE"
    )));
}

#[test]
pub(super) fn evangelion_radio_rows_paint_at_virtual_option_bounds() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            UiRole("evangelion-radio-group".into()),
            RadioGroup::new(["INTERNAL", "EXTERNAL"], Some(0)),
            UiLayoutResult {
                window,
                rect: UiRect::new(10.0, 20.0, 240.0, 110.0),
                clip: None,
                z: 1,
                content_size: [240.0, 110.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    for y in [40.0, 89.0] {
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::RoundedRect { rect, .. }
                if rect.x == 10.0 && rect.y == y && rect.width == 240.0 && rect.height == 41.0
        )));
    }
}

#[test]
pub(super) fn switch_styles_recolor_each_state_for_both_shapes() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let on = Rgba(0.7, 0.2, 0.1, 1.0);
    let off = Rgba(0.1, 0.3, 0.5, 1.0);
    let thumb = Rgba(0.9, 0.8, 0.2, 1.0);
    let disabled_track = Rgba(0.3, 0.2, 0.1, 1.0);
    let disabled_thumb = Rgba(0.6, 0.5, 0.4, 1.0);
    let mut style = UiComputedStyle::default();
    for (property, color) in [
        (UiStyleProperty::AccentColor, on),
        (UiStyleProperty::SwitchOffTrackColor, off),
        (UiStyleProperty::SwitchThumbColor, thumb),
        (UiStyleProperty::SwitchDisabledTrackColor, disabled_track),
        (UiStyleProperty::SwitchDisabledThumbColor, disabled_thumb),
    ] {
        style
            .properties
            .insert(property, UiStyleValue::Color(color));
    }
    let mut controls = Vec::new();
    for (shape, role) in ["switch", "switch-square"].into_iter().enumerate() {
        for state in 0..3 {
            let mut checkbox = Checkbox::new("", state != 1);
            checkbox.enabled = state != 2;
            let entity = app
                .world_mut()
                .spawn((
                    UiNode,
                    UiRole(role.into()),
                    checkbox,
                    style.clone(),
                    UiLayoutResult {
                        window,
                        rect: UiRect::new(10.0, (shape * 3 + state) as f32 * 30.0, 42.0, 24.0),
                        clip: None,
                        z: 1,
                        content_size: [42.0, 24.0],
                        dpi_scale: 1.0,
                    },
                ))
                .id();
            controls.push(entity);
        }
    }
    app.update();
    let display = app.world().resource::<DisplayList>();
    let close = |a: Rgba, b: Rgba| {
        [a.0 - b.0, a.1 - b.1, a.2 - b.2, a.3 - b.3]
            .into_iter()
            .all(|difference| difference.abs() < 1e-6)
    };
    for (index, entity) in controls.into_iter().enumerate() {
        let items = &display.widget_fragments()[&entity].items;
        let expected_track = [on, off, disabled_track][index % 3];
        let expected_thumb = if index % 3 == 2 {
            disabled_thumb
        } else {
            thumb
        };
        assert!(matches!(
            items[0].primitive,
            Primitive::RoundedRect { color, .. } if close(color, expected_track)
        ));
        assert!(matches!(
            items[1].primitive,
            Primitive::RoundedRect { color, .. } | Primitive::Ellipse { color, .. }
                if close(color, expected_thumb)
        ));
    }
}

#[test]
pub(super) fn switch_modifiers_follow_track_shape_and_state() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let visuals = SwitchVisuals::default()
        .with_track_outline(crate::SwitchOutline::new(
            crate::SwitchStateColors::both(Rgba(0.1, 0.2, 0.3, 1.0), Rgba(0.7, 0.8, 0.9, 1.0)),
            1.5,
        ))
        .with_thumb_outline(crate::SwitchOutline::new(
            crate::SwitchStateColors::on(Rgba(1.0, 0.5, 0.2, 1.0)),
            1.0,
        ))
        .with_track_glow(crate::SwitchGlow::new(
            crate::SwitchStateColors::on(Rgba(0.4, 0.6, 1.0, 1.0)),
            8.0,
            1.0,
        ));
    let mut controls = Vec::new();
    for (shape, role) in ["switch", "switch-square"].into_iter().enumerate() {
        for checked in [false, true] {
            controls.push(
                app.world_mut()
                    .spawn((
                        UiNode,
                        UiRole(role.into()),
                        Checkbox::new("", checked),
                        visuals.clone(),
                        UiLayoutResult {
                            window,
                            rect: UiRect::new(
                                10.0,
                                (shape * 2 + checked as usize) as f32 * 30.0,
                                42.0,
                                24.0,
                            ),
                            clip: None,
                            z: 1,
                            content_size: [42.0, 24.0],
                            dpi_scale: 1.0,
                        },
                    ))
                    .id(),
            );
        }
    }
    app.update();
    let display = app.world().resource::<DisplayList>();
    for (index, entity) in controls.into_iter().enumerate() {
        let items = &display.widget_fragments()[&entity].items;
        let on = index % 2 == 1;
        let radius = if index < 2 { 11.0 } else { 4.0 };
        assert_eq!(
            items
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::Shadow { .. }))
                .count(),
            usize::from(on)
        );
        assert!(items.iter().any(|item| matches!(item.primitive,
            Primitive::RoundedBorder { rect, radius: border_radius, width: 1.5, color }
                if rect.width == 42.0 && border_radius == radius && color == if on { Rgba(0.7, 0.8, 0.9, 1.0) } else { Rgba(0.1, 0.2, 0.3, 1.0) }
        )));
        assert_eq!(
            items
                .iter()
                .filter(|item| matches!(
                    item.primitive,
                    Primitive::RoundedBorder { width: 1.0, .. }
                ))
                .count(),
            usize::from(on)
        );
    }
}

#[test]
pub(super) fn switch_gradients_paint_track_thumb_outline_and_glow() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let palette = crate::SwitchGradient::on([
        ThemeColorToken::Accent,
        ThemeColorToken::EditorObjectAccent,
        ThemeColorToken::Accent,
    ]);
    let visuals = SwitchVisuals::default()
        .with_track_gradient(palette.clone())
        .with_thumb_gradient(palette.clone())
        .with_track_outline(crate::SwitchOutline::gradient(palette.clone(), 2.0))
        .with_track_glow(crate::SwitchGlow::gradient(palette, 8.0, 1.0))
        .with_gradient_phase(0.25);
    let mut controls = Vec::new();
    for enabled in [true, false] {
        let mut checkbox = Checkbox::new("", true);
        checkbox.enabled = enabled;
        controls.push(
            app.world_mut()
                .spawn((
                    UiNode,
                    UiRole("switch-square".into()),
                    checkbox,
                    visuals.clone(),
                    UiLayoutResult {
                        window,
                        rect: UiRect::new(10.0, if enabled { 0.0 } else { 30.0 }, 42.0, 24.0),
                        clip: None,
                        z: 1,
                        content_size: [42.0, 24.0],
                        dpi_scale: 1.0,
                    },
                ))
                .id(),
        );
    }
    app.update();
    let display = app.world().resource::<DisplayList>();
    let enabled = &display.widget_fragments()[&controls[0]].items;
    assert!(enabled.iter().any(|item| matches!(&item.primitive,
        Primitive::RoundedLinearGradient { rect, radius: 4.0, stops }
            if rect.width == 42.0 && stops.len() >= 3
    )));
    assert!(enabled.iter().any(|item| matches!(&item.primitive,
        Primitive::RoundedLinearGradient { rect, radius: 2.0, .. }
            if rect.width == 16.0
    )));
    assert!(enabled.iter().any(|item| matches!(&item.primitive,
        Primitive::GradientBorder { width: 2.0, phase, .. }
            if *phase == 0.25
    )));
    assert!(enabled.iter().any(|item| matches!(&item.primitive,
        Primitive::GradientBorder { width, phase, .. }
            if *width != 2.0 && *phase == 0.25
    )));
    let disabled = &display.widget_fragments()[&controls[1]].items;
    assert!(matches!(
        disabled[0].primitive,
        Primitive::RoundedRect { .. }
    ));
    assert!(disabled.iter().all(|item| !matches!(
        item.primitive,
        Primitive::RoundedLinearGradient { .. } | Primitive::GradientBorder { .. }
    )));
}

#[test]
pub(super) fn text_field_placeholder_is_muted_and_replaced_by_input() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, bbui_text::TextPlugin, WidgetPlugin));
    app.world_mut()
        .resource_mut::<bevy_asset::Assets<bevy_text::Font>>()
        .insert(
            bevy_asset::AssetId::default(),
            bevy_text::Font::from_bytes(bbui_text::UI_DEFAULT_FONT_DATA.to_vec()),
        )
        .unwrap();
    let window = app.world_mut().spawn_empty().id();
    let field = WidgetTree::new(WidgetNode::text_field_with_placeholder(
        "Search settings",
        "",
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    assert_eq!(
        app.world().get::<TextField>(field).unwrap().placeholder,
        "Search settings"
    );
    assert_eq!(
        app.world()
            .get::<bbui_core::UiAccessibleName>(field)
            .unwrap()
            .0,
        "Search settings"
    );
    app.world_mut().entity_mut(field).insert(UiLayoutResult {
        window,
        rect: UiRect::new(10.0, 10.0, 194.0, 30.0),
        clip: None,
        z: 1,
        content_size: [194.0, 30.0],
        dpi_scale: 1.0,
    });
    app.update();
    bbui_text::update_text_layouts(app.world_mut());
    collect_widget_paint(app.world_mut());
    let painted = |app: &App| {
        app.world().resource::<DisplayList>().widget_fragments()[&field]
            .items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::TextWrapped { text, color, .. } => Some((text.clone(), *color)),
                _ => None,
            })
            .unwrap()
    };
    let theme = app.world().resource::<Theme>().clone();
    assert_eq!(painted(&app), ("Search settings".into(), theme.text_muted));
    let layout = app.world().get::<UiTextLayout>(field).unwrap();
    let line_height = layout.layout().unwrap().bounds().height;
    let expected_y = 10.0 + (30.0 - line_height) * 0.5;
    assert!((layout.text_origin().unwrap()[1] - expected_y).abs() < 0.01);

    app.world_mut()
        .entity_mut(field)
        .insert(TextBuffer::new("typed"));
    app.update();
    bbui_text::update_text_layouts(app.world_mut());
    collect_widget_paint(app.world_mut());
    assert_eq!(painted(&app), ("typed".into(), theme.text));
}

#[test]
pub(super) fn command_palette_action_text_is_centered_inside_its_row() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let layout = UiLayoutNode {
        padding: bbui_layout::UiEdges::horizontal_vertical(12.0, 0.0),
        ..Default::default()
    };
    app.world_mut().spawn((
        UiNode,
        UiRole("command-palette-action".into()),
        Button::new("Assign Material"),
        layout,
        UiLayoutResult {
            window,
            rect: UiRect::new(100.0, 200.0, 260.0, 38.0),
            clip: None,
            z: 3,
            content_size: [260.0, 38.0],
            dpi_scale: 1.0,
        },
    ));
    app.update();

    let theme = app.world().resource::<Theme>();
    let expected_y = 200.0 + (38.0 - theme.font_size * theme.line_height) * 0.5;
    let origin = app
        .world()
        .resource::<DisplayList>()
        .widget_items()
        .iter()
        .find_map(|item| match &item.primitive {
            Primitive::TextWrapped { text, origin, .. } if text == "Assign Material" => {
                Some(*origin)
            }
            _ => None,
        });
    assert_eq!(origin, Some([112.0, expected_y]));
}

#[test]
pub(super) fn palette_action_highlights_match_and_truncates_before_shortcut() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let appearance = crate::commands::CommandPaletteAppearance::default();
    app.world_mut().spawn((
        UiNode,
        UiRole("command-palette-action".into()),
        Button::new("Very Long Material Processing Command"),
        crate::commands::PaletteActionText {
            query: "material".into(),
            icon: Some("◆".into()),
            highlight_color: appearance.highlight_color,
            icon_color: appearance.icon_color,
            icon_width: appearance.icon_width,
            shortcut_hint: Some("Ctrl+E".into()),
            shortcut_max_width: appearance.shortcut_column_width,
            shortcut_style: appearance.shortcut_style.clone(),
            shortcut_surface_style: appearance.shortcut_surface_style.clone(),
            reserved_trailing_width: 8.0,
            category: String::new(),
            description: String::new(),
            category_style: appearance.category_style.clone(),
            detail_style: appearance.detail_style.clone(),
        },
        UiLayoutNode {
            padding: bbui_layout::UiEdges::horizontal_vertical(12.0, 0.0),
            ..Default::default()
        },
        UiLayoutResult {
            window,
            rect: UiRect::new(100.0, 200.0, 260.0, 38.0),
            clip: None,
            z: 3,
            content_size: [260.0, 38.0],
            dpi_scale: 1.0,
        },
    ));
    app.update();
    let items = app.world().resource::<DisplayList>();
    let texts: Vec<_> = items
        .widget_items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::TextWrapped { text, color, .. } => Some((text.as_str(), *color)),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|(text, _)| *text == "Material"));
    assert!(texts.iter().any(|(text, _)| text.ends_with('…')));
    assert!(texts.iter().any(|(text, _)| *text == "Ctrl+E"));
    assert!(items.widget_items().iter().any(|item| matches!(
        item.primitive,
        Primitive::RoundedRect { rect, .. }
            if rect.x > 100.0 && rect.x + rect.width < 360.0
    )));
    let accent = app
        .world()
        .resource::<Theme>()
        .color(appearance.highlight_color);
    assert!(
        texts
            .iter()
            .any(|(text, color)| *text == "Material" && *color == accent)
    );
}

#[test]
pub(super) fn widget_paint_uses_computed_colors_opacity_and_corner_radius() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let mut style = UiComputedStyle::default();
    style.properties.insert(
        UiStyleProperty::Background,
        bbui_style::UiStyleValue::Color(Rgba(0.2, 0.3, 0.4, 1.0)),
    );
    style.properties.insert(
        UiStyleProperty::Foreground,
        bbui_style::UiStyleValue::Color(Rgba(0.6, 0.7, 0.8, 1.0)),
    );
    style.properties.insert(
        UiStyleProperty::CornerRadius,
        bbui_style::UiStyleValue::Scalar(11.0),
    );
    style.properties.insert(
        UiStyleProperty::Opacity,
        bbui_style::UiStyleValue::Scalar(0.5),
    );
    style.properties.insert(
        UiStyleProperty::FontSize,
        bbui_style::UiStyleValue::Scalar(20.0),
    );
    style.properties.insert(
        UiStyleProperty::LineHeight,
        bbui_style::UiStyleValue::Scalar(1.5),
    );
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            Button::new("styled"),
            style,
            UiLayoutResult {
                window,
                rect: UiRect::new(4.0, 8.0, 90.0, 26.0),
                clip: None,
                z: 3,
                content_size: [90.0, 26.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();

    let items = app.world().resource::<DisplayList>().widget_items();
    assert!(items.iter().any(|item| matches!(
        item.primitive,
        Primitive::RoundedRect { radius: 11.0, color, .. }
            if color == Rgba(0.2, 0.3, 0.4, 0.5)
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { color, style: Some(style), .. }
            if *color == Rgba(0.6, 0.7, 0.8, 0.5)
                && style.font.as_ref().is_some_and(|font| matches!(
                    font.font_size,
                    bevy_text::FontSize::Px(20.0)
                ))
                && style.line_height == Some(LineHeight::RelativeToFont(1.5))
    )));
    app.world_mut().entity_mut(entity).despawn();
}

#[test]
pub(super) fn widget_paint_uses_semantic_button_tokens_and_control_spacing() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let mut theme = Theme::new(bbui_style::ThemeKind::Light);
    theme.spacing.control.padding_x = 13.0;
    theme.spacing.control.padding_y = 7.0;
    let disabled_surface = theme.color(ThemeColorToken::ButtonDisabledSurface);
    let disabled_text = theme.color(ThemeColorToken::DisabledText);
    *app.world_mut().resource_mut::<Theme>() = theme;
    let mut button = Button::new("disabled");
    button.enabled = false;
    app.world_mut().spawn((
        UiNode,
        button,
        UiLayoutResult {
            window,
            rect: UiRect::new(20.0, 30.0, 120.0, 28.0),
            clip: None,
            z: 3,
            content_size: [120.0, 28.0],
            dpi_scale: 1.0,
        },
    ));
    app.update();

    let items = app.world().resource::<DisplayList>().widget_items();
    assert!(items.iter().any(|item| matches!(
        item.primitive,
        Primitive::RoundedRect { color, .. } if color == disabled_surface
    )));
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { origin, color, .. }
            if *origin == [33.0, 37.0] && *color == disabled_text
    )));
}

#[test]
pub(super) fn widget_paint_keeps_screen_and_camera_layers_separate() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let screen = app.world_mut().spawn_empty().id();
    let camera = app.world_mut().spawn(bevy_camera::Camera::default()).id();
    app.world_mut().spawn((
        UiNode,
        Checkbox::new("screen", true),
        UiLayoutResult {
            window: screen,
            rect: UiRect::new(0.0, 0.0, 80.0, 20.0),
            clip: None,
            z: 1,
            content_size: [80.0, 20.0],
            dpi_scale: 1.0,
        },
    ));
    app.world_mut().spawn((
        UiNode,
        Checkbox::new("world", true),
        UiLayoutResult {
            window: camera,
            rect: UiRect::new(0.0, 0.0, 80.0, 20.0),
            clip: None,
            z: 2,
            content_size: [80.0, 20.0],
            dpi_scale: 1.0,
        },
    ));
    app.update();
    let display_list = app.world().resource::<DisplayList>();
    assert!(!display_list.widget_items().is_empty());
    assert!(
        display_list
            .camera_items(camera)
            .is_some_and(|items| !items.is_empty())
    );
    assert!(display_list.items().iter().any(|item| item.z == 1));
    assert!(display_list.items().iter().any(|item| item.z == 2));
}

#[test]
pub(super) fn application_actions_are_applied_in_plugin_widget_phase() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let entity = app.world_mut().spawn(Checkbox::new("enabled", false)).id();
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(entity, WidgetActionKind::SetBool(true)));
    app.update();
    assert!(app.world().get::<Checkbox>(entity).unwrap().is_checked());
    assert_eq!(
        app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .len(),
        1
    );
}

#[test]
pub(super) fn radio_group_and_icon_button_are_visible_and_route_pointer_keyboard_and_events() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let mut radio = RadioGroup::new(["Object", "Edit", "Sculpt"], Some(0));
    radio.options[2].enabled = false;
    let tree = WidgetTree::new(WidgetNode::row([
        WidgetNode::radio_group("Mode", radio),
        WidgetNode::icon_button("+", "Add object"),
        WidgetNode::button("Disabled"),
        WidgetNode::text_field("Read only", "locked"),
    ]));
    let root = tree.spawn(app.world_mut(), None).unwrap();
    let controls = app.world().get::<UiChildren>(root).unwrap().0.clone();
    let radio = controls[0];
    let icon = controls[1];
    let disabled = controls[2];
    let read_only = controls[3];
    app.world_mut().get_mut::<Button>(disabled).unwrap().enabled = false;
    app.world_mut()
        .get_mut::<TextField>(read_only)
        .unwrap()
        .read_only = true;
    app.world_mut().entity_mut(read_only).insert(UiReadOnly);
    for (entity, rect) in [
        (radio, UiRect::new(10.0, 10.0, 220.0, 96.0)),
        (icon, UiRect::new(260.0, 10.0, 32.0, 28.0)),
        (disabled, UiRect::new(300.0, 10.0, 100.0, 28.0)),
    ] {
        app.world_mut().entity_mut(entity).insert((
            UiLayoutResult {
                window,
                rect,
                clip: None,
                z: 5,
                content_size: [rect.width, rect.height],
                dpi_scale: 1.0,
            },
            UiHitBox {
                window: Some(window),
                rect,
                clip: None,
                z_index: 5,
            },
        ));
    }
    app.update();
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .any(
                |item| matches!(&item.primitive, Primitive::TextWrapped { text, .. } if text == "+")
            )
    );
    assert!(app.world().resource::<DisplayList>().widget_items().iter().any(
            |item| matches!(&item.primitive, Primitive::TextWrapped { text, .. } if text == "Edit")
        ));
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .any(|item| matches!(item.primitive, Primitive::Ellipse { .. }))
    );

    let click = |target, position| UiRoutedEvent::Click {
        window,
        target,
        button: UiPointerButton::Primary,
        click_count: 1,
        position,
    };
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![click(radio, [24.0, 70.0])];
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(radio).unwrap().selected,
        Some(1)
    );
    assert!(app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { target, before: WidgetValue::Option(Some(0)), after: WidgetValue::Option(Some(1)) } if *target == radio)));

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![click(radio, [24.0, 94.0])];
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(radio).unwrap().selected,
        Some(1),
        "disabled options cannot be selected by pointer"
    );

    let key = |key| UiRoutedEvent::Key {
        window,
        target: radio,
        key,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers::default(),
    };
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(UiKeyCode::ArrowRight)];
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(radio).unwrap().selected,
        Some(0)
    );
    assert!(app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { target, .. } if *target == radio)));
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(UiKeyCode::Enter)];
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(radio).unwrap().selected,
        Some(1)
    );
    assert!(app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { target, .. } if *target == radio)));

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![click(icon, [276.0, 24.0])];
    app.update();
    assert_eq!(app.world().get::<IconButton>(icon).unwrap().activations, 1);
    assert!(
        app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::Activated { target } if *target == icon))
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![click(disabled, [320.0, 24.0])];
    app.update();
    assert_eq!(app.world().get::<Button>(disabled).unwrap().activations, 0);
    assert!(
        !app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::Activated { target } if *target == disabled))
    );
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(
            read_only,
            WidgetActionKind::InsertText(" edit".to_owned()),
        ));
    app.update();
    assert_eq!(
        app.world().get::<TextBuffer>(read_only).unwrap().as_str(),
        "locked",
        "read-only text controls ignore routed insert actions"
    );
    assert!(!app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::TextChanged { target, .. } if *target == read_only)));
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
        window,
        target: icon,
        key: UiKeyCode::Space,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers::default(),
    }];
    app.update();
    assert_eq!(app.world().get::<IconButton>(icon).unwrap().activations, 2);
    assert!(
        app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::Activated { target } if *target == icon))
    );
}
