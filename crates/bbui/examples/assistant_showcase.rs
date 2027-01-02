//! Deterministic, offline assistant conversation showcase.
//!
//! Desktop: `cargo run -p bbui --example assistant_showcase`

use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
#[cfg(test)]
use bbui_widgets::WidgetEventQueue;
use bbui_widgets::assistant::Message as AssistantMessage;
use bbui_widgets::assistant::*;
use bbui_widgets::assistant_media::{RichMedia, RichMediaCache, RichMediaKind};
use bbui_widgets::{ClipboardRequest, ClipboardRequestQueue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: u32 = 1120;
const HEIGHT: u32 = 1040;
const STREAM: &str = "Streaming is an ordered host event flow. The transcript changes only when data arrives, while the composer, scroll position, and generated controls keep their state.";
const REASONING_SUMMARY: &str = "Checking the request and preparing a concise answer.";
const THINKING_WAIT_SECS: f64 = 0.45;
const REASONING_STREAM_SECS: f64 = 0.8;
const ANSWER_STREAM_SECS: f64 = 1.7;
const STREAM_DIAGRAM: &str = "flowchart LR\n Host --> Stream --> BBUI\n BBUI --> Actions --> Host";
const EVENTS_DIAGRAM: &str = "flowchart LR\n Host --> Events --> BBUI\n BBUI --> Actions --> Host";
const MATH_SOURCE: &str = r"E = mc^2";

fn prepare_fixed_showcase_media(media: &mut RichMediaCache) {
    let assets: [(RichMediaKind, &str, ThemeKind, &str, &[u8]); 6] = [
        (
            RichMediaKind::Mermaid,
            STREAM_DIAGRAM,
            ThemeKind::Dark,
            include_str!("assistant_showcase/assets/stream-dark.svg"),
            include_bytes!("assistant_showcase/assets/stream-dark.png"),
        ),
        (
            RichMediaKind::Mermaid,
            EVENTS_DIAGRAM,
            ThemeKind::Dark,
            include_str!("assistant_showcase/assets/events-dark.svg"),
            include_bytes!("assistant_showcase/assets/events-dark.png"),
        ),
        (
            RichMediaKind::DisplayMath,
            MATH_SOURCE,
            ThemeKind::Dark,
            include_str!("assistant_showcase/assets/math-dark.svg"),
            include_bytes!("assistant_showcase/assets/math-dark.png"),
        ),
        (
            RichMediaKind::Mermaid,
            STREAM_DIAGRAM,
            ThemeKind::Light,
            include_str!("assistant_showcase/assets/stream-light.svg"),
            include_bytes!("assistant_showcase/assets/stream-light.png"),
        ),
        (
            RichMediaKind::Mermaid,
            EVENTS_DIAGRAM,
            ThemeKind::Light,
            include_str!("assistant_showcase/assets/events-light.svg"),
            include_bytes!("assistant_showcase/assets/events-light.png"),
        ),
        (
            RichMediaKind::DisplayMath,
            MATH_SOURCE,
            ThemeKind::Light,
            include_str!("assistant_showcase/assets/math-light.svg"),
            include_bytes!("assistant_showcase/assets/math-light.png"),
        ),
    ];
    for (kind, source, theme, svg, png) in assets {
        let Ok(image) = bbui_media::decode_image(png) else {
            error!("Invalid checked-in assistant showcase image for {source}");
            continue;
        };
        media.insert_prepared(
            kind,
            source.into(),
            theme,
            Ok(RichMedia {
                svg: svg.into(),
                image,
            }),
        );
    }
    media.poll_ready();
}

#[derive(Resource)]
struct Showcase {
    view: ConversationView,
    catalog: GeneratedCatalog,
    media: RichMediaCache,
    mount: ConversationMount,
    active_run: Option<ActiveRun>,
    next_message: u64,
    next_part: u64,
    next_run: u64,
    response_text: String,
}

struct ActiveRun {
    message_id: MessageId,
    part_id: PartId,
    reasoning_part_id: Option<PartId>,
    reasoning_emitted: usize,
    reasoning_finished: bool,
    run_id: RunId,
    text: String,
    emitted: usize,
    started_at: f64,
}

#[derive(Debug)]
struct DemoStatusComponent;

impl GeneratedComponent for DemoStatusComponent {
    fn validate(&self, props: &serde_json::Value) -> bool {
        props
            .get("label")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|label| !label.is_empty() && label.len() <= 32)
    }

    fn render(&self, props: &serde_json::Value, children: Vec<WidgetNode>) -> WidgetNode {
        let label = props
            .get("label")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        WidgetNode::row(
            std::iter::once(WidgetNode::tag(
                Tag::new(label).tone(IndicatorTone::Success),
            ))
            .chain(children)
            .collect::<Vec<_>>(),
        )
        .with_gap(8.0)
    }
}

