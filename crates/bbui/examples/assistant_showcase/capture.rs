//! Opt-in GPU captures for the assistant showcase.

use super::*;
use bevy::{
    app::PluginGroup,
    camera::RenderTarget,
    image::Image,
    render::{
        RenderPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
        settings::{RenderCreation, WgpuSettings},
    },
    ui::IsDefaultUiCamera,
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::{
    collections::HashMap,
    thread,
    time::{Duration, Instant},
};

#[derive(Resource, Default)]
struct Frames(HashMap<usize, Vec<u8>>);

fn new_app() -> (App, Handle<Image>) {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    force_fallback_adapter: true,
                    ..default()
                })),
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    )
    .add_plugins(BbuiPlugin)
    .add_systems(Update, update.in_set(UiSystems::Style))
    .init_resource::<Frames>();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    app.finish();
    app.cleanup();
    let mut target = Image::new_target_texture(WIDTH, HEIGHT, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    let window = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(target.clone().into()),
            IsDefaultUiCamera,
            Window {
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    install_ui(app.world_mut(), window);
    (app, target)
}

#[allow(clippy::expect_used)]
fn read_frame(app: &mut App, target: &Handle<Image>, index: usize) -> Vec<u8> {
    let readback = app
        .world_mut()
        .spawn(Readback::texture(target.clone()))
        .observe(
            move |completed: bevy::ecs::observer::On<ReadbackComplete>,
                  mut frames: ResMut<Frames>| {
                frames.0.insert(index, completed.data.clone());
            },
        )
        .id();
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline && !app.world().resource::<Frames>().0.contains_key(&index) {
        app.update();
        thread::sleep(Duration::from_millis(5));
    }
    let bytes = app
        .world()
        .resource::<Frames>()
        .0
        .get(&index)
        .cloned()
        .expect("assistant showcase GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

#[allow(clippy::expect_used)]
fn save_png(path: &std::path::Path, padded: &[u8]) {
    let row_stride = (WIDTH as usize * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(WIDTH as usize * HEIGHT as usize * 4);
    for y in 0..HEIGHT as usize {
        pixels.extend_from_slice(&padded[y * row_stride..y * row_stride + WIDTH as usize * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save assistant showcase capture");
}

#[test]
#[ignore = "run explicitly to write the README screenshot and optional 60 fps frames"]
fn capture_assistant_showcase() {
    let (mut app, target) = new_app();
    // Keep the still focused on completed content; the clip introduces the stream.
    let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
    apply(
        &mut showcase.view,
        ConversationChange::RemoveMessage(MessageId(3)),
    );
    app.world_mut().insert_resource(showcase);
    for _ in 0..8 {
        app.update();
    }
    let output =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples");
    std::fs::create_dir_all(&output).expect("create visuals directory");
    save_png(
        &output.join("assistant-showcase.png"),
        &read_frame(&mut app, &target, 0),
    );
    let Some(frames_dir) = std::env::var_os("BBUI_ASSISTANT_CAPTURE_DIR") else {
        return;
    };
    let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
    apply(
        &mut showcase.view,
        ConversationChange::UpsertMessage(AssistantMessage {
            id: MessageId(3),
            role: MessageRole::Assistant,
            status: MessageStatus::Streaming,
            run_id: Some(RunId(1)),
            parent_id: Some(MessageId(2)),
            parts: vec![part(9, PartContent::Text(String::new()))],
        }),
    );
    app.world_mut().insert_resource(showcase);
    let frames_dir = std::path::PathBuf::from(frames_dir);
    std::fs::create_dir_all(&frames_dir).expect("create animation directory");
    let transcript = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "transcript")
            .then_some(entry.id())
    });
    if let Some(transcript) = transcript
        && let Some(mut scroll) = app.world_mut().get_mut::<UiScroll>(transcript)
    {
        scroll.offset[1] = f32::MAX;
    }
    app.update();
    for index in 0..120 {
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f64(1.0 / 60.0),
            ));
        app.update();
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::ZERO,
            ));
        save_png(
            &frames_dir.join(format!("frame-{index:03}.png")),
            &read_frame(&mut app, &target, index + 1),
        );
    }
}

const MOCK_PROMPT: &str = "Can you show how a host streams a reply into BBUI?";
const MOCK_REPLY: &str = "Yes. The host sends ordered updates. BBUI changes only the active message, while the composer and earlier turns keep their state.";

