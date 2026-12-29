use super::*;

#[test]
pub(super) fn revealed_content_height_reflows_following_sibling_and_hit_geometry() {
    let mut app = App::new();
    app.add_plugins((CorePlugin, LayoutPlugin));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(4.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 200.0, 240.0), 1.0),
        ))
        .id();
    let panel = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges {
                    left: 0.0,
                    top: 28.0,
                    right: 0.0,
                    bottom: 8.0,
                },
                gap: 4.0,
                clip_contents: true,
                ..UiLayoutNode::default()
            },
            UiContentReveal::new(1.0),
        ))
        .id();
    let first = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Px(100.0), UiLength::Px(50.0)),
        ))
        .id();
    let second = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Px(100.0), UiLength::Px(50.0)),
        ))
        .id();
    let following = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Px(100.0), UiLength::Px(20.0)),
        ))
        .id();
    set_parent(app.world_mut(), panel, root).unwrap();
    set_parent(app.world_mut(), first, panel).unwrap();
    set_parent(app.world_mut(), second, panel).unwrap();
    set_parent(app.world_mut(), following, root).unwrap();
    app.update();
    assert_eq!(
        app.world()
            .get::<UiLayoutResult>(panel)
            .unwrap()
            .rect
            .height,
        140.0
    );
    assert_eq!(
        app.world().get::<UiLayoutResult>(following).unwrap().rect.y,
        144.0
    );

    app.world_mut()
        .get_mut::<UiContentReveal>(panel)
        .unwrap()
        .progress = 0.5;
    app.update();
    assert_eq!(
        app.world()
            .get::<UiLayoutResult>(panel)
            .unwrap()
            .rect
            .height,
        88.0
    );
    assert_eq!(
        app.world().get::<UiLayoutResult>(following).unwrap().rect.y,
        92.0
    );
    assert_eq!(app.world().get::<UiHitBox>(following).unwrap().rect.y, 92.0);

    app.world_mut()
        .get_mut::<UiContentReveal>(panel)
        .unwrap()
        .progress = 0.0;
    app.update();
    assert_eq!(
        app.world()
            .get::<UiLayoutResult>(panel)
            .unwrap()
            .rect
            .height,
        36.0
    );
    assert_eq!(
        app.world().get::<UiLayoutResult>(following).unwrap().rect.y,
        40.0
    );
    app.world_mut()
        .get_mut::<UiContentReveal>(panel)
        .unwrap()
        .progress = 0.5;
    app.update();
    assert_eq!(
        app.world().get::<UiLayoutResult>(following).unwrap().rect.y,
        92.0
    );
    app.world_mut()
        .get_mut::<UiContentReveal>(panel)
        .unwrap()
        .progress = 1.0;
    app.update();
    assert_eq!(
        app.world().get::<UiLayoutResult>(following).unwrap().rect.y,
        144.0
    );
    app.update();
    assert_eq!(app.world().resource::<UiLayoutStats>().roots_processed, 0);
}

#[test]
pub(super) fn hidden_child_reflows_siblings_and_releases_stale_hit_geometry() {
    let mut app = App::new();
    app.add_plugins((CorePlugin, LayoutPlugin));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 200.0, 120.0), 1.0),
        ))
        .id();
    let first = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiLayoutNode::leaf(UiLength::Px(100.0), UiLength::Px(24.0)),
        ))
        .id();
    let second = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiLayoutNode::leaf(UiLength::Px(100.0), UiLength::Px(24.0)),
        ))
        .id();
    set_parent(app.world_mut(), first, root).unwrap();
    set_parent(app.world_mut(), second, root).unwrap();
    app.update();
    assert_eq!(
        app.world().get::<UiLayoutResult>(second).unwrap().rect.y,
        24.0
    );

    app.world_mut().get_mut::<UiVisible>(first).unwrap().0 = false;
    app.update();
    assert_eq!(
        app.world().get::<UiLayoutResult>(second).unwrap().rect.y,
        0.0
    );
    assert!(app.world().get::<UiLayoutResult>(first).is_none());
    assert!(app.world().get::<UiHitBox>(first).is_none());

    app.world_mut().get_mut::<UiVisible>(first).unwrap().0 = true;
    app.update();
    assert_eq!(
        app.world().get::<UiLayoutResult>(second).unwrap().rect.y,
        24.0
    );
    assert!(app.world().get::<UiHitBox>(first).is_some());
}