fn part(id: u64, content: PartContent) -> MessagePart {
    MessagePart {
        id: PartId(id),
        content,
    }
}

#[cfg(test)]
fn generated_preferences() -> GeneratedUiNode {
    GeneratedUiNode {
        id: 1,
        catalog_key: "demo.panel".into(),
        kind: GeneratedNodeKind::Panel {
            title: "View preferences".into(),
            children: vec![
                GeneratedUiNode {
                    id: 2,
                    catalog_key: "demo.row".into(),
                    kind: GeneratedNodeKind::Row {
                        children: vec![
                            GeneratedUiNode {
                                id: 3,
                                catalog_key: "demo.choice".into(),
                                kind: GeneratedNodeKind::Choice {
                                    label: "View mode".into(),
                                    options: vec!["Compact".into(), "Comfortable".into()],
                                    selected: Some(1),
                                },
                            },
                            GeneratedUiNode {
                                id: 4,
                                catalog_key: "demo.toggle".into(),
                                kind: GeneratedNodeKind::Toggle {
                                    label: "Show details".into(),
                                    value: false,
                                },
                            },
                        ],
                    },
                },
                GeneratedUiNode {
                    id: 5,
                    catalog_key: "demo.status_tag".into(),
                    kind: GeneratedNodeKind::Custom {
                        props: serde_json::json!({"label": "Ready"}),
                        children: vec![GeneratedUiNode {
                            id: 6,
                            catalog_key: "demo.label".into(),
                            kind: GeneratedNodeKind::Label {
                                text: "Host-approved BBUI component".into(),
                            },
                        }],
                    },
                },
            ],
        },
    }
}

#[cfg(test)]
fn sample_view() -> ConversationView {
    ConversationView::new(ConversationSnapshot {
        thread_id: ThreadId(1), sequence: 0,
        messages: vec![
            AssistantMessage { id: MessageId(1), role: MessageRole::User, status: MessageStatus::Complete,
                run_id: None, parent_id: None, parts: vec![part(1, PartContent::Text(
                    "Show me an assistant conversation with **streaming**, tools, math, and diagrams.".into()))] },
            AssistantMessage { id: MessageId(2), role: MessageRole::Assistant, status: MessageStatus::Complete,
                run_id: None, parent_id: Some(MessageId(1)), parts: vec![
                    part(2, PartContent::Text("## A reusable conversation UI\n\nBBUI receives typed updates from the host. The host keeps the canonical conversation and services.".into())),
                    part(3, PartContent::Mermaid(STREAM_DIAGRAM.into())),
                    part(4, PartContent::Math { source: MATH_SOURCE.into(), display: true }),
                    part(5, PartContent::ReasoningSummary(ReasoningSummary {
                        summary: "Checked the host event flow and UI states.".into(),
                        detail: "The example is deterministic and uses no network service.".into(),
                        status: ReasoningStatus::Complete,
                    })),
                    part(6, PartContent::Tool(ToolCall { name: "Inspect workspace".into(),
                        summary: "Read the local project summary?".into(), status: ToolStatus::AwaitingApproval })),
                    part(7, PartContent::Source(Citation { title: "BBUI documentation".into(),
                        url: "https://github.com/urothis/bbui".into() })),
                    part(8, PartContent::GeneratedTree(generated_preferences())),
                ] },
            AssistantMessage { id: MessageId(3), role: MessageRole::Assistant, status: MessageStatus::Streaming,
                run_id: Some(RunId(1)), parent_id: Some(MessageId(2)),
                parts: vec![part(9, PartContent::Text("".into()))] },
        ],
    })
}

