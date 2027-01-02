//! Run with cargo run -p bbui --example document_reader.
use bbui::{prelude::*, widgets::WidgetEvent};
use bevy::{
    prelude::{App, Camera2d, DefaultPlugins, Entity, Resource, Startup, Window, With, World},
    window::PrimaryWindow,
};

const PAGES: [(&str, &str, &str, &str); 2] = [
    (
        "intro",
        "Introduction",
        "GUIDE",
        "# Read a document\n\nA **BBUI** paragraph with *emphasis* and a [link to the example](example).\n\n## Experiment\n\n```demo\nClick me\n```\n\n## Selection\n\nSelect a range in the read-only text below.",
    ),
    (
        "example",
        "Examples",
        "GUIDE",
        "# Code sample\n\n```rust\nlet label = WidgetNode::label(\"Hello\");\n```\n\n## Return\n\n[Back to introduction](intro)",
    ),
];

#[derive(Resource)]
struct Reader {
    root: Entity,
    window: Entity,
    size: [f32; 2],
    page: String,
    menu: bool,
    clicks: usize,
}

fn view(reader: &Reader) -> WidgetTree {
    let [w, h] = reader.size;
    let colors = ShellPalette::default();
    let nav = NavigationSidebar::new()
        .section("GUIDE")
        .item("intro", "Introduction")
        .item("example", "Examples");
    let mut shell = AppShell::new(w, h).navigation(nav.view(&reader.page, colors));
    shell.drawer.open = reader.menu;
    let width = (shell.content_width(true) - 48.).max(60.);
    let header = if shell.drawer.collapsed(w) {
        WidgetNode::button("Menu").with_key("menu")
    } else {
        RichText::new()
            .strong("BBUI  /  ")
            .text("Document reader")
            .view(w)
    };
    shell = shell.header(header.with_height(UiLength::Px(42.)));
    let blocks = if reader.page == "find" {
        vec![SearchResults::find("example", PAGES).view(colors, width, 8)]
    } else {
        let source = PAGES
            .iter()
            .find(|row| row.0 == reader.page)
            .unwrap_or(&PAGES[0])
            .3;
        let md = Markdown::new(source).with_heading_anchors(true);
        let doc = md.render(width, |embed| match embed {
            Embed::Fence {
                language: "demo",
                source,
            } => Some(
                Card::new(colors.panel).view([WidgetNode::button(format!(
                    "{}   {}",
                    source.trim(),
                    reader.clicks
                ))
                .with_key("count")]),
            ),
            _ => None,
        });
        shell = shell.inspector(
            DocumentOutline {
                headings: &doc.headings,
                active: None,
            }
            .view("toc", colors),
        );

        doc.blocks
    };
    WidgetTree::new(
        shell
            .footer(WidgetNode::button("Find “example”").with_key("find"))
            .view(
                WidgetNode::scroll(blocks)
                    .with_key("body")
                    .with_padding(UiEdges::all(24.))
                    .with_gap(16.)
                    .with_height(UiLength::Fill(1.)),
            ),
    )
}
fn setup(world: &mut World) -> bevy::prelude::Result {
    world.spawn(Camera2d);
    let (window, w) = world
        .query_filtered::<(Entity, &Window), With<PrimaryWindow>>()
        .single(world)?;
    let mut reader = Reader {
        root: window,
        window,
        size: [w.width(), w.height()],
        page: "intro".into(),
        menu: false,
        clicks: 0,
    };
    reader.root = view(&reader)
        .spawn(world, None)
        .map_err(|e| format!("{e:?}"))?;
    world.entity_mut(reader.root).insert(UiLayoutRoot::new(
        window,
        Rect::new(0., 0., reader.size[0], reader.size[1]),
        1.,
    ));
    let mount = ViewMount(reader.root);
    reader.bind(world, mount);
    Ok(())
}
impl ViewModel for Reader {
    const CONTINUOUS: bool = true;
    fn view(&self) -> WidgetNode {
        view(self).root
    }
    fn update(frame: ViewFrame<Self>) -> bool {
        frame.scope(|reader, world, events| {
            let Some(w) = world.get::<Window>(reader.window) else {
                return false;
            };
            let size = [w.width(), w.height()];
            let mut changed = reader.size != size;
            reader.size = size;
            for event in events {
                let WidgetEvent::Activated { target } = event else {
                    continue;
                };
                let key = world
                    .get::<Hyperlink>(target)
                    .map(|link| link.destination.clone())
                    .or_else(|| world.get::<UiKey>(target).map(|key| key.0.clone()))
                    .unwrap_or_default();
                match key.as_str() {
                    "menu" => reader.menu = !reader.menu,
                    "count" => reader.clicks += 1,
                    "intro" | "example" | "find" => {
                        reader.menu = false;
                        reader.page = key;
                    }
                    k if k.starts_with("toc") => {
                        if let Some(body) = ViewMount(reader.root).keyed(world, "body") {
                            if let Some(id) = k.strip_prefix("toc/")
                                && let Some(item) =
                                    ViewMount(reader.root).keyed(world, &format!("section:{id}"))
                            {
                                ScrollAnchor::jump(world, body, item, 12.);
                            } else if let Some(mut scroll) = world.get_mut::<UiScroll>(body) {
                                scroll.offset[1] = 0.;
                            }
                        }
                        continue;
                    }
                    _ => continue,
                }
                changed = true;
            }
            changed
        })
    }
}
fn main() {
    App::new()
        .add_plugins((DefaultPlugins, BbuiPlugin))
        .add_systems(Startup, setup)
        .register_view::<Reader>()
        .run();
}
