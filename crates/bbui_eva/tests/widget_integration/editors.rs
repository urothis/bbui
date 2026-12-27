use super::*;

#[test]
fn eva_slider_value_uses_its_mono_face_and_measured_alignment() {
    use bbui_eva::{EvaFontRole, EvaPreset, EvaTheme, EvaVisuals, controls};
    use bbui_style::ThemeKind;
    use bevy_text::FontSource;

    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let owner = WidgetTree::new(controls::slider(
        &theme,
        "A.T. FIELD",
        74.0,
        0.0,
        100.0,
        1.0,
        &EvaVisuals::default(),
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
    let mono = theme.typography.face(EvaFontRole::Mono);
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
    let width = measured_text_width_with_font(
        app.world_mut(),
        Some(owner),
        &text,
        &font,
        Default::default(),
        Theme::new(ThemeKind::Dark).font_size,
    );
    assert!((origin[0] + width - (rect.x + rect.width)).abs() < 0.01);
}

#[test]
fn eva_fields_keep_native_editing_with_preset_frames() {
    for (preset, underline) in [
        (bbui_eva::EvaPreset::Original, false),
        (bbui_eva::EvaPreset::Modern, true),
    ] {
        let mut app = App::new();
        app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
        let window = app.world_mut().spawn_empty().id();
        let theme = bbui_eva::EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
        let owner = WidgetTree::new(bbui_eva::controls::input(
            &theme,
            "REPORT",
            "READY",
            &bbui_eva::EvaVisuals::default(),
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
fn eva_slider_uses_source_track_and_rectangular_thumb() {
    for (preset, track_height, thumb_width) in [
        (bbui_eva::EvaPreset::Original, 5.0, 11.0),
        (bbui_eva::EvaPreset::Modern, 1.0, 6.0),
    ] {
        let mut app = App::new();
        app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
        let window = app.world_mut().spawn_empty().id();
        let theme = bbui_eva::EvaTheme::new(preset, bbui_style::ThemeKind::Dark);
        let owner = WidgetTree::new(bbui_eva::controls::slider(
            &theme,
            "SYNC RATIO",
            68.0,
            0.0,
            100.0,
            1.0,
            &bbui_eva::EvaVisuals::default(),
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
        let (left, right) = (10.0 + 84.0, 310.0 - 52.0);
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::RoundedRect { rect, radius: 0.0, .. }
                if rect.height == track_height && rect.x == left && rect.width == right - left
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
