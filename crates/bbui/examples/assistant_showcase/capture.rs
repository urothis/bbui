//! Opt-in GPU captures for the assistant showcase.

use super::*;
use bbui_layout::UiLayoutResult;
use bbui_widgets::{WidgetEvent, WidgetValue};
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

#[test]
#[ignore = "regenerate fixed showcase media outside the runtime startup path"]
#[allow(clippy::expect_used)]
fn export_showcase_media_assets() {
    let output = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/assistant_showcase/assets");
    std::fs::create_dir_all(&output).expect("create assistant media asset directory");
    for (theme, theme_name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        for (kind, source, name) in [
            (RichMediaKind::Mermaid, STREAM_DIAGRAM, "stream"),
            (RichMediaKind::Mermaid, EVENTS_DIAGRAM, "events"),
            (RichMediaKind::DisplayMath, MATH_SOURCE, "math"),
        ] {
            let media = RichMediaCache::render_source(kind, source, theme)
                .expect("render fixed assistant media");
            let stem = format!("{name}-{theme_name}");
            std::fs::write(output.join(format!("{stem}.svg")), media.svg)
                .expect("write assistant SVG");
            image::save_buffer_with_format(
                output.join(format!("{stem}.png")),
                &media.image.pixels,
                media.image.width,
                media.image.height,
                image::ColorType::Rgba8,
                image::ImageFormat::Png,
            )
            .expect("write assistant PNG");
        }
    }
}

#[test]
fn local_conversation_actions_complete_a_second_turn() {
    let mut world = World::new();
    let root = world.spawn_empty().id();
    let mut view = sample_view();
    let mount = ConversationMount::new(root, &mut view, &mut world);
    let mut showcase = Showcase {
        view,
        catalog: GeneratedCatalog::default(),
        media: RichMediaCache::default(),
        mount,
        active_run: None,
        next_message: 4,
        next_part: 10,
        next_run: 2,
        response_text: STREAM.into(),
    };
    let target = world.spawn(UiKey("send".into())).id();
    showcase.view.draft = "A follow-up".into();
    let action = showcase
        .view
        .route_event(
            &world,
            &WidgetEvent::Activated { target },
            &showcase.catalog,
        )
        .unwrap();
    let _ = handle_action(&mut showcase, action, 5.0);
    assert_eq!(
        showcase.view.snapshot().messages.last().unwrap().status,
        MessageStatus::Streaming
    );
    assert_eq!(
        showcase.active_run.as_ref().unwrap().message_id,
        MessageId(5)
    );
    let stop = ConversationAction::Stop {
        thread_id: ThreadId(1),
        run_id: RunId(2),
    };
    let _ = handle_action(&mut showcase, stop, 5.1);
    assert!(showcase.active_run.is_none());
    assert_eq!(
        showcase.view.snapshot().messages.last().unwrap().status,
        MessageStatus::Cancelled
    );
    let _ = handle_action(
        &mut showcase,
        ConversationAction::Retry {
            thread_id: ThreadId(1),
            message_id: MessageId(5),
        },
        6.0,
    );
    assert_eq!(
        showcase.active_run.as_ref().unwrap().message_id,
        MessageId(6)
    );
    assert_eq!(
        showcase.view.snapshot().messages.last().unwrap().parent_id,
        Some(MessageId(4))
    );
}

