//! Native CPU pipeline benchmark with shaped text and display-list validation.
use bbui::{
    BbuiPlugin,
    widgets::{WidgetNode, WidgetTree},
};
use bbui_core::{UiChildren, UiFocus, UiInputEvent, UiInputQueue};
use bbui_layout::{Rect, UiLayoutResult, UiLayoutRoot};
use bbui_render::DisplayList;
use bbui_text::TextDocument;
use bbui_text::UiTextLayout;

use bevy::{
    asset::{AssetPlugin, Assets},
    clipboard::ClipboardPlugin,
    input::InputPlugin,
    prelude::{App, ImagePlugin, MinimalPlugins, Update, Window},
    text::{Font, load_font_assets_into_font_collection},
    window::WindowPlugin,
};

fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(AssetPlugin::default())
        .add_plugins(WindowPlugin {
            primary_window: None,
            ..Default::default()
        })
        .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
        .add_plugins(BbuiPlugin);
    app.add_systems(Update, load_font_assets_into_font_collection);
    app.world_mut()
        .resource_mut::<Assets<Font>>()
        .add(Font::from_bytes(bbui_text::UI_DEFAULT_FONT_DATA.to_vec()));
    // Populate Bevy's font collection before the first text widget is shaped.
    app.update();
    app
}

#[allow(clippy::unwrap_used)]
fn main() {
    let mut app = headless_app();
    let window = app.world_mut().spawn(Window::default()).id();
    let doc = TextDocument::markdown(("word ".repeat(99) + "**last**\n\n").repeat(1000) + "tail");
    let root = WidgetTree::new(WidgetNode::column([
        WidgetNode::text_field("Input", ""),
        WidgetNode::document(&doc),
    ]))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(root).insert(UiLayoutRoot::new(
        window,
        Rect::new(0., 0., 1280., 720.),
        1.,
    ));
    let children = app.world().get::<UiChildren>(root).unwrap();
    let (field, body) = (children.0[0], children.0[1]);
    let tail = *app
        .world()
        .get::<UiChildren>(body)
        .unwrap()
        .0
        .last()
        .unwrap();
    app.world_mut()
        .resource_mut::<UiFocus>()
        .state_mut(window)
        .focused = Some(field);
    for _ in 0..3 {
        app.update();
    }
    for mode in ["idle", "append", "input"] {
        let mut samples = vec![];
        for _ in 0..15 {
            let begin = std::time::Instant::now();
            match mode {
                "append" => doc.append(" next"),
                "input" => {
                    app.world_mut()
                        .resource_mut::<UiInputQueue>()
                        .push(UiInputEvent::Text {
                            window,
                            text: "x".into(),
                        })
                }
                _ => {}
            }
            app.update();
            samples.push(begin.elapsed());
        }
        samples.sort();
        println!("{mode} median {:?} max {:?}", samples[7], samples[14]);
    }
    let world = app.world();
    assert!(world.get::<UiLayoutResult>(tail).unwrap().rect.height > 0.);
    let layout = world.get::<UiTextLayout>(tail).unwrap();
    assert!(layout.layout().is_some());
    assert_eq!(
        layout.display_text().unwrap(),
        format!("tail{}", " next".repeat(15))
    );
    assert_eq!(
        world.get::<TextDocument>(field).unwrap().text(),
        "x".repeat(15)
    );
    let list = world.resource::<DisplayList>();
    assert!(list.item_count() > 0);
    assert!(list.widget_fragments().contains_key(&field));
    println!("paint items {}", list.item_count());
}
