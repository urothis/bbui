//! Deterministic, offline assistant conversation showcase.
//!
//! Desktop: `cargo run -p bbui --example assistant_showcase`

use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_widgets::WidgetEventQueue;
use bbui_widgets::assistant::Message as AssistantMessage;
use bbui_widgets::assistant::*;
use bbui_widgets::assistant_media::RichMediaCache;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: u32 = 1120;
const HEIGHT: u32 = 780;
const STREAM: &str = "Streaming is an ordered host event flow. The transcript changes only when data arrives, while the composer, scroll position, and generated controls keep their state.";

#[derive(Resource)]
struct Showcase {
    view: ConversationView,
    catalog: GeneratedCatalog,
    media: RichMediaCache,
    mount: ConversationMount,
    last_character: usize,
    next_message: u64,
}

fn part(id: u64, content: PartContent) -> MessagePart {
    MessagePart {
        id: PartId(id),
        content,
    }
}

fn initial_view() -> ConversationView {
    ConversationView::new(ConversationSnapshot {
        thread_id: ThreadId(1), sequence: 0,
        messages: vec![
            AssistantMessage { id: MessageId(1), role: MessageRole::User, status: MessageStatus::Complete,
                run_id: None, parent_id: None, parts: vec![part(1, PartContent::Text(
                    "Show me an assistant conversation with **streaming**, tools, math, and diagrams.".into()))] },
            AssistantMessage { id: MessageId(2), role: MessageRole::Assistant, status: MessageStatus::Complete,
                run_id: None, parent_id: Some(MessageId(1)), parts: vec![
                    part(2, PartContent::Text("## A reusable conversation UI\n\nBBUI receives typed updates from the host. The host keeps the canonical conversation and services.".into())),
                    part(3, PartContent::Mermaid("flowchart LR\n Host --> Stream --> BBUI\n BBUI --> Actions --> Host".into())),
                    part(4, PartContent::Math { source: r"E = mc^2".into(), display: true }),
                    part(5, PartContent::Reasoning("The example is deterministic and uses no network service.".into())),
                    part(6, PartContent::Tool(ToolCall { name: "Inspect workspace".into(),
                        summary: "Read the local project summary?".into(), status: ToolStatus::AwaitingApproval })),
                    part(7, PartContent::Source(Citation { title: "BBUI documentation".into(),
                        url: "https://github.com/urothis/bbui".into() })),
                    part(8, PartContent::Generated(GeneratedControl { catalog_key: "demo.choice".into(),
                        label: "View mode".into(), value: GeneratedValue::Choice {
                            options: vec!["Compact".into(), "Comfortable".into()], selected: Some(1) } })),
                ] },
            AssistantMessage { id: MessageId(3), role: MessageRole::Assistant, status: MessageStatus::Streaming,
                run_id: Some(RunId(1)), parent_id: Some(MessageId(2)),
                parts: vec![part(9, PartContent::Text(String::new()))] },
        ],
    })
}

fn install_ui(world: &mut World, window: Entity) {
    let background = world.resource::<Theme>().background;
    let parent = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(22.0),
                ..default()
            },
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                1.0,
            ),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: background,
            }),
        ))
        .id();
    let mut catalog = GeneratedCatalog::default();
    catalog.allow("demo.choice", GeneratedKind::Choice);
    let mut view = initial_view();
    let mut media = RichMediaCache::default();
    let tree = view.widget_tree_with_media(&catalog, &mut media, world);
    let Ok(root) = tree.spawn(world, Some(parent)) else {
        return;
    };
    let mount = ConversationMount::new(root, &mut view, world);
    world.insert_resource(Showcase {
        view,
        catalog,
        media,
        mount,
        last_character: 0,
        next_message: 4,
    });
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        install_ui(world, window);
    }
}

fn apply(view: &mut ConversationView, change: ConversationChange) {
    let sequence = view.snapshot().sequence.saturating_add(1);
    let _ = view.apply(ConversationInput::Update(ConversationUpdate {
        thread_id: view.snapshot().thread_id,
        sequence,
        change,
    }));
}

