use super::*;

fn data_table_cells(world: &mut World, owner: Entity) -> Vec<(Entity, DataTableCellControl)> {
    let mut query = world.query::<(Entity, &DataTableCellControl)>();
    query
        .iter(world)
        .filter(|(_, cell)| cell.owner == owner)
        .map(|(entity, cell)| (entity, cell.clone()))
        .collect()
}

fn data_table_headers(world: &mut World, owner: Entity) -> Vec<(Entity, DataTableHeaderControl)> {
    let mut query = world.query::<(Entity, &DataTableHeaderControl)>();
    query
        .iter(world)
        .filter(|(_, header)| header.owner == owner)
        .map(|(entity, header)| (entity, header.clone()))
        .collect()
}

fn sample_table(rows: usize) -> DataTable {
    DataTable {
        columns: vec![
            bbui_widgets::TableColumn::new("Name", 104.0),
            bbui_widgets::TableColumn::new("Type", 92.0),
        ],
        rows: (0..rows)
            .map(|index| bbui_widgets::TableRow {
                id: index as u64 + 1,
                cells: vec![
                    format!("Object {index:03}"),
                    if index % 2 == 0 {
                        "Mesh".into()
                    } else {
                        "Light".into()
                    },
                ],
            })
            .collect(),
        ..DataTable::default()
    }
}

#[test]
fn eva_table_uses_source_header_geometry_without_a_title_row() {
    use bbui_eva::{EvaFontRole, EvaPreset, EvaTheme, EvaVisuals, controls};
    use bbui_style::ThemeKind;
    use bevy_text::{FontSize, FontSource, LetterSpacing};

    for preset in [EvaPreset::Original, EvaPreset::Modern] {
        let mut app = App::new();
        app.add_plugins(WidgetPlugin);
        let window = app.world_mut().spawn_empty().id();
        let theme = EvaTheme::new(preset, ThemeKind::Dark);
        let owner = WidgetTree::new(controls::table(
            &theme,
            "Inventory",
            sample_table(3),
            &EvaVisuals::default(),
        ))
        .spawn(app.world_mut(), None)
        .unwrap();
        let rect = UiRect::new(15.0, 20.0, 250.0, 144.0);
        app.world_mut().entity_mut(owner).insert(UiLayoutResult {
            window,
            rect,
            clip: None,
            z: 12,
            content_size: [rect.width, rect.height],
            dpi_scale: 1.0,
        });
        app.update();

        let (header_entity, _) = data_table_headers(app.world_mut(), owner)
            .into_iter()
            .find(|(_, header)| header.column == 0)
            .unwrap();
        let (cell_entity, _) = data_table_cells(app.world_mut(), owner)
            .into_iter()
            .find(|(_, cell)| cell.row_index == 0 && cell.column == 0)
            .unwrap();
        assert_eq!(
            app.world().get::<UiHitBox>(header_entity).unwrap().rect.y,
            20.0
        );
        assert_eq!(
            app.world()
                .get::<UiHitBox>(header_entity)
                .unwrap()
                .rect
                .height,
            30.0
        );
        assert_eq!(
            app.world().get::<UiHitBox>(cell_entity).unwrap().rect.y,
            50.0
        );
        assert_eq!(
            app.world()
                .get::<UiHitBox>(cell_entity)
                .unwrap()
                .rect
                .height,
            36.0
        );
        let items = app.world().resource::<DisplayList>().widget_items();
        assert!(!items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::TextWrapped { text, .. } if text.contains("Inventory")
        )));
        assert!(items.iter().any(|item| matches!(
            &item.primitive,
            Primitive::TextWrapped { text, .. } if text == "Name"
        )));
        let heading = items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::TextWrapped {
                    text,
                    style: Some(style),
                    ..
                } if text == "Name" => Some(style),
                _ => None,
            })
            .unwrap();
        let face = theme.typography.face(EvaFontRole::Action);
        let font = heading.font.as_ref().unwrap();
        assert_eq!(
            font.font,
            FontSource::list([
                FontSource::Family(face.family.clone().into()),
                FontSource::Family(bbui_text::UI_DEFAULT_FONT_FAMILY.into()),
                FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
            ])
        );
        assert_eq!(font.font_size, FontSize::Px(12.0));
        assert_eq!(heading.letter_spacing, LetterSpacing::Px(0.96));
        let cell = items
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::TextWrapped {
                    text,
                    style: Some(style),
                    ..
                } if text == "Object 000" => Some(style),
                _ => None,
            })
            .unwrap();
        let cell_font = cell.font.as_ref().unwrap();
        let mono_font = cell_font.font.clone();
        let mono = theme.typography.face(EvaFontRole::Mono);
        assert_eq!(
            cell_font.font,
            FontSource::list([
                FontSource::Family(mono.family.clone().into()),
                FontSource::Family(bbui_text::UI_DEFAULT_FONT_FAMILY.into()),
                FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
            ])
        );
        let mut typography = theme.typography.clone();
        typography.action = mono.clone();
        let adjusted = theme.clone().with_typography(typography);
        WidgetTree::new(controls::table(
            &adjusted,
            "Inventory",
            sample_table(3),
            &EvaVisuals::default(),
        ))
        .reconcile(app.world_mut(), owner)
        .unwrap();

        assert!(
            app.world()
                .get::<UiChildren>(owner)
                .unwrap()
                .0
                .contains(&header_entity)
        );
        app.update();
        assert_eq!(
            data_table_headers(app.world_mut(), owner)
                .into_iter()
                .find(|(_, header)| header.column == 0)
                .unwrap()
                .0,
            header_entity
        );
        let changed = app.world().resource::<DisplayList>().widget_items();
        let changed_heading = changed
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::TextWrapped {
                    text,
                    style: Some(style),
                    ..
                } if text == "Name" => style.font.as_ref(),
                _ => None,
            })
            .unwrap();
        assert_eq!(changed_heading.font, mono_font);
    }
}
