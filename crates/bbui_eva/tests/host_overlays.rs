//! Cross-package behavior through one host BBUI runtime.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use bbui::{
    BbuiPlugin,
    modal::{ModalDialogs, ModalDismissal, ModalEvent},
};
use bbui_core::{UiFocus, UiInputEvent, UiInputQueue, UiKeyCode, UiModalScopes, UiModifiers};
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    overlays::{
        AlertFlashOptions, AlertFlashVariant, EmergencyTakeoverOptions, show_alert_flash,
        show_emergency_takeover,
    },
};
use bbui_style::ThemeKind;
use bevy::prelude::*;
use bevy::{
    asset::AssetPlugin, clipboard::ClipboardPlugin, input::InputPlugin, window::PrimaryWindow,
};

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(AssetPlugin::default())
        .add_plugins(WindowPlugin {
            primary_window: None,
            ..default()
        })
        .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
        .add_plugins(BbuiPlugin);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    (app, window)
}

#[test]
fn emergency_takeover_uses_host_modal_and_routes_acknowledgement() {
    let (mut app, window) = app();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let options = EmergencyTakeoverOptions::new([1280.0, 900.0]);
    show_emergency_takeover(
        app.world_mut(),
        window,
        &theme,
        &options,
        &EvaVisuals::default(),
    )
    .unwrap();
    app.update();
    assert!(app.world().resource::<ModalDialogs>().is_open(window));
    assert!(
        app.world()
            .resource::<UiModalScopes>()
            .0
            .contains_key(&window)
    );
    assert!(
        app.world()
            .resource::<UiFocus>()
            .state(window)
            .and_then(|state| state.focused)
            .is_some()
    );
    let root = app.world().resource::<UiModalScopes>().0[&window];
    let mut query = app.world_mut().query::<(Entity, &bbui_core::UiKey)>();
    let action = query
        .iter(app.world())
        .find_map(|(entity, key)| (key.0 == "modal:action:0").then_some(entity))
        .unwrap();
    assert!(bbui_core::is_interactable_in_window(
        app.world(),
        action,
        window
    ));
    app.world_mut()
        .resource_mut::<bbui_widgets::WidgetEventQueue>()
        .0
        .push(bbui_widgets::WidgetEvent::Activated { target: action });
    app.update();
    assert!(!app.world().resource::<ModalDialogs>().is_open(window));
    assert!(
        app.world()
            .resource::<Messages<ModalEvent>>()
            .iter_current_update_messages()
            .any(|event| event.dismissal == ModalDismissal::Action("acknowledge".into()))
    );
    assert!(app.world().get_entity(root).is_err());
}

#[test]
fn alert_flash_uses_host_modal_and_escape() {
    let (mut app, window) = app();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let options = AlertFlashOptions::new(AlertFlashVariant::Emergency, [1280.0, 720.0]);
    show_alert_flash(
        app.world_mut(),
        window,
        &theme,
        &options,
        &EvaVisuals::default(),
    )
    .unwrap();
    app.update();
    assert!(app.world().resource::<ModalDialogs>().is_open(window));
    app.world_mut()
        .resource_mut::<UiInputQueue>()
        .push(UiInputEvent::Key {
            window,
            key: UiKeyCode::Escape,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        });
    app.update();
    assert!(!app.world().resource::<ModalDialogs>().is_open(window));
    assert!(
        app.world()
            .resource::<Messages<ModalEvent>>()
            .iter_current_update_messages()
            .any(|event| event.dismissal == ModalDismissal::Escape)
    );
}
