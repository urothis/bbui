//! Host-owned assistant conversations presented with BBUI widgets.
//!
//! The host remains the source of truth. `ConversationView` holds one bounded,
//! replaceable projection of a thread so streaming updates can be reconciled
//! once per frame without rebuilding the UI for every token.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::assistant_media::{RichMediaCache, RichMediaKind};
use crate::{EmptyState, WidgetEvent, WidgetNode, WidgetTree, WidgetTreeError, WidgetValue};
use bbui_core::{UiChildren, UiKey};
use bbui_layout::{UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLayoutResult, UiLength, UiScroll};
use bbui_style::{ThemeColorToken, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy_ecs::world::World;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

macro_rules! id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub struct $name(pub u64);
    };
}

/// Retains mounted message entities so a token burst reconciles only the
/// affected message subtree. Adding or removing a message reconciles the
/// transcript once and refreshes this index.
#[derive(Debug)]
pub struct ConversationMount {
    pub root: bevy_ecs::entity::Entity,
    message_entities: HashMap<MessageId, bevy_ecs::entity::Entity>,
    transcript: Option<bevy_ecs::entity::Entity>,
    revision: u64,
}

impl ConversationMount {
    pub fn new(root: bevy_ecs::entity::Entity, view: &mut ConversationView, world: &World) -> Self {
        let mut mount = Self {
            root,
            message_entities: HashMap::new(),
            transcript: None,
            revision: view.revision,
        };
        mount.rebuild_index(&view.snapshot, world);
        view.dirty_messages.clear();
        view.structure_dirty = false;
        mount
    }

    pub fn sync(
        &mut self,
        view: &mut ConversationView,
        catalog: &GeneratedCatalog,
        cache: &mut RichMediaCache,
        world: &mut World,
    ) -> Result<bool, WidgetTreeError> {
        if self.revision == view.revision {
            return Ok(false);
        }
        let should_follow = view.follow_output
            && self.transcript.is_some_and(|transcript| {
                let offset = world
                    .get::<UiScroll>(transcript)
                    .map_or(0.0, |scroll| scroll.offset[1]);
                let maximum = world
                    .get::<UiLayoutResult>(transcript)
                    .map_or(0.0, |layout| {
                        (layout.content_size[1] - layout.rect.height).max(0.0)
                    });
                offset >= maximum - 4.0
            });
        if view.structure_dirty {
            let tree = view.widget_tree_with_media(catalog, cache, world);
            self.root = tree.reconcile(world, self.root)?;
            self.rebuild_index(&view.snapshot, world);
        } else {
            for id in &view.dirty_messages {
                let Some(entity) = self.message_entities.get(id).copied() else {
                    continue;
                };
                let Some(message) = view.message(*id) else {
                    continue;
                };
                let tree = WidgetTree::new(message_node_with_media(message, catalog, cache, world));
                tree.reconcile(world, entity)?;
            }
        }
        if should_follow
            && let Some(transcript) = self.transcript
            && let Some(mut scroll) = world.get_mut::<UiScroll>(transcript)
        {
            scroll.offset[1] = f32::MAX;
        }
        self.revision = view.revision;
        view.dirty_messages.clear();
        view.structure_dirty = false;
        Ok(true)
    }

    fn rebuild_index(&mut self, snapshot: &ConversationSnapshot, world: &World) {
        self.message_entities.clear();
        let transcript = world.get::<UiChildren>(self.root).and_then(|children| {
            children.0.iter().copied().find(|entity| {
                world
                    .get::<UiKey>(*entity)
                    .is_some_and(|key| key.0 == "transcript")
            })
        });
        self.transcript = transcript;
        let Some(transcript) = transcript else {
            return;
        };
        let Some(children) = world.get::<UiChildren>(transcript) else {
            return;
        };
        for (message, entity) in snapshot.messages.iter().zip(&children.0) {
            self.message_entities.insert(message.id, *entity);
        }
    }
}

