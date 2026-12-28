//! Six ornament materials on ordinary BBUI nodes.
//! cargo run -p bbui --example ornament_gallery
use bbui::prelude::*;
use bbui_layout::{Rect, UiLayoutMode, UiSize};
use bbui_ornament::{Design, Ornament, OrnamentMaterial, OrnamentPlugin, ornament_paint};
use bevy::{prelude::*, window::PrimaryWindow};

const WIDTH: f32 = 400.;
const HEIGHT: f32 = WIDTH * 616. / 856.;
const GAP: f32 = 12.;
const WINDOW: (u32, u32) = (
    (3. * WIDTH + 4. * GAP) as u32,
    (2. * HEIGHT + 3. * GAP).round() as u32,
);

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                mode: UiLayoutMode::Overlay,
                ..default()
            },
            UiLayoutRoot::new(
                window,
                Rect::new(0., 0., WINDOW.0 as f32, WINDOW.1 as f32),
                1.,
            ),
        ))
        .id();

    for (i, design) in [
        Design::Gilded,
        Design::Porcelain,
        Design::Verdant,
        Design::Nocturne,
        Design::Circuit,
        Design::Illuminated,
    ]
    .into_iter()
    .enumerate()
    {
        let art = Ornament {
            design,
            stroke: 0.85,
            ..default()
        };
        let handle = world
            .resource_mut::<Assets<OrnamentMaterial>>()
            .add(OrnamentMaterial::from(art));
        let node = world
            .spawn((
                UiNode,
                UiLayoutNode {
                    translation: [
                        GAP + (i % 3) as f32 * (WIDTH + GAP),
                        GAP + (i / 3) as f32 * (HEIGHT + GAP),
                    ],
                    size: UiSize {
                        width: UiLength::Px(WIDTH),
                        height: UiLength::Px(HEIGHT),
                    },
                    ..default()
                },
                ornament_paint(handle),
            ))
            .id();
        if let Err(e) = bbui_core::set_parent(world, node, root) {
            error!("{e:?}");
        }
    }
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.06, 0.07, 0.08)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI / Ornaments".into(),
                resolution: WINDOW.into(),
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((BbuiPlugin, OrnamentPlugin))
        .add_systems(Startup, setup)
        .run();
}
