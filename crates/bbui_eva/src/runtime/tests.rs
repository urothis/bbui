//! Package-level retained widget behavior.
use super::*;
use crate::{EvaPreset, EvaTheme};
use bbui_core::{CorePlugin, UiNode, UiPointerButton, UiRoutedEvent, UiRoutedEvents};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot, UiLength};
use bbui_style::{StylePlugin, Theme, ThemeKind, UiThemeScope};
use bbui_text::TextPlugin;
use bbui_widgets::{SwitchRoleRegistry, WidgetNode, WidgetPlugin, WidgetTree};

#[test]
fn eva_registers_source_switch_motion_without_per_entity_attachment() {
    let mut app = App::new();
    app.add_plugins((WidgetPlugin, EvaPlugin));
    let registry = app.world().resource::<SwitchRoleRegistry>();
    for role in [
        "switch/eva",
        "switch-square/eva",
        "switch-row/eva",
        "switch-row-square/eva",
    ] {
        assert_eq!(registry.get(role).unwrap().duration.as_millis(), 120);
    }
}

#[test]
fn hex_field_mounts_and_repaints_through_package_plugin() {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 360.0, 240.0), 1.0),
        ))
        .id();
    let field = hex_field::EvaHexField::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
    let entity = WidgetTree::new(WidgetNode::widget(field))
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    app.update();
    let list = app.world().resource::<DisplayList>();
    let fragment = list.widget_fragments().get(&entity).unwrap();
    assert!(fragment.items.iter().any(|item| {
        matches!(
            item.primitive,
            bbui_render::Primitive::CustomMaterial { .. }
        )
    }));
    assert!(
        crate::gpu::material_snapshots(app.world(), entity)
            .iter()
            .any(|material| material.parameters.w < 3.0)
    );
    let handles = crate::gpu::material_handles(app.world(), entity);
    assert!(!handles.is_empty());
    assert!(
        list.pending_widget_fragment_changes()
            .any(|owner| owner == entity)
    );
    app.update();
    app.world_mut()
        .get_mut::<hex_field::EvaHexField>(entity)
        .unwrap()
        .set_progress(0.5)
        .unwrap();
    app.update();
    assert_eq!(crate::gpu::material_handles(app.world(), entity), handles);
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .contains_key(&entity)
    );
    app.world_mut()
        .resource_mut::<UiRoutedEvents>()
        .events
        .push(UiRoutedEvent::Click {
            window,
            target: entity,
            button: UiPointerButton::Primary,
            click_count: 1,
            position: [180.0, 120.0],
        });
    app.world_mut()
        .run_system_cached(input::process_hex_input)
        .unwrap();
    assert!(
        app.world()
            .resource::<Messages<HexFieldClicked>>()
            .iter_current_update_messages()
            .any(|click| click.target == entity
                && click
                    .position
                    .iter()
                    .all(|value| (0.0..=1.0).contains(value)))
    );
    let scoped = EvaTheme::new(EvaPreset::Modern, ThemeKind::Light);
    app.world_mut()
        .entity_mut(root)
        .insert(UiThemeScope::new(Theme::new(ThemeKind::Light)).with_tokens(scoped.clone()));
    app.update();
    let item = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items[0];
    assert!(matches!(
        item.primitive,
        bbui_render::Primitive::RoundedRect { color, .. }
            if color == hex_field::HexFieldColors::from_theme(&scoped).background
    ));
    assert_eq!(
        app.world()
            .get::<hex_field::EvaHexField>(entity)
            .unwrap()
            .theme()
            .kind,
        ThemeKind::Dark
    );
    app.world_mut().entity_mut(root).remove::<UiThemeScope>();
    app.update();
    let item = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items[0];
    let base = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    assert!(matches!(
        item.primitive,
        bbui_render::Primitive::RoundedRect { color, .. }
            if color == hex_field::HexFieldColors::from_theme(&base).background
    ));
    app.update();
    assert!(!app.world().resource::<EvaPaintDirty>().full);
}

#[test]
fn hex_field_source_overlays_keep_regions_and_idle_fragment() {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 400.0, 340.0), 1.0),
        ))
        .id();
    let mut field =
        hex_field::EvaHexField::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
    field.nameplate = Some("TOP BAND".into());
    field.tags.push(hex_field::HexFieldTag {
        code: "SYN".into(),
        label: "SYNC".into(),
    });
    field.alarm_word = Some("BREACH".into());
    field.alarm_line = Some("PATTERN".into());
    let entity = WidgetTree::new(
        WidgetNode::widget(field)
            .with_width(UiLength::Px(400.0))
            .with_height(UiLength::Px(340.0)),
    )
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    app.update();
    let before = app.world().resource::<DisplayList>().widget_fragments()[&entity]
        .items
        .clone();
    assert_eq!(
        before
            .iter()
            .filter(|item| matches!(
                item.primitive,
                bbui_render::Primitive::CustomMaterial { .. }
            ))
            .count(),
        3
    );
    assert_eq!(
        crate::gpu::material_snapshots(app.world(), entity)
            .iter()
            .filter(|material| (6.0..=8.75).contains(&material.parameters.w))
            .count(),
        2
    );
    let text_position = |value: &str| {
        before.iter().find_map(|item| match &item.primitive {
            bbui_render::Primitive::TextWrapped { origin, text, .. } if text == value => {
                Some(*origin)
            }
            _ => None,
        })
    };
    assert!(text_position("TOP BAND").unwrap()[1] < 32.0);
    assert!(text_position("SYN").unwrap()[1] > 32.0);
    assert!(text_position("BREACH").unwrap()[0] > text_position("SYN").unwrap()[0] + 60.0);
    assert!(text_position("FIELD ACTIVE").unwrap()[1] > 200.0);
    app.update();
    assert_eq!(
        app.world().resource::<DisplayList>().widget_fragments()[&entity].items,
        before
    );
    app.world_mut()
        .get_mut::<hex_field::EvaHexField>(entity)
        .unwrap()
        .label = false;
    app.update();
    let after = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(after.iter().any(|item| matches!(&item.primitive, bbui_render::Primitive::TextWrapped { text, .. } if text == "TOP BAND")));
    assert!(!after.iter().any(|item| matches!(&item.primitive, bbui_render::Primitive::TextWrapped { text, .. } if text == "SYN" || text == "BREACH" || text == "FIELD ACTIVE")));
}