id!(ThreadId);
id!(MessageId);
id!(PartId);
id!(RunId);
id!(AttachmentId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageRole {
    User,
    Assistant,
    System,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageStatus {
    Complete,
    Streaming,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Citation {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToolStatus {
    Pending,
    AwaitingApproval,
    Running,
    Complete,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    pub summary: String,
    pub status: ToolStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AttachmentStatus {
    Pending,
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: AttachmentId,
    pub name: String,
    pub media_type: String,
    pub status: AttachmentStatus,
}

/// A generated control must name a component registered by the host.
/// Payloads are data, never executable UI code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneratedControl {
    pub catalog_key: String,
    pub label: String,
    pub value: GeneratedValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GeneratedValue {
    Action,
    Choice {
        options: Vec<String>,
        selected: Option<usize>,
    },
    Toggle(bool),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PartContent {
    Text(String),
    Reasoning(String),
    Code { language: String, source: String },
    Math { source: String, display: bool },
    Mermaid(String),
    Tool(ToolCall),
    Source(Citation),
    Attachment(Attachment),
    Generated(GeneratedControl),
}

impl PartContent {
    fn append_text(&mut self, text: &str) -> bool {
        match self {
            Self::Text(value) | Self::Reasoning(value) => {
                value.push_str(text);
                true
            }
            Self::Code { source, .. } | Self::Math { source, .. } | Self::Mermaid(source) => {
                source.push_str(text);
                true
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessagePart {
    pub id: PartId,
    pub content: PartContent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: MessageId,
    pub role: MessageRole,
    pub status: MessageStatus,
    pub run_id: Option<RunId>,
    pub parent_id: Option<MessageId>,
    pub parts: Vec<MessagePart>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationSnapshot {
    pub thread_id: ThreadId,
    pub sequence: u64,
    pub messages: Vec<Message>,
}

impl ConversationSnapshot {
    /// Serializes the host's current snapshot without choosing a storage backend.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConversationChange {
    UpsertMessage(Message),
    UpsertPart {
        message_id: MessageId,
        part: MessagePart,
    },
    AppendText {
        message_id: MessageId,
        part_id: PartId,
        text: String,
    },
    SetStatus {
        message_id: MessageId,
        run_id: Option<RunId>,
        status: MessageStatus,
    },
    RemoveMessage(MessageId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversationUpdate {
    pub thread_id: ThreadId,
    pub sequence: u64,
    pub change: ConversationChange,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConversationInput {
    Snapshot(ConversationSnapshot),
    Update(ConversationUpdate),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamError {
    Full,
    NeedsSnapshot,
    InvalidTarget,
}

/// A bounded handoff from the host to the UI. `drain` is intended to run once
/// before layout; the caller renders only if the projection changed.
#[derive(Debug)]
pub struct ConversationInbox {
    entries: VecDeque<ConversationInput>,
    capacity: usize,
    needs_snapshot: bool,
}

impl ConversationInbox {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity: capacity.max(1),
            needs_snapshot: false,
        }
    }

    pub fn push(&mut self, input: ConversationInput) -> Result<(), StreamError> {
        if matches!(input, ConversationInput::Snapshot(_)) {
            self.needs_snapshot = false;
            self.entries.clear();
            self.entries.push_back(input);
            return Ok(());
        }
        if self.entries.len() == self.capacity {
            self.entries.clear();
            self.needs_snapshot = true;
            return Err(StreamError::Full);
        }
        if self.needs_snapshot && !matches!(input, ConversationInput::Snapshot(_)) {
            return Err(StreamError::NeedsSnapshot);
        }
        self.entries.push_back(input);
        Ok(())
    }

    pub fn drain_into(&mut self, view: &mut ConversationView) -> Result<bool, StreamError> {
        if self.needs_snapshot {
            return Err(StreamError::NeedsSnapshot);
        }
        let mut changed = false;
        for input in self.entries.drain(..) {
            match view.apply(input) {
                Ok(applied) => changed |= applied,
                Err(error) => {
                    self.needs_snapshot = true;
                    return Err(error);
                }
            }
        }
        Ok(changed)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConversationAction {
    Send {
        thread_id: ThreadId,
        text: String,
        attachments: Vec<AttachmentId>,
    },
    Stop {
        thread_id: ThreadId,
        run_id: RunId,
    },
    Retry {
        thread_id: ThreadId,
        message_id: MessageId,
    },
    Edit {
        thread_id: ThreadId,
        message_id: MessageId,
        text: String,
    },
    SelectBranch {
        thread_id: ThreadId,
        message_id: MessageId,
    },
    ApproveTool {
        thread_id: ThreadId,
        message_id: MessageId,
        part_id: PartId,
        approved: bool,
    },
    RemoveAttachment {
        thread_id: ThreadId,
        attachment_id: AttachmentId,
    },
    Generated {
        thread_id: ThreadId,
        message_id: MessageId,
        part_id: PartId,
        value: GeneratedValue,
    },
    Copy {
        thread_id: ThreadId,
        message_id: MessageId,
    },
}

#[derive(Debug, Default)]
pub struct GeneratedCatalog {
    kinds: HashMap<String, GeneratedKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedKind {
    Action,
    Choice,
    Toggle,
    Text,
}

impl GeneratedCatalog {
    pub fn allow(&mut self, key: impl Into<String>, kind: GeneratedKind) {
        self.kinds.insert(key.into(), kind);
    }
    pub fn accepts(&self, control: &GeneratedControl) -> bool {
        matches!(
            (self.kinds.get(&control.catalog_key), &control.value),
            (Some(GeneratedKind::Action), GeneratedValue::Action)
                | (Some(GeneratedKind::Choice), GeneratedValue::Choice { .. })
                | (Some(GeneratedKind::Toggle), GeneratedValue::Toggle(_))
                | (Some(GeneratedKind::Text), GeneratedValue::Text(_))
        )
    }
}

#[derive(Debug, Clone)]
pub struct ConversationView {
    snapshot: ConversationSnapshot,
    pub draft: String,
    pub follow_output: bool,
    pub revision: u64,
    needs_snapshot: bool,
    message_index: HashMap<MessageId, usize>,
    dirty_messages: HashSet<MessageId>,
    structure_dirty: bool,
}

impl ConversationView {
    pub fn snapshot(&self) -> &ConversationSnapshot {
        &self.snapshot
    }

    pub fn new(snapshot: ConversationSnapshot) -> Self {
        let message_index = snapshot
            .messages
            .iter()
            .enumerate()
            .map(|(index, message)| (message.id, index))
            .collect();
        Self {
            snapshot,
            draft: String::new(),
            follow_output: true,
            revision: 0,
            needs_snapshot: false,
            message_index,
            dirty_messages: HashSet::new(),
            structure_dirty: true,
        }
    }

    pub fn needs_snapshot(&self) -> bool {
        self.needs_snapshot
    }

    pub fn apply(&mut self, input: ConversationInput) -> Result<bool, StreamError> {
        match input {
            ConversationInput::Snapshot(snapshot) => {
                if snapshot.thread_id != self.snapshot.thread_id {
                    self.draft.clear();
                }
                self.snapshot = snapshot;
                self.rebuild_message_index();
                self.needs_snapshot = false;
                self.dirty_messages.clear();
                self.structure_dirty = true;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
            ConversationInput::Update(update) => {
                if self.needs_snapshot {
                    return Err(StreamError::NeedsSnapshot);
                }
                if update.thread_id != self.snapshot.thread_id {
                    return Ok(false);
                }
                if update.sequence <= self.snapshot.sequence {
                    return Ok(false);
                }
                if update.sequence != self.snapshot.sequence.saturating_add(1) {
                    self.needs_snapshot = true;
                    return Err(StreamError::NeedsSnapshot);
                }
                if let Err(error) = self.apply_change(update.change) {
                    self.needs_snapshot = true;
                    return Err(error);
                }
                self.snapshot.sequence = update.sequence;
                self.revision = self.revision.wrapping_add(1);
                Ok(true)
            }
        }
    }

    fn apply_change(&mut self, change: ConversationChange) -> Result<(), StreamError> {
        match change {
            ConversationChange::UpsertMessage(message) => {
                let id = message.id;
                if let Some(index) = self.message_index.get(&id).copied() {
                    self.snapshot.messages[index] = message;
                } else {
                    let index = self.snapshot.messages.len();
                    self.snapshot.messages.push(message);
                    self.message_index.insert(id, index);
                    self.structure_dirty = true;
                }
                self.dirty_messages.insert(id);
            }
            ConversationChange::UpsertPart { message_id, part } => {
                let message = self.message_mut(message_id)?;
                if let Some(existing) = message.parts.iter_mut().find(|p| p.id == part.id) {
                    *existing = part;
                } else {
                    message.parts.push(part);
                }
                self.dirty_messages.insert(message_id);
            }
            ConversationChange::AppendText {
                message_id,
                part_id,
                text,
            } => {
                let part = self
                    .message_mut(message_id)?
                    .parts
                    .iter_mut()
                    .find(|p| p.id == part_id)
                    .ok_or(StreamError::InvalidTarget)?;
                if !part.content.append_text(&text) {
                    return Err(StreamError::InvalidTarget);
                }
                self.dirty_messages.insert(message_id);
            }
            ConversationChange::SetStatus {
                message_id,
                run_id,
                status,
            } => {
                let message = self.message_mut(message_id)?;
                if run_id.is_some() && message.run_id != run_id {
                    return Err(StreamError::InvalidTarget);
                }
                message.status = status;
                self.dirty_messages.insert(message_id);
                self.structure_dirty = true;
            }
            ConversationChange::RemoveMessage(id) => {
                self.snapshot.messages.retain(|message| message.id != id);
                self.rebuild_message_index();
                self.structure_dirty = true;
            }
        }
        Ok(())
    }

    fn message_mut(&mut self, id: MessageId) -> Result<&mut Message, StreamError> {
        let index = self
            .message_index
            .get(&id)
            .copied()
            .ok_or(StreamError::InvalidTarget)?;
        self.snapshot
            .messages
            .get_mut(index)
            .ok_or(StreamError::InvalidTarget)
    }

    fn message(&self, id: MessageId) -> Option<&Message> {
        self.message_index
            .get(&id)
            .and_then(|index| self.snapshot.messages.get(*index))
    }

    fn rebuild_message_index(&mut self) {
        self.message_index = self
            .snapshot
            .messages
            .iter()
            .enumerate()
            .map(|(index, message)| (message.id, index))
            .collect();
    }

    /// Build a keyed BBUI tree. The host should reconcile only when `revision`
    /// changes; keyed descendants preserve focus and scroll state.
    pub fn widget_tree(&self, catalog: &GeneratedCatalog) -> WidgetTree {
        let running = self
            .snapshot
            .messages
            .iter()
            .rev()
            .find(|message| message.status == MessageStatus::Streaming && message.run_id.is_some())
            .map(|message| message.id);
        let messages = self
            .snapshot
            .messages
            .iter()
            .map(|message| message_node(message, catalog));
        WidgetTree::new(thread_node(messages, &self.draft, running))
    }

    /// Like `widget_tree`, but registers completed math and Mermaid renders as
    /// BBUI images. The cache must be retained between reconciliations.
    pub fn widget_tree_with_media(
        &self,
        catalog: &GeneratedCatalog,
        cache: &mut RichMediaCache,
        world: &mut World,
    ) -> WidgetTree {
        let running = self
            .snapshot
            .messages
            .iter()
            .rev()
            .find(|message| message.status == MessageStatus::Streaming && message.run_id.is_some())
            .map(|message| message.id);
        let messages = self
            .snapshot
            .messages
            .iter()
            .map(|message| message_node_with_media(message, catalog, cache, world));
        WidgetTree::new(thread_node(messages, &self.draft, running))
    }

    /// Translate events from the mounted tree into host actions. Other widget
    /// events pass through untouched for the application's normal handlers.
    pub fn route_event(
        &mut self,
        world: &World,
        event: &WidgetEvent,
    ) -> Option<ConversationAction> {
        let target = match event {
            WidgetEvent::Activated { target }
            | WidgetEvent::ValueChanged { target, .. }
            | WidgetEvent::TextChanged { target, .. } => *target,
            _ => return None,
        };
        let key = &world.get::<UiKey>(target)?.0;
        let thread_id = self.snapshot.thread_id;
        match (key.as_str(), event) {
            ("draft", WidgetEvent::TextChanged { text, .. }) => {
                self.draft = text.clone();
                None
            }
            ("send", WidgetEvent::Activated { .. }) if !self.draft.trim().is_empty() => {
                let text = std::mem::take(&mut self.draft);
                self.structure_dirty = true;
                self.revision = self.revision.wrapping_add(1);
                Some(ConversationAction::Send {
                    thread_id,
                    text,
                    attachments: Vec::new(),
                })
            }
            _ => {
                let (verb, id) = key.split_once('-')?;
                let id = id.parse::<u64>().ok()?;
                match (verb, event) {
                    ("part", WidgetEvent::Activated { .. }) => {
                        let (message_id, part) = self.generated_part(PartId(id))?;
                        matches!(part.value, GeneratedValue::Action).then_some(
                            ConversationAction::Generated {
                                thread_id,
                                message_id,
                                part_id: PartId(id),
                                value: GeneratedValue::Action,
                            },
                        )
                    }
                    ("part", WidgetEvent::ValueChanged { after, .. }) => {
                        let (message_id, part) = self.generated_part(PartId(id))?;
                        let value = match (&part.value, after) {
                            (GeneratedValue::Toggle(_), WidgetValue::Bool(value)) => {
                                GeneratedValue::Toggle(*value)
                            }
                            (
                                GeneratedValue::Choice { options, .. },
                                WidgetValue::Option(selected),
                            ) => GeneratedValue::Choice {
                                options: options.clone(),
                                selected: *selected,
                            },
                            _ => return None,
                        };
                        Some(ConversationAction::Generated {
                            thread_id,
                            message_id,
                            part_id: PartId(id),
                            value,
                        })
                    }
                    ("part", WidgetEvent::TextChanged { text, .. }) => {
                        let (message_id, part) = self.generated_part(PartId(id))?;
                        matches!(part.value, GeneratedValue::Text(_)).then(|| {
                            ConversationAction::Generated {
                                thread_id,
                                message_id,
                                part_id: PartId(id),
                                value: GeneratedValue::Text(text.clone()),
                            }
                        })
                    }
                    ("approve" | "reject", WidgetEvent::Activated { .. }) => {
                        let message_id = self
                            .snapshot
                            .messages
                            .iter()
                            .find(|message| message.parts.iter().any(|part| part.id == PartId(id)))?
                            .id;
                        Some(ConversationAction::ApproveTool {
                            thread_id,
                            message_id,
                            part_id: PartId(id),
                            approved: verb == "approve",
                        })
                    }
                    ("remove", WidgetEvent::Activated { .. }) => {
                        Some(ConversationAction::RemoveAttachment {
                            thread_id,
                            attachment_id: AttachmentId(id),
                        })
                    }
                    ("retry", WidgetEvent::Activated { .. }) => Some(ConversationAction::Retry {
                        thread_id,
                        message_id: MessageId(id),
                    }),
                    ("copy", WidgetEvent::Activated { .. }) => Some(ConversationAction::Copy {
                        thread_id,
                        message_id: MessageId(id),
                    }),
                    ("branch", WidgetEvent::Activated { .. }) => {
                        Some(ConversationAction::SelectBranch {
                            thread_id,
                            message_id: MessageId(id),
                        })
                    }
                    ("stop", WidgetEvent::Activated { .. }) => {
                        let run_id = self
                            .snapshot
                            .messages
                            .iter()
                            .find(|m| m.id == MessageId(id))?
                            .run_id?;
                        Some(ConversationAction::Stop { thread_id, run_id })
                    }
                    _ => None,
                }
            }
        }
    }

    fn generated_part(&self, id: PartId) -> Option<(MessageId, &GeneratedControl)> {
        self.snapshot.messages.iter().find_map(|message| {
            message.parts.iter().find_map(|part| match &part.content {
                PartContent::Generated(control) if part.id == id => Some((message.id, control)),
                _ => None,
            })
        })
    }
}

fn thread_node(
    messages: impl IntoIterator<Item = WidgetNode>,
    draft: &str,
    running: Option<MessageId>,
) -> WidgetNode {
    let messages: Vec<_> = messages.into_iter().collect();
    let transcript_children = if messages.is_empty() {
        let mut centered = UiLayoutNode::column(0.0);
        centered.align_items = UiAlign::Center;
        centered.justify_content = UiJustify::Center;
        vec![
            WidgetNode::column([EmptyState::new(
                "Start a conversation",
                "Ask a question to see BBUI stream an assistant reply.",
            )
            .id("assistant-start")
            .view()
            .with_width(UiLength::Px(500.0))])
            .with_role("assistant-empty-state")
            .with_width(UiLength::Px(800.0))
            .with_height(UiLength::Px(450.0))
            .with_layout(centered),
        ]
    } else {
        messages
    };
    let mut title_style = UiInlineStyle::default();
    title_style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(19.0));
    let mut meta_style = UiInlineStyle::default();
    meta_style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
    meta_style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(11.0));
    let mut viewport_layout = UiLayoutNode::column(18.0);
    viewport_layout.align_items = UiAlign::Center;
    let mut composer_row = UiLayoutNode::row(0.0);
    composer_row.justify_content = UiJustify::Center;
    let mut toolbar_layout = UiLayoutNode::row(8.0);
    toolbar_layout.align_items = UiAlign::Center;
    let primary_action = if let Some(message_id) = running {
        WidgetNode::button("Stop").with_key(format!("stop-{}", message_id.0))
    } else {
        WidgetNode::button("Send").with_key("send")
    };
    WidgetNode::column([
        WidgetNode::row([
            WidgetNode::label("BBUI Assistant")
                .with_style(title_style)
                .with_width(UiLength::Fill(1.0)),
            WidgetNode::label("LOCAL DEMO").with_style(meta_style),
        ])
        .with_key("assistant-header")
        .with_height(UiLength::Px(38.0))
        .with_width(UiLength::Fill(1.0)),
        WidgetNode::scroll(transcript_children)
            .with_key("transcript")
            .with_role("assistant-transcript")
            .with_layout(viewport_layout)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Fill(1.0)),
        WidgetNode::row([WidgetNode::column([
            WidgetNode::text_area("", draft)
                .with_key("draft")
                .with_role("assistant-composer-input")
                .with_accessible_name("Ask anything")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(52.0)),
            WidgetNode::row([
                WidgetNode::button("+ Attach")
                    .with_key("attachment-placeholder")
                    .with_enabled(false)
                    .with_width(UiLength::Px(92.0))
                    .with_height(UiLength::Px(30.0)),
                WidgetNode::label(" ").with_width(UiLength::Fill(1.0)),
                WidgetNode::button("Voice")
                    .with_key("voice-placeholder")
                    .with_role("assistant-voice-placeholder")
                    .with_enabled(false)
                    .with_width(UiLength::Px(68.0))
                    .with_height(UiLength::Px(30.0)),
                primary_action
                    .with_width(UiLength::Px(68.0))
                    .with_height(UiLength::Px(30.0)),
            ])
            .with_layout(toolbar_layout)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Px(32.0)),
        ])
        .with_key("composer")
        .with_role("assistant-composer")
        .with_width(UiLength::Px(800.0))
        .with_height(UiLength::Px(112.0))
        .with_padding(UiEdges::all(12.0))
        .with_gap(4.0)])
        .with_layout(composer_row)
        .with_height(UiLength::Px(116.0))
        .with_width(UiLength::Fill(1.0)),
    ])
    .with_key("assistant-thread")
    .with_gap(12.0)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Fill(1.0))
}

fn message_node(message: &Message, catalog: &GeneratedCatalog) -> WidgetNode {
    let is_user = message.role == MessageRole::User;
    let role = match message.role {
        MessageRole::User => "You",
        MessageRole::Assistant => "Assistant",
        MessageRole::System => "System",
        MessageRole::Tool => "Tool",
    };
    let status = match message.status {
        MessageStatus::Complete => "",
        MessageStatus::Streaming => "  ·  Writing…",
        MessageStatus::Failed => "  ·  Failed",
        MessageStatus::Cancelled => "  ·  Stopped",
    };
    let mut heading_style = UiInlineStyle::default();
    heading_style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
    heading_style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(12.0));
    let mut children = Vec::new();
    if !is_user {
        children.push(
            WidgetNode::label(format!("{role}{status}"))
                .with_key("heading")
                .with_role("assistant-message-heading")
                .with_height(UiLength::Px(20.0))
                .with_style(heading_style),
        );
    }
    children.extend(message.parts.iter().map(|part| part_node(part, catalog)));
    if !is_user && message.status != MessageStatus::Streaming {
        let mut actions = vec![
            WidgetNode::button("Copy")
                .with_key(format!("copy-{}", message.id.0))
                .with_width(UiLength::Px(62.0))
                .with_height(UiLength::Px(24.0)),
        ];
        if message.role == MessageRole::Assistant {
            actions.push(
                WidgetNode::button("Retry")
                    .with_key(format!("retry-{}", message.id.0))
                    .with_width(UiLength::Px(62.0))
                    .with_height(UiLength::Px(24.0)),
            );
        }
        children.push(WidgetNode::row(actions).with_key("actions").with_gap(6.0));
    }
    let content = WidgetNode::column(children)
        .with_key("content")
        .with_role(if is_user {
            "assistant-user-message"
        } else {
            "assistant-message"
        })
        .with_width(if is_user {
            UiLength::Px(550.0)
        } else {
            UiLength::Fill(1.0)
        })
        .with_padding(if is_user {
            UiEdges::horizontal_vertical(16.0, 10.0)
        } else {
            UiEdges::ZERO
        })
        .with_gap(if is_user { 4.0 } else { 10.0 });
    let leading = if is_user {
        WidgetNode::column([]).with_width(UiLength::Fill(1.0))
    } else {
        let mut avatar_style = UiInlineStyle::default();
        avatar_style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::Accent);
        avatar_style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(22.0));
        WidgetNode::label("●")
            .with_role("assistant-avatar")
            .with_style(avatar_style)
            .with_width(UiLength::Px(28.0))
            .with_height(UiLength::Px(28.0))
    };
    WidgetNode::row([leading, content])
        .with_key(format!("message-{}", message.id.0))
        .with_role("assistant-message-row")
        .with_width(UiLength::Px(800.0))
        .with_gap(if is_user { 0.0 } else { 12.0 })
}

fn message_node_with_media(
    message: &Message,
    catalog: &GeneratedCatalog,
    cache: &mut RichMediaCache,
    world: &mut World,
) -> WidgetNode {
    let mut node = message_node(message, catalog);
    if message.status == MessageStatus::Streaming {
        return node;
    }
    for (index, part) in message.parts.iter().enumerate() {
        let media = match &part.content {
            PartContent::Math { source, display } => Some((
                if *display {
                    RichMediaKind::DisplayMath
                } else {
                    RichMediaKind::InlineMath
                },
                source.as_str(),
            )),
            PartContent::Mermaid(source) => Some((RichMediaKind::Mermaid, source.as_str())),
            _ => None,
        };
        let Some((kind, source)) = media else {
            continue;
        };
        let Ok(rendered) = cache.register(world, kind, source) else {
            continue;
        };
        let scale = (700.0 / rendered.width as f32).min(1.0);
        let image = WidgetNode::image(
            rendered.asset_id,
            rendered.width as f32 * scale,
            rendered.height as f32 * scale,
        )
        .with_key(format!("part-{}", part.id.0))
        .with_role("assistant-rich-media");
        let offset = usize::from(message.role != MessageRole::User);
        if let Some(slot) = node
            .children
            .get_mut(1)
            .and_then(|content| content.children.get_mut(index + offset))
        {
            *slot = image;
        }
    }
    node
}

fn part_node(part: &MessagePart, catalog: &GeneratedCatalog) -> WidgetNode {
    let node = match &part.content {
        PartContent::Text(text) => markdown_node(text),
        PartContent::Reasoning(text) => WidgetNode::boxed([
            WidgetNode::label("Reasoning"),
            WidgetNode::label(text.clone()),
        ])
        .with_role("assistant-reasoning"),
        PartContent::Code { language, source } => WidgetNode::boxed([
            WidgetNode::label(language.clone()),
            WidgetNode::label(source.clone()),
        ])
        .with_role("assistant-code"),
        PartContent::Math { source, .. } => {
            WidgetNode::label(source.clone()).with_role("assistant-math")
        }
        PartContent::Mermaid(source) => {
            WidgetNode::label(source.clone()).with_role("assistant-mermaid")
        }
        PartContent::Tool(tool) => {
            let status = match tool.status {
                ToolStatus::Pending => "Pending",
                ToolStatus::AwaitingApproval => "Needs approval",
                ToolStatus::Running => "Running",
                ToolStatus::Complete => "Complete",
                ToolStatus::Failed => "Failed",
            };
            let mut children = vec![
                WidgetNode::label(format!("{} · {status}", tool.name)),
                WidgetNode::wrapped_label(tool.summary.clone()),
            ];
            if tool.status == ToolStatus::AwaitingApproval {
                children.push(
                    WidgetNode::row([
                        WidgetNode::button("Approve")
                            .with_key(format!("approve-{}", part.id.0))
                            .with_width(UiLength::Px(86.0))
                            .with_height(UiLength::Px(28.0)),
                        WidgetNode::button("Reject")
                            .with_key(format!("reject-{}", part.id.0))
                            .with_width(UiLength::Px(86.0))
                            .with_height(UiLength::Px(28.0)),
                    ])
                    .with_gap(8.0),
                );
            }
            WidgetNode::boxed(children)
                .with_role("assistant-tool")
                .with_padding(UiEdges::all(12.0))
                .with_gap(6.0)
        }
        PartContent::Source(source) => {
            WidgetNode::button(source.title.clone()).with_role("assistant-citation")
        }
        PartContent::Attachment(file) => WidgetNode::row([
            WidgetNode::label(format!("{} · {:?}", file.name, file.status)),
            WidgetNode::button("Remove").with_key(format!("remove-{}", file.id.0)),
        ])
        .with_role("assistant-attachment")
        .with_gap(8.0),
        PartContent::Generated(control) if catalog.accepts(control) => match &control.value {
            GeneratedValue::Action => WidgetNode::button(control.label.clone()),
            GeneratedValue::Toggle(value) => WidgetNode::switch(control.label.clone(), *value),
            GeneratedValue::Choice { options, selected } => {
                WidgetNode::dropdown(control.label.clone(), options.clone(), *selected)
            }
            GeneratedValue::Text(value) => {
                WidgetNode::text_field(control.label.clone(), value.clone())
            }
        }
        .with_role("assistant-generated"),
        PartContent::Generated(_) => {
            WidgetNode::label("Unavailable interactive content").with_role("assistant-unavailable")
        }
    };
    let width = match &part.content {
        PartContent::Tool(_) => UiLength::Px(500.0),
        PartContent::Generated(_) => UiLength::Px(260.0),
        PartContent::Source(_) => UiLength::Px(220.0),
        _ => UiLength::Fill(1.0),
    };
    node.with_key(format!("part-{}", part.id.0))
        .with_width(width)
}

fn markdown_node(source: &str) -> WidgetNode {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_MATH);
    let mut children = Vec::new();
    let mut text = String::new();
    let mut code: Option<String> = None;
    let mut code_language = String::new();
    let mut heading = false;
    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                flush_markdown_text(&mut children, &mut text, heading);
                heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                flush_markdown_text(&mut children, &mut text, true);
                heading = false;
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush_markdown_text(&mut children, &mut text, heading);
                code_language = match kind {
                    CodeBlockKind::Fenced(language) => language.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(source) = code.take() {
                    children.push(
                        WidgetNode::boxed([
                            WidgetNode::label(code_language.clone())
                                .with_height(UiLength::Px(22.0)),
                            WidgetNode::wrapped_label(source),
                        ])
                        .with_role("assistant-code-block")
                        .with_padding(UiEdges::all(10.0)),
                    );
                }
            }
            Event::End(TagEnd::Paragraph) | Event::End(TagEnd::Item) => {
                if code.is_none() {
                    flush_markdown_text(&mut children, &mut text, heading);
                }
            }
            Event::Start(Tag::Item) => text.push_str("• "),
            Event::Text(value)
            | Event::Code(value)
            | Event::InlineMath(value)
            | Event::DisplayMath(value) => {
                if let Some(code) = code.as_mut() {
                    code.push_str(&value);
                } else {
                    text.push_str(&value);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(code) = code.as_mut() {
                    code.push('\n');
                } else {
                    text.push('\n');
                }
            }
            Event::Rule => children.push(WidgetNode::label("────────").with_role("assistant-rule")),
            _ => {}
        }
    }
    flush_markdown_text(&mut children, &mut text, heading);
    WidgetNode::column(children)
        .with_role("assistant-markdown")
        .with_width(UiLength::Fill(1.0))
        .with_gap(5.0)
}

fn flush_markdown_text(children: &mut Vec<WidgetNode>, text: &mut String, heading: bool) {
    let content = text.trim();
    if !content.is_empty() {
        children.push(
            WidgetNode::wrapped_label(content.to_owned())
                .with_role(if heading {
                    "assistant-heading"
                } else {
                    "assistant-paragraph"
                })
                .with_width(UiLength::Fill(1.0)),
        );
    }
    text.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> ConversationView {
        ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![],
        })
    }

    #[test]
    fn ordered_stream_and_snapshot_recovery() {
        let mut view = empty();
        let message = Message {
            id: MessageId(1),
            role: MessageRole::Assistant,
            status: MessageStatus::Streaming,
            run_id: Some(RunId(7)),
            parent_id: None,
            parts: vec![MessagePart {
                id: PartId(1),
                content: PartContent::Text(String::new()),
            }],
        };
        assert_eq!(
            view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence: 1,
                change: ConversationChange::UpsertMessage(message)
            })),
            Ok(true)
        );
        assert_eq!(
            view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence: 1,
                change: ConversationChange::RemoveMessage(MessageId(1))
            })),
            Ok(false)
        );
        assert_eq!(
            view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence: 3,
                change: ConversationChange::AppendText {
                    message_id: MessageId(1),
                    part_id: PartId(1),
                    text: "lost".into()
                }
            })),
            Err(StreamError::NeedsSnapshot)
        );
        assert!(view.needs_snapshot());
        assert_eq!(
            view.apply(ConversationInput::Snapshot(ConversationSnapshot {
                thread_id: ThreadId(1),
                sequence: 3,
                messages: vec![]
            })),
            Ok(true)
        );
        assert!(!view.needs_snapshot());
    }

    #[test]
    fn inbox_is_bounded_and_requires_recovery() {
        let mut inbox = ConversationInbox::new(1);
        let input = ConversationInput::Update(ConversationUpdate {
            thread_id: ThreadId(1),
            sequence: 1,
            change: ConversationChange::RemoveMessage(MessageId(8)),
        });
        assert_eq!(inbox.push(input.clone()), Ok(()));
        assert_eq!(inbox.push(input.clone()), Err(StreamError::Full));
        assert_eq!(inbox.push(input), Err(StreamError::NeedsSnapshot));
        assert_eq!(
            inbox.push(ConversationInput::Snapshot(empty().snapshot)),
            Ok(())
        );
        assert_eq!(inbox.drain_into(&mut empty()), Ok(true));
    }

    #[test]
    fn unapproved_generated_control_does_not_render_as_control() {
        let mut view = empty();
        view.snapshot.messages.push(Message {
            id: MessageId(1),
            role: MessageRole::Assistant,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: None,
            parts: vec![MessagePart {
                id: PartId(2),
                content: PartContent::Generated(GeneratedControl {
                    catalog_key: "unknown".into(),
                    label: "Danger".into(),
                    value: GeneratedValue::Action,
                }),
            }],
        });
        let tree = view.widget_tree(&GeneratedCatalog::default());
        assert!(format!("{:?}", tree.root).contains("Unavailable interactive content"));
        let mut catalog = GeneratedCatalog::default();
        catalog.allow("unknown", GeneratedKind::Choice);
        let tree = view.widget_tree(&catalog);
        assert!(format!("{:?}", tree.root).contains("Unavailable interactive content"));
    }

    #[test]
    fn snapshot_round_trip() {
        let snapshot = empty().snapshot;
        let json = snapshot.to_json().unwrap();
        assert_eq!(ConversationSnapshot::from_json(&json).unwrap(), snapshot);
    }
}
