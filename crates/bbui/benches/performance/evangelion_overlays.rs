use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    overlays::{self, AlarmLevel},
};
use bbui::modal::ModalAction;
use bbui::toasts::{ToastCenter, ToastLifetime, ToastSeverity};
use bbui_style::ThemeKind;
use bevy::ecs::world::World;
use criterion::Criterion;
use std::hint::black_box;

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    c.bench_function("evangelion_overlays/dialog_appearance", |b| {
        b.iter(|| {
            black_box(overlays::dialog_appearance(
                &theme,
                bbui::evangelion::EvangelionTone::Danger,
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/dialog_build", |b| {
        b.iter(|| {
            black_box(overlays::dialog(
                &theme,
                "CHANNEL STATUS",
                "Review the active channel",
                vec![ModalAction::new("dismiss", "DISMISS")],
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/alert_dialog_build", |b| {
        b.iter(|| {
            black_box(overlays::alert_dialog(
                &theme,
                "STOP CHANNEL",
                "Confirm the shutdown",
                vec![
                    ModalAction::new("cancel", "CANCEL"),
                    ModalAction::new("stop", "STOP CHANNEL"),
                ],
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/emergency_wall_24", |b| {
        b.iter(|| {
            black_box(overlays::emergency(
                &theme,
                "EMERGENCY",
                (0..24).map(|index| format!("UNIT-{index}")),
                AlarmLevel::Emergency,
                &visuals,
            ))
        })
    });
    let mut world = World::new();
    let window = world.spawn_empty().id();
    let mut center = ToastCenter::default();
    for index in 0..3 {
        center.post(
            window,
            ToastSeverity::Warning,
            Some(format!("CHANNEL {index}")),
            "Connection degraded",
            ToastLifetime::Persistent,
        );
    }
    c.bench_function("evangelion_overlays/toast_view_3", |b| {
        b.iter(|| black_box(overlays::toast_view(&center, window, &theme, &visuals)))
    });
}