pub(super) fn root(world: &mut World, viewport: Rect) -> (Entity, Entity) {
    let window = world.spawn_empty().id();
    let root = world
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, viewport, 1.0),
            UiLayoutNode {
                mode: UiLayoutMode::Row,
                padding: UiEdges::all(10.0),
                gap: 10.0,
                ..UiLayoutNode::default()
            },
        ))
        .id();
    (window, root)
}

#[test]
pub(super) fn row_distributes_fill_children_inside_padding_and_gap() {
    let mut world = World::new();
    let (_, parent) = root(&mut world, Rect::new(0.0, 0.0, 300.0, 100.0));
    let fixed = world
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Px(50.0), UiLength::Fill(1.0)),
        ))
        .id();
    let fill = world
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Fill(1.0), UiLength::Fill(1.0)),
        ))
        .id();
    set_parent(&mut world, fixed, parent).unwrap();
    set_parent(&mut world, fill, parent).unwrap();
    compute_layout(&mut world);
    assert_eq!(
        world.get::<UiLayoutResult>(fixed).unwrap().rect,
        Rect::new(10.0, 10.0, 50.0, 80.0)
    );
    assert_eq!(
        world.get::<UiLayoutResult>(fill).unwrap().rect,
        Rect::new(70.0, 10.0, 220.0, 80.0)
    );
    assert_eq!(
        world.get::<UiHitBox>(fill).unwrap().rect,
        world.get::<UiLayoutResult>(fill).unwrap().rect
    );
}

#[test]
pub(super) fn nested_clipping_is_shared_with_hit_testing_and_dpi_is_reported() {
    let mut world = World::new();
    let window = world.spawn_empty().id();
    let parent = world
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(5.0, 7.0, 80.0, 50.0), 2.0),
            UiLayoutNode {
                mode: UiLayoutMode::Overlay,
                clip_contents: true,
                ..UiLayoutNode::default()
            },
        ))
        .id();
    let child = world
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Px(120.0), UiLength::Px(40.0)),
        ))
        .id();
    set_parent(&mut world, child, parent).unwrap();
    compute_layout(&mut world);
    let result = world.get::<UiLayoutResult>(child).unwrap();
    assert_eq!(result.rect, Rect::new(5.0, 7.0, 120.0, 40.0));
    assert_eq!(result.clip, Some(Rect::new(5.0, 7.0, 80.0, 50.0)));
    assert_eq!(result.dpi_scale, 2.0);
    assert_eq!(world.get::<UiHitBox>(child).unwrap().clip, result.clip);
}