#[test]
fn solenoid_mounts_with_retained_gpu_paint_and_inherited_theme() {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 440.0, 720.0), 1.0),
        ))
        .id();
    let entity = WidgetTree::new(WidgetNode::widget(solenoid::EvaSolenoidGraph::new(
        EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
    )))
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(items.iter().any(|item| matches!(
        item.primitive,
        bbui_render::Primitive::CustomMaterial { .. }
    )));
    assert!(
        crate::gpu::material_snapshots(app.world(), entity)
            .iter()
            .any(|material| material.parameters.w == 12.0)
    );
    let previous = items.clone();
    app.update();
    assert_eq!(
        app.world().resource::<DisplayList>().widget_fragments()[&entity].items,
        previous
    );
    let scoped = EvaTheme::new(EvaPreset::Modern, ThemeKind::Light);
    app.world_mut()
        .entity_mut(root)
        .insert(UiThemeScope::new(Theme::new(ThemeKind::Light)).with_tokens(scoped.clone()));
    app.update();
    let item = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items[0];
    assert!(
        matches!(item.primitive, bbui_render::Primitive::RoundedRect { color, .. }
            if color == solenoid::SolenoidColors::from_theme(&scoped).background)
    );
    assert_eq!(
        app.world()
            .get::<solenoid::EvaSolenoidGraph>(entity)
            .unwrap()
            .theme()
            .kind,
        ThemeKind::Dark
    );
}

#[test]
fn waveform_retains_three_gpu_tubes_and_repaints_on_host_changes() {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 360.0, 240.0), 1.0),
        ))
        .id();
    let entity = WidgetTree::new(WidgetNode::widget(waveform::EvaWaveform::new(
        EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
    )))
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    app.update();
    let tubes = |app: &App| {
        app.world().resource::<DisplayList>().widget_fragments()[&entity]
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item.primitive,
                    bbui_render::Primitive::CustomMaterial { .. }
                )
            })
            .count()
    };
    assert_eq!(tubes(&app), 3);
    let before = app.world().resource::<DisplayList>().widget_fragments()[&entity]
        .items
        .clone();
    app.update();
    assert_eq!(
        app.world().resource::<DisplayList>().widget_fragments()[&entity].items,
        before
    );
    app.world_mut()
        .get_mut::<waveform::EvaWaveform>(entity)
        .unwrap()
        .advance(1.0 / 60.0)
        .unwrap();
    app.update();
    assert_eq!(tubes(&app), 3);
    app.world_mut()
        .get_mut::<waveform::EvaWaveform>(entity)
        .unwrap()
        .reference = true;
    app.update();
    assert_eq!(tubes(&app), 2);
    app.world_mut()
        .get_mut::<waveform::EvaWaveform>(entity)
        .unwrap()
        .readout = true;
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(items.iter().any(|item| matches!(&item.primitive, bbui_render::Primitive::TextWrapped { text, style: Some(_), .. } if text == "PHASE")));
    assert!(items.iter().any(|item| matches!(&item.primitive, bbui_render::Primitive::TextWrapped { text, style: Some(_), .. } if text == "+12°")));
    {
        let mut wave = app
            .world_mut()
            .get_mut::<waveform::EvaWaveform>(entity)
            .unwrap();
        wave.header = false;
        wave.readout = false;
    }
    app.update();
    let bare = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(
        !bare
            .iter()
            .any(|item| matches!(item.primitive, bbui_render::Primitive::RoundedBorder { .. }))
    );
}

#[test]
fn sync_view_is_owned_and_repainted_by_eva_package() {
    use crate::EvaTone;
    use crate::signals::{EvaSyncView, SyncChannel, SyncModel, SyncViewKind};
    use std::sync::Arc;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 380.0, 260.0), 1.0),
        ))
        .id();
    let model = Arc::new(
        SyncModel::new(
            vec![SyncChannel::new(
                "a",
                "A",
                3.0,
                vec![1.0, 2.0, 3.0],
                EvaTone::Live,
            )],
            30.0,
            90.0,
            1.0,
            12.0,
        )
        .unwrap(),
    );
    let view = EvaSyncView::new(
        SyncViewKind::PhasePlot,
        EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
        model,
    )
    .unwrap();
    let entity = WidgetTree::new(WidgetNode::widget(view))
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    app.update();
    let first = app
        .world()
        .resource::<DisplayList>()
        .widget_fragments()
        .get(&entity)
        .unwrap()
        .clone();
    assert!(!first.items.is_empty());
    app.update();
    assert_eq!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .get(&entity),
        Some(&first)
    );
    app.world_mut()
        .get_mut::<EvaSyncView>(entity)
        .unwrap()
        .caption = Some("UPDATED".into());
    app.update();
    assert_ne!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .get(&entity),
        Some(&first)
    );
}