#[test]
fn generated_child_actions_update_host_owned_tree() {
    let mut world = World::new();
    let root = world.spawn_empty().id();
    let mut view = sample_view();
    let mount = ConversationMount::new(root, &mut view, &mut world);
    let mut catalog = GeneratedCatalog::default();
    catalog.allow("demo.panel", GeneratedKind::Panel);
    catalog.allow("demo.row", GeneratedKind::Row);
    catalog.allow("demo.choice", GeneratedKind::Choice);
    catalog.allow("demo.toggle", GeneratedKind::Toggle);
    catalog.allow("demo.label", GeneratedKind::Label);
    catalog.register("demo.status_tag", DemoStatusComponent);
    let mut showcase = Showcase {
        view,
        catalog,
        media: RichMediaCache::default(),
        mount,
        active_run: None,
        next_message: 4,
        next_part: 10,
        next_run: 2,
        response_text: STREAM.into(),
    };
    let choice = world.spawn(UiKey("g-8-3".into())).id();
    let toggle = world.spawn(UiKey("g-8-4".into())).id();
    for event in [
        WidgetEvent::ValueChanged {
            target: choice,
            before: WidgetValue::Option(Some(1)),
            after: WidgetValue::Option(Some(0)),
        },
        WidgetEvent::ValueChanged {
            target: toggle,
            before: WidgetValue::Bool(false),
            after: WidgetValue::Bool(true),
        },
    ] {
        let action = showcase
            .view
            .route_event(&world, &event, &showcase.catalog)
            .unwrap();
        let _ = handle_action(&mut showcase, action, 0.0);
    }
    let tree = showcase
        .view
        .snapshot()
        .messages
        .iter()
        .flat_map(|message| &message.parts)
        .find_map(|part| match &part.content {
            PartContent::GeneratedTree(tree) => Some(tree),
            _ => None,
        })
        .unwrap();
    assert!(matches!(
        tree.find(3).unwrap().kind,
        GeneratedNodeKind::Choice {
            selected: Some(0),
            ..
        }
    ));
    assert!(matches!(
        tree.find(4).unwrap().kind,
        GeneratedNodeKind::Toggle { value: true, .. }
    ));
}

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
    .add_systems(
        Update,
        drive_view::<Showcase>
            .after(UiSystems::Widgets)
            .before(UiSystems::Render),
    )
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
    for _ in 0..8 {
        app.update();
    }
    let output =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples");
    std::fs::create_dir_all(&output).expect("create visuals directory");
    save_png(
        &output.join("assistant-empty.png"),
        &read_frame(&mut app, &target, 0),
    );
    // Keep the existing response still focused on completed content.
    let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
    showcase
        .view
        .apply(ConversationInput::Snapshot(
            sample_view().snapshot().clone(),
        ))
        .unwrap();
    apply(
        &mut showcase.view,
        ConversationChange::RemoveMessage(MessageId(3)),
    );
    showcase.active_run = None;
    app.world_mut().insert_resource(showcase);
    for _ in 0..8 {
        app.update();
    }
    if let Some(transcript) = find_key(&app, "transcript")
        && let Some(mut scroll) = app.world_mut().get_mut::<UiScroll>(transcript)
    {
        scroll.offset[1] = 0.0;
    }
    app.update();
    save_png(
        &output.join("assistant-showcase.png"),
        &read_frame(&mut app, &target, 1),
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
            parts: vec![part(9, PartContent::Text("".into()))],
        }),
    );
    showcase.active_run = Some(ActiveRun {
        message_id: MessageId(3),
        part_id: PartId(9),
        reasoning_part_id: None,
        reasoning_emitted: 0,
        reasoning_finished: true,
        run_id: RunId(1),
        text: STREAM.into(),
        emitted: 0,
        started_at: app.world().resource::<Time>().elapsed_secs_f64(),
    });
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
        if index == 20 {
            assert!(find_key(&app, "thinking-3").is_some());
            assert!(find_key(&app, "thinking-dot-3-0").is_some());
        }
        if index == 40 {
            assert!(find_key(&app, "thinking-3").is_none());
        }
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
    let sequence = showcase.view.snapshot().sequence.saturating_add(1);
    let thread_id = showcase.view.snapshot().thread_id;
    let result = showcase
        .view
        .apply(ConversationInput::Update(ConversationUpdate {
            thread_id,
            sequence,
            change,
        }));
    assert!(result.is_ok(), "mock update failed: {result:?}");
    app.world_mut().insert_resource(showcase);
}

fn find_key(app: &App, key: &str) -> Option<Entity> {
    app.world()
        .iter_entities()
        .find(|entity| entity.get::<UiKey>().is_some_and(|found| found.0 == key))
        .map(|entity| entity.id())
}