#[test]
pub(super) fn scroll_offsets_clamp_to_content_and_viewport_resize_without_idle_relayout() {
    let mut app = App::new();
    app.add_plugins(LayoutPlugin);
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 100.0, 100.0), 1.0),
            UiLayoutNode {
                mode: UiLayoutMode::Overlay,
                align_items: UiAlign::Start,
                ..UiLayoutNode::default()
            },
        ))
        .id();
    let scroll = app
        .world_mut()
        .spawn((
            UiNode,
            UiScroll::at(0.0, 500.0),
            UiLayoutNode {
                mode: UiLayoutMode::Column,
                size: UiSize {
                    width: UiLength::Px(80.0),
                    height: UiLength::Percent(0.5),
                },
                ..UiLayoutNode::default()
            },
        ))
        .id();
    let children: Vec<_> = (0..2)
        .map(|_| {
            app.world_mut()
                .spawn((
                    UiNode,
                    UiLayoutNode::leaf(UiLength::Px(80.0), UiLength::Px(40.0)),
                ))
                .id()
        })
        .collect();
    set_parent(app.world_mut(), scroll, root).unwrap();
    for child in &children {
        set_parent(app.world_mut(), *child, scroll).unwrap();
    }

    app.update();
    assert_eq!(
        app.world().get::<UiScroll>(scroll).unwrap().offset,
        [0.0, 30.0]
    );
    assert_eq!(
        app.world().get::<UiLayoutResult>(children[0]).unwrap().rect,
        Rect::new(0.0, -30.0, 80.0, 40.0)
    );
    let viewport_clip = Some(Rect::new(0.0, 0.0, 80.0, 50.0));
    assert_eq!(
        app.world().get::<UiLayoutResult>(children[0]).unwrap().clip,
        viewport_clip
    );
    assert_eq!(
        app.world().get::<UiHitBox>(children[0]).unwrap().clip,
        viewport_clip
    );

    app.update();
    assert_eq!(app.world().resource::<UiLayoutStats>().roots_processed, 0);

    app.world_mut()
        .get_mut::<UiLayoutRoot>(root)
        .unwrap()
        .viewport = Rect::new(0.0, 0.0, 100.0, 120.0);
    app.update();
    assert_eq!(
        app.world().get::<UiScroll>(scroll).unwrap().offset,
        [0.0, 20.0]
    );
    assert_eq!(
        app.world()
            .get::<UiLayoutResult>(children[0])
            .unwrap()
            .rect
            .y,
        -20.0
    );
    assert_eq!(
        app.world().get::<UiLayoutResult>(children[0]).unwrap().clip,
        Some(Rect::new(0.0, 0.0, 80.0, 60.0))
    );
    app.update();
    assert_eq!(app.world().resource::<UiLayoutStats>().roots_processed, 0);

    app.world_mut()
        .get_mut::<UiScroll>(scroll)
        .unwrap()
        .set_offset(-5.0, f32::NAN);
    app.update();
    assert_eq!(
        app.world().get::<UiScroll>(scroll).unwrap().offset,
        [0.0, 0.0]
    );
    assert_eq!(
        app.world()
            .get::<UiLayoutResult>(children[0])
            .unwrap()
            .rect
            .y,
        0.0
    );
    app.world_mut()
        .get_mut::<UiScroll>(scroll)
        .unwrap()
        .set_offset(-5.0, f32::NAN);
    app.update();
    assert_eq!(app.world().resource::<UiLayoutStats>().roots_processed, 0);
    assert_eq!(
        app.world()
            .resource::<UiLayoutStats>()
            .scroll_translated_nodes,
        0
    );
}