#[test]
fn sync_block_source_typography_stays_idle_after_settling() {
    use crate::{
        EvaTone,
        signals::{EvaSyncBlock, SyncChannel, SyncModel},
    };
    use std::sync::Arc;
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 830.0, 790.0), 1.0),
            UiLayoutNode::column(0.0),
        ))
        .id();
    let model = Arc::new(
        SyncModel::new(
            vec![SyncChannel::new(
                "link-1",
                "LINK 01",
                0.0,
                vec![0.0, 0.0],
                EvaTone::Live,
            )],
            30.0,
            90.0,
            1.0,
            1.0,
        )
        .unwrap(),
    );
    let view = EvaSyncBlock::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark), model)
        .unwrap()
        .view()
        .unwrap()
        .with_width(UiLength::Px(830.0));
    WidgetTree::new(view)
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let list = app.world().resource::<DisplayList>();
    let before = list.widget_fragments().clone();
    assert!(!before.is_empty());
    app.update();
    assert_eq!(
        app.world().resource::<DisplayList>().widget_fragments(),
        &before
    );
}

#[test]
fn eva_show_cards_paint_source_archetypes_and_keep_vote_host_owned() {
    use crate::cards::{ChamberVote, EvaShowCard};
    use crate::{EvaPreset, EvaTheme, EvaVisuals};
    use bbui_core::{UiEnabled, UiFocus};
    use bbui_layout::UiLayoutResult;
    use bbui_render::Primitive;
    use bbui_widgets::Button;
    use bbui_widgets::actions::{WidgetEvent, WidgetEventQueue};

    let mut app = App::new();
    app.add_plugins((WidgetPlugin, EvaPlugin))
        .init_resource::<UiFocus>();
    let window = app.world_mut().spawn_empty().id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let cards = [
        EvaShowCard::episode(
            &theme,
            "EPISODE: 01",
            "使\n徒、襲来",
            "ANGEL ATTACK",
            &visuals,
        ),
        EvaShowCard::monolith(&theme, "COUNCIL // 01", "01", "SOUND ONLY", &visuals),
        EvaShowCard::chamber(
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
            let rect = Rect::new(10.0 + at as f32 * 230.0, 20.0, 220.0, 196.0);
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
            .any(|item| matches!(&item.primitive, Primitive::CustomMaterial { .. }))
    );
    assert!(
        crate::gpu::material_snapshots(app.world(), owners[2])
            .iter()
            .any(|material| material.parameters.w == 5.5
                && material.parameters.y == 0.16
                && material.parameters.z == 0.2)
    );

    app.world_mut()
        .resource_mut::<UiFocus>()
        .state_mut(window)
        .focused = Some(owners[2]);
    app.update();
    assert!(
        crate::gpu::material_snapshots(app.world(), owners[2])
            .iter()
            .any(|material| material.parameters.w == 5.5
                && material.background == bevy::math::Vec4::ZERO
                && material.parameters.x == 2.0)
    );
    app.world_mut()
        .entity_mut(owners[2])
        .insert(UiEnabled(false));
    app.update();
    let chamber_shapes: Vec<_> = crate::gpu::material_snapshots(app.world(), owners[2])
        .into_iter()
        .filter(|material| material.parameters.w == 5.5)
        .map(|material| material.background.w)
        .collect();
    assert_eq!(chamber_shapes.len(), 1);
    assert!((chamber_shapes[0] - 0.36).abs() < 0.001);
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
        &app.world().get::<EvaShowCard>(owners[2]).unwrap().content,
        crate::cards::ShowCardContent::Chamber {
            vote: ChamberVote::Approved,
            ..
        }
    ));

    let gradient = EvaVisuals {
        gradient: vec![
            theme.palette.live.with_alpha(0.6),
            theme.palette.danger,
            theme.palette.nominal,
        ],
        ..Default::default()
    };
    let updated = EvaShowCard::chamber(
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
        crate::gpu::material_snapshots(app.world(), owners[2])
            .iter()
            .any(|material| material.parameters.w == 5.5
                && material.pointer.x == 1.0
                && material.pointer.y == 0.25)
    );
    app.world_mut()
        .entity_mut(owners[2])
        .insert(UiEnabled(false));
    app.update();
    assert!(
        crate::gpu::material_snapshots(app.world(), owners[2])
            .iter()
            .any(|material| material.parameters.w == 5.5
                && (material.active.w - 0.216).abs() < 0.001)
    );
}

#[test]
fn chamber_cards_use_preset_surfaces_and_respect_theme_and_widget_colors() {
    use crate::EvaVisuals;
    use crate::cards::{ChamberVote, EvaShowCard};
    use bbui_layout::UiLayoutResult;
    use bbui_style::Rgba;

    let mut app = App::new();
    app.add_plugins((WidgetPlugin, EvaPlugin));
    let window = app.world_mut().spawn_empty().id();
    for (index, preset) in [EvaPreset::Modern, EvaPreset::Mono].into_iter().enumerate() {
        let mut theme = EvaTheme::new(preset, ThemeKind::Dark);
        theme.palette.raised = Rgba(0.17, 0.19, 0.21, 1.0);
        let visuals = EvaVisuals::default();
        let card = EvaShowCard::chamber(
            &theme,
            "NODE-02",
            "CORTEX·2",
            ChamberVote::Approved,
            &visuals,
        );
        let owner = WidgetTree::new(card.view())
            .spawn(app.world_mut(), None)
            .unwrap();
        let rect = Rect::new(10.0 + index as f32 * 230.0, 20.0, 220.0, 196.0);
        app.world_mut().entity_mut(owner).insert(UiLayoutResult {
            window,
            rect,
            clip: None,
            z: 1,
            content_size: [rect.width, rect.height],
            dpi_scale: 1.0,
        });
        app.update();
        let surface = crate::gpu::material_snapshots(app.world(), owner)
            .into_iter()
            .find(|material| material.parameters.w == 5.5)
            .unwrap();
        assert_eq!(surface.background.x, theme.palette.raised.0);
        assert_eq!(surface.background.y, theme.palette.raised.1);
        assert_eq!(surface.background.z, theme.palette.raised.2);

        let explicit = Rgba(0.31, 0.23, 0.15, 1.0);
        let card = EvaShowCard::chamber(
            &theme,
            "NODE-02",
            "CORTEX·2",
            ChamberVote::Approved,
            &EvaVisuals {
                background: Some(explicit),
                ..Default::default()
            },
        );
        WidgetTree::new(card.view())
            .reconcile(app.world_mut(), owner)
            .unwrap();
        app.update();
        let surface = crate::gpu::material_snapshots(app.world(), owner)
            .into_iter()
            .find(|material| material.parameters.w == 5.5)
            .unwrap();
        assert_eq!(surface.background.x, explicit.0);
        assert_eq!(surface.background.y, explicit.1);
        assert_eq!(surface.background.z, explicit.2);
    }
}

