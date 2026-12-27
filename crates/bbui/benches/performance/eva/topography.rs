use bbui_eva::{
    EvaPlugin, EvaPreset, EvaTheme,
    topography::{ElevationGrid, TopoScene, TopoStyle, contour_mesh},
};
use bbui_style::ThemeKind;
use bevy::{asset::Assets, image::Image, mesh::Mesh, pbr::StandardMaterial, prelude::*};
use criterion::Criterion;
use std::hint::black_box;

#[expect(
    clippy::expect_used,
    reason = "fixed benchmark grid and style must validate"
)]
pub fn bench(c: &mut Criterion) {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(EvaPlugin);
    let grid = ElevationGrid::new(
        128,
        128,
        (0..128 * 128)
            .map(|index| {
                let x = index % 128;
                let y = index / 128;
                ((x as f32 * 0.04).sin() + (y as f32 * 0.06).cos() + 2.0) * 50.0
            })
            .collect(),
        None,
    )
    .expect("benchmark grid");
    let mut style = TopoStyle::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
    style.resolution = 128;
    let mut analysis = TopoStyle::analysis(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
    analysis.resolution = 128;
    c.bench_function("eva/topography_analysis_contour_build_128", |b| {
        b.iter(|| black_box(contour_mesh(&grid, &analysis).expect("valid contour analysis")))
    });
    let scene = TopoScene::spawn(app.world_mut(), &grid, &style).expect("benchmark scene");
    let mut dense = false;
    c.bench_function("eva/topography_change_contour_step_128", |b| {
        b.iter(|| {
            dense = !dense;
            style.elevation_step = Some(if dense { 5.0 } else { 10.0 });
            scene
                .update_contours(app.world_mut(), &grid, &style)
                .expect("valid contour step");
            black_box(dense);
        });
    });
    scene.despawn(app.world_mut());
    let mut scene = TopoScene::spawn(app.world_mut(), &grid, &style).expect("benchmark scene");
    c.bench_function("eva/topography_full_elevation_update_128", |b| {
        b.iter(|| {
            dense = !dense;
            style.elevation_step = Some(if dense { 5.0 } else { 10.0 });
            scene
                .update_elevation(app.world_mut(), &grid, &style)
                .expect("valid elevation update");
            black_box(dense);
        });
    });
    scene.despawn(app.world_mut());
}
