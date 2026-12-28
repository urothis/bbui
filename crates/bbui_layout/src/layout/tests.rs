use super::*;
use bbui_core::{
    CorePlugin, UiFocus, UiFocusable, UiInputEvent, UiInputQueue, UiPointerButton, UiRoutedEvent,
    UiRoutedEvents, UiSystems, UiVisible, set_parent,
};

#[derive(Resource, Default)]
struct ScrollPhaseObservation {
    target: Option<Entity>,
    text_rect: Option<Rect>,
    widget_hit_box: Option<UiHitBox>,
}

fn observe_text_phase(
    layouts: Query<&UiLayoutResult>,
    mut observation: ResMut<ScrollPhaseObservation>,
) {
    if let Some(target) = observation.target
        && let Ok(layout) = layouts.get(target)
    {
        observation.text_rect = Some(layout.rect);
    }
}

fn observe_widget_phase(
    hit_boxes: Query<&UiHitBox>,
    mut observation: ResMut<ScrollPhaseObservation>,
) {
    if let Some(target) = observation.target
        && let Ok(hit_box) = hit_boxes.get(target)
    {
        observation.widget_hit_box = Some(*hit_box);
    }
}

#[path = "tests/flow_and_scroll.rs"]
mod flow_and_scroll;
use flow_and_scroll::*;
#[path = "tests/layout_modes_and_validation.rs"]
mod layout_modes_and_validation;
use layout_modes_and_validation::*;
#[path = "tests/incremental_layout.rs"]
mod incremental_layout;

#[test]
fn compact_flow_excludes_anchored_badge_and_respects_ratio() {
    use UiLength::*;
    let mut app = App::new();
    app.add_plugins((CorePlugin, LayoutPlugin));
    let world = app.world_mut();
    let window = world.spawn_empty().id();
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                compact: Some((250., UiLayoutMode::Column)),
                ..UiLayoutNode::row(4.)
            },
            UiLayoutRoot::new(window, Rect::new(0., 0., 200., 120.), 1.),
        ))
        .id();
    let photo = world
        .spawn((
            UiNode,
            UiLayoutNode {
                aspect_ratio: Some(2.),
                ..UiLayoutNode::leaf(Px(80.), Auto)
            },
        ))
        .id();
    let badge = world
        .spawn((
            UiNode,
            UiLayoutNode {
                absolute: Some(UiInsets {
                    bottom: Some(6.),
                    right: Some(8.),
                    ..Default::default()
                }),
                ..UiLayoutNode::leaf(Px(20.), Px(20.))
            },
        ))
        .id();
    let next = world
        .spawn((UiNode, UiLayoutNode::leaf(Px(12.), Px(12.))))
        .id();
    for child in [photo, badge, next] {
        set_parent(world, child, root).unwrap();
    }
    app.update();
    let rect = |e| app.world().get::<UiLayoutResult>(e).unwrap().rect;
    assert_eq!(rect(photo).height, 40.);
    assert_eq!(rect(next).y, 44.);
    assert_eq!(rect(badge), Rect::new(172., 94., 20., 20.));
}

#[test]
fn mounted_relative_sizes_follow_registered_viewport_and_fonts() {
    use UiLength::*;
    let mut app = App::new();
    app.add_plugins((CorePlugin, LayoutPlugin));
    let w = app.world_mut();
    let win = w.spawn_empty().id();
    let root = w
        .spawn((
            UiNode,
            UiLayoutNode {
                font_size: 18.,
                ..UiLayoutNode::column(0.)
            },
            UiLayoutRoot::new(win, Rect::new(0., 0., 600., 500.), 1.),
        ))
        .id();
    let wrapper = w.spawn((UiNode, UiLayoutNode::column(0.))).id();
    let a = w.spawn((UiNode, UiLayoutNode::leaf(Vw(50.), Vh(10.)))).id();
    let b = w
        .spawn((
            UiNode,
            UiLayoutNode {
                font_size: 12.,
                ..UiLayoutNode::leaf(Em(5.), Rem(2.))
            },
        ))
        .id();
    for (child, parent) in [(wrapper, root), (a, wrapper), (b, wrapper)] {
        set_parent(w, child, parent).unwrap();
    }
    app.update();
    let size = |app: &App, e| {
        let r = app.world().get::<UiLayoutResult>(e).unwrap().rect;
        [r.width, r.height]
    };
    assert_eq!(size(&app, a), [300., 50.]);
    assert_eq!(size(&app, b), [60., 36.]);
    app.world_mut()
        .get_mut::<UiLayoutNode>(root)
        .unwrap()
        .font_size = 20.;
    app.update();
    assert_eq!(size(&app, b), [60., 40.]);
    app.world_mut()
        .get_mut::<UiLayoutNode>(b)
        .unwrap()
        .font_size = 15.;
    app.world_mut().resource_mut::<UiViewports>().0.insert(
        root,
        UiViewport {
            rect: Rect::new(0., 0., 800., 700.),
            dpi_scale: 2.,
        },
    );
    app.update();
    assert_eq!(size(&app, a), [400., 70.]);
    assert_eq!(size(&app, b), [75., 40.]);
    assert_eq!(
        app.world().get::<UiLayoutNode>(a).unwrap().size.width,
        Vw(50.)
    );
}