#[test]
fn eva_level_bars_idle_and_one_channel_change_are_local() {
    use crate::telemetry::LevelBarsPaint;
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_layout::UiLayoutResult;
    use bbui_style::Rgba;
    use bbui_style::StylePlugin;
    use bbui_text::TextPlugin;
    use bevy::time::Time;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let bars = LevelBarsPaint {
        count: 8,
        segments: 12,
        active: smallvec::SmallVec::from_elem(6, 8),
        colors: smallvec::SmallVec::from_elem(Rgba(0.2, 0.8, 0.5, 1.0), 8),
        states: smallvec::SmallVec::from_elem(crate::telemetry::LevelBarCellState::default(), 8),
        track: Rgba(0.08, 0.10, 0.11, 1.0),
        threshold: Some(0.55),
        threshold_color: Rgba(0.9, 0.2, 0.1, 1.0),
        gradient: None,
        fui: None,
    };
    let entities = (0..12)
        .map(|index| {
            app.world_mut()
                .spawn((
                    UiNode,
                    bars.clone(),
                    UiLayoutResult {
                        window: Entity::PLACEHOLDER,
                        rect: Rect::new(0.0, index as f32 * 120.0, 326.0, 106.0),
                        clip: None,
                        z: 1,
                        content_size: [326.0, 106.0],
                        dpi_scale: 1.0,
                    },
                ))
                .id()
        })
        .collect::<Vec<_>>();
    app.update();
    app.update();
    app.world_mut()
        .resource_mut::<DisplayList>()
        .take_widget_fragment_changes();
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty()
    );
    app.world_mut()
        .get_mut::<LevelBarsPaint>(entities[6])
        .unwrap()
        .active[3] = 9;
    app.update();
    assert_eq!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes(),
        vec![entities[6]]
    );
    assert_eq!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .len(),
        12
    );
}

#[test]
fn eva_fui_level_bars_paint_outlined_alternating_and_alert_cells() {
    use crate::telemetry::{LevelBarCellState, LevelBarsFuiPaint, LevelBarsPaint};
    use bbui_layout::UiLayoutResult;
    use bbui_render::{DisplayList, Primitive};
    use bbui_style::Rgba;

    let blue = Rgba(0.35, 0.41, 0.77, 1.0);
    let blue_lit = Rgba(0.56, 0.61, 0.86, 1.0);
    let red = Rgba(0.88, 0.21, 0.11, 1.0);
    let yellow = Rgba(0.84, 0.71, 0.40, 1.0);
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            LevelBarsPaint {
                count: 2,
                segments: 4,
                active: smallvec::smallvec![2, 2],
                colors: smallvec::smallvec![blue, red],
                states: smallvec::smallvec![
                    LevelBarCellState::default(),
                    LevelBarCellState::new(false, true, false)
                ],
                track: Rgba(0.1, 0.1, 0.1, 1.0),
                threshold: Some(0.55),
                threshold_color: Rgba(1.0, 1.0, 1.0, 0.7),
                gradient: None,
                fui: Some(LevelBarsFuiPaint {
                    alternate: blue_lit,
                    inactive_border: Rgba(0.15, 0.15, 0.16, 1.0),
                    alert_fill: Rgba(0.49, 0.12, 0.06, 1.0),
                    center_mark: yellow,
                }),
            },
            UiLayoutResult {
                window: Entity::PLACEHOLDER,
                rect: Rect::new(0.0, 0.0, 72.0, 49.0),
                clip: None,
                z: 1,
                content_size: [72.0, 49.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(items.iter().any(|item| matches!(&item.primitive,
        Primitive::RoundedRect { rect, color, .. }
            if rect.x == 0.0 && rect.y == 26.0 && *color == blue_lit.with_alpha(0.38)
    )));
    assert!(items.iter().any(|item| matches!(&item.primitive,
        Primitive::RoundedBorder { rect, color, .. }
            if rect.x == 41.0 && rect.y == 26.0 && *color == red
    )));
    assert!(items.iter().any(|item| matches!(&item.primitive,
        Primitive::Line { from, to, color, .. }
            if from[0] == 41.0 + 31.0 * 0.2 && to[0] == 41.0 + 31.0 * 0.8 && *color == yellow
    )));
    assert!(items.iter().any(|item| matches!(&item.primitive,
        Primitive::Line { from, to, color, .. }
            if from[0] == 0.0 && to[0] == 4.0 && *color == Rgba(1.0, 1.0, 1.0, 0.7)
    )));
}

#[test]
fn eva_level_bars_fill_parent_width_and_reflow_on_resize() {
    use crate::telemetry::{LevelBarColumn, LevelBarsOptions, level_bars_with};
    use bbui_core::UiKey;
    use bbui_layout::UiLayoutResult;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 400.0, 300.0), 1.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
    let columns = (0..5)
        .map(|index| LevelBarColumn {
            id: format!("disk-{index}"),
            label: Some(format!("DISK {index}").into()),
            value: 80.0,
            max: None,
            tone: None,
            color: None,
        })
        .collect::<Vec<_>>();
    WidgetTree::new(
        level_bars_with(
            &theme,
            &columns,
            &LevelBarsOptions {
                box_frame: true,
                ..Default::default()
            },
            &crate::EvaVisuals::default(),
        )
        .unwrap(),
    )
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    app.update();
    let cells = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "level-cells")
                .then_some(entry.id())
        })
        .unwrap();
    let wide = app.world().get::<UiLayoutResult>(cells).unwrap().rect;
    assert_eq!(wide.height, 101.0);
    assert!(wide.width > 350.0);
    app.world_mut()
        .get_mut::<UiLayoutRoot>(root)
        .unwrap()
        .viewport
        .width = 300.0;
    app.update();
    let narrow = app.world().get::<UiLayoutResult>(cells).unwrap().rect;
    assert_eq!(narrow.height, 101.0);
    assert!(narrow.width < wide.width - 90.0);
}

