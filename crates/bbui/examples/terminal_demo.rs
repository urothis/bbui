//! A recorded terminal stream in a focusable BBUI viewport.
//! Run with `cargo run -p bbui --features terminal --example terminal_demo`.

use bbui::prelude::*;
use bbui::terminal::{CellMetrics, Terminal, TerminalView};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[cfg(test)]
#[path = "terminal_demo/capture.rs"]
mod capture;

fn install_demo(world: &mut World) -> Result<(), String> {
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows
        .single(world)
        .map_err(|error| format!("primary window: {error:?}"))?;
    let (width, height) = {
        let window = world
            .get::<Window>(window)
            .ok_or("primary window component missing")?;
        (window.resolution.width(), window.resolution.height())
    };
    let root = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::row([
                WidgetNode::label("COLLECTIVE  /  TERMINAL").with_width(UiLength::Fill(1.0)),
                WidgetNode::label("RECORDED OUTPUT  •  120 × 40"),
            ])
            .with_height(UiLength::Px(40.0)),
            WidgetNode::column([])
                .with_key("terminal:viewport")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Fill(1.0)),
            WidgetNode::row([
                WidgetNode::label("rio-vt / BBUI").with_width(UiLength::Fill(1.0)),
                WidgetNode::label("Native capture fixture"),
            ])
            .with_height(UiLength::Px(28.0)),
        ])
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Fill(1.0)),
    )
    .spawn(world, None)
    .map_err(|error| format!("mount terminal demo: {error:?}"))?;
    world.entity_mut(root).insert(UiLayoutRoot::new(
        window,
        bbui_layout::Rect::new(0.0, 0.0, width, height),
        1.0,
    ));
    let mut keys = world.query::<(Entity, &UiKey)>();
    let host = keys
        .iter(world)
        .find_map(|(entity, key)| (key.0 == "terminal:viewport").then_some(entity))
        .ok_or("terminal viewport key missing")?;
    let mut terminal =
        Terminal::new(100, 30).map_err(|error| format!("terminal size: {error:?}"))?;
    terminal.feed(concat!(
        "\x1b[38;2;115;222;157mcollective@workstation\x1b[0m \x1b[38;2;105;177;235m~\x1b[0m % cargo test --workspace\r\n",
        "\r\n",
        "   Compiling collective_host v0.1.0\r\n",
        "   Compiling collective_terminal v0.1.0\r\n",
        "\x1b[38;2;115;222;157m    Finished\x1b[0m test profile in 1.42s\r\n",
        "\r\n",
        "running 12 tests\r\n",
        "test discovery::announces_mdns_service ........ \x1b[38;2;115;222;157mok\x1b[0m\r\n",
        "test transport::reconnects_quic_session ....... \x1b[38;2;115;222;157mok\x1b[0m\r\n",
        "test terminal::replays_vt_stream ............. \x1b[38;2;115;222;157mok\x1b[0m\r\n",
        "test terminal::bracketed_paste ............... \x1b[38;2;115;222;157mok\x1b[0m\r\n",
        "\r\n",
        "test result: \x1b[38;2;115;222;157mok\x1b[0m. 12 passed; 0 failed; 0 ignored\r\n",
        "\r\n",
        "\x1b[38;2;115;222;157mcollective@workstation\x1b[0m \x1b[38;2;105;177;235m~\x1b[0m % ",
    ).as_bytes());
    world.entity_mut(host).insert((
        UiFocusable,
        TerminalView::new(
            terminal,
            CellMetrics {
                width: 9.64,
                height: 20.0,
            },
            16.0,
        ),
    ));
    Ok(())
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Err(error) = install_demo(world) {
        error!("{error}");
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(BbuiPlugin)
        .insert_resource(Theme::new(ThemeKind::Dark))
        .add_systems(Startup, setup)
        .run();
}