/// Measures the actual Bevy/BBUI update path used by the showcase. Rendering
/// runs on Bevy's render thread, so these are CPU frame times, not GPU latency.
#[test]
#[ignore = "measure assistant showcase frame phases on the offscreen renderer"]
fn benchmark_assistant_frames() {
    let (mut app, _) = new_app();
    for _ in 0..8 {
        app.update();
    }
    let mut samples = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut layout_nodes = [0_usize; 10];
    let mut translated_nodes = [0_usize; 10];
    let mut render_entries = [0_usize; 10];
    let mut frame_counts = [0_usize; 10];
    for frame in 0..240 {
        if frame == 20 {
            let target = find_key(&app, "draft").expect("mounted composer input");
            let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
            showcase.view.draft = MOCK_PROMPT.into();
            app.world_mut().insert_resource(showcase);
            app.world_mut()
                .resource_mut::<WidgetEventQueue>()
                .0
                .push(WidgetEvent::Activated { target });
        }
        if frame == 65 {
            mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(5),
                    part: part(
                        21,
                        PartContent::Tool(ToolCall {
                            name: "Read project notes".into(),
                            summary: "May I inspect the local summary?".into(),
                            status: ToolStatus::AwaitingApproval,
                        }),
                    ),
                },
            );
        }
        if frame == 90 {
            mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(5),
                    part: part(23, PartContent::GeneratedTree(generated_preferences())),
                },
            );
        }
        if frame == 120 {
            let mut showcase = app.world_mut().remove_resource::<Showcase>().unwrap();
            let mut snapshot = showcase.view.snapshot().clone();
            snapshot.messages.splice(
                0..0,
                (0..120).map(|index| AssistantMessage {
                    id: MessageId(1_000 + index),
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: None,
                    parts: vec![part(
                        1_000 + index,
                        PartContent::Text(format!("Earlier conversation turn {index}").into()),
                    )],
                }),
            );
            showcase
                .view
                .apply(ConversationInput::Snapshot(snapshot))
                .expect("history snapshot");
            app.world_mut().insert_resource(showcase);
        }
        if frame == 180 {
            let target = find_key(&app, "load-earlier").expect("history pagination control");
            app.world_mut()
                .resource_mut::<WidgetEventQueue>()
                .0
                .push(WidgetEvent::Activated { target });
        }
        if (150..180).contains(&frame) || frame >= 210 {
            let step = if frame < 180 {
                frame - 150
            } else {
                frame - 210
            };
            if let Some(transcript) = find_key(&app, "transcript")
                && let Some(mut scroll) = app.world_mut().get_mut::<UiScroll>(transcript)
            {
                scroll.offset[1] = step as f32 * 70.0;
            }
        }
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f64(1.0 / 60.0),
            ));
        let started = Instant::now();
        app.update();
        let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
        let phase = match frame {
            0..20 => 0,
            20..65 => 1,
            65..90 => 2,
            90..120 => 3,
            120 => 4,
            121..150 => 5,
            150..180 => 6,
            180 => 7,
            181..210 => 8,
            _ => 9,
        };
        samples[phase].push(elapsed);
        let layout = app.world().resource::<bbui_layout::UiLayoutStats>();
        layout_nodes[phase] += layout.nodes_processed;
        translated_nodes[phase] += layout.scroll_translated_nodes;
        render_entries[phase] += app
            .world()
            .resource::<bbui_render::RenderSyncStats>()
            .updated_render_entries;
        frame_counts[phase] += 1;
    }
    assert!(find_key(&app, "part-21").is_some(), "tool was not mounted");
    assert!(
        find_key(&app, "part-23").is_some(),
        "generated UI was not mounted"
    );
    for (phase, (name, mut values)) in [
        "empty",
        "send-and-stream",
        "tool",
        "generated-ui",
        "history-mount",
        "history-idle",
        "history-scroll",
        "expanded-history-mount",
        "expanded-history-idle",
        "expanded-history-scroll",
    ]
    .into_iter()
    .zip(samples)
    .enumerate()
    {
        values.sort_by(f64::total_cmp);
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        eprintln!(
            "assistant {name}: mean={mean:.3}ms p95={:.3}ms max={:.3}ms n={} layout_nodes/frame={:.1} translated_nodes/frame={:.1} render_entries/frame={:.1}",
            values[values.len() * 95 / 100],
            values[values.len() - 1],
            values.len(),
            layout_nodes[phase] as f64 / frame_counts[phase] as f64,
            translated_nodes[phase] as f64 / frame_counts[phase] as f64,
            render_entries[phase] as f64 / frame_counts[phase] as f64,
        );
    }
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
        showcase.active_run = None;
        showcase.response_text = MOCK_REPLY.into();
        app.world_mut().insert_resource(showcase);
    }
    for _ in 0..8 {
        app.update();
    }
    let mut centered_top = None;
    let mut dock_samples = Vec::new();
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
                let target = find_key(&app, "draft").expect("mounted composer input");
                app.world_mut()
                    .resource_mut::<WidgetEventQueue>()
                    .0
                    .push(WidgetEvent::Activated { target });
            }
            132 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(5),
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
            165 => {
                let target = find_key(&app, "approve-21").expect("mounted approval control");
                app.world_mut()
                    .resource_mut::<WidgetEventQueue>()
                    .0
                    .push(WidgetEvent::Activated { target });
            }
            177 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(5),
                    part: part(22, PartContent::Mermaid(EVENTS_DIAGRAM.into())),
                },
            ),
            188 => mock_change(
                &mut app,
                ConversationChange::UpsertPart {
                    message_id: MessageId(5),
                    part: part(23, PartContent::GeneratedTree(generated_preferences())),
                },
            ),
            _ => {}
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
        if index == 39 || (40..=62).contains(&index) {
            let composer = find_key(&app, "composer").expect("mounted composer");
            let top = app
                .world()
                .get::<UiLayoutResult>(composer)
                .expect("composer layout")
                .rect
                .y;
            if index == 39 {
                assert!(top < HEIGHT as f32 * 0.7, "empty composer is not centered");
                centered_top = Some(top);
            } else {
                dock_samples.push(top);
                if index == 62 {
                    let largest_step = dock_samples
                        .windows(2)
                        .map(|positions| positions[1] - positions[0])
                        .fold(0.0_f32, f32::max);
                    assert!(
                        (dock_samples[0] - centered_top.unwrap()).abs() <= 2.0
                            && dock_samples
                                .windows(2)
                                .all(|positions| positions[1] >= positions[0] - 1.0)
                            && largest_step < 55.0
                            && top > HEIGHT as f32 * 0.75
                            && top < HEIGHT as f32 - 100.0,
                        "composer did not smoothly dock (largest step {largest_step}): {dock_samples:?}"
                    );
                }
            }
        }
        if index == 178 {
            let showcase = app.world().resource::<Showcase>();
            assert_eq!(
                showcase
                    .view
                    .snapshot()
                    .messages
                    .iter()
                    .find(|message| message.id == MessageId(5))
                    .map(|message| message.status),
                Some(MessageStatus::Streaming)
            );
            let diagram = find_key(&app, "part-22").expect("mounted diagram part");
            assert!(
                app.world()
                    .get::<bbui_widgets::declarative::WidgetImage>(diagram)
                    .is_some(),
                "diagram did not render during stream"
            );
        }
        if index == 55 {
            assert!(
                find_key(&app, "thinking-5").is_some(),
                "missing thinking indicator"
            );
            assert!(find_key(&app, "thinking-dot-5-0").is_some());
        }
        if index == 80 {
            assert!(
                find_key(&app, "thinking-5").is_none(),
                "thinking indicator survived first content"
            );
        }
        save_png(
            &frames_dir.join(format!("frame-{index:03}.png")),
            &read_frame(&mut app, &target, index),
        );
    }
}