fn handle_action(showcase: &mut Showcase, action: ConversationAction) {
    match action {
        ConversationAction::Send { text, .. } => {
            let id = MessageId(showcase.next_message);
            showcase.next_message += 1;
            apply(
                &mut showcase.view,
                ConversationChange::UpsertMessage(AssistantMessage {
                    id,
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: None,
                    parts: vec![part(showcase.next_message + 100, PartContent::Text(text))],
                }),
            );
        }
        ConversationAction::Stop { run_id, .. } => {
            if let Some(id) = showcase
                .view
                .snapshot()
                .messages
                .iter()
                .find(|message| message.run_id == Some(run_id))
                .map(|message| message.id)
            {
                apply(
                    &mut showcase.view,
                    ConversationChange::SetStatus {
                        message_id: id,
                        run_id: Some(run_id),
                        status: MessageStatus::Cancelled,
                    },
                );
            }
        }
        ConversationAction::ApproveTool {
            message_id,
            part_id,
            approved,
            ..
        } => {
            let status = if approved {
                ToolStatus::Complete
            } else {
                ToolStatus::Failed
            };
            apply(
                &mut showcase.view,
                ConversationChange::UpsertPart {
                    message_id,
                    part: part(
                        part_id.0,
                        PartContent::Tool(ToolCall {
                            name: "Inspect workspace".into(),
                            summary: if approved {
                                "Approved locally".into()
                            } else {
                                "Rejected locally".into()
                            },
                            status,
                        }),
                    ),
                },
            );
        }
        ConversationAction::Generated {
            message_id,
            part_id,
            value,
            ..
        } => {
            apply(
                &mut showcase.view,
                ConversationChange::UpsertPart {
                    message_id,
                    part: part(
                        part_id.0,
                        PartContent::Generated(GeneratedControl {
                            catalog_key: "demo.choice".into(),
                            label: "View mode".into(),
                            value,
                        }),
                    ),
                },
            );
        }
        _ => {}
    }
}

fn update(world: &mut World) {
    let Some(mut showcase) = world.remove_resource::<Showcase>() else {
        return;
    };
    if !world.resource::<WidgetEventQueue>().is_empty() {
        for event in world.resource_mut::<WidgetEventQueue>().take() {
            if let Some(action) = showcase.view.route_event(world, &event) {
                handle_action(&mut showcase, action);
            }
        }
    }
    let elapsed = world.resource::<Time>().elapsed_secs_f64();
    let target = ((elapsed * STREAM.len() as f64 / 2.0) as usize).min(STREAM.len());
    if showcase
        .view
        .snapshot()
        .messages
        .iter()
        .any(|message| message.id == MessageId(3) && message.status == MessageStatus::Streaming)
    {
        for index in showcase.last_character..target {
            apply(
                &mut showcase.view,
                ConversationChange::AppendText {
                    message_id: MessageId(3),
                    part_id: PartId(9),
                    text: STREAM[index..index + 1].to_owned(),
                },
            );
        }
        showcase.last_character = target;
        if target == STREAM.len() {
            apply(
                &mut showcase.view,
                ConversationChange::SetStatus {
                    message_id: MessageId(3),
                    run_id: Some(RunId(1)),
                    status: MessageStatus::Complete,
                },
            );
        }
    }
    let _ = showcase.mount.sync(
        &mut showcase.view,
        &showcase.catalog,
        &mut showcase.media,
        world,
    );
    world.insert_resource(showcase);
}

fn main() {
    let window = Window {
        title: "BBUI Assistant Showcase".into(),
        resolution: WindowResolution::new(WIDTH, HEIGHT),
        #[cfg(target_arch = "wasm32")]
        canvas: Some("#bbui-assistant-canvas".into()),
        #[cfg(target_arch = "wasm32")]
        fit_canvas_to_parent: true,
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, update.in_set(UiSystems::Style))
        .run();
}

#[cfg(test)]
#[path = "assistant_showcase/capture.rs"]
mod capture;