#[test]
fn eva_level_bars_paints_only_columns_inside_the_inherited_clip() {
    use crate::telemetry::LevelBarsPaint;
    use bbui_layout::UiLayoutResult;
    use bbui_style::Rgba;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    app.insert_resource(bevy::time::Time::<()>::default());
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            LevelBarsPaint {
                count: 40,
                segments: 8,
                active: smallvec::SmallVec::from_elem(4, 40),
                colors: smallvec::SmallVec::from_elem(Rgba(0.2, 0.8, 0.5, 1.0), 40),
                states: smallvec::SmallVec::from_elem(
                    crate::telemetry::LevelBarCellState::default(),
                    40,
                ),
                track: Rgba(0.08, 0.1, 0.11, 1.0),
                threshold: None,
                threshold_color: Rgba(0.9, 0.2, 0.1, 1.0),
                gradient: None,
                fui: None,
            },
            UiLayoutResult {
                window: Entity::PLACEHOLDER,
                rect: Rect::new(0.0, 0.0, 1668.0, 70.0),
                clip: Some(Rect::new(0.0, 0.0, 300.0, 70.0)),
                z: 1,
                content_size: [1668.0, 70.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    let fragments = app.world().resource::<DisplayList>().widget_fragments();
    let items = &fragments[&entity].items;
    assert!(
        items.len() <= 8 * 8,
        "the clipped view must not paint all 40 columns"
    );
    assert!(
        items.len() >= 7 * 8,
        "the clipped view must paint its visible columns"
    );
    app.world_mut()
        .get_mut::<UiLayoutResult>(entity)
        .unwrap()
        .clip = Some(Rect::new(1368.0, 0.0, 300.0, 70.0));
    app.update();
    let fragments = app.world().resource::<DisplayList>().widget_fragments();
    let items = &fragments[&entity].items;
    assert!(items.len() <= 9 * 8);
    assert!(items.len() >= 7 * 8, "scrolling must paint the far columns");
    assert!(items.iter().any(|item| matches!(
        item.primitive,
        Primitive::RoundedRect { rect, .. } if rect.x > 1600.0
    )));

    app.world_mut()
        .get_mut::<LevelBarsPaint>(entity)
        .unwrap()
        .segments = 128;
    {
        let mut layout = app.world_mut().get_mut::<UiLayoutResult>(entity).unwrap();
        layout.rect = Rect::new(0.0, 0.0, 1668.0, 1150.0);
        layout.clip = Some(Rect::new(1368.0, 900.0, 300.0, 214.0));
    }
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(
        items.len() <= 9 * 25,
        "vertical clipping must bound emitted cells"
    );
    assert!(items.len() >= 7 * 20);

    {
        let mut layout = app.world_mut().get_mut::<UiLayoutResult>(entity).unwrap();
        layout.rect = Rect::new(0.0, 0.0, 1668.0, 5.0);
        layout.clip = Some(Rect::new(0.0, 0.0, 300.0, 5.0));
    }
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&entity].items;
    assert!(
        items.len() <= 40 * 2,
        "subpixel cells must use bounded paint"
    );
    assert!(!items.is_empty());
}

#[test]
fn eva_countdown_idle_and_one_centisecond_change_are_local() {
    use crate::telemetry::{SevenSegmentReadout, seven_segment_mask};
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_layout::UiLayoutResult;
    use bbui_style::Rgba;
    use bbui_style::StylePlugin;
    use bbui_text::TextPlugin;
    use bevy::time::Time;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let readout = SevenSegmentReadout {
        masks: [1, 3, 5, 0, 0].map(seven_segment_mask),
        on: Rgba(0.9, 0.2, 0.1, 1.0),
        off: Rgba(0.12, 0.08, 0.06, 1.0),
        glow_strength: 0.8,
    };
    let digits = (0..12)
        .map(|index| {
            app.world_mut()
                .spawn((
                    UiNode,
                    readout,
                    UiLayoutResult {
                        window: Entity::PLACEHOLDER,
                        rect: Rect::new(0.0, index as f32 * 80.0, 215.0, 68.0),
                        clip: None,
                        z: 1,
                        content_size: [215.0, 68.0],
                        dpi_scale: 1.0,
                    },
                ))
                .id()
        })
        .collect::<Vec<_>>();
    app.update();
    app.update();
    app.world_mut()
        .resource_mut::<DisplayList>()
        .take_widget_fragment_changes();
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty()
    );
    let target = digits[6];
    let handles = crate::gpu::material_handles(app.world(), target);
    let before = crate::gpu::material_snapshots(app.world(), target);
    app.world_mut()
        .get_mut::<SevenSegmentReadout>(target)
        .unwrap()
        .masks[4] = seven_segment_mask(1);
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty(),
        "a uniform update must retain the existing render node"
    );
    assert_eq!(crate::gpu::material_handles(app.world(), target), handles);
    assert_ne!(crate::gpu::material_snapshots(app.world(), target), before);
    assert_eq!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .len(),
        12
    );
}

