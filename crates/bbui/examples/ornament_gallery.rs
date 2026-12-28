//! cargo run -p bbui --example ornament_gallery
use bbui::{
    prelude::*,
    widgets::{WidgetEvent, WidgetEventQueue, WidgetValue},
};
use bbui_core::UiKey;
use bbui_layout::Rect;
use bbui_ornament::*;
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Resource)]
struct Gallery {
    handle: Handle<OrnamentMaterial>,
    art: Ornament,
    speed: f32,
    playing: bool,
    replay: Option<f32>,
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let art = Ornament::default();
    let handle = world
        .resource_mut::<Assets<OrnamentMaterial>>()
        .add(OrnamentMaterial::from(art));
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                mode: bbui_layout::UiLayoutMode::Overlay,
                ..default()
            },
            UiLayoutRoot::new(window, Rect::new(0., 0., 1278., 760.), 1.),
        ))
        .id();
    let surface = |rect: Rect| UiLayoutNode {
        translation: [rect.x, rect.y],
        size: bbui_layout::UiSize {
            width: UiLength::Px(rect.width),
            height: UiLength::Px(rect.height),
        },
        ..default()
    };
    let preview = world
        .spawn((
            UiNode,
            surface(Rect::new(22., 72., 856., 616.)),
            ornament_paint(handle.clone()),
        ))
        .id();
    if let Err(e) = bbui_core::set_parent(world, preview, root) {
        error!("{e:?}");
    }
    world.insert_resource(Gallery {
        handle,
        art,
        speed: 1.,
        playing: true,
        replay: None,
    });
    let mut panel = |rect: Rect, node: WidgetNode| {
        let container = world.spawn((UiNode, surface(rect))).id();
        if let Err(e) = bbui_core::set_parent(world, container, root) {
            error!("{e:?}");
        }
        if let Err(e) =
            WidgetTree::new(node.with_width(UiLength::Px(rect.width))).spawn(world, Some(container))
        {
            error!("{e:?}");
        }
    };
    panel(
        Rect::new(22., 20., 856., 40.),
        WidgetNode::choice_tabs(ChoiceTabs::new(
            [
                "Gilded",
                "Porcelain",
                "Verdant",
                "Nocturne",
                "Circuit",
                "Illuminated",
            ],
            0,
        ))
        .with_key("design")
        .with_accessible_name("Design"),
    );
    panel(
        Rect::new(22., 706., 856., 42.),
        WidgetNode::choice_tabs(ChoiceTabs::new(
            ["Seeds", "Cells", "Branches", "Placement", "Finished"],
            4,
        ))
        .with_key("stage")
        .with_accessible_name("Generation stage"),
    );
    let slider = |key: &str, v: f64, min, max, step| {
        WidgetNode::slider_range(key, v, min, max, step)
            .with_key(key.to_owned())
            .with_width(UiLength::Fill(1.))
    };
    panel(
        Rect::new(896., 20., 362., 730.),
        WidgetNode::column([
            WidgetNode::label("BBUI   /   ORNAMENT STUDIO"),
            WidgetNode::label("01    Structure"),
            WidgetNode::integer_slider_range("Seed", 42., 0., 999., 1.)
                .with_key("Seed")
                .with_width(UiLength::Fill(1.)),
            slider("Density", 8., 3., 10.5, 0.5),
            slider("Flowers", 0.42, 0., 1., 0.01),
            slider("Branching", 0.55, 0., 1., 0.01),
            slider("Curvature", 0.7, 0., 1., 0.01),
            WidgetNode::label("02    Finish"),
            slider("Stroke", 1.35, 0.4, 4., 0.05),
            slider("Palette hue", 0., 0., 1., 0.01),
            WidgetNode::label("03    Motion"),
            slider("Growth", 1., 0., 1., 0.01),
            slider("Speed", 1., 0., 3., 0.05),
            WidgetNode::checkbox("Animate", true).with_key("play"),
            WidgetNode::button("Replay growth")
                .with_key("replay")
                .with_width(UiLength::Fill(1.)),
            WidgetNode::label("04    Palette"),
            WidgetNode::choice_tabs(ChoiceTabs::new(
                ["Base", "Plum", "Linen", "Lagoon", "Ember", "Iris", "Moss"],
                0,
            ))
            .with_key("palette")
            .with_accessible_name("Color palette")
            .with_width(UiLength::Fill(1.)),
        ])
        .with_gap(13.),
    );
}
fn update(
    mut gallery: ResMut<Gallery>,
    mut events: ResMut<WidgetEventQueue>,
    keys: Query<&UiKey>,
    sliders: Query<(&UiKey, &bbui::widgets::Slider), Changed<bbui::widgets::Slider>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut materials: ResMut<Assets<OrnamentMaterial>>,
) {
    let g = &mut *gallery;
    for e in events.take() {
        let (target, value) = match e {
            WidgetEvent::ValueChanged { target, after, .. } => (target, Some(after)),
            WidgetEvent::Activated { target } => (target, None),
            _ => continue,
        };
        let Ok(key) = keys.get(target) else { continue };
        match value {
            Some(WidgetValue::Option(Some(i))) => match key.0.as_str() {
                "palette" => {
                    g.art.palette = [
                        Palette::Original,
                        Palette::Plum,
                        Palette::Linen,
                        Palette::Lagoon,
                        Palette::Ember,
                        Palette::Iris,
                        Palette::Moss,
                    ][i]
                }
                "design" => {
                    g.art.design = [
                        Design::Gilded,
                        Design::Porcelain,
                        Design::Verdant,
                        Design::Nocturne,
                        Design::Circuit,
                        Design::Illuminated,
                    ][i]
                }
                "stage" => {
                    g.art.stage = [
                        Stage::Seeds,
                        Stage::Cells,
                        Stage::Branches,
                        Stage::Placement,
                        Stage::Finished,
                    ][i]
                }
                _ => {}
            },
            Some(WidgetValue::Bool(b)) => g.playing = b,
            None if key.0 == "replay" => {
                g.replay = Some(0.);
            }
            _ => {}
        }
    }
    // Read the model so drag samples, keyboard edits and undo stay in sync.
    for (key, slider) in &sliders {
        let v = slider.value_projection() as f32;
        match key.0.as_str() {
            "Seed" => g.art.seed = v as u32,
            "Density" => g.art.density = v,
            "Flowers" => g.art.flowers = v,
            "Branching" => g.art.branching = v,
            "Curvature" => g.art.curvature = v,
            "Stroke" => g.art.stroke = v,
            "Palette hue" => g.art.hue = v,
            "Growth" => {
                if g.art.growth != v {
                    g.art.growth = v;
                    g.replay = None;
                }
            }
            "Speed" => g.speed = v,
            _ => {}
        }
    }
    let Ok(window) = windows.single() else { return };
    let mut art = g.art;
    if (g.playing || g.replay.is_some()) && window.focused {
        let dt = time.delta_secs() * g.speed;
        if g.playing {
            g.art.seconds += dt;
        }
        art.seconds = g.art.seconds;
        if let Some(t) = &mut g.replay {
            *t += dt / 4.;
            if *t >= 1. {
                g.replay = None;
            }
        }
    }
    art.growth *= g.replay.unwrap_or(1.);
    art.pointer = window
        .cursor_position()
        .map(|p| (p - Vec2::new(22., 72.)) / Vec2::new(856., 616.))
        .filter(|p| p.min_element() >= 0. && p.max_element() <= 1.);
    let Some(current) = materials.get(&g.handle) else {
        return;
    };
    let next = current.updated(art);
    if materials.get(&g.handle) != Some(&next)
        && let Some(mut m) = materials.get_mut(&g.handle)
    {
        *m = next;
    }
}
fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.085, 0.092, 0.105)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI  /  Ornament Studio".into(),
                resolution: (1278, 760).into(),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((BbuiPlugin, OrnamentPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, update.after(bbui_core::UiSystems::Widgets))
        .run();
}