#[test]
pub(super) fn nested_scroll_clips_translate_descendant_hitboxes_together() {
    let mut app = App::new();
    app.add_plugins(LayoutPlugin);
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 100.0, 100.0), 1.0),
            UiLayoutNode {
                mode: UiLayoutMode::Overlay,
                align_items: UiAlign::Start,
                ..UiLayoutNode::default()
            },
        ))
        .id();
    let outer = app
        .world_mut()
        .spawn((
            UiNode,
            UiScroll::new(),
            UiLayoutNode {
                mode: UiLayoutMode::Column,
                size: UiSize {
                    width: UiLength::Px(70.0),
                    height: UiLength::Px(40.0),
                },
                ..UiLayoutNode::default()
            },
        ))
        .id();
    let inner = app
        .world_mut()
        .spawn((
            UiNode,
            UiScroll::at(0.0, 15.0),
            UiLayoutNode {
                mode: UiLayoutMode::Column,
                size: UiSize {
                    width: UiLength::Px(60.0),
                    height: UiLength::Px(30.0),
                },
                ..UiLayoutNode::default()
            },
        ))
        .id();
    let content = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::leaf(UiLength::Px(60.0), UiLength::Px(60.0)),
        ))
        .id();
    set_parent(app.world_mut(), outer, root).unwrap();
    set_parent(app.world_mut(), inner, outer).unwrap();
    set_parent(app.world_mut(), content, inner).unwrap();

    app.update();
    let inner_rect = app.world().get::<UiLayoutResult>(inner).unwrap().rect;
    let content_layout = app.world().get::<UiLayoutResult>(content).unwrap();
    let content_hit = app.world().get::<UiHitBox>(content).unwrap();
    assert_eq!(inner_rect, Rect::new(0.0, 0.0, 60.0, 30.0));
    assert_eq!(content_layout.rect, Rect::new(0.0, -15.0, 60.0, 60.0));
    assert_eq!(content_layout.clip, Some(inner_rect));
    assert_eq!(content_hit.rect, content_layout.rect);
    assert_eq!(content_hit.clip, content_layout.clip);
    assert!(content_hit.contains([5.0, 5.0]));
    assert!(!content_hit.contains([5.0, 35.0]));

    app.world_mut()
        .get_mut::<UiLayoutNode>(outer)
        .unwrap()
        .size
        .height = UiLength::Px(20.0);
    app.update();
    app.world_mut()
        .get_mut::<UiScroll>(outer)
        .unwrap()
        .set_offset(0.0, 10.0);
    app.update();
    assert!(
        app.world()
            .resource::<UiLayoutStats>()
            .scroll_translated_nodes
            > 0
    );
    let translated_layout = *app.world().get::<UiLayoutResult>(content).unwrap();
    let translated_hit = *app.world().get::<UiHitBox>(content).unwrap();
    assert_eq!(translated_layout.rect.y, -25.0);
    assert_eq!(
        translated_layout.clip,
        Some(Rect::new(0.0, 0.0, 60.0, 20.0))
    );
    assert!(translated_hit.contains([5.0, 5.0]));
    assert!(!translated_hit.contains([5.0, 25.0]));

    app.world_mut()
        .resource_mut::<UiDirty>()
        .mark_all(UiDirtyDomain::Layout);
    app.update();
    assert_eq!(
        *app.world().get::<UiLayoutResult>(content).unwrap(),
        translated_layout
    );
    assert_eq!(
        *app.world().get::<UiHitBox>(content).unwrap(),
        translated_hit
    );
}

#[path = "flow_and_scroll/scroll_input.rs"]
mod scroll_input;

#[test]
fn preserve_visible_row_across_preceding_reflow_but_honor_navigation() {
    let mut app = App::new();
    app.add_plugins((CorePlugin, LayoutPlugin));
    let w = app.world_mut().spawn_empty().id();
    let pane = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.),
            UiScroll::at(0., 75.),
            UiLayoutRoot::new(w, Rect::new(0., 0., 100., 100.), 1.),
        ))
        .id();
    let rows: Vec<_> = (0..7)
        .map(|_| {
            let e = app
                .world_mut()
                .spawn((
                    UiNode,
                    UiLayoutNode::leaf(UiLength::Px(80.), UiLength::Px(50.)),
                ))
                .id();
            set_parent(app.world_mut(), e, pane).unwrap();
            e
        })
        .collect();
    app.update();
    let y = app.world().get::<UiLayoutResult>(rows[1]).unwrap().rect.y;
    assert_eq!(y, -25.);
    for height in [110., 40.] {
        app.world_mut()
            .get_mut::<UiLayoutNode>(rows[0])
            .unwrap()
            .size
            .height = UiLength::Px(height);
        app.update();
        assert_eq!(app.world().get::<UiHitBox>(rows[1]).unwrap().rect.y, y);
    }
    app.world_mut().get_mut::<UiScroll>(pane).unwrap().offset[1] = 115.;
    app.world_mut()
        .get_mut::<UiLayoutNode>(rows[0])
        .unwrap()
        .size
        .height = UiLength::Px(80.);
    app.update();
    assert_eq!(app.world().get::<UiScroll>(pane).unwrap().offset[1], 115.);
}