fn empty_view() -> ConversationView {
    ConversationView::new(ConversationSnapshot {
        thread_id: ThreadId(1),
        sequence: 0,
        messages: Vec::new(),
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
    catalog.allow("demo.panel", GeneratedKind::Panel);
    catalog.allow("demo.row", GeneratedKind::Row);
    catalog.allow("demo.choice", GeneratedKind::Choice);
    catalog.allow("demo.toggle", GeneratedKind::Toggle);
    catalog.allow("demo.label", GeneratedKind::Label);
    catalog.register("demo.status_tag", DemoStatusComponent);
    let mut view = empty_view();
    let mut media = RichMediaCache::default();
    // Fixed demo diagrams are generated by the ignored export test and decoded
    // as small image assets. Live native media still uses the worker cache.
    prepare_fixed_showcase_media(&mut media);
    let tree = view.widget_tree_with_media(&catalog, &mut media, world);
    let Ok(bbui::views::ViewMount(root)) = bbui::views::ViewMount::mount(world, tree, Some(parent))
    else {
        return;
    };
    let mount = ConversationMount::new(root, &mut view, world);
    Showcase {
        view,
        catalog,
        media,
        mount,
        active_run: None,
        next_message: 4,
        next_part: 10,
        next_run: 2,
        response_text: STREAM.into(),
    }
    .bind(world, ViewMount(root));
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
    let thread_id = view.snapshot().thread_id;
    assert!(
        view.apply(ConversationInput::Update(ConversationUpdate {
            thread_id,
            sequence,
            change,
        }))
        .is_ok(),
        "showcase update failed"
    );
}

fn stream_boundary(text: &str, target: usize) -> usize {
    let mut target = target.min(text.len());
    while !text.is_char_boundary(target) {
        target -= 1;
    }
    target
}

fn start_reply(showcase: &mut Showcase, parent_id: MessageId, started_at: f64) {
    if let Some(previous) = showcase.active_run.take() {
        if let Some(part_id) = previous.reasoning_part_id
            && !previous.reasoning_finished
        {
            apply(
                &mut showcase.view,
                ConversationChange::SetReasoningStatus {
                    message_id: previous.message_id,
                    part_id,
                    run_id: previous.run_id,
                    status: ReasoningStatus::Cancelled,
                },
            );
        }
        apply(
            &mut showcase.view,
            ConversationChange::SetStatus {
                message_id: previous.message_id,
                run_id: Some(previous.run_id),
                status: MessageStatus::Cancelled,
            },
        );
    }
    let message_id = MessageId(showcase.next_message);
    showcase.next_message += 1;
    let reasoning_part_id = PartId(showcase.next_part);
    showcase.next_part += 1;
    let part_id = PartId(showcase.next_part);
    showcase.next_part += 1;
    let run_id = RunId(showcase.next_run);
    showcase.next_run += 1;
    apply(
        &mut showcase.view,
        ConversationChange::UpsertMessage(AssistantMessage {
            id: message_id,
            role: MessageRole::Assistant,
            status: MessageStatus::Streaming,
            run_id: Some(run_id),
            parent_id: Some(parent_id),
            parts: vec![
                part(
                    reasoning_part_id.0,
                    PartContent::ReasoningSummary(ReasoningSummary {
                        summary: String::new(),
                        detail: String::new(),
                        status: ReasoningStatus::Thinking,
                    }),
                ),
                part(part_id.0, PartContent::Text("".into())),
            ],
        }),
    );
    showcase.active_run = Some(ActiveRun {
        message_id,
        part_id,
        reasoning_part_id: Some(reasoning_part_id),
        reasoning_emitted: 0,
        reasoning_finished: false,
        run_id,
        text: showcase.response_text.clone(),
        emitted: 0,
        started_at,
    });
}

fn handle_action(showcase: &mut Showcase, action: ConversationAction, now: f64) -> Option<String> {
    match action {
        ConversationAction::Send {
            text, attachments, ..
        } => {
            let id = MessageId(showcase.next_message);
            showcase.next_message += 1;
            let mut parts = Vec::new();
            if !text.is_empty() {
                parts.push(part(showcase.next_part, PartContent::Text(text.into())));
                showcase.next_part += 1;
            }
            for attachment_id in attachments {
                parts.push(part(
                    showcase.next_part,
                    PartContent::Attachment(Attachment {
                        id: attachment_id,
                        name: "project-notes.txt".into(),
                        media_type: "text/plain".into(),
                        status: AttachmentStatus::Ready,
                    }),
                ));
                showcase.next_part += 1;
            }
            apply(
                &mut showcase.view,
                ConversationChange::UpsertMessage(AssistantMessage {
                    id,
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: None,
                    parts,
                }),
            );
            start_reply(showcase, id, now);
        }
        ConversationAction::RequestAttachment { .. } => {
            let mut attachments = showcase.view.composer_attachments().to_vec();
            attachments.push(Attachment {
                id: AttachmentId(showcase.next_part),
                name: "project-notes.txt".into(),
                media_type: "text/plain".into(),
                status: AttachmentStatus::Ready,
            });
            showcase.next_part += 1;
            showcase.view.set_composer_attachments(attachments);
        }
        ConversationAction::RemoveAttachment { attachment_id, .. } => {
            showcase.view.set_composer_attachments(
                showcase
                    .view
                    .composer_attachments()
                    .iter()
                    .filter(|file| file.id != attachment_id)
                    .cloned()
                    .collect(),
            );
        }
        ConversationAction::Stop { run_id, .. } => {
            let stopped_run = if showcase
                .active_run
                .as_ref()
                .is_some_and(|run| run.run_id == run_id)
            {
                showcase.active_run.take()
            } else {
                None
            };
            if let Some(run) = stopped_run
                && let Some(part_id) = run.reasoning_part_id
                && !run.reasoning_finished
            {
                apply(
                    &mut showcase.view,
                    ConversationChange::SetReasoningStatus {
                        message_id: run.message_id,
                        part_id,
                        run_id,
                        status: ReasoningStatus::Cancelled,
                    },
                );
            }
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
            let mut tool = showcase
                .view
                .snapshot()
                .messages
                .iter()
                .find(|message| message.id == message_id)
                .and_then(|message| message.parts.iter().find(|part| part.id == part_id))
                .and_then(|part| match &part.content {
                    PartContent::Tool(tool) => Some(tool.clone()),
                    _ => None,
                })?;
            tool.status = status;
            tool.summary = if approved {
                "Approved by the host".into()
            } else {
                "Rejected by the host".into()
            };
            apply(
                &mut showcase.view,
                ConversationChange::UpsertPart {
                    message_id,
                    part: part(part_id.0, PartContent::Tool(tool)),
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
        ConversationAction::GeneratedNode {
            message_id,
            part_id,
            node_id,
            value,
            ..
        } => {
            let mut root = showcase
                .view
                .snapshot()
                .messages
                .iter()
                .find(|message| message.id == message_id)
                .and_then(|message| message.parts.iter().find(|part| part.id == part_id))
                .and_then(|part| match &part.content {
                    PartContent::GeneratedTree(root) => Some(root.clone()),
                    _ => None,
                })?;
            let node = root.find_mut(node_id)?;
            match (&mut node.kind, value) {
                (
                    GeneratedNodeKind::Choice {
                        options, selected, ..
                    },
                    GeneratedValue::Choice {
                        options: proposed,
                        selected: next,
                    },
                ) if *options == proposed => *selected = next,
                (GeneratedNodeKind::Toggle { value, .. }, GeneratedValue::Toggle(next)) => {
                    *value = next
                }
                (GeneratedNodeKind::Text { value, .. }, GeneratedValue::Text(next)) => {
                    *value = next
                }
                (GeneratedNodeKind::Action { .. }, GeneratedValue::Action) => {}
                _ => return None,
            }
            apply(
                &mut showcase.view,
                ConversationChange::UpsertPart {
                    message_id,
                    part: part(part_id.0, PartContent::GeneratedTree(root)),
                },
            );
        }
        ConversationAction::Retry { message_id, .. } => {
            if let Some(parent) = showcase
                .view
                .snapshot()
                .messages
                .iter()
                .find(|message| message.id == message_id && message.role == MessageRole::Assistant)
                .and_then(|message| message.parent_id)
            {
                start_reply(showcase, parent, now);
            }
        }
        ConversationAction::Edit {
            message_id, text, ..
        } => {
            if let Some(mut message) = showcase
                .view
                .snapshot()
                .messages
                .iter()
                .find(|message| message.id == message_id && message.role == MessageRole::User)
                .cloned()
                && let Some(part) = message
                    .parts
                    .iter_mut()
                    .find(|part| matches!(&part.content, PartContent::Text(_)))
            {
                part.content = PartContent::Text(text.into());
                apply(
                    &mut showcase.view,
                    ConversationChange::UpsertMessage(message),
                );
                start_reply(showcase, message_id, now);
            }
        }
        ConversationAction::Copy { message_id, .. } => {
            let text = showcase
                .view
                .snapshot()
                .messages
                .iter()
                .find(|message| message.id == message_id)
                .map(|message| {
                    message
                        .parts
                        .iter()
                        .filter_map(|part| match &part.content {
                            PartContent::Text(text) => Some(text.text()),
                            PartContent::Code { source, .. } => Some(source.clone()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n")
                });
            return text.filter(|text| !text.is_empty());
        }
        ConversationAction::OpenSource { url, .. } | ConversationAction::OpenLink { url, .. } => {
            return Some(url);
        }
        _ => {}
    }
    None
}

impl ViewModel for Showcase {
    const CONTINUOUS: bool = true;
    fn view(&self) -> WidgetNode {
        self.view.widget_tree(&self.catalog).root
    }
    fn update(frame: ViewFrame<Self>) -> bool {
        frame.scope(|showcase, world, events| {
            if events.is_empty()
                && showcase.active_run.is_none()
                && !showcase.media.has_pending()
                && !showcase.media.has_ready()
                && !showcase.mount.needs_sync(&showcase.view, world)
            {
                return false;
            }
            let elapsed = world.resource::<Time>().elapsed_secs_f64();
            let mut clipboard_writes = Vec::new();
            if !events.is_empty() {
                for event in events {
                    if let Some(action) =
                        showcase.view.route_event(world, &event, &showcase.catalog)
                    {
                        if matches!(action, ConversationAction::JumpToLatest { .. }) {
                            showcase.mount.scroll_to_latest(world);
                        } else if let Some(text) = handle_action(showcase, action, elapsed) {
                            clipboard_writes.push(text);
                        }
                    }
                }
            }
            for text in clipboard_writes {
                world
                    .resource_mut::<ClipboardRequestQueue>()
                    .push(ClipboardRequest::Write(text));
            }
            if let Some(run) = showcase.active_run.as_mut() {
                let run_elapsed = (elapsed - run.started_at).max(0.0);
                if let Some(part_id) = run.reasoning_part_id
                    && !run.reasoning_finished
                {
                    let summary_elapsed = (run_elapsed - THINKING_WAIT_SECS).max(0.0);
                    let target = stream_boundary(
                        REASONING_SUMMARY,
                        ((summary_elapsed / REASONING_STREAM_SECS) * REASONING_SUMMARY.len() as f64)
                            as usize,
                    );
                    if target > run.reasoning_emitted {
                        apply(
                            &mut showcase.view,
                            ConversationChange::AppendReasoningSummary {
                                message_id: run.message_id,
                                part_id,
                                run_id: run.run_id,
                                text: REASONING_SUMMARY[run.reasoning_emitted..target].to_owned(),
                            },
                        );
                        run.reasoning_emitted = target;
                    }
                    if target == REASONING_SUMMARY.len() {
                        apply(
                            &mut showcase.view,
                            ConversationChange::SetReasoningStatus {
                                message_id: run.message_id,
                                part_id,
                                run_id: run.run_id,
                                status: ReasoningStatus::Complete,
                            },
                        );
                        run.reasoning_finished = true;
                    }
                }
                let answer_elapsed = if run.reasoning_part_id.is_some() {
                    (run_elapsed - THINKING_WAIT_SECS - REASONING_STREAM_SECS).max(0.0)
                } else {
                    (run_elapsed - THINKING_WAIT_SECS).max(0.0)
                };
                let target = stream_boundary(
                    &run.text,
                    ((answer_elapsed * run.text.len() as f64 / ANSWER_STREAM_SECS) as usize)
                        .min(run.text.len()),
                );
                if target > run.emitted {
                    let change = ConversationChange::AppendText {
                        message_id: run.message_id,
                        part_id: run.part_id,
                        run_id: run.run_id,
                        text: run.text[run.emitted..target].to_owned(),
                    };
                    run.emitted = target;
                    apply(&mut showcase.view, change);
                }
                if target == run.text.len() {
                    let message_id = run.message_id;
                    let run_id = run.run_id;
                    showcase.active_run = None;
                    apply(
                        &mut showcase.view,
                        ConversationChange::SetStatus {
                            message_id,
                            run_id: Some(run_id),
                            status: MessageStatus::Complete,
                        },
                    );
                }
            }

            true
        })
    }
    fn refresh(frame: ViewFrame<Self>) -> Result<(), bbui_widgets::WidgetTreeError> {
        frame.scope(|s, world, _| {
            s.mount.sync(&mut s.view, &s.catalog, &mut s.media, world)?;
            Ok(())
        })
    }
}
fn resize_viewport(
    mut showcase: ResMut<Showcase>,
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
) {
    if let Ok(window) = windows.single() {
        showcase.view.set_viewport_width(window.width());
    }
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
        .add_systems(
            Update,
            resize_viewport
                .after(UiSystems::Widgets)
                .before(UiSystems::Render),
        )
        .register_view::<Showcase>()
        .run();
}

#[cfg(test)]
#[path = "assistant_showcase/capture.rs"]
mod capture;

#[cfg(test)]
#[test]
fn checked_in_showcase_images_decode() {
    for png in [
        include_bytes!("assistant_showcase/assets/stream-dark.png").as_slice(),
        include_bytes!("assistant_showcase/assets/stream-light.png").as_slice(),
        include_bytes!("assistant_showcase/assets/events-dark.png").as_slice(),
        include_bytes!("assistant_showcase/assets/events-light.png").as_slice(),
        include_bytes!("assistant_showcase/assets/math-dark.png").as_slice(),
        include_bytes!("assistant_showcase/assets/math-light.png").as_slice(),
    ] {
        assert!(bbui_media::decode_image(png).is_ok());
    }
}
