use bbui_widgets::assistant::{
    ConversationChange, ConversationInbox, ConversationInput, ConversationMount,
    ConversationSnapshot, ConversationUpdate, ConversationView, GeneratedCatalog, Message,
    MessageId, MessagePart, MessageRole, MessageStatus, PartContent, PartId, ThreadId,
};
use bbui_widgets::assistant_media::{RichMediaCache, RichMediaKind};
use bevy::ecs::world::World;
use criterion::Criterion;
use std::hint::black_box;

fn long_history() -> ConversationSnapshot {
    ConversationSnapshot {
        thread_id: ThreadId(1),
        sequence: 0,
        messages: (0..10_000)
            .map(|index| Message {
                id: MessageId(index),
                role: MessageRole::Assistant,
                status: if index == 9_999 {
                    MessageStatus::Streaming
                } else {
                    MessageStatus::Complete
                },
                run_id: (index == 9_999).then_some(bbui_widgets::assistant::RunId(1)),
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(index),
                    content: PartContent::Text("History".into()),
                }],
            })
            .collect(),
    }
}

pub fn bench(c: &mut Criterion) {
    let snapshot = long_history();
    c.bench_function("assistant/idle_inbox_10k_messages", |b| {
        let mut view = ConversationView::new(snapshot.clone());
        let mut inbox = ConversationInbox::new(4096);
        b.iter(|| black_box(inbox.drain_into(&mut view)));
    });
    c.bench_function("assistant/100_deltas_10k_messages", |b| {
        let mut view = ConversationView::new(snapshot.clone());
        let mut sequence = 0;
        b.iter(|| {
            for _ in 0..100 {
                sequence += 1;
                let _ = view.apply(ConversationInput::Update(ConversationUpdate {
                    thread_id: ThreadId(1),
                    sequence,
                    change: ConversationChange::AppendText {
                        message_id: MessageId(9999),
                        part_id: PartId(9999),
                        run_id: bbui_widgets::assistant::RunId(1),
                        text: "x".into(),
                    },
                }));
            }
            sequence += 1;
            let _ = view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence,
                change: ConversationChange::UpsertPart {
                    message_id: MessageId(9999),
                    part: MessagePart {
                        id: PartId(9999),
                        content: PartContent::Text(String::new().into()),
                    },
                },
            }));
            black_box(view.revision)
        });
    });
    c.bench_function("assistant/100_deltas_and_reconcile_10k_messages", |b| {
        let mut world = World::new();
        let mut view = ConversationView::new(snapshot.clone());
        let catalog = GeneratedCatalog::default();
        let mut media = RichMediaCache::default();
        let Ok(root) = view.widget_tree(&catalog).spawn(&mut world, None) else {
            return;
        };
        let mut mount = ConversationMount::new(root, &mut view, &mut world);
        let mut sequence = 0;
        b.iter(|| {
            for _ in 0..100 {
                sequence += 1;
                let _ = view.apply(ConversationInput::Update(ConversationUpdate {
                    thread_id: ThreadId(1),
                    sequence,
                    change: ConversationChange::AppendText {
                        message_id: MessageId(9999),
                        part_id: PartId(9999),
                        run_id: bbui_widgets::assistant::RunId(1),
                        text: "x".into(),
                    },
                }));
            }
            let _ = black_box(mount.sync(&mut view, &catalog, &mut media, &mut world));
            sequence += 1;
            let _ = view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence,
                change: ConversationChange::UpsertPart {
                    message_id: MessageId(9999),
                    part: MessagePart {
                        id: PartId(9999),
                        content: PartContent::Text("History".into()),
                    },
                },
            }));
            let _ = black_box(mount.sync(&mut view, &catalog, &mut media, &mut world));
        });
    });
    c.bench_function("assistant/100_stream_frames_8k_answer_10k_history", |b| {
        let mut history = snapshot.clone();
        let Some(last) = history.messages.last_mut() else {
            return;
        };
        last.parts[0].content = PartContent::Text("x".repeat(8_192).into());
        let mut world = World::new();
        let mut view = ConversationView::new(history);
        let catalog = GeneratedCatalog::default();
        let mut media = RichMediaCache::default();
        let Ok(root) = view.widget_tree(&catalog).spawn(&mut world, None) else {
            return;
        };
        let mut mount = ConversationMount::new(root, &mut view, &mut world);
        let mut sequence = 0;
        b.iter(|| {
            for _ in 0..100 {
                sequence += 1;
                assert!(
                    view.apply(ConversationInput::Update(ConversationUpdate {
                        thread_id: ThreadId(1),
                        sequence,
                        change: ConversationChange::AppendText {
                            message_id: MessageId(9999),
                            part_id: PartId(9999),
                            run_id: bbui_widgets::assistant::RunId(1),
                            text: "x".into(),
                        },
                    }))
                    .is_ok()
                );
                assert!(black_box(mount.sync(&mut view, &catalog, &mut media, &mut world)).is_ok());
            }
            sequence += 1;
            assert!(
                view.apply(ConversationInput::Update(ConversationUpdate {
                    thread_id: ThreadId(1),
                    sequence,
                    change: ConversationChange::UpsertPart {
                        message_id: MessageId(9999),
                        part: MessagePart {
                            id: PartId(9999),
                            content: PartContent::Text("x".repeat(8_192).into()),
                        },
                    },
                }))
                .is_ok()
            );
            assert!(black_box(mount.sync(&mut view, &catalog, &mut media, &mut world)).is_ok());
        });
    });

    for count in [1_000, 10_000] {
        let history = ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: snapshot.messages[..count].to_vec(),
        };
        let id = MessageId((count - 1) as u64);
        let part_id = PartId((count - 1) as u64);
        let part_name = format!("assistant/upsert_part_{count}_messages");
        c.bench_function(&part_name, |b| {
            let mut view = ConversationView::new(history.clone());
            let mut sequence = 0;
            b.iter(|| {
                sequence += 1;
                black_box(view.apply(ConversationInput::Update(ConversationUpdate {
                    thread_id: ThreadId(1),
                    sequence,
                    change: ConversationChange::UpsertPart {
                        message_id: id,
                        part: MessagePart {
                            id: part_id,
                            content: PartContent::Text("Updated".into()),
                        },
                    },
                })))
            });
        });
        let message_name = format!("assistant/upsert_message_{count}_messages");
        c.bench_function(&message_name, |b| {
            let mut view = ConversationView::new(history.clone());
            let mut sequence = 0;
            b.iter(|| {
                sequence += 1;
                black_box(view.apply(ConversationInput::Update(ConversationUpdate {
                    thread_id: ThreadId(1),
                    sequence,
                    change: ConversationChange::UpsertMessage(Message {
                        id,
                        role: MessageRole::Assistant,
                        status: MessageStatus::Complete,
                        run_id: None,
                        parent_id: None,
                        parts: vec![MessagePart {
                            id: part_id,
                            content: PartContent::Text("Updated".into()),
                        }],
                    }),
                })))
            });
        });
        let tree_name = format!("assistant/build_tree_{count}_messages");
        c.bench_function(&tree_name, |b| {
            let view = ConversationView::new(history.clone());
            let catalog = GeneratedCatalog::default();
            b.iter(|| black_box(view.widget_tree(&catalog)));
        });
    }
    c.bench_function("assistant/completed_styled_markdown_5k_words_mount", |b| {
        let source = format!(
            "{}**important** {}",
            "word ".repeat(2_500),
            "word ".repeat(2_500)
        );
        let view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(1),
                    content: PartContent::Text(source.into()),
                }],
            }],
        });
        let catalog = GeneratedCatalog::default();
        b.iter(|| {
            let mut world = World::new();
            black_box(view.widget_tree(&catalog).spawn(&mut world, None))
        });
    });
    c.bench_function("assistant/fixed_diagram_png_decode", |b| {
        let png = include_bytes!("../../examples/assistant_showcase/assets/stream-dark.png");
        b.iter(|| black_box(bbui_media::decode_image(black_box(png))));
    });
    c.bench_function("assistant/mermaid_cold_render", |b| {
        let mut cache = RichMediaCache::default();
        assert!(
            cache
                .render(RichMediaKind::Mermaid, "flowchart LR\n A0 --> B")
                .is_ok()
        );
        let mut index = 0;
        b.iter(|| {
            index += 1;
            let source = format!("flowchart LR\n A{index} --> B");
            black_box(cache.render(RichMediaKind::Mermaid, &source).is_ok())
        });
    });
}