fn mock_change(app: &mut App, change: ConversationChange) {
    let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
    apply(&mut showcase.view, change);
    app.world_mut().insert_resource(showcase);
}

#[test]
#[ignore = "run explicitly to capture a scripted four-second mock conversation"]
fn capture_mock_conversation() {
    let Some(frames_dir) = std::env::var_os("BBUI_ASSISTANT_MOCK_CAPTURE_DIR") else {
        return;
    };
    let frames_dir = std::path::PathBuf::from(frames_dir);
    std::fs::create_dir_all(&frames_dir).expect("create mock animation directory");
    let (mut app, target) = new_app();
    {
        let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
        showcase
            .view
            .apply(ConversationInput::Snapshot(ConversationSnapshot {
                thread_id: ThreadId(2),
                sequence: 0,
                messages: Vec::new(),
            }))
            .unwrap();
        app.world_mut().insert_resource(showcase);
    }
    for _ in 0..8 {
        app.update();
    }
    let mut streamed = 0;
    for index in 0..240 {
        if index < 36 && index % 2 == 0 {
            let count = ((index + 2) as usize * MOCK_PROMPT.len() / 36).min(MOCK_PROMPT.len());
            let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
            showcase.view.draft = MOCK_PROMPT[..count].to_owned();
            let snapshot = showcase.view.snapshot().clone();
            showcase
                .view
                .apply(ConversationInput::Snapshot(snapshot))
                .unwrap();
            app.world_mut().insert_resource(showcase);
        }
        match index {
            40 => {
                let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
                showcase.view.draft.clear();
                handle_action(
                    &mut showcase,
                    ConversationAction::Send {
                        thread_id: ThreadId(2),
                        text: MOCK_PROMPT.into(),
                        attachments: Vec::new(),
                    },
                );
                app.world_mut().insert_resource(showcase);
            }
            51 => mock_change(
                &mut app,
                ConversationChange::UpsertMessage(AssistantMessage {
                    id: MessageId(20),
                    role: MessageRole::Assistant,
                    status: MessageStatus::Streaming,
                    run_id: Some(RunId(20)),
                    parent_id: Some(MessageId(4)),
                    parts: vec![part(20, PartContent::Text(String::new()))],
                }),
            ),
            132 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(20),
                    part: part(
                        21,
                        PartContent::Tool(ToolCall {
                            name: "Read project notes".into(),
                            summary: "May I inspect the local summary?".into(),
                            status: ToolStatus::AwaitingApproval,
                        }),
                    ),
                },
            ),
            165 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(20),
                    part: part(
                        21,
                        PartContent::Tool(ToolCall {
                            name: "Read project notes".into(),
                            summary: "Approved by the host".into(),
                            status: ToolStatus::Complete,
                        }),
                    ),
                },
            ),
            176 => mock_change(
                &mut app,
                ConversationChange::SetStatus {
                    message_id: MessageId(20),
                    run_id: Some(RunId(20)),
                    status: MessageStatus::Complete,
                },
            ),
            177 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(20),
                    part: part(
                        22,
                        PartContent::Mermaid(
                            "flowchart LR\n Host --> Events --> BBUI\n BBUI --> Actions --> Host"
                                .into(),
                        ),
                    ),
                },
            ),
            188 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(20),
                    part: part(
                        23,
                        PartContent::Generated(GeneratedControl {
                            catalog_key: "demo.choice".into(),
                            label: "View mode".into(),
                            value: GeneratedValue::Choice {
                                options: vec!["Compact".into(), "Comfortable".into()],
                                selected: Some(1),
                            },
                        }),
                    ),
                },
            ),
            _ => {}
        }
        if (55..=130).contains(&index) {
            let target = ((index - 54) as usize * MOCK_REPLY.len() / 76).min(MOCK_REPLY.len());
            if target > streamed {
                mock_change(
                    &mut app,
                    ConversationChange::AppendText {
                        message_id: MessageId(20),
                        part_id: PartId(20),
                        text: MOCK_REPLY[streamed..target].into(),
                    },
                );
                streamed = target;
            }
        }
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f64(1.0 / 60.0),
            ));
        app.update();
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::ZERO,
            ));
        save_png(
            &frames_dir.join(format!("frame-{index:03}.png")),
            &read_frame(&mut app, &target, index),
        );
    }
}