#[test]
fn eva_countdown_console_direct_tick_updates_only_digit_material() {
    use crate::{
        EvaTheme, EvaVisuals,
        telemetry::{
            self, CountdownConsoleOptions, CountdownPower, CountdownReading, CountdownTempo,
            SevenSegmentReadout,
        },
    };
    use bbui_core::{CorePlugin, UiAccessibleName, UiKey};
    use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
    use bbui_style::StylePlugin;
    use bbui_text::TextPlugin;
    use bevy::time::Time;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 800.0, 300.0), 1.0),
            UiLayoutNode::column(0.0),
        ))
        .id();
    let reading = CountdownReading {
        remaining_centiseconds: 9_500,
        power: CountdownPower::Internal,
    };
    let node = telemetry::countdown_console(
        &EvaTheme::default(),
        &CountdownConsoleOptions::new(reading, CountdownTempo::Normal),
        &EvaVisuals::default(),
    );
    WidgetTree::new(node)
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    app.update();
    app.update();
    let digits = app
        .world()
        .iter_entities()
        .find_map(|entity| {
            entity
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "countdown-console-digits")
                .then_some(entity.id())
        })
        .unwrap();
    app.world_mut()
        .resource_mut::<DisplayList>()
        .take_widget_fragment_changes();
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty()
    );
    let handles = crate::gpu::material_handles(app.world(), digits);
    let before = crate::gpu::material_snapshots(app.world(), digits);

    let next = CountdownReading {
        remaining_centiseconds: 9_499,
        ..reading
    };
    app.world_mut()
        .get_mut::<SevenSegmentReadout>(digits)
        .unwrap()
        .masks = telemetry::seven_segment_masks(next);
    app.world_mut()
        .get_mut::<UiAccessibleName>(digits)
        .unwrap()
        .0 = next.display_value();
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty(),
        "the digit material should update without replacing its render node"
    );
    assert_eq!(crate::gpu::material_handles(app.world(), digits), handles);
    assert_ne!(crate::gpu::material_snapshots(app.world(), digits), before);
    assert_eq!(
        app.world().get::<UiAccessibleName>(digits).unwrap().0,
        "1:34.99"
    );
}

use bbui_core::UiChildren;
use bbui_layout::UiLayoutResult;
use bbui_widgets::Panel;

#[test]
fn eva_accordion_uses_keyed_exclusive_state_and_source_header_hit_area() {
    use crate::{EvaPreset, EvaTheme, EvaVisuals, display};
    use bbui_style::ThemeKind;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        bbui_layout::LayoutPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let root = WidgetTree::new(display::accordion(
        &theme,
        [
            ("at-field".into(), "A.T. Field".into(), true, vec![]),
            ("entry-plug".into(), "Entry Plug".into(), false, vec![]),
        ],
        &EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    let panels: Vec<_> = app.world().get::<UiChildren>(root).unwrap().0.clone();
    assert_eq!(panels.len(), 2);
    app.world_mut()
        .entity_mut(panels[1])
        .insert(UiLayoutResult {
            window: Entity::PLACEHOLDER,
            rect: Rect::new(0.0, 50.0, 300.0, 150.0),
            clip: None,
            z: 0,
            content_size: [300.0, 150.0],
            dpi_scale: 1.0,
        });
    assert!(bbui_widgets::actions::panel_header_contains(
        app.world(),
        panels[1],
        [25.0, 90.0]
    ));
    assert!(!bbui_widgets::actions::panel_header_contains(
        app.world(),
        panels[1],
        [25.0, 95.0]
    ));
    assert!(app.world().get::<Panel>(panels[1]).unwrap().exclusive);
    assert_eq!(
        app.world()
            .get::<Panel>(panels[1])
            .unwrap()
            .persistence_key
            .as_deref(),
        Some("entry-plug")
    );
}

#[test]
fn eva_collapsible_only_activates_its_separate_button() {
    use crate::{EvaPreset, EvaTheme, EvaVisuals, display};
    use bbui_style::ThemeKind;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        bbui_layout::LayoutPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let panel = WidgetTree::new(display::collapsible(
        &theme,
        "biometrics",
        "ENTRY PLUG BIO-METRICS",
        false,
        [WidgetNode::label("LCL Purity")],
        &EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(panel).insert(UiLayoutResult {
        window: Entity::PLACEHOLDER,
        rect: Rect::new(20.0, 30.0, 320.0, 180.0),
        clip: None,
        z: 0,
        content_size: [320.0, 180.0],
        dpi_scale: 1.0,
    });
    assert!(!bbui_widgets::actions::panel_header_contains(
        app.world(),
        panel,
        [35.0, 55.0]
    ));
    assert!(bbui_widgets::actions::panel_header_contains(
        app.world(),
        panel,
        [255.0, 55.0]
    ));
    assert!(!bbui_widgets::actions::panel_header_contains(
        app.world(),
        panel,
        [255.0, 100.0]
    ));
    app.world_mut()
        .get_mut::<crate::disclosures::EvaDisclosure>(panel)
        .unwrap()
        .theme
        .density = 1.5;
    app.update();
    assert_eq!(
        app.world()
            .get::<bbui_widgets::PanelHeaderLayout>(panel)
            .unwrap()
            .height,
        96.0
    );
    assert!(bbui_widgets::actions::panel_header_contains(
        app.world(),
        panel,
        [190.0, 60.0]
    ));
}

#[test]
fn eva_disclosure_publishes_only_its_changed_panel_fragment() {
    use crate::{EvaVisuals, display};
    use bbui_widgets::Panel;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 480.0, 360.0), 1.0),
        ))
        .id();
    let first = WidgetTree::new(display::collapsible(
        &EvaTheme::default(),
        "first",
        "FIRST",
        false,
        [WidgetNode::label("One")],
        &EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    let second = WidgetTree::new(display::collapsible(
        &EvaTheme::default(),
        "second",
        "SECOND",
        false,
        [WidgetNode::label("Two")],
        &EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    app.update();
    app.update();
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .contains_key(&first)
    );
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .contains_key(&second)
    );
    app.world_mut()
        .resource_mut::<DisplayList>()
        .take_widget_fragment_changes();
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty()
    );
    app.world_mut()
        .get_mut::<Panel>(first)
        .unwrap()
        .set_expanded(true);
    app.update();
    assert_eq!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes(),
        vec![first]
    );
    app.world_mut()
        .entity_mut(first)
        .remove::<crate::disclosures::EvaDisclosure>();
    app.update();
    assert!(
        app.world()
            .get::<bbui_widgets::PanelHeaderLayout>(first)
            .is_none()
    );
    assert!(
        app.world()
            .get::<bbui_widgets::WidgetPaintOwner>(first)
            .is_none()
    );
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .contains_key(&first)
    );
}

use bbui_core::UiRect;
use bbui_render::Primitive;
use bevy_text::LetterSpacing;

#[test]
fn eva_chart_idle_and_one_snapshot_change_are_local() {
    use crate::{
        EvaPreset, EvaTheme, EvaTone,
        charts::{ChartKind, ChartSeries, ChartValueFormatter, EvaChart},
    };
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_style::{StylePlugin, ThemeKind};
    use bbui_text::TextPlugin;
    use bevy::time::Time;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let formatter_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&formatter_calls);
    let formatter = ChartValueFormatter::new(move |value| {
        calls.fetch_add(1, Ordering::Relaxed);
        format!("{value:.1} units")
    });
    let mut charts = Vec::new();
    for index in 0..48 {
        let mut chart = EvaChart::new(
            ChartKind::Line,
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            (0..24).map(|value| value.to_string()).collect(),
            vec![ChartSeries::new("LINK", vec![50.0; 24], EvaTone::Live)],
        )
        .expect("valid chart");
        if index == 24 {
            chart.y_formatter = Some(formatter.clone());
        }
        charts.push(
            app.world_mut()
                .spawn((
                    UiNode,
                    chart,
                    UiLayoutResult {
                        window: Entity::PLACEHOLDER,
                        rect: UiRect::new(0.0, index as f32 * 250.0, 360.0, 240.0),
                        clip: None,
                        z: 1,
                        content_size: [360.0, 240.0],
                        dpi_scale: 1.0,
                    },
                ))
                .id(),
        );
    }
    app.update();
    app.update();
    let formatted_at_first_paint = formatter_calls.load(Ordering::Relaxed);
    assert!(formatted_at_first_paint > 0);
    app.world_mut()
        .resource_mut::<DisplayList>()
        .take_widget_fragment_changes();
    app.update();
    assert_eq!(
        formatter_calls.load(Ordering::Relaxed),
        formatted_at_first_paint
    );
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty()
    );
    app.world_mut()
        .resource_mut::<bbui_core::UiFocus>()
        .state_mut(Entity::PLACEHOLDER)
        .focused = Some(charts[0]);
    app.update();
    assert_eq!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes(),
        vec![charts[0]]
    );
    app.world_mut()
        .resource_mut::<bbui_core::UiFocus>()
        .state_mut(Entity::PLACEHOLDER)
        .focused = None;
    app.update();
    assert_eq!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes(),
        vec![charts[0]]
    );
    let changed = charts[24];
    app.world_mut()
        .get_mut::<EvaChart>(changed)
        .unwrap()
        .set_values(0, vec![75.0; 24])
        .expect("valid update");
    app.update();
    assert!(formatter_calls.load(Ordering::Relaxed) > formatted_at_first_paint);
    assert_eq!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes(),
        vec![changed]
    );
    assert_eq!(
        app.world()
            .resource::<DisplayList>()
            .widget_fragments()
            .len(),
        48
    );
    app.world_mut()
        .get_mut::<EvaChart>(changed)
        .unwrap()
        .set_hovered_sample(Some(4))
        .expect("valid hover");
    app.update();
    let fragment = &app.world().resource::<DisplayList>().widget_fragments()[&changed];
    assert!(fragment.items.iter().any(|item| {
        matches!(&item.primitive, Primitive::TextWrapped { text, .. } if text == "LINK 75.0 units")
    }));
    {
        let mut chart = app.world_mut().get_mut::<EvaChart>(changed).unwrap();
        chart.dots = true;
        chart.limit = Some(70.0);
    }
    app.update();
    let fragment = &app.world().resource::<DisplayList>().widget_fragments()[&changed];
    assert_eq!(
        fragment
            .items
            .iter()
            .filter(|item| matches!(item.primitive, Primitive::Ellipse { .. }))
            .count(),
        24
    );
    assert!(fragment.items.iter().any(|item| {
        matches!(&item.primitive, Primitive::TextWrapped { text, .. } if text == "NEAR LIMIT")
    }));
    app.world_mut().get_mut::<EvaChart>(changed).unwrap().kind = ChartKind::Area;
    app.update();
    let fragment = &app.world().resource::<DisplayList>().widget_fragments()[&changed];
    assert_eq!(
        fragment
            .items
            .iter()
            .filter(|item| matches!(item.primitive, Primitive::BezierArea { .. }))
            .count(),
        23
    );
    assert_eq!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes(),
        vec![changed]
    );
}

#[test]
fn eva_original_bar_highlights_use_capsules_and_settle_without_repaint() {
    use crate::{
        EvaPreset, EvaTheme, EvaTone,
        charts::{ChartKind, ChartSeries, EvaChart},
    };
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_style::{StylePlugin, ThemeKind};
    use bbui_text::TextPlugin;
    use bevy::time::Time;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let mut chart = EvaChart::new(
        ChartKind::Bar,
        EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
        ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        vec![ChartSeries::new(
            "CORE",
            vec![45.0, 65.0, 48.0, 54.0],
            EvaTone::Live,
        )],
    )
    .unwrap();
    chart.highlight = vec![1];
    let entity = app
        .world_mut()
        .spawn((
            UiNode,
            chart,
            UiLayoutResult {
                window: Entity::PLACEHOLDER,
                rect: UiRect::new(0.0, 0.0, 360.0, 240.0),
                clip: None,
                z: 1,
                content_size: [360.0, 240.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    let fragment = &app.world().resource::<DisplayList>().widget_fragments()[&entity];
    assert!(fragment.items.iter().any(|item| matches!(
        item.primitive,
        Primitive::RoundedLinearGradient { radius: 0.0, .. }
    )));
    assert!(fragment.items.iter().any(
        |item| matches!(item.primitive, Primitive::RoundedRect { radius, .. } if radius > 4.0)
    ));
    app.world_mut()
        .resource_mut::<DisplayList>()
        .take_widget_fragment_changes();
    app.update();
    assert!(
        app.world_mut()
            .resource_mut::<DisplayList>()
            .take_widget_fragment_changes()
            .is_empty()
    );
}

#[test]
fn eva_chart_headings_use_source_faces_and_measured_spacing() {
    use crate::{
        EvaFontRole, EvaPreset, EvaTheme, EvaTone,
        charts::{ChartKind, ChartSeries, EvaChart},
    };
    use bbui_core::CorePlugin;
    use bbui_layout::LayoutPlugin;
    use bbui_style::StylePlugin;
    use bbui_style::ThemeKind;
    use bbui_text::TextPlugin;
    use bevy_text::FontSource;

    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
    let Ok(mut chart) = EvaChart::new(
        ChartKind::Line,
        theme.clone(),
        vec!["A".into(), "B".into()],
        vec![ChartSeries::new("CORE", vec![40.0, 60.0], EvaTone::Live)],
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
                    .face(EvaFontRole::Wide)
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
                    .face(EvaFontRole::Mincho)
                    .family
                    .clone()
                    .into()
            ),
            FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
        ])
    );
    let width = bbui_widgets::actions::measured_text_width_with_font(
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
fn topographic_view_controls_work_without_connectors_mounted() {
    use crate::topography::{EvaTopoMap, TopoFullscreenRequested, TopoInteraction, TopoView};
    use bbui_layout::UiLayoutResult;
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let camera = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            Camera::default(),
            Transform::default(),
            GlobalTransform::default(),
        ))
        .id();
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 500.0, 600.0), 1.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let map = WidgetTree::new(EvaTopoMap::new(theme, camera).view())
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    app.update();
    let rect = app.world().get::<UiLayoutResult>(map).unwrap().rect;
    let views = crate::topography::chrome::TopoChromeGeometry::new(
        app.world().get::<EvaTopoMap>(map).unwrap(),
        rect,
    )
    .views
    .unwrap();
    for (step, (index, expected)) in [
        (1, TopoView::Top),
        (2, TopoView::Low),
        (3, TopoView::Stack),
        (0, TopoView::Perspective),
    ]
    .into_iter()
    .enumerate()
    {
        let button = views[index];
        let position = [
            button.x + button.width * 0.5,
            button.y + button.height * 0.5,
        ];
        let time = step as f64;
        let mut queue = app.world_mut().resource_mut::<bbui_core::UiInputQueue>();
        queue.push(bbui_core::UiInputEvent::PointerMove {
            window,
            position,
            time_seconds: time,
        });
        queue.push(bbui_core::UiInputEvent::PointerButton {
            window,
            button: UiPointerButton::Primary,
            pressed: true,
            position,
            time_seconds: time + 0.01,
        });
        queue.push(bbui_core::UiInputEvent::PointerButton {
            window,
            button: UiPointerButton::Primary,
            pressed: false,
            position,
            time_seconds: time + 0.02,
        });
        app.update();
        let state = app.world().get::<TopoInteraction>(map).unwrap();
        assert_eq!(state.view, expected);
        assert_eq!(
            *app.world().get::<Transform>(camera).unwrap(),
            state.transform()
        );
    }
    let fullscreen = crate::topography::chrome::TopoChromeGeometry::new(
        app.world().get::<EvaTopoMap>(map).unwrap(),
        rect,
    )
    .fullscreen
    .unwrap();
    let position = [
        fullscreen.x + fullscreen.width * 0.5,
        fullscreen.y + fullscreen.height * 0.5,
    ];
    let mut queue = app.world_mut().resource_mut::<bbui_core::UiInputQueue>();
    queue.push(bbui_core::UiInputEvent::PointerMove {
        window,
        position,
        time_seconds: 5.0,
    });
    queue.push(bbui_core::UiInputEvent::PointerButton {
        window,
        button: UiPointerButton::Primary,
        pressed: true,
        position,
        time_seconds: 5.01,
    });
    queue.push(bbui_core::UiInputEvent::PointerButton {
        window,
        button: UiPointerButton::Primary,
        pressed: false,
        position,
        time_seconds: 5.02,
    });
    app.update();
    assert!(
        app.world()
            .resource::<Messages<TopoFullscreenRequested>>()
            .iter_current_update_messages()
            .any(|request| request.target == map)
    );
}

#[test]
fn marker_camera_visibility_invalidates_only_its_topographic_map() {
    use crate::topography::{EvaTopoMap, TopoMarkersVisible};
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 500.0, 600.0), 1.0),
        ))
        .id();
    let camera = app.world_mut().spawn(TopoMarkersVisible(true)).id();
    let map = WidgetTree::new(
        EvaTopoMap::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark), camera).view(),
    )
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    app.update();
    app.update();
    app.world_mut()
        .get_mut::<TopoMarkersVisible>(camera)
        .unwrap()
        .0 = false;
    app.world_mut()
        .run_system_cached(collect_eva_dirty)
        .unwrap();
    assert_eq!(
        app.world().resource::<EvaPaintDirty>().topography,
        vec![map]
    );
    assert!(app.world_mut().run_system_cached(eva_paint_dirty).unwrap());
}
