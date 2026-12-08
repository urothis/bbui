//! Host-owned assistant conversations presented with BBUI widgets.
//!
//! The host remains the source of truth. `ConversationView` holds one bounded,
//! replaceable projection of a thread so streaming updates can be reconciled
//! once per frame without rebuilding the UI for every token.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::assistant_media::{RichMediaCache, RichMediaKind};
use crate::declarative::{WidgetElement, WidgetSpec};
use crate::{
    EmptyState, Label, UiTextEffects, WidgetEvent, WidgetNode, WidgetTree, WidgetTreeError,
    WidgetValue,
};
use bbui_core::{UiChildren, UiDirty, UiDirtyDomain, UiKey, UiLiveRegion, UiParent};
use bbui_layout::{UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLayoutResult, UiLength, UiScroll};
use bbui_motion::{
    Keyframe, KeyframeTrack, MotionBinding, MotionClip, MotionCurve, MotionPlayer, MotionPriority,
};
use bbui_style::{
    Rgba, Theme, ThemeColorToken, ThemeKind, ThemeMotionToken, UiInlineStyle, UiReducedMotion,
    UiRole, UiStyleProperty, UiStyleValue, style_motion_binding,
};
use bbui_text::TextBuffer;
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
    text_entities: HashMap<PartId, bevy_ecs::entity::Entity>,
    transcript: Option<bevy_ecs::entity::Entity>,
    body: Option<bevy_ecs::entity::Entity>,
    composer_dock: Option<bevy_ecs::entity::Entity>,
    revision: u64,
    media_theme: Option<ThemeKind>,
}

const COMPOSER_DOCK_BINDING: u64 = 0x4242_5549_000E;
const THINKING_PULSE: Duration = Duration::from_millis(900);
const HISTORY_PAGE_SIZE: usize = 32;

fn media_theme(world: &World) -> Option<ThemeKind> {
    world.get_resource::<Theme>().map(|theme| theme.kind)
}

fn thinking_dot_clip() -> Option<MotionClip> {
    let opacity = |value| UiStyleValue::Scalar(value);
    let track = KeyframeTrack::new([
        Keyframe::at(Duration::ZERO, opacity(0.35)).curve(MotionCurve::EaseInOut),
        Keyframe::at(Duration::from_millis(240), opacity(1.0)).curve(MotionCurve::EaseInOut),
        Keyframe::at(Duration::from_millis(480), opacity(0.35)),
        Keyframe::at(THINKING_PULSE, opacity(0.35)),
    ])
    .ok()?;
    Some(MotionClip::new().track(style_motion_binding(UiStyleProperty::Opacity), track))
}

fn start_thinking_dots(world: &mut World, root: bevy_ecs::entity::Entity) {
    if world
        .get_resource::<UiReducedMotion>()
        .is_some_and(|setting| setting.0)
        || world.get_resource::<MotionPlayer>().is_none()
    {
        return;
    }
    let mut stack = vec![root];
    let mut dots = Vec::new();
    while let Some(entity) = stack.pop() {
        if world
            .get::<UiKey>(entity)
            .is_some_and(|key| key.0.starts_with("thinking-dot-"))
        {
            dots.push(entity);
        }
        if let Some(children) = world.get::<UiChildren>(entity) {
            stack.extend(children.0.iter().copied());
        }
    }
    if dots.is_empty() {
        return;
    }
    dots.sort_unstable_by_key(|entity| {
        world
            .get::<UiKey>(*entity)
            .and_then(|key| key.0.rsplit('-').next()?.parse::<u8>().ok())
            .unwrap_or(0)
    });
    let binding = style_motion_binding(UiStyleProperty::Opacity);
    let Some(mut player) = world.get_resource_mut::<MotionPlayer>() else {
        return;
    };
    for (index, entity) in dots.into_iter().enumerate() {
        if player.is_animating(entity, binding.id()) {
            continue;
        }
        if let Some(clip) = thinking_dot_clip()
            && let Some(handle) = player.play_deferred(entity, clip, MotionPriority::Explicit)
        {
            player.set_delay(handle, Duration::from_millis(index as u64 * 140));
            player.set_repeats(handle, None);
        }
    }
}

fn composer_dock_binding() -> MotionBinding<f32> {
    MotionBinding::with_id(
        COMPOSER_DOCK_BINDING,
        |world, entity| Some(world.get::<UiLayoutNode>(entity)?.translation[1]),
        |world, entity, offset| {
            if offset.is_finite()
                && let Some(mut layout) = world.get_mut::<UiLayoutNode>(entity)
            {
                layout.translation[1] = offset;
            }
        },
    )
}

fn animate_composer_dock(world: &mut World, composer: bevy_ecs::entity::Entity, offset: f32) {
    if !offset.is_finite() || offset.abs() < 1.0 {
        return;
    }
    let Some(theme) = world.get_resource::<Theme>() else {
        return;
    };
    let duration = theme.motion.duration(ThemeMotionToken::Slow);
    let curve = theme.motion.animation(ThemeMotionToken::Slow).curve;
    let scale = theme.motion_scale;
    if duration.is_zero()
        || scale <= 0.0
        || world
            .get_resource::<UiReducedMotion>()
            .is_some_and(|setting| setting.0)
    {
        return;
    }
    let Ok(track) = KeyframeTrack::new([
        Keyframe::at(Duration::ZERO, offset).curve(curve),
        Keyframe::at(duration, 0.0),
    ]) else {
        return;
    };
    let Some(mut player) = world.get_resource_mut::<MotionPlayer>() else {
        return;
    };
    player.set_time_scale(1.0 / scale);
    player.play_deferred(
        composer,
        MotionClip::new().track(composer_dock_binding(), track),
        MotionPriority::Explicit,
    );
}

impl ConversationMount {
    pub fn needs_sync(&self, view: &ConversationView, world: &World) -> bool {
        self.revision != view.revision || self.media_theme != media_theme(world)
    }

    pub fn scroll_to_latest(&self, world: &mut World) {
        if let Some(transcript) = self.transcript
            && let Some(mut scroll) = world.get_mut::<UiScroll>(transcript)
        {
            scroll.offset[1] = f32::MAX;
        }
    }

    pub fn new(
        root: bevy_ecs::entity::Entity,
        view: &mut ConversationView,
        world: &mut World,
    ) -> Self {
        let mut mount = Self {
            root,
            message_entities: HashMap::new(),
            text_entities: HashMap::new(),
            transcript: None,
            body: None,
            composer_dock: None,
            revision: view.revision,
            media_theme: media_theme(world),
        };
        mount.rebuild_index(view, world);
        mount.rebuild_text_index(world);
        mount.sync_thinking_dots(view, world);
        view.dirty_messages.clear();
        view.force_reconcile.clear();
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
        if cache.poll_ready() {
            view.structure_dirty = true;
            view.media_dirty = true;
            view.revision = view.revision.wrapping_add(1);
        }
        let current_theme = media_theme(world);
        if self.revision == view.revision && self.media_theme == current_theme {
            return Ok(false);
        }
        if self.media_theme != current_theme {
            view.structure_dirty = true;
            view.media_dirty = true;
            view.revision = view.revision.wrapping_add(1);
        }
        let reclaim_media = view.media_dirty || view.structure_dirty;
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
            let dock_offset = if self.transcript.is_none() && !view.displayed_messages().is_empty()
            {
                self.composer_dock
                    .and_then(|dock| world.get::<UiLayoutResult>(dock))
                    .zip(self.body.and_then(|body| world.get::<UiLayoutResult>(body)))
                    .map(|(dock, body)| dock.rect.y - (body.rect.bottom() - dock.rect.height))
            } else {
                None
            };
            let tree = view.widget_tree_with_media(catalog, cache, world);
            self.root = tree.reconcile(world, self.root)?;
            self.rebuild_index(view, world);
            self.rebuild_text_index(world);
            self.sync_thinking_dots(view, world);
            if let Some(offset) = dock_offset
                && let Some(dock) = self.composer_dock
            {
                animate_composer_dock(world, dock, offset);
            }
        } else {
            let appends = std::mem::take(&mut view.append_only);
            for id in &view.dirty_messages {
                let Some(entity) = self.message_entities.get(id).copied() else {
                    continue;
                };
                let Some(message) = view.message(*id) else {
                    continue;
                };
                if !view.force_reconcile.contains(id)
                    && appends.get(id).is_some_and(|patches| {
                        apply_text_appends(world, &self.text_entities, message, patches)
                    })
                {
                    continue;
                }
                let presentation = view.presentation(message, catalog);
                let tree = WidgetTree::new(message_node_with_media(
                    message,
                    &presentation,
                    cache,
                    world,
                ));
                tree.reconcile(world, entity)?;
                for part in &message.parts {
                    self.text_entities.remove(&part.id);
                }
                self.index_text_parts(world, entity);
                if needs_thinking_indicator(message) {
                    start_thinking_dots(world, entity);
                }
            }
        }
        if should_follow
            && let Some(transcript) = self.transcript
            && let Some(mut scroll) = world.get_mut::<UiScroll>(transcript)
        {
            scroll.offset[1] = f32::MAX;
        }
        if reclaim_media && cache.has_registered() {
            cache.collect_unused(world);
        }
        self.revision = view.revision;
        self.media_theme = current_theme;
        view.dirty_messages.clear();
        view.append_only.clear();
        view.force_reconcile.clear();
        view.structure_dirty = false;
        view.media_dirty = false;
        Ok(true)
    }

    fn rebuild_index(&mut self, view: &ConversationView, world: &World) {
        self.message_entities.clear();
        let body = world.get::<UiChildren>(self.root).and_then(|children| {
            children.0.iter().copied().find(|entity| {
                world
                    .get::<UiKey>(*entity)
                    .is_some_and(|key| key.0 == "assistant-body")
            })
        });
        self.body = body;
        self.composer_dock = body
            .and_then(|body| world.get::<UiChildren>(body))
            .and_then(|children| {
                children.0.iter().copied().find(|entity| {
                    world
                        .get::<UiKey>(*entity)
                        .is_some_and(|key| key.0 == "composer-dock")
                })
            });
        let transcript = body
            .and_then(|body| world.get::<UiChildren>(body))
            .and_then(|children| {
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
        let displayed = view.displayed_messages();
        let start = displayed.len().saturating_sub(view.visible_limit);
        let children = children.0.iter().skip(usize::from(start > 0));
        for (message, entity) in displayed.into_iter().skip(start).zip(children) {
            self.message_entities.insert(message.id, *entity);
        }
    }

    fn sync_thinking_dots(&self, view: &ConversationView, world: &mut World) {
        for (message_id, entity) in &self.message_entities {
            if view
                .message(*message_id)
                .is_some_and(needs_thinking_indicator)
            {
                start_thinking_dots(world, *entity);
            }
        }
    }

    fn rebuild_text_index(&mut self, world: &World) {
        self.text_entities.clear();
        for entity in self.message_entities.values().copied().collect::<Vec<_>>() {
            self.index_text_parts(world, entity);
        }
    }

    fn index_text_parts(&mut self, world: &World, root: bevy_ecs::entity::Entity) {
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if world
                .get::<UiRole>(entity)
                .is_some_and(|role| role.0 == "assistant-streaming-text")
                && let Some(part_id) = world
                    .get::<UiKey>(entity)
                    .and_then(|key| key.0.strip_prefix("part-"))
                    .and_then(|id| id.parse::<u64>().ok())
            {
                self.text_entities.insert(PartId(part_id), entity);
            }
            if let Some(children) = world.get::<UiChildren>(entity) {
                stack.extend(children.0.iter().copied());
            }
        }
    }
}

fn apply_text_appends(
    world: &mut World,
    entities: &HashMap<PartId, bevy_ecs::entity::Entity>,
    message: &Message,
    patches: &HashMap<PartId, String>,
) -> bool {
    let mut targets = Vec::with_capacity(patches.len());
    for (part_id, delta) in patches {
        let Some(entity) = entities.get(part_id).copied() else {
            return false;
        };
        let Some(PartContent::Text(current)) = message
            .parts
            .iter()
            .find(|part| part.id == *part_id)
            .map(|part| &part.content)
        else {
            return false;
        };
        let Some(label) = world.get::<Label>(entity) else {
            return false;
        };
        let Some(buffer) = world.get::<TextBuffer>(entity) else {
            return false;
        };
        let Some(element) = world.get::<WidgetElement>(entity) else {
            return false;
        };
        let WidgetSpec::Label { text: declared, .. } = &element.spec else {
            return false;
        };
        if current.len() != label.text.len() + delta.len()
            || !current.ends_with(delta)
            || label.text.len() != buffer.len_bytes()
            || label.text.len() != declared.len()
        {
            return false;
        }
        targets.push((entity, delta));
    }
    for (entity, delta) in targets {
        let Some(mut label) = world.get_mut::<Label>(entity) else {
            return false;
        };
        label.text.push_str(delta);
        let Some(mut buffer) = world.get_mut::<TextBuffer>(entity) else {
            return false;
        };
        buffer.append_presentation_text(delta);
        let Some(mut element) = world.get_mut::<WidgetElement>(entity) else {
            return false;
        };
        let WidgetSpec::Label { text, .. } = &mut element.spec else {
            return false;
        };
        text.push_str(delta);
        if let Some(mut dirty) = world.get_resource_mut::<UiDirty>() {
            for domain in [
                UiDirtyDomain::TextMeasure,
                UiDirtyDomain::TextLayout,
                UiDirtyDomain::Paint,
                UiDirtyDomain::Accessibility,
            ] {
                dirty.mark(domain, entity);
            }
        }
    }
    true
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Unavailable,
    Idle,
    Listening,
    Transcribing,
    Playing,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceCommand {
    StartDictation,
    StopDictation,
    StopPlayback,
    PlayMessage(MessageId),
    Retry,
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
    Custom(serde_json::Value),
}

/// A host-authored component tree. IDs are stable within one message part and
/// every node must name a kind admitted by the same catalog used for events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneratedUiNode {
    pub id: u64,
    pub catalog_key: String,
    pub kind: GeneratedNodeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GeneratedNodeKind {
    Panel {
        title: String,
        children: Vec<GeneratedUiNode>,
    },
    Row {
        children: Vec<GeneratedUiNode>,
    },
    Column {
        children: Vec<GeneratedUiNode>,
    },
    Label {
        text: String,
    },
    Action {
        label: String,
    },
    Choice {
        label: String,
        options: Vec<String>,
        selected: Option<usize>,
    },
    Toggle {
        label: String,
        value: bool,
    },
    Text {
        label: String,
        value: String,
    },
    Custom {
        props: serde_json::Value,
        children: Vec<GeneratedUiNode>,
    },
}

impl GeneratedUiNode {
    /// Finds a node by its stable ID.
    pub fn find(&self, id: u64) -> Option<&Self> {
        if self.id == id {
            return Some(self);
        }
        self.kind.children().iter().find_map(|child| child.find(id))
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut Self> {
        if self.id == id {
            return Some(self);
        }
        self.kind
            .children_mut()
            .iter_mut()
            .find_map(|child| child.find_mut(id))
    }
}

impl GeneratedNodeKind {
    fn children(&self) -> &[GeneratedUiNode] {
        match self {
            Self::Panel { children, .. }
            | Self::Row { children }
            | Self::Column { children }
            | Self::Custom { children, .. } => children,
            _ => &[],
        }
    }

    fn children_mut(&mut self) -> &mut [GeneratedUiNode] {
        match self {
            Self::Panel { children, .. }
            | Self::Row { children }
            | Self::Column { children }
            | Self::Custom { children, .. } => children,
            _ => &mut [],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PartContent {
    Text(String),
    Reasoning(String),
    ReasoningSummary(ReasoningSummary),
    Code { language: String, source: String },
    Math { source: String, display: bool },
    Mermaid(String),
    Tool(ToolCall),
    Source(Citation),
    Attachment(Attachment),
    Generated(GeneratedControl),
    GeneratedTree(GeneratedUiNode),
}

/// A short, host-provided account of work in progress. `detail` is optional
/// explanatory text approved by the host, not an implicit model trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReasoningSummary {
    pub summary: String,
    pub detail: String,
    pub status: ReasoningStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReasoningStatus {
    Thinking,
    Complete,
    Failed,
    Cancelled,
}

impl PartContent {
    fn append_text(&mut self, text: &str) -> bool {
        match self {
            Self::Text(value) | Self::Reasoning(value) => {
                value.push_str(text);
                true
            }
            Self::Code { source, .. } => {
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
        let snapshot: Self = serde_json::from_str(json)?;
        snapshot
            .validate()
            .map_err(|error| serde::de::Error::custom(format!("{error:?}")))?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), StreamError> {
        let mut message_ids = HashSet::new();
        let mut part_ids = HashSet::new();
        for message in &self.messages {
            if !message_ids.insert(message.id)
                || message
                    .parent_id
                    .is_some_and(|parent| !message_ids.contains(&parent))
                || message.parts.iter().any(|part| !part_ids.insert(part.id))
            {
                return Err(StreamError::InvalidSnapshot);
            }
        }
        Ok(())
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
        run_id: RunId,
        text: String,
    },
    AppendReasoningSummary {
        message_id: MessageId,
        part_id: PartId,
        run_id: RunId,
        text: String,
    },
    AppendReasoningDetail {
        message_id: MessageId,
        part_id: PartId,
        run_id: RunId,
        text: String,
    },
    SetReasoningStatus {
        message_id: MessageId,
        part_id: PartId,
        run_id: RunId,
        status: ReasoningStatus,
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
    InvalidSnapshot,
    StaleRun,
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
    RequestAttachment {
        thread_id: ThreadId,
    },
    JumpToLatest {
        thread_id: ThreadId,
    },
    Voice {
        thread_id: ThreadId,
        command: VoiceCommand,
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
    GeneratedNode {
        thread_id: ThreadId,
        message_id: MessageId,
        part_id: PartId,
        node_id: u64,
        value: GeneratedValue,
    },
    Copy {
        thread_id: ThreadId,
        message_id: MessageId,
    },
    OpenSource {
        thread_id: ThreadId,
        message_id: MessageId,
        part_id: PartId,
        url: String,
    },
    OpenLink {
        thread_id: ThreadId,
        message_id: MessageId,
        part_id: PartId,
        url: String,
    },
}

/// Host code admitted to render one generated component key. The props and
/// returned actions are serialized data; only registered host code creates UI.
pub trait GeneratedComponent: std::fmt::Debug + Send + Sync {
    fn validate(&self, props: &serde_json::Value) -> bool;
    fn render(&self, props: &serde_json::Value, children: Vec<WidgetNode>) -> WidgetNode;
    fn action(
        &self,
        _props: &serde_json::Value,
        _event: &WidgetEvent,
    ) -> Option<serde_json::Value> {
        None
    }
}

#[derive(Debug)]
enum CatalogEntry {
    Builtin(GeneratedKind),
    Custom(Arc<dyn GeneratedComponent>),
}

#[derive(Debug, Default)]
pub struct GeneratedCatalog {
    kinds: HashMap<String, CatalogEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratedKind {
    Panel,
    Row,
    Column,
    Label,
    Action,
    Choice,
    Toggle,
    Text,
}

impl GeneratedCatalog {
    pub fn allow(&mut self, key: impl Into<String>, kind: GeneratedKind) {
        self.kinds.insert(key.into(), CatalogEntry::Builtin(kind));
    }

    pub fn register<C: GeneratedComponent + 'static>(
        &mut self,
        key: impl Into<String>,
        component: C,
    ) {
        self.kinds
            .insert(key.into(), CatalogEntry::Custom(Arc::new(component)));
    }

    fn component(&self, key: &str) -> Option<&dyn GeneratedComponent> {
        match self.kinds.get(key)? {
            CatalogEntry::Custom(component) => Some(component.as_ref()),
            CatalogEntry::Builtin(_) => None,
        }
    }

    pub fn accepts(&self, control: &GeneratedControl) -> bool {
        match (self.kinds.get(&control.catalog_key), &control.value) {
            (Some(CatalogEntry::Builtin(GeneratedKind::Action)), GeneratedValue::Action)
            | (Some(CatalogEntry::Builtin(GeneratedKind::Toggle)), GeneratedValue::Toggle(_)) => {
                true
            }
            (
                Some(CatalogEntry::Builtin(GeneratedKind::Choice)),
                GeneratedValue::Choice { options, selected },
            ) => {
                !options.is_empty()
                    && options.len() <= 64
                    && selected.is_none_or(|index| index < options.len())
            }
            (Some(CatalogEntry::Builtin(GeneratedKind::Text)), GeneratedValue::Text(text)) => {
                text.len() <= 65_536
            }
            _ => false,
        }
    }

    /// Reject an entire tree if any node is unapproved or exceeds a bounded
    /// structural or payload limit. Validation also makes event lookup unique.
    pub fn accepts_tree(&self, root: &GeneratedUiNode) -> bool {
        if !matches!(
            root.kind,
            GeneratedNodeKind::Panel { .. }
                | GeneratedNodeKind::Column { .. }
                | GeneratedNodeKind::Custom { .. }
        ) {
            return false;
        }
        let mut seen = HashSet::new();
        let mut remaining = 64;
        self.accepts_node(root, 0, &mut remaining, &mut seen)
    }

    fn accepts_node(
        &self,
        node: &GeneratedUiNode,
        depth: usize,
        remaining: &mut usize,
        seen: &mut HashSet<u64>,
    ) -> bool {
        if depth > 8 || *remaining == 0 || !seen.insert(node.id) {
            return false;
        }
        *remaining -= 1;
        if let GeneratedNodeKind::Custom { props, .. } = &node.kind {
            return serde_json::to_vec(props).is_ok_and(|payload| payload.len() <= 16_384)
                && self
                    .component(&node.catalog_key)
                    .is_some_and(|component| component.validate(props))
                && node
                    .kind
                    .children()
                    .iter()
                    .all(|child| self.accepts_node(child, depth + 1, remaining, seen));
        }
        let kind = match &node.kind {
            GeneratedNodeKind::Panel { title, .. } if title.len() <= 4_096 => GeneratedKind::Panel,
            GeneratedNodeKind::Row { .. } => GeneratedKind::Row,
            GeneratedNodeKind::Column { .. } => GeneratedKind::Column,
            GeneratedNodeKind::Label { text } if text.len() <= 4_096 => GeneratedKind::Label,
            GeneratedNodeKind::Action { label } if label.len() <= 256 => GeneratedKind::Action,
            GeneratedNodeKind::Choice {
                label,
                options,
                selected,
            } if label.len() <= 256
                && !options.is_empty()
                && options.len() <= 64
                && options.iter().all(|option| option.len() <= 256)
                && selected.is_none_or(|index| index < options.len()) =>
            {
                GeneratedKind::Choice
            }
            GeneratedNodeKind::Toggle { label, .. } if label.len() <= 256 => GeneratedKind::Toggle,
            GeneratedNodeKind::Text { label, value }
                if label.len() <= 256 && value.len() <= 65_536 =>
            {
                GeneratedKind::Text
            }
            _ => return false,
        };
        matches!(self.kinds.get(&node.catalog_key), Some(CatalogEntry::Builtin(approved)) if *approved == kind)
            && node
                .kind
                .children()
                .iter()
                .all(|child| self.accepts_node(child, depth + 1, remaining, seen))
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
    part_index: HashMap<PartId, (MessageId, usize)>,
    dirty_messages: HashSet<MessageId>,
    append_only: HashMap<MessageId, HashMap<PartId, String>>,
    force_reconcile: HashSet<MessageId>,
    structure_dirty: bool,
    media_dirty: bool,
    visible_limit: usize,
    composer_attachments: Vec<Attachment>,
    editing: Option<(MessageId, String)>,
    selected_branches: HashMap<MessageId, MessageId>,
    branches: HashMap<MessageId, Vec<MessageId>>,
    expanded_reasoning: HashSet<PartId>,
    reading_width: f32,
    voice_state: VoiceState,
    appearance: AssistantAppearance,
}

/// Surface styles for a conversation. Hosts can replace these with their own
/// theme tokens, colors, borders, and corner radii.
#[derive(Debug, Clone)]
pub struct AssistantAppearance {
    pub user: UiInlineStyle,
    pub assistant: UiInlineStyle,
    pub section: UiInlineStyle,
    pub tool: UiInlineStyle,
    pub composer: UiInlineStyle,
}

impl Default for AssistantAppearance {
    fn default() -> Self {
        fn surface(background: ThemeColorToken, radius: f32, border: f32) -> UiInlineStyle {
            let mut style = UiInlineStyle::default();
            style.set_color_token(UiStyleProperty::Background, background);
            style.set_color_token(UiStyleProperty::BorderColor, ThemeColorToken::Border);
            style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(radius));
            style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(border));
            style
        }
        let mut section = surface(ThemeColorToken::AssistantSectionSurface, 10.0, 1.0);
        section.set_color_token(
            UiStyleProperty::BorderColor,
            ThemeColorToken::AssistantSectionBorder,
        );
        Self {
            user: surface(ThemeColorToken::AssistantUserSurface, 14.0, 0.0),
            assistant: surface(ThemeColorToken::AssistantMessageSurface, 16.0, 1.0),
            section: section.clone(),
            tool: section,
            composer: surface(ThemeColorToken::Surface, 14.0, 1.0),
        }
    }
}

#[derive(Clone, Copy)]
struct MessagePresentation<'a> {
    catalog: &'a GeneratedCatalog,
    editing: Option<&'a str>,
    branch: Option<(usize, usize)>,
    expanded_reasoning: &'a HashSet<PartId>,
    reading_width: f32,
    voice_state: VoiceState,
    appearance: &'a AssistantAppearance,
}

impl ConversationView {
    fn presentation<'a>(
        &'a self,
        message: &Message,
        catalog: &'a GeneratedCatalog,
    ) -> MessagePresentation<'a> {
        MessagePresentation {
            catalog,
            editing: self
                .editing
                .as_ref()
                .and_then(|(id, text)| (*id == message.id).then_some(text.as_str())),
            branch: self.branch_position(message),
            expanded_reasoning: &self.expanded_reasoning,
            reading_width: self.reading_width,
            voice_state: self.voice_state,
            appearance: &self.appearance,
        }
    }

    pub fn snapshot(&self) -> &ConversationSnapshot {
        &self.snapshot
    }

    /// Validates a host snapshot before using it as a conversation projection.
    pub fn try_new(snapshot: ConversationSnapshot) -> Result<Self, StreamError> {
        snapshot.validate()?;
        Ok(Self::new(snapshot))
    }

    /// Constructs a view from a snapshot already validated by the host.
    pub fn new(snapshot: ConversationSnapshot) -> Self {
        let message_index = snapshot
            .messages
            .iter()
            .enumerate()
            .map(|(index, message)| (message.id, index))
            .collect();
        let part_index = snapshot
            .messages
            .iter()
            .flat_map(|message| {
                message
                    .parts
                    .iter()
                    .enumerate()
                    .map(move |(index, part)| (part.id, (message.id, index)))
            })
            .collect();
        let branches = branch_index(&snapshot);
        Self {
            snapshot,
            draft: String::new(),
            follow_output: true,
            revision: 0,
            needs_snapshot: false,
            message_index,
            part_index,
            dirty_messages: HashSet::new(),
            append_only: HashMap::new(),
            force_reconcile: HashSet::new(),
            structure_dirty: true,
            media_dirty: false,
            visible_limit: HISTORY_PAGE_SIZE,
            composer_attachments: Vec::new(),
            editing: None,
            selected_branches: HashMap::new(),
            branches,
            expanded_reasoning: HashSet::new(),
            reading_width: 800.0,
            voice_state: VoiceState::Unavailable,
            appearance: AssistantAppearance::default(),
        }
    }

    pub fn set_appearance(&mut self, appearance: AssistantAppearance) {
        self.appearance = appearance;
        self.structure_dirty = true;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn needs_snapshot(&self) -> bool {
        self.needs_snapshot
    }

    pub fn set_composer_attachments(&mut self, attachments: Vec<Attachment>) {
        if self.composer_attachments != attachments {
            self.composer_attachments = attachments;
            self.structure_dirty = true;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn composer_attachments(&self) -> &[Attachment] {
        &self.composer_attachments
    }

    pub fn set_voice_state(&mut self, state: VoiceState) {
        if self.voice_state != state {
            self.voice_state = state;
            self.structure_dirty = true;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn set_viewport_width(&mut self, width: f32) {
        let reading_width = (width - 44.0).clamp(220.0, 800.0);
        if (self.reading_width - reading_width).abs() >= 1.0 {
            self.reading_width = reading_width;
            self.structure_dirty = true;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    fn visible_start(&self) -> usize {
        self.displayed_messages()
            .len()
            .saturating_sub(self.visible_limit)
    }

    fn displayed_messages(&self) -> Vec<&Message> {
        let mut hidden = HashSet::new();
        let mut displayed = Vec::new();
        for message in &self.snapshot.messages {
            let parent_hidden = message
                .parent_id
                .is_some_and(|parent| hidden.contains(&parent));
            let unselected = message.role == MessageRole::Assistant
                && message.parent_id.is_some_and(|parent| {
                    self.selected_branches
                        .get(&parent)
                        .or_else(|| {
                            self.branches
                                .get(&parent)
                                .and_then(|siblings| siblings.last())
                        })
                        .is_some_and(|selected| *selected != message.id)
                });
            if parent_hidden || unselected {
                hidden.insert(message.id);
            } else {
                displayed.push(message);
            }
        }
        displayed
    }

    fn branch_position(&self, message: &Message) -> Option<(usize, usize)> {
        if message.role != MessageRole::Assistant {
            return None;
        }
        let parent = message.parent_id?;
        let siblings = self.branches.get(&parent)?;
        (siblings.len() > 1).then(|| {
            (
                siblings
                    .iter()
                    .position(|candidate| *candidate == message.id)
                    .unwrap_or(0)
                    + 1,
                siblings.len(),
            )
        })
    }

    pub fn apply(&mut self, input: ConversationInput) -> Result<bool, StreamError> {
        match input {
            ConversationInput::Snapshot(snapshot) => {
                snapshot.validate()?;
                if snapshot.thread_id != self.snapshot.thread_id {
                    self.draft.clear();
                    self.composer_attachments.clear();
                    self.editing = None;
                    self.visible_limit = HISTORY_PAGE_SIZE;
                }
                self.snapshot = snapshot;
                self.selected_branches.clear();
                self.expanded_reasoning.clear();
                self.branches = branch_index(&self.snapshot);
                self.rebuild_indexes();
                self.needs_snapshot = false;
                self.dirty_messages.clear();
                self.append_only.clear();
                self.force_reconcile.clear();
                self.structure_dirty = true;
                self.media_dirty = true;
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
                let visible_change = !matches!(
                    &update.change,
                    ConversationChange::AppendReasoningDetail { part_id, .. }
                        if !self.expanded_reasoning.contains(part_id)
                );
                if let Err(error) = self.apply_change(update.change) {
                    if error == StreamError::StaleRun {
                        self.snapshot.sequence = update.sequence;
                        return Ok(false);
                    }
                    self.needs_snapshot = true;
                    return Err(error);
                }
                self.snapshot.sequence = update.sequence;
                if visible_change {
                    self.revision = self.revision.wrapping_add(1);
                }
                Ok(visible_change)
            }
        }
    }

    fn apply_change(&mut self, change: ConversationChange) -> Result<(), StreamError> {
        match change {
            ConversationChange::UpsertMessage(message) => {
                let id = message.id;
                let mut part_ids = HashSet::new();
                if message.parent_id.is_some_and(|parent| {
                    self.message_index.get(&parent).is_none_or(|parent_index| {
                        self.message_index
                            .get(&id)
                            .is_some_and(|index| parent_index >= index)
                    })
                }) || message.parts.iter().any(|part| !part_ids.insert(part.id))
                    || part_ids.iter().any(|part_id| {
                        self.part_index
                            .get(part_id)
                            .is_some_and(|(owner, _)| *owner != id)
                    })
                {
                    return Err(StreamError::InvalidTarget);
                }
                let parent = if message.role == MessageRole::Assistant {
                    message.parent_id
                } else {
                    None
                };
                if let Some(index) = self.message_index.get(&id).copied() {
                    let previous = std::mem::replace(&mut self.snapshot.messages[index], message);
                    let previous_parent = (previous.role == MessageRole::Assistant)
                        .then_some(previous.parent_id)
                        .flatten();
                    for part in previous.parts {
                        self.part_index.remove(&part.id);
                    }
                    for (part_index, part) in self.snapshot.messages[index].parts.iter().enumerate()
                    {
                        self.part_index.insert(part.id, (id, part_index));
                    }
                    if previous_parent != parent {
                        self.branches = branch_index(&self.snapshot);
                    }
                } else {
                    let index = self.snapshot.messages.len();
                    for (part_index, part) in message.parts.iter().enumerate() {
                        self.part_index.insert(part.id, (id, part_index));
                    }
                    self.snapshot.messages.push(message);
                    self.message_index.insert(id, index);
                    self.structure_dirty = true;
                    if let Some(parent) = parent {
                        self.selected_branches.insert(parent, id);
                        self.branches.entry(parent).or_default().push(id);
                    }
                }
                self.dirty_messages.insert(id);
                self.append_only.remove(&id);
                self.force_reconcile.insert(id);
                self.media_dirty = true;
            }
            ConversationChange::UpsertPart { message_id, part } => {
                if self
                    .part_index
                    .get(&part.id)
                    .is_some_and(|(owner, _)| *owner != message_id)
                {
                    return Err(StreamError::InvalidTarget);
                }
                let part_id = part.id;
                let existing_index = self.part_index.get(&part_id).map(|(_, index)| *index);
                let message = self.message_mut(message_id)?;
                if let Some(index) = existing_index {
                    message.parts[index] = part;
                } else {
                    let index = message.parts.len();
                    message.parts.push(part);
                    self.part_index.insert(part_id, (message_id, index));
                }
                self.dirty_messages.insert(message_id);
                self.append_only.remove(&message_id);
                self.force_reconcile.insert(message_id);
                self.media_dirty = true;
            }
            ConversationChange::AppendText {
                message_id,
                part_id,
                run_id,
                text,
            } => {
                let message = self.message(message_id).ok_or(StreamError::InvalidTarget)?;
                if message.run_id != Some(run_id) || message.status != MessageStatus::Streaming {
                    return Err(StreamError::StaleRun);
                }
                let part = self.part_mut(message_id, part_id)?;
                if !part.content.append_text(&text) {
                    return Err(StreamError::InvalidTarget);
                }
                let is_text = matches!(part.content, PartContent::Text(_));
                self.dirty_messages.insert(message_id);
                if is_text {
                    self.append_only
                        .entry(message_id)
                        .or_default()
                        .entry(part_id)
                        .or_default()
                        .push_str(&text);
                } else {
                    self.append_only.remove(&message_id);
                    self.force_reconcile.insert(message_id);
                }
            }
            ConversationChange::AppendReasoningSummary {
                message_id,
                part_id,
                run_id,
                text,
            } => {
                self.active_reasoning_mut(message_id, part_id, run_id)?
                    .summary
                    .push_str(&text);
                self.dirty_messages.insert(message_id);
                self.append_only.remove(&message_id);
                self.force_reconcile.insert(message_id);
            }
            ConversationChange::AppendReasoningDetail {
                message_id,
                part_id,
                run_id,
                text,
            } => {
                self.active_reasoning_mut(message_id, part_id, run_id)?
                    .detail
                    .push_str(&text);
                if self.expanded_reasoning.contains(&part_id) {
                    self.dirty_messages.insert(message_id);
                    self.append_only.remove(&message_id);
                    self.force_reconcile.insert(message_id);
                }
            }
            ConversationChange::SetReasoningStatus {
                message_id,
                part_id,
                run_id,
                status,
            } => {
                self.active_reasoning_mut(message_id, part_id, run_id)?
                    .status = status;
                self.dirty_messages.insert(message_id);
                self.append_only.remove(&message_id);
                self.force_reconcile.insert(message_id);
            }
            ConversationChange::SetStatus {
                message_id,
                run_id,
                status,
            } => {
                let message = self.message_mut(message_id)?;
                if run_id.is_some() && message.run_id != run_id {
                    return Err(StreamError::StaleRun);
                }
                let changed_running = (message.status == MessageStatus::Streaming)
                    != (status == MessageStatus::Streaming);
                message.status = status;
                self.dirty_messages.insert(message_id);
                self.append_only.remove(&message_id);
                self.force_reconcile.insert(message_id);
                self.structure_dirty |= changed_running;
            }
            ConversationChange::RemoveMessage(id) => {
                let mut removed = HashSet::from([id]);
                for message in &self.snapshot.messages {
                    if message
                        .parent_id
                        .is_some_and(|parent| removed.contains(&parent))
                    {
                        removed.insert(message.id);
                    }
                }
                self.snapshot
                    .messages
                    .retain(|message| !removed.contains(&message.id));
                self.rebuild_indexes();
                self.branches = branch_index(&self.snapshot);
                self.selected_branches
                    .retain(|_, selected| self.message_index.contains_key(selected));
                self.expanded_reasoning
                    .retain(|part_id| self.part_index.contains_key(part_id));
                self.structure_dirty = true;
                self.media_dirty = true;
                self.append_only.clear();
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

    fn part_mut(
        &mut self,
        message_id: MessageId,
        part_id: PartId,
    ) -> Result<&mut MessagePart, StreamError> {
        let &(owner, part_index) = self
            .part_index
            .get(&part_id)
            .ok_or(StreamError::InvalidTarget)?;
        if owner != message_id {
            return Err(StreamError::InvalidTarget);
        }
        self.message_mut(message_id)?
            .parts
            .get_mut(part_index)
            .ok_or(StreamError::InvalidTarget)
    }

    fn active_reasoning_mut(
        &mut self,
        message_id: MessageId,
        part_id: PartId,
        run_id: RunId,
    ) -> Result<&mut ReasoningSummary, StreamError> {
        let part_index = self
            .part_index
            .get(&part_id)
            .and_then(|(owner, index)| (*owner == message_id).then_some(*index));
        let message = self
            .message_mut(message_id)
            .map_err(|_| StreamError::StaleRun)?;
        if message.run_id != Some(run_id) || message.status != MessageStatus::Streaming {
            return Err(StreamError::StaleRun);
        }
        let part = message
            .parts
            .get_mut(part_index.ok_or(StreamError::InvalidTarget)?)
            .ok_or(StreamError::InvalidTarget)?;
        let PartContent::ReasoningSummary(summary) = &mut part.content else {
            return Err(StreamError::InvalidTarget);
        };
        if summary.status != ReasoningStatus::Thinking {
            return Err(StreamError::StaleRun);
        }
        Ok(summary)
    }

    fn message(&self, id: MessageId) -> Option<&Message> {
        self.message_index
            .get(&id)
            .and_then(|index| self.snapshot.messages.get(*index))
    }

    fn rebuild_indexes(&mut self) {
        self.message_index = self
            .snapshot
            .messages
            .iter()
            .enumerate()
            .map(|(index, message)| (message.id, index))
            .collect();
        self.part_index = self
            .snapshot
            .messages
            .iter()
            .flat_map(|message| {
                message
                    .parts
                    .iter()
                    .enumerate()
                    .map(move |(index, part)| (part.id, (message.id, index)))
            })
            .collect();
    }

    /// Build a keyed BBUI tree. The host should reconcile only when `revision`
    /// changes; keyed descendants preserve focus and scroll state.
    pub fn widget_tree(&self, catalog: &GeneratedCatalog) -> WidgetTree {
        let displayed = self.displayed_messages();
        let start = displayed.len().saturating_sub(self.visible_limit);
        let running = displayed
            .iter()
            .rev()
            .find(|message| message.status == MessageStatus::Streaming && message.run_id.is_some())
            .map(|message| message.id);
        let messages = displayed
            .into_iter()
            .skip(start)
            .map(|message| message_node(message, &self.presentation(message, catalog)));
        WidgetTree::new(thread_node(
            messages,
            &self.draft,
            &self.composer_attachments,
            ThreadPresentation {
                running,
                has_earlier: start > 0,
                reading_width: self.reading_width,
                voice_state: self.voice_state,
                appearance: &self.appearance,
            },
        ))
    }

    /// Like `widget_tree`, but registers completed math and Mermaid renders as
    /// BBUI images. The cache must be retained between reconciliations.
    pub fn widget_tree_with_media(
        &self,
        catalog: &GeneratedCatalog,
        cache: &mut RichMediaCache,
        world: &mut World,
    ) -> WidgetTree {
        let displayed = self.displayed_messages();
        let start = displayed.len().saturating_sub(self.visible_limit);
        let running = displayed
            .iter()
            .rev()
            .find(|message| message.status == MessageStatus::Streaming && message.run_id.is_some())
            .map(|message| message.id);
        let messages = displayed.into_iter().skip(start).map(|message| {
            message_node_with_media(message, &self.presentation(message, catalog), cache, world)
        });
        WidgetTree::new(thread_node(
            messages,
            &self.draft,
            &self.composer_attachments,
            ThreadPresentation {
                running,
                has_earlier: start > 0,
                reading_width: self.reading_width,
                voice_state: self.voice_state,
                appearance: &self.appearance,
            },
        ))
    }

    /// Translate events from the mounted tree into host actions. Other widget
    /// events pass through untouched for the application's normal handlers.
    pub fn route_event(
        &mut self,
        world: &World,
        event: &WidgetEvent,
        catalog: &GeneratedCatalog,
    ) -> Option<ConversationAction> {
        let target = match event {
            WidgetEvent::Activated { target }
            | WidgetEvent::ValueChanged { target, .. }
            | WidgetEvent::TextChanged { target, .. } => *target,
            _ => return None,
        };
        let key = world.get::<UiKey>(target).map(|key| key.0.as_str());
        if !key.is_some_and(|key| key.starts_with("g-")) {
            let mut parent = world.get::<UiParent>(target).map(|parent| parent.0);
            for _ in 0..64 {
                let Some(entity) = parent else {
                    break;
                };
                if let Some(generated_key) = world.get::<UiKey>(entity).map(|key| key.0.as_str())
                    && generated_key.starts_with("g-")
                {
                    return self.route_generated_node_event(generated_key, event, catalog);
                }
                parent = world.get::<UiParent>(entity).map(|parent| parent.0);
            }
        }
        let key = key?;
        let thread_id = self.snapshot.thread_id;
        match (key, event) {
            ("load-earlier", WidgetEvent::Activated { .. }) if self.visible_start() > 0 => {
                self.visible_limit = self.visible_limit.saturating_add(HISTORY_PAGE_SIZE);
                self.structure_dirty = true;
                self.revision = self.revision.wrapping_add(1);
                None
            }
            ("draft", WidgetEvent::TextChanged { text, .. }) => {
                self.draft = text.clone();
                None
            }
            (key, WidgetEvent::TextChanged { text, .. }) if key.starts_with("edit-draft-") => {
                let id = MessageId(key[11..].parse().ok()?);
                if let Some((editing_id, editing_text)) = &mut self.editing
                    && *editing_id == id
                {
                    *editing_text = text.clone();
                }
                None
            }
            ("attach", WidgetEvent::Activated { .. }) => {
                Some(ConversationAction::RequestAttachment { thread_id })
            }
            ("latest", WidgetEvent::Activated { .. }) => {
                self.follow_output = true;
                Some(ConversationAction::JumpToLatest { thread_id })
            }
            ("voice", WidgetEvent::Activated { .. }) => {
                let command = match self.voice_state {
                    VoiceState::Idle => VoiceCommand::StartDictation,
                    VoiceState::Listening => VoiceCommand::StopDictation,
                    VoiceState::Playing => VoiceCommand::StopPlayback,
                    VoiceState::Error => VoiceCommand::Retry,
                    VoiceState::Unavailable | VoiceState::Transcribing => return None,
                };
                Some(ConversationAction::Voice { thread_id, command })
            }
            ("send" | "draft", WidgetEvent::Activated { .. })
                if !self.draft.trim().is_empty() || !self.composer_attachments.is_empty() =>
            {
                let text = std::mem::take(&mut self.draft);
                let attachments = self
                    .composer_attachments
                    .drain(..)
                    .map(|file| file.id)
                    .collect();
                self.structure_dirty = true;
                self.revision = self.revision.wrapping_add(1);
                Some(ConversationAction::Send {
                    thread_id,
                    text,
                    attachments,
                })
            }
            (key, WidgetEvent::Activated { .. }) if key.starts_with("markdown-link-") => {
                let mut ids = key[14..].split('-');
                let part_id = PartId(ids.next()?.parse().ok()?);
                let ordinal: usize = ids.next()?.parse().ok()?;
                if ids.next().is_some() {
                    return None;
                }
                let (message_id, part) = self.part(part_id)?;
                let PartContent::Text(source) = &part.content else {
                    return None;
                };
                let url = Parser::new(source)
                    .filter_map(|event| match event {
                        Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.to_string()),
                        _ => None,
                    })
                    .nth(ordinal)?;
                Some(ConversationAction::OpenLink {
                    thread_id,
                    message_id,
                    part_id,
                    url,
                })
            }
            (key, event) if key.starts_with("g-") => {
                self.route_generated_node_event(key, event, catalog)
            }
            _ => {
                let (verb, id) = key.split_once('-')?;
                let id = id.parse::<u64>().ok()?;
                match (verb, event) {
                    ("reasoning", WidgetEvent::Activated { .. }) => {
                        let part_id = PartId(id);
                        let (message_id, part) = self.part(part_id)?;
                        if !matches!(
                            &part.content,
                            PartContent::Reasoning(_) | PartContent::ReasoningSummary(_)
                        ) {
                            return None;
                        }
                        if !self.expanded_reasoning.insert(part_id) {
                            self.expanded_reasoning.remove(&part_id);
                        }
                        self.dirty_messages.insert(message_id);
                        self.append_only.remove(&message_id);
                        self.force_reconcile.insert(message_id);
                        self.revision = self.revision.wrapping_add(1);
                        None
                    }
                    ("edit", WidgetEvent::Activated { .. }) => {
                        let message = self.message(MessageId(id))?;
                        if message.role != MessageRole::User {
                            return None;
                        }
                        let text = message.parts.iter().find_map(|part| match &part.content {
                            PartContent::Text(text) => Some(text.clone()),
                            _ => None,
                        })?;
                        self.editing = Some((MessageId(id), text));
                        self.dirty_messages.insert(MessageId(id));
                        self.append_only.remove(&MessageId(id));
                        self.force_reconcile.insert(MessageId(id));
                        self.revision = self.revision.wrapping_add(1);
                        None
                    }
                    ("save", WidgetEvent::Activated { .. }) => {
                        let (message_id, text) = self.editing.take()?;
                        if message_id != MessageId(id) || text.trim().is_empty() {
                            self.editing = Some((message_id, text));
                            return None;
                        }
                        self.dirty_messages.insert(message_id);
                        self.append_only.remove(&message_id);
                        self.force_reconcile.insert(message_id);
                        self.revision = self.revision.wrapping_add(1);
                        Some(ConversationAction::Edit {
                            thread_id,
                            message_id,
                            text,
                        })
                    }
                    ("cancel", WidgetEvent::Activated { .. }) => {
                        if self
                            .editing
                            .as_ref()
                            .is_some_and(|(editing_id, _)| *editing_id == MessageId(id))
                        {
                            self.editing = None;
                            self.dirty_messages.insert(MessageId(id));
                            self.append_only.remove(&MessageId(id));
                            self.force_reconcile.insert(MessageId(id));
                            self.revision = self.revision.wrapping_add(1);
                        }
                        None
                    }
                    ("part", WidgetEvent::Activated { .. }) => {
                        let (message_id, part) = self.generated_part(PartId(id))?;
                        (catalog.accepts(part) && matches!(part.value, GeneratedValue::Action))
                            .then_some(ConversationAction::Generated {
                                thread_id,
                                message_id,
                                part_id: PartId(id),
                                value: GeneratedValue::Action,
                            })
                    }
                    ("part", WidgetEvent::ValueChanged { after, .. }) => {
                        let (message_id, part) = self.generated_part(PartId(id))?;
                        if !catalog.accepts(part) {
                            return None;
                        }
                        let value = match (&part.value, after) {
                            (GeneratedValue::Toggle(_), WidgetValue::Bool(value)) => {
                                GeneratedValue::Toggle(*value)
                            }
                            (
                                GeneratedValue::Choice { options, .. },
                                WidgetValue::Option(selected),
                            ) if selected.is_none_or(|index| index < options.len()) => {
                                GeneratedValue::Choice {
                                    options: options.clone(),
                                    selected: *selected,
                                }
                            }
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
                        (catalog.accepts(part)
                            && matches!(part.value, GeneratedValue::Text(_))
                            && text.len() <= 65_536)
                            .then(|| ConversationAction::Generated {
                                thread_id,
                                message_id,
                                part_id: PartId(id),
                                value: GeneratedValue::Text(text.clone()),
                            })
                    }
                    ("approve" | "reject", WidgetEvent::Activated { .. }) => {
                        let (message_id, part) = self.part(PartId(id))?;
                        if !matches!(&part.content, PartContent::Tool(tool) if tool.status == ToolStatus::AwaitingApproval)
                        {
                            return None;
                        }
                        Some(ConversationAction::ApproveTool {
                            thread_id,
                            message_id,
                            part_id: PartId(id),
                            approved: verb == "approve",
                        })
                    }
                    ("remove", WidgetEvent::Activated { .. }) => {
                        if !self
                            .composer_attachments
                            .iter()
                            .any(|file| file.id == AttachmentId(id))
                        {
                            return None;
                        }
                        Some(ConversationAction::RemoveAttachment {
                            thread_id,
                            attachment_id: AttachmentId(id),
                        })
                    }
                    ("retry", WidgetEvent::Activated { .. }) => {
                        let message = self.message(MessageId(id))?;
                        (message.role == MessageRole::Assistant
                            && message.status != MessageStatus::Streaming)
                            .then_some(ConversationAction::Retry {
                                thread_id,
                                message_id: MessageId(id),
                            })
                    }
                    ("speak", WidgetEvent::Activated { .. }) => {
                        let message = self.message(MessageId(id))?;
                        (self.voice_state == VoiceState::Idle
                            && message.role == MessageRole::Assistant
                            && message.status == MessageStatus::Complete)
                            .then_some(ConversationAction::Voice {
                                thread_id,
                                command: VoiceCommand::PlayMessage(MessageId(id)),
                            })
                    }
                    ("copy", WidgetEvent::Activated { .. }) => {
                        let message = self.message(MessageId(id))?;
                        (message.status != MessageStatus::Streaming).then_some(
                            ConversationAction::Copy {
                                thread_id,
                                message_id: MessageId(id),
                            },
                        )
                    }
                    ("source", WidgetEvent::Activated { .. }) => {
                        let (message_id, part) = self.part(PartId(id))?;
                        let PartContent::Source(source) = &part.content else {
                            return None;
                        };
                        Some(ConversationAction::OpenSource {
                            thread_id,
                            message_id,
                            part_id: PartId(id),
                            url: source.url.clone(),
                        })
                    }
                    ("branch", WidgetEvent::Activated { .. }) => {
                        let parent = self.message(MessageId(id))?.parent_id?;
                        let siblings = self.branches.get(&parent)?;
                        if siblings.len() < 2 {
                            return None;
                        }
                        let index = siblings
                            .iter()
                            .position(|candidate| *candidate == MessageId(id))?;
                        let selected = siblings[(index + 1) % siblings.len()];
                        self.selected_branches.insert(parent, selected);
                        self.structure_dirty = true;
                        self.revision = self.revision.wrapping_add(1);
                        Some(ConversationAction::SelectBranch {
                            thread_id,
                            message_id: selected,
                        })
                    }
                    ("stop", WidgetEvent::Activated { .. }) => {
                        let message = self.message(MessageId(id))?;
                        if message.status != MessageStatus::Streaming {
                            return None;
                        }
                        let run_id = message.run_id?;
                        Some(ConversationAction::Stop { thread_id, run_id })
                    }
                    _ => None,
                }
            }
        }
    }

    fn part(&self, id: PartId) -> Option<(MessageId, &MessagePart)> {
        let &(message_id, part_index) = self.part_index.get(&id)?;
        let part = self.message(message_id)?.parts.get(part_index)?;
        Some((message_id, part))
    }

    fn generated_part(&self, id: PartId) -> Option<(MessageId, &GeneratedControl)> {
        let (message_id, part) = self.part(id)?;
        let PartContent::Generated(control) = &part.content else {
            return None;
        };
        Some((message_id, control))
    }

    fn route_generated_node_event(
        &self,
        key: &str,
        event: &WidgetEvent,
        catalog: &GeneratedCatalog,
    ) -> Option<ConversationAction> {
        let mut ids = key.split('-');
        if ids.next()? != "g" {
            return None;
        }
        let part_id = PartId(ids.next()?.parse().ok()?);
        let node_id: u64 = ids.next()?.parse().ok()?;
        if ids.next().is_some() {
            return None;
        }
        let (message_id, part) = self.part(part_id)?;
        let PartContent::GeneratedTree(root) = &part.content else {
            return None;
        };
        if !catalog.accepts_tree(root) {
            return None;
        }
        let node = root.find(node_id)?;
        let value = match (&node.kind, event) {
            (GeneratedNodeKind::Action { .. }, WidgetEvent::Activated { .. }) => {
                GeneratedValue::Action
            }
            (
                GeneratedNodeKind::Toggle { .. },
                WidgetEvent::ValueChanged {
                    after: WidgetValue::Bool(value),
                    ..
                },
            ) => GeneratedValue::Toggle(*value),
            (
                GeneratedNodeKind::Choice { options, .. },
                WidgetEvent::ValueChanged {
                    after: WidgetValue::Option(selected),
                    ..
                },
            ) if selected.is_none_or(|index| index < options.len()) => GeneratedValue::Choice {
                options: options.clone(),
                selected: *selected,
            },
            (GeneratedNodeKind::Text { .. }, WidgetEvent::TextChanged { text, .. })
                if text.len() <= 65_536 =>
            {
                GeneratedValue::Text(text.clone())
            }
            (GeneratedNodeKind::Custom { props, .. }, event) => {
                let action = catalog.component(&node.catalog_key)?.action(props, event)?;
                if !serde_json::to_vec(&action).is_ok_and(|payload| payload.len() <= 16_384) {
                    return None;
                }
                GeneratedValue::Custom(action)
            }
            _ => return None,
        };
        Some(ConversationAction::GeneratedNode {
            thread_id: self.snapshot.thread_id,
            message_id,
            part_id,
            node_id,
            value,
        })
    }
}

fn branch_index(snapshot: &ConversationSnapshot) -> HashMap<MessageId, Vec<MessageId>> {
    let mut branches = HashMap::new();
    for message in &snapshot.messages {
        if message.role == MessageRole::Assistant
            && let Some(parent) = message.parent_id
        {
            branches
                .entry(parent)
                .or_insert_with(Vec::new)
                .push(message.id);
        }
    }
    branches
}

struct ThreadPresentation<'a> {
    running: Option<MessageId>,
    has_earlier: bool,
    reading_width: f32,
    voice_state: VoiceState,
    appearance: &'a AssistantAppearance,
}

fn thread_node(
    messages: impl IntoIterator<Item = WidgetNode>,
    draft: &str,
    attachments: &[Attachment],
    presentation: ThreadPresentation<'_>,
) -> WidgetNode {
    let ThreadPresentation {
        running,
        has_earlier,
        reading_width,
        voice_state,
        appearance,
    } = presentation;
    let messages: Vec<_> = messages.into_iter().collect();
    let empty = messages.is_empty();
    let transcript_children = if empty {
        vec![
            EmptyState::new(
                "Start a conversation",
                "Ask a question to see BBUI stream an assistant reply.",
            )
            .id("assistant-start")
            .title_effects(
                UiTextEffects::gradient([
                    Rgba(0.28, 0.68, 1.0, 1.0),
                    Rgba(0.66, 0.42, 1.0, 1.0),
                    Rgba(1.0, 0.37, 0.7, 1.0),
                    Rgba(0.27, 0.91, 0.88, 1.0),
                ])
                .with_glow(5.0, 0.18),
            )
            .view()
            .with_width(UiLength::Px(reading_width.min(500.0)))
            .with_role("assistant-empty-state"),
        ]
    } else if has_earlier {
        let mut children = Vec::with_capacity(messages.len() + 1);
        children.push(
            WidgetNode::button("Load earlier messages")
                .with_key("load-earlier")
                .with_role("assistant-load-earlier")
                .with_width(UiLength::Px(200.0)),
        );
        children.extend(messages);
        children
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
    let compact = reading_width < 420.0;
    let primary_action = if let Some(message_id) = running {
        WidgetNode::button("Stop").with_key(format!("stop-{}", message_id.0))
    } else {
        WidgetNode::button("Send").with_key("send")
    };
    let mut composer_children = vec![
        WidgetNode::text_area("", draft)
            .with_key("draft")
            .with_submit_on_enter()
            .with_role("assistant-composer-input")
            .with_accessible_name("Ask anything")
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Px(52.0)),
    ];
    if !attachments.is_empty() {
        composer_children.push(
            WidgetNode::row(attachments.iter().map(|file| {
                WidgetNode::row([
                    WidgetNode::label(file.name.clone()),
                    WidgetNode::button("Remove").with_key(format!("remove-{}", file.id.0)),
                ])
                .with_role("assistant-staged-attachment")
                .with_gap(6.0)
            }))
            .with_gap(8.0)
            .with_height(UiLength::Px(28.0)),
        );
    }
    let mut toolbar = vec![
        WidgetNode::button(if compact { "+" } else { "+ Attach" })
            .with_key("attach")
            .with_accessible_name("Attach a file")
            .with_width(UiLength::Px(if compact { 40.0 } else { 92.0 }))
            .with_height(UiLength::Px(30.0)),
    ];
    if !empty {
        toolbar.push(
            WidgetNode::button(if compact { "↓" } else { "↓ Latest" })
                .with_key("latest")
                .with_accessible_name("Jump to latest message")
                .with_width(UiLength::Px(if compact { 40.0 } else { 76.0 }))
                .with_height(UiLength::Px(30.0)),
        );
    }
    toolbar.push(WidgetNode::label(" ").with_width(UiLength::Fill(1.0)));
    if !compact {
        let (label, enabled) = match voice_state {
            VoiceState::Unavailable => ("Voice", false),
            VoiceState::Idle => ("Dictate", true),
            VoiceState::Listening => ("Stop mic", true),
            VoiceState::Transcribing => ("Working", false),
            VoiceState::Playing => ("Stop audio", true),
            VoiceState::Error => ("Retry mic", true),
        };
        toolbar.push(
            WidgetNode::button(label)
                .with_key("voice")
                .with_role("assistant-voice-control")
                .with_enabled(enabled)
                .with_width(UiLength::Px(68.0))
                .with_height(UiLength::Px(30.0)),
        );
    }
    toolbar.push(
        primary_action
            .with_width(UiLength::Px(if compact { 56.0 } else { 68.0 }))
            .with_height(UiLength::Px(30.0)),
    );
    composer_children.push(
        WidgetNode::row(toolbar)
            .with_layout(toolbar_layout)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Px(32.0)),
    );
    let composer = WidgetNode::row([WidgetNode::column(composer_children)
        .with_key("composer")
        .with_role("assistant-composer")
        .with_style(appearance.composer.clone())
        .with_width(UiLength::Px(reading_width))
        .with_height(UiLength::Px(if attachments.is_empty() {
            112.0
        } else {
            144.0
        }))
        .with_padding(UiEdges::all(12.0))
        .with_gap(4.0)])
    .with_layout(composer_row)
    .with_key("composer-dock")
    .with_height(UiLength::Px(if attachments.is_empty() {
        116.0
    } else {
        148.0
    }))
    .with_width(UiLength::Fill(1.0));
    let body_children = if empty {
        let mut upper_layout = UiLayoutNode::column(0.0);
        upper_layout.align_items = UiAlign::Center;
        upper_layout.justify_content = UiJustify::End;
        vec![
            WidgetNode::column(transcript_children)
                .with_key("assistant-empty-region")
                .with_layout(upper_layout)
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Fill(1.0)),
            composer,
            WidgetNode::column([])
                .with_key("assistant-empty-spacer")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Fill(1.0)),
        ]
    } else {
        vec![
            WidgetNode::scroll(transcript_children)
                .with_key("transcript")
                .with_role("assistant-transcript")
                .with_layout(viewport_layout)
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Fill(1.0)),
            composer,
        ]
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
        WidgetNode::column(body_children)
            .with_key("assistant-body")
            .with_gap(12.0)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Fill(1.0)),
    ])
    .with_key("assistant-thread")
    .with_gap(12.0)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Fill(1.0))
}

fn has_visible_part(part: &MessagePart) -> bool {
    match &part.content {
        PartContent::Text(text) | PartContent::Reasoning(text) | PartContent::Mermaid(text) => {
            !text.is_empty()
        }
        PartContent::Code { source, .. } | PartContent::Math { source, .. } => !source.is_empty(),
        PartContent::ReasoningSummary(reasoning) => {
            !reasoning.summary.is_empty() || reasoning.status != ReasoningStatus::Thinking
        }
        _ => true,
    }
}

fn needs_thinking_indicator(message: &Message) -> bool {
    message.role == MessageRole::Assistant
        && message.status == MessageStatus::Streaming
        && message.parts.iter().all(|part| !has_visible_part(part))
}

fn thinking_indicator(message_id: MessageId) -> WidgetNode {
    let dots = (0..3).map(|index| {
        let mut style = UiInlineStyle::default();
        style.set_color_token(UiStyleProperty::Background, ThemeColorToken::MutedText);
        style.set(UiStyleProperty::CornerRadius, UiStyleValue::Scalar(3.0));
        style.set(UiStyleProperty::Opacity, UiStyleValue::Scalar(0.35));
        WidgetNode::column([])
            .with_key(format!("thinking-dot-{}-{index}", message_id.0))
            .with_role("box")
            .with_style(style)
            .with_width(UiLength::Px(6.0))
            .with_height(UiLength::Px(6.0))
    });
    let mut label_style = UiInlineStyle::default();
    label_style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
    label_style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(12.0));
    WidgetNode::row([
        WidgetNode::label("Thinking")
            .with_key("thinking-label")
            .with_style(label_style),
        WidgetNode::row(dots)
            .with_gap(5.0)
            .with_height(UiLength::Px(12.0)),
    ])
    .with_key(format!("thinking-{}", message_id.0))
    .with_role("assistant-thinking-indicator")
    .with_accessible_name("Thinking")
    .with_gap(8.0)
    .with_height(UiLength::Px(18.0))
}

fn message_node(message: &Message, presentation: &MessagePresentation<'_>) -> WidgetNode {
    let MessagePresentation {
        catalog,
        editing,
        branch,
        expanded_reasoning,
        reading_width,
        voice_state,
        appearance,
    } = *presentation;
    let is_user = message.role == MessageRole::User;
    let role = match message.role {
        MessageRole::User => "You",
        MessageRole::Assistant => "Assistant",
        MessageRole::System => "System",
        MessageRole::Tool => "Tool",
    };
    let awaiting_content = needs_thinking_indicator(message);
    let status = match message.status {
        MessageStatus::Complete => "",
        MessageStatus::Streaming if awaiting_content => "",
        MessageStatus::Streaming
            if message.parts.iter().any(|part| {
                matches!(
                    &part.content,
                    PartContent::ReasoningSummary(reasoning)
                        if reasoning.status == ReasoningStatus::Thinking
                )
            }) =>
        {
            ""
        }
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
                .with_live_region(UiLiveRegion::polite())
                .with_height(UiLength::Px(20.0))
                .with_style(heading_style),
        );
    }
    if awaiting_content {
        children.push(thinking_indicator(message.id));
    }
    if let Some(text) = editing {
        children.push(
            WidgetNode::text_area("Edit message", text)
                .with_key(format!("edit-draft-{}", message.id.0))
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(70.0)),
        );
        children.push(
            WidgetNode::row([
                WidgetNode::button("Save").with_key(format!("save-{}", message.id.0)),
                WidgetNode::button("Cancel").with_key(format!("cancel-{}", message.id.0)),
            ])
            .with_gap(6.0),
        );
    } else {
        children.extend(
            message
                .parts
                .iter()
                .filter(|part| {
                    has_visible_part(part) || !matches!(message.status, MessageStatus::Streaming)
                })
                .map(|part| {
                    let node = part_node(
                        part,
                        catalog,
                        expanded_reasoning.contains(&part.id),
                        message.status == MessageStatus::Streaming,
                        reading_width,
                    );
                    if is_user {
                        node
                    } else {
                        part_surface(part, node, appearance)
                    }
                }),
        );
    }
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
            if let Some((index, total)) = branch {
                actions.push(
                    WidgetNode::button(format!("Response {index}/{total}"))
                        .with_key(format!("branch-{}", message.id.0))
                        .with_width(UiLength::Px(116.0))
                        .with_height(UiLength::Px(24.0)),
                );
            }
            if voice_state == VoiceState::Idle && message.status == MessageStatus::Complete {
                actions.push(
                    WidgetNode::button("Read aloud")
                        .with_key(format!("speak-{}", message.id.0))
                        .with_width(UiLength::Px(96.0))
                        .with_height(UiLength::Px(24.0)),
                );
            }
        }
        children.push(WidgetNode::row(actions).with_key("actions").with_gap(6.0));
    }
    let user_width = (reading_width * 0.7).max(reading_width - 40.0).min(550.0);
    let content = WidgetNode::column(children)
        .with_key("content")
        .with_role(if is_user {
            "assistant-user-message"
        } else {
            "assistant-message"
        })
        .with_style(if is_user {
            appearance.user.clone()
        } else {
            appearance.assistant.clone()
        })
        .with_width(if is_user {
            UiLength::Px(user_width)
        } else {
            UiLength::Fill(1.0)
        })
        .with_padding(UiEdges::horizontal_vertical(16.0, 12.0))
        .with_gap(if is_user { 4.0 } else { 10.0 });
    let body = if is_user && editing.is_none() {
        WidgetNode::column([
            content,
            WidgetNode::row([
                WidgetNode::label(" ").with_width(UiLength::Fill(1.0)),
                WidgetNode::button("Edit")
                    .with_key(format!("edit-{}", message.id.0))
                    .with_width(UiLength::Px(58.0))
                    .with_height(UiLength::Px(24.0)),
            ])
            .with_width(UiLength::Px(user_width)),
        ])
        .with_width(UiLength::Px(user_width))
        .with_gap(2.0)
    } else {
        content
    };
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
    WidgetNode::row([leading, body])
        .with_key(format!("message-{}", message.id.0))
        .with_role("assistant-message-row")
        .with_width(UiLength::Px(reading_width))
        .with_gap(if is_user { 0.0 } else { 12.0 })
}

fn message_node_with_media(
    message: &Message,
    presentation: &MessagePresentation<'_>,
    cache: &mut RichMediaCache,
    world: &mut World,
) -> WidgetNode {
    let mut node = message_node(message, presentation);
    if presentation.editing.is_some() {
        return node;
    }
    for part in &message.parts {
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
        let available_width = if message.role == MessageRole::User {
            (presentation.reading_width * 0.7)
                .max(presentation.reading_width - 40.0)
                .min(550.0)
                - 32.0
        } else {
            presentation.reading_width - 28.0 - 12.0 - 32.0 - 24.0
        };
        let scale = (available_width.max(1.0) / rendered.width as f32).min(1.0);
        let image = WidgetNode::image(
            rendered.asset_id,
            rendered.width as f32 * scale,
            rendered.height as f32 * scale,
        )
        .with_key(format!("part-{}", part.id.0))
        .with_role("assistant-rich-media");
        let content = node.children.get_mut(1).and_then(|body| {
            if message.role == MessageRole::User {
                body.children.get_mut(0)
            } else {
                Some(body)
            }
        });
        let key = if message.role == MessageRole::User {
            format!("part-{}", part.id.0)
        } else {
            format!("surface-{}", part.id.0)
        };
        if let Some(slot) = content.and_then(|content| {
            content
                .children
                .iter_mut()
                .find(|child| child.key.as_deref() == Some(key.as_str()))
        }) {
            *slot = if message.role == MessageRole::User {
                image
            } else {
                part_surface(part, image, presentation.appearance)
            };
        }
    }
    node
}

fn part_surface(
    part: &MessagePart,
    node: WidgetNode,
    appearance: &AssistantAppearance,
) -> WidgetNode {
    if matches!(&part.content, PartContent::Tool(_)) {
        return node
            .with_style(appearance.tool.clone())
            .with_width(UiLength::Fill(1.0));
    }
    WidgetNode::column([node])
        .with_key(format!("surface-{}", part.id.0))
        .with_role("assistant-response-part")
        .with_style(appearance.section.clone())
        .with_width(UiLength::Fill(1.0))
        .with_padding(UiEdges::all(12.0))
}

fn part_node(
    part: &MessagePart,
    catalog: &GeneratedCatalog,
    reasoning_expanded: bool,
    streaming: bool,
    reading_width: f32,
) -> WidgetNode {
    let node = match &part.content {
        PartContent::Text(text) if streaming => WidgetNode::wrapped_label(text.clone())
            .with_role("assistant-streaming-text")
            .with_width(UiLength::Fill(1.0)),
        PartContent::Text(text) => markdown_node(text, part.id, reading_width),
        PartContent::Reasoning(text) => {
            let mut children = vec![
                WidgetNode::button(if reasoning_expanded {
                    "Hide reasoning"
                } else {
                    "Show reasoning"
                })
                .with_key(format!("reasoning-{}", part.id.0)),
            ];
            if reasoning_expanded {
                children.push(WidgetNode::wrapped_label(text.clone()));
            }
            WidgetNode::column(children)
                .with_role("assistant-reasoning")
                .with_gap(6.0)
        }
        PartContent::ReasoningSummary(reasoning) => {
            let status = match reasoning.status {
                ReasoningStatus::Thinking => "Thinking…",
                ReasoningStatus::Complete => "Reasoning complete",
                ReasoningStatus::Failed => "Reasoning failed",
                ReasoningStatus::Cancelled => "Reasoning stopped",
            };
            let mut muted = UiInlineStyle::default();
            muted.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
            muted.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(12.0));
            let mut children = vec![
                WidgetNode::label(status)
                    .with_key("status")
                    .with_live_region(UiLiveRegion::polite())
                    .with_style(muted),
            ];
            if !reasoning.summary.is_empty() {
                children.push(
                    WidgetNode::wrapped_label(reasoning.summary.clone())
                        .with_key("summary")
                        .with_role("assistant-reasoning-summary")
                        .with_width(UiLength::Fill(1.0)),
                );
            }
            if !reasoning.detail.is_empty() {
                children.push(
                    WidgetNode::button(if reasoning_expanded {
                        "Hide details"
                    } else {
                        "Show details"
                    })
                    .with_key(format!("reasoning-{}", part.id.0)),
                );
                if reasoning_expanded {
                    children.push(WidgetNode::wrapped_label(reasoning.detail.clone()));
                }
            }
            WidgetNode::column(children)
                .with_role("assistant-reasoning-summary-block")
                .with_gap(4.0)
        }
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
        PartContent::Source(source) => WidgetNode::button(format!("Copy link · {}", source.title))
            .with_key(format!("source-{}", part.id.0))
            .with_role("assistant-citation"),
        PartContent::Attachment(file) => {
            WidgetNode::label(format!("{} · {:?}", file.name, file.status))
                .with_role("assistant-attachment")
        }
        PartContent::Generated(control) if catalog.accepts(control) => match &control.value {
            GeneratedValue::Action => WidgetNode::button(control.label.clone()),
            GeneratedValue::Toggle(value) => WidgetNode::switch(control.label.clone(), *value),
            GeneratedValue::Choice { options, selected } => {
                WidgetNode::dropdown(control.label.clone(), options.clone(), *selected)
            }
            GeneratedValue::Text(value) => {
                WidgetNode::text_field(control.label.clone(), value.clone())
            }
            GeneratedValue::Custom(_) => WidgetNode::label("Unavailable interactive content")
                .with_role("assistant-unavailable"),
        },
        PartContent::GeneratedTree(root) if catalog.accepts_tree(root) => {
            WidgetNode::column([generated_tree_node(root, part.id, catalog)])
                .with_role("assistant-generated-tree")
        }
        PartContent::GeneratedTree(_) => {
            WidgetNode::label("Unavailable interactive content").with_role("assistant-unavailable")
        }
        PartContent::Generated(_) => {
            WidgetNode::label("Unavailable interactive content").with_role("assistant-unavailable")
        }
    };
    let width = match &part.content {
        PartContent::Tool(_) => UiLength::Fill(1.0),
        PartContent::Generated(_) => UiLength::Px((reading_width - 40.0).min(260.0)),
        PartContent::GeneratedTree(_) => UiLength::Fill(1.0),
        PartContent::Source(_) => UiLength::Px((reading_width - 40.0).min(220.0)),
        _ => UiLength::Fill(1.0),
    };
    node.with_key(format!("part-{}", part.id.0))
        .with_width(width)
}

fn generated_tree_node(
    node: &GeneratedUiNode,
    part_id: PartId,
    catalog: &GeneratedCatalog,
) -> WidgetNode {
    let children = || {
        node.kind
            .children()
            .iter()
            .map(|child| generated_tree_node(child, part_id, catalog))
    };
    let widget = match &node.kind {
        GeneratedNodeKind::Panel { title, .. } => WidgetNode::column(
            std::iter::once(WidgetNode::label(title.clone()))
                .chain(children())
                .collect::<Vec<_>>(),
        )
        .with_gap(8.0)
        .with_width(UiLength::Fill(1.0)),
        GeneratedNodeKind::Row { .. } => WidgetNode::row(children().collect::<Vec<_>>())
            .with_gap(8.0)
            .with_width(UiLength::Fill(1.0)),
        GeneratedNodeKind::Column { .. } => WidgetNode::column(children().collect::<Vec<_>>())
            .with_gap(8.0)
            .with_width(UiLength::Fill(1.0)),
        GeneratedNodeKind::Label { text } => {
            WidgetNode::wrapped_label(text.clone()).with_width(UiLength::Fill(1.0))
        }
        GeneratedNodeKind::Action { label } => {
            WidgetNode::button(label.clone()).with_width(UiLength::Px(140.0))
        }
        GeneratedNodeKind::Choice {
            label,
            options,
            selected,
        } => WidgetNode::dropdown(label.clone(), options.clone(), *selected)
            .with_width(UiLength::Px(260.0)),
        GeneratedNodeKind::Toggle { label, value } => WidgetNode::row([
            WidgetNode::label(label.clone()).with_width(UiLength::Px(110.0)),
            WidgetNode::switch(label.clone(), *value)
                .with_key(format!("g-{}-{}", part_id.0, node.id)),
        ])
        .with_gap(8.0)
        .with_width(UiLength::Px(170.0)),
        GeneratedNodeKind::Text { label, value } => {
            WidgetNode::text_field(label.clone(), value.clone()).with_width(UiLength::Px(260.0))
        }
        GeneratedNodeKind::Custom { props, .. } => catalog
            .component(&node.catalog_key)
            .map(|component| component.render(props, children().collect()))
            .unwrap_or_else(|| {
                WidgetNode::label("Unavailable interactive content")
                    .with_role("assistant-unavailable")
            }),
    };
    let key = match &node.kind {
        GeneratedNodeKind::Toggle { .. } => format!("g-wrap-{}-{}", part_id.0, node.id),
        _ => format!("g-{}-{}", part_id.0, node.id),
    };
    widget.with_key(key)
}

#[derive(Default)]
struct MarkdownRun {
    text: String,
    strong: bool,
    emphasis: bool,
    code: bool,
    link: Option<usize>,
}

fn push_markdown_run(runs: &mut Vec<MarkdownRun>, text: &mut String, strong: bool, emphasis: bool) {
    if !text.is_empty() {
        runs.push(MarkdownRun {
            text: std::mem::take(text),
            strong,
            emphasis,
            ..Default::default()
        });
    }
}

fn markdown_block(
    runs: &mut Vec<MarkdownRun>,
    heading: bool,
    part_id: PartId,
    max_width: f32,
) -> Option<WidgetNode> {
    let runs = std::mem::take(runs);
    if runs.is_empty() {
        return None;
    }
    let role = if heading {
        "assistant-heading"
    } else {
        "assistant-paragraph"
    };
    if runs
        .iter()
        .all(|run| !run.strong && !run.emphasis && !run.code && run.link.is_none())
    {
        let text: String = runs.into_iter().map(|run| run.text).collect();
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut style = UiInlineStyle::default();
        if heading {
            style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(18.0));
        }
        return Some(
            WidgetNode::wrapped_label(text)
                .with_style(style)
                .with_role(role)
                .with_width(UiLength::Fill(1.0)),
        );
    }
    let total_chars: usize = runs.iter().map(|run| run.text.chars().count()).sum();
    let target_chars = total_chars
        .div_ceil(128)
        .max((max_width * 0.6 / 8.0) as usize)
        .max(16);
    let mut nodes = Vec::new();
    for run in runs {
        if let Some(index) = run.link {
            let mut style = UiInlineStyle::default();
            style.set(
                UiStyleProperty::Background,
                UiStyleValue::Color(bbui_style::Rgba::TRANSPARENT),
            );
            style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
            style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::Accent);
            nodes.push(
                WidgetNode::button(run.text.trim().to_owned())
                    .with_key(format!("markdown-link-{}-{index}", part_id.0))
                    .with_role("assistant-markdown-link")
                    .with_style(style)
                    .with_width(UiLength::Px(
                        (run.text.chars().count() as f32 * 8.0 + 12.0).clamp(48.0, 320.0),
                    )),
            );
            continue;
        }
        let mut style = UiInlineStyle::default();
        if heading || run.strong {
            style.set(
                UiStyleProperty::FontSize,
                UiStyleValue::Scalar(if heading { 18.0 } else { 14.0 }),
            );
        }
        if run.strong {
            style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::Accent);
        } else if run.emphasis {
            style.set_color_token(UiStyleProperty::Foreground, ThemeColorToken::MutedText);
        }
        if run.code {
            style.set_color_token(UiStyleProperty::Background, ThemeColorToken::Surface);
        }
        let role = if run.strong {
            "assistant-markdown-strong"
        } else if run.emphasis {
            "assistant-markdown-emphasis"
        } else if run.code {
            "assistant-markdown-code"
        } else {
            "assistant-markdown-word"
        };
        let mut chunk = String::new();
        let mut chunk_chars = 0;
        for word in run.text.split_inclusive(char::is_whitespace) {
            let word_chars = word.chars().count();
            if !chunk.is_empty() && chunk_chars + word_chars > target_chars {
                nodes.push(markdown_text_chunk(
                    std::mem::take(&mut chunk),
                    &style,
                    role,
                    max_width,
                ));
                chunk_chars = 0;
            }
            chunk.push_str(word);
            chunk_chars += word_chars;
        }
        if !chunk.is_empty() {
            nodes.push(markdown_text_chunk(chunk, &style, role, max_width));
        }
    }
    Some(
        WidgetNode::inline(nodes)
            .with_role(role)
            .with_width(UiLength::Fill(1.0)),
    )
}

fn markdown_text_chunk(
    text: String,
    style: &UiInlineStyle,
    role: &'static str,
    max_width: f32,
) -> WidgetNode {
    let node = if text.chars().count() as f32 * 8.0 <= max_width * 0.8 {
        WidgetNode::label(text)
    } else {
        WidgetNode::wrapped_label(text).with_width(UiLength::Fill(1.0))
    };
    node.with_style(style.clone()).with_role(role)
}

fn markdown_node(source: &str, part_id: PartId, reading_width: f32) -> WidgetNode {
    let max_width = (reading_width - 100.0).max(120.0);
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_MATH);
    let mut children = Vec::new();
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut code: Option<String> = None;
    let mut code_language = String::new();
    let mut heading = false;
    let mut strong = false;
    let mut emphasis = false;
    let mut link_target: Option<(String, usize)> = None;
    let mut link_index = 0;
    let mut list_numbers: Vec<Option<u64>> = Vec::new();
    let mut table_rows = Vec::new();
    let mut table_cells = Vec::new();
    let mut in_table = false;
    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                link_target = Some((dest_url.to_string(), link_index));
                link_index += 1;
            }
            Event::End(TagEnd::Link) => {
                if let Some((url, index)) = link_target.take() {
                    runs.push(MarkdownRun {
                        text: if text.is_empty() {
                            url
                        } else {
                            std::mem::take(&mut text)
                        },
                        link: Some(index),
                        ..Default::default()
                    });
                }
            }
            Event::Start(Tag::Strong) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                strong = true;
            }
            Event::End(TagEnd::Strong) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                strong = false;
            }
            Event::Start(Tag::Emphasis) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                emphasis = true;
            }
            Event::End(TagEnd::Emphasis) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                emphasis = false;
            }
            Event::Start(Tag::List(start)) => list_numbers.push(start),
            Event::End(TagEnd::List(_)) => {
                list_numbers.pop();
            }
            Event::Start(Tag::Item) => {
                if let Some(counter) = list_numbers.last_mut() {
                    if let Some(number) = counter.as_mut() {
                        text.push_str(&format!("{number}. "));
                        *number += 1;
                    } else {
                        text.push_str("• ");
                    }
                }
            }
            Event::TaskListMarker(checked) => text.push_str(if checked { "☑ " } else { "☐ " }),
            Event::Start(Tag::Table(_)) => {
                in_table = true;
                table_rows.clear();
            }
            Event::End(TagEnd::Table) => {
                in_table = false;
                children.push(
                    WidgetNode::column(std::mem::take(&mut table_rows))
                        .with_role("assistant-table")
                        .with_width(UiLength::Fill(1.0))
                        .with_gap(3.0),
                );
            }
            Event::End(TagEnd::TableCell) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                let cell = markdown_block(&mut runs, false, part_id, max_width.min(160.0))
                    .unwrap_or_else(|| WidgetNode::label(" "));
                table_cells.push(
                    WidgetNode::column([cell])
                        .with_width(UiLength::Fill(1.0))
                        .with_padding(UiEdges::all(4.0)),
                );
            }
            Event::End(TagEnd::TableRow) => {
                table_rows.push(
                    WidgetNode::row(std::mem::take(&mut table_cells))
                        .with_width(UiLength::Fill(1.0))
                        .with_gap(4.0),
                );
            }
            Event::Start(Tag::Heading { .. }) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                if let Some(node) = markdown_block(&mut runs, heading, part_id, max_width) {
                    children.push(node);
                }
                heading = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                if let Some(node) = markdown_block(&mut runs, true, part_id, max_width) {
                    children.push(node);
                }
                heading = false;
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                if let Some(node) = markdown_block(&mut runs, heading, part_id, max_width) {
                    children.push(node);
                }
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
                if code.is_none() && !in_table {
                    push_markdown_run(&mut runs, &mut text, strong, emphasis);
                    if let Some(node) = markdown_block(&mut runs, heading, part_id, max_width) {
                        children.push(node);
                    }
                }
            }
            Event::Code(value) | Event::InlineMath(value) | Event::DisplayMath(value)
                if code.is_none() =>
            {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                runs.push(MarkdownRun {
                    text: value.to_string(),
                    code: true,
                    ..Default::default()
                });
            }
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
            Event::SoftBreak => {
                if let Some(code) = code.as_mut() {
                    code.push('\n');
                } else {
                    text.push(' ');
                }
            }
            Event::HardBreak => {
                push_markdown_run(&mut runs, &mut text, strong, emphasis);
                if let Some(node) = markdown_block(&mut runs, heading, part_id, max_width) {
                    children.push(node);
                }
            }
            Event::Rule => children.push(WidgetNode::label("────────").with_role("assistant-rule")),
            _ => {}
        }
    }
    push_markdown_run(&mut runs, &mut text, strong, emphasis);
    if let Some(node) = markdown_block(&mut runs, heading, part_id, max_width) {
        children.push(node);
    }
    WidgetNode::column(children)
        .with_role("assistant-markdown")
        .with_width(UiLength::Fill(1.0))
        .with_gap(5.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestGeneratedComponent;

    impl GeneratedComponent for TestGeneratedComponent {
        fn validate(&self, props: &serde_json::Value) -> bool {
            props.get("label").and_then(serde_json::Value::as_str) == Some("Ready")
        }

        fn render(&self, _props: &serde_json::Value, children: Vec<WidgetNode>) -> WidgetNode {
            WidgetNode::column(
                std::iter::once(WidgetNode::button("Inner action").with_key("host-inner-action"))
                    .chain(children)
                    .collect::<Vec<_>>(),
            )
            .with_role("host-component")
        }

        fn action(
            &self,
            _props: &serde_json::Value,
            event: &WidgetEvent,
        ) -> Option<serde_json::Value> {
            matches!(event, WidgetEvent::Activated { .. })
                .then(|| serde_json::json!({"accepted": true}))
        }
    }

    fn activate(
        view: &mut ConversationView,
        key: &str,
        catalog: &GeneratedCatalog,
    ) -> Option<ConversationAction> {
        let mut world = World::new();
        let target = world.spawn(UiKey(key.into())).id();
        view.route_event(&world, &WidgetEvent::Activated { target }, catalog)
    }

    fn empty() -> ConversationView {
        ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![],
        })
    }

    fn push_change(
        view: &mut ConversationView,
        change: ConversationChange,
    ) -> Result<bool, StreamError> {
        view.apply(ConversationInput::Update(ConversationUpdate {
            thread_id: view.snapshot().thread_id,
            sequence: view.snapshot().sequence + 1,
            change,
        }))
    }

    #[test]
    fn composer_dock_motion_samples_only_during_transition_and_respects_reduced_motion() {
        let mut world = World::new();
        world.insert_resource(Theme::default());
        world.insert_resource(MotionPlayer::default());
        world.insert_resource(UiReducedMotion(true));
        let composer = world.spawn(UiLayoutNode::column(0.0)).id();
        animate_composer_dock(&mut world, composer, -400.0);
        assert_eq!(world.resource::<MotionPlayer>().active_count(), 0);
        assert_eq!(
            world.get::<UiLayoutNode>(composer).unwrap().translation[1],
            0.0
        );

        world.resource_mut::<UiReducedMotion>().0 = false;
        animate_composer_dock(&mut world, composer, -400.0);
        assert_eq!(world.resource::<MotionPlayer>().active_count(), 1);
        bbui_motion::advance_motion_by(&mut world, Duration::ZERO);
        assert_eq!(
            world.get::<UiLayoutNode>(composer).unwrap().translation[1],
            -400.0
        );
        bbui_motion::advance_motion_by(&mut world, Duration::from_millis(140));
        let midway = world.get::<UiLayoutNode>(composer).unwrap().translation[1];
        assert!(midway > -400.0 && midway < 0.0);
        bbui_motion::advance_motion_by(&mut world, Duration::from_millis(140));
        assert_eq!(
            world.get::<UiLayoutNode>(composer).unwrap().translation[1],
            0.0
        );
        assert_eq!(world.resource::<MotionPlayer>().active_count(), 0);
    }

    #[test]
    fn thinking_dots_run_only_while_waiting_and_yield_to_first_content() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(1)),
                parent_id: None,
                parts: vec![
                    MessagePart {
                        id: PartId(1),
                        content: PartContent::ReasoningSummary(ReasoningSummary {
                            summary: String::new(),
                            detail: String::new(),
                            status: ReasoningStatus::Thinking,
                        }),
                    },
                    MessagePart {
                        id: PartId(2),
                        content: PartContent::Text(String::new()),
                    },
                ],
            }],
        });
        let initial = format!("{:?}", view.widget_tree(&GeneratedCatalog::default()));
        assert!(initial.contains("assistant-thinking-indicator"));
        assert!(!initial.contains("assistant-reasoning-summary-block"));
        assert!(!initial.contains("Writing…"));
        push_change(
            &mut view,
            ConversationChange::AppendReasoningDetail {
                message_id: MessageId(1),
                part_id: PartId(1),
                run_id: RunId(1),
                text: "Hidden detail".into(),
            },
        )
        .unwrap();
        assert!(
            format!("{:?}", view.widget_tree(&GeneratedCatalog::default()))
                .contains("assistant-thinking-indicator")
        );
        push_change(
            &mut view,
            ConversationChange::AppendReasoningSummary {
                message_id: MessageId(1),
                part_id: PartId(1),
                run_id: RunId(1),
                text: "Checking".into(),
            },
        )
        .unwrap();
        let summary = format!("{:?}", view.widget_tree(&GeneratedCatalog::default()));
        assert!(!summary.contains("assistant-thinking-indicator"));
        assert!(summary.contains("Checking"));

        let mut answer_first = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(2),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(2),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(2)),
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(3),
                    content: PartContent::Text(String::new()),
                }],
            }],
        });
        assert!(
            format!(
                "{:?}",
                answer_first.widget_tree(&GeneratedCatalog::default())
            )
            .contains("assistant-thinking-indicator")
        );
        push_change(
            &mut answer_first,
            ConversationChange::AppendText {
                message_id: MessageId(2),
                part_id: PartId(3),
                run_id: RunId(2),
                text: "Hello".into(),
            },
        )
        .unwrap();
        let answer = format!(
            "{:?}",
            answer_first.widget_tree(&GeneratedCatalog::default())
        );
        assert!(!answer.contains("assistant-thinking-indicator"));
        assert!(answer.contains("Hello"));
        assert!(answer.contains("Writing…"));
    }

    #[test]
    fn cancelled_run_rejects_late_answer_chunks() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(1)),
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(1),
                    content: PartContent::Text(String::new()),
                }],
            }],
        });
        push_change(
            &mut view,
            ConversationChange::SetStatus {
                message_id: MessageId(1),
                run_id: Some(RunId(1)),
                status: MessageStatus::Cancelled,
            },
        )
        .unwrap();
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::AppendText {
                    message_id: MessageId(1),
                    part_id: PartId(1),
                    run_id: RunId(1),
                    text: "late".into(),
                },
            ),
            Ok(false)
        );
        assert!(matches!(
            &view.snapshot().messages[0].parts[0].content,
            PartContent::Text(text) if text.is_empty()
        ));
    }

    #[test]
    fn streaming_append_reuses_mounted_text_entity() {
        let mut world = World::new();
        world.insert_resource(UiDirty::default());
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(1)),
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(1),
                    content: PartContent::Text("Hello".into()),
                }],
            }],
        });
        let catalog = GeneratedCatalog::default();
        let root = view.widget_tree(&catalog).spawn(&mut world, None).unwrap();
        let mut mount = ConversationMount::new(root, &mut view, &mut world);
        let entity = mount.text_entities[&PartId(1)];
        push_change(
            &mut view,
            ConversationChange::AppendText {
                message_id: MessageId(1),
                part_id: PartId(1),
                run_id: RunId(1),
                text: " world".into(),
            },
        )
        .unwrap();
        mount
            .sync(
                &mut view,
                &catalog,
                &mut RichMediaCache::default(),
                &mut world,
            )
            .unwrap();
        assert_eq!(mount.text_entities[&PartId(1)], entity);
        assert_eq!(world.get::<Label>(entity).unwrap().text, "Hello world");
        assert_eq!(
            world.get::<TextBuffer>(entity).unwrap().as_str(),
            "Hello world"
        );
    }

    #[test]
    fn part_insert_and_text_append_in_one_frame_mounts_new_part() {
        let mut world = World::new();
        world.insert_resource(UiDirty::default());
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(1)),
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(1),
                    content: PartContent::Text("Hello".into()),
                }],
            }],
        });
        let catalog = GeneratedCatalog::default();
        let root = view.widget_tree(&catalog).spawn(&mut world, None).unwrap();
        let mut mount = ConversationMount::new(root, &mut view, &mut world);
        push_change(
            &mut view,
            ConversationChange::UpsertPart {
                message_id: MessageId(1),
                part: MessagePart {
                    id: PartId(2),
                    content: PartContent::Tool(ToolCall {
                        name: "Inspect".into(),
                        summary: "Read?".into(),
                        status: ToolStatus::AwaitingApproval,
                    }),
                },
            },
        )
        .unwrap();
        push_change(
            &mut view,
            ConversationChange::AppendText {
                message_id: MessageId(1),
                part_id: PartId(1),
                run_id: RunId(1),
                text: " world".into(),
            },
        )
        .unwrap();
        mount
            .sync(
                &mut view,
                &catalog,
                &mut RichMediaCache::default(),
                &mut world,
            )
            .unwrap();
        assert!(world.iter_entities().any(|entity| {
            entity
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "approve-2")
        }));
    }

    #[test]
    fn completed_markdown_styles_runs_and_routes_links() {
        let source = "Read **bold**, *emphasis*, and [the guide](https://example.com/guide).\n\n| A | B |\n|---|---|\n| 1 | 2 |";
        let mut view = ConversationView::new(ConversationSnapshot {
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
        let tree = format!("{:?}", view.widget_tree(&GeneratedCatalog::default()));
        assert!(tree.contains("assistant-markdown-strong"));
        assert!(tree.contains("assistant-markdown-emphasis"));
        assert!(tree.contains("assistant-markdown-link"));
        assert!(tree.contains("assistant-table"));
        assert_eq!(
            activate(&mut view, "markdown-link-1-0", &GeneratedCatalog::default()),
            Some(ConversationAction::OpenLink {
                thread_id: ThreadId(1),
                message_id: MessageId(1),
                part_id: PartId(1),
                url: "https://example.com/guide".into(),
            })
        );
    }

    #[test]
    fn long_styled_markdown_uses_bounded_text_chunks() {
        fn count_nodes(node: &WidgetNode) -> usize {
            1 + node.children.iter().map(count_nodes).sum::<usize>()
        }

        let source = format!(
            "{}**important** {}",
            "word ".repeat(2_500),
            "word ".repeat(2_500)
        );
        for width in [240.0, 800.0] {
            let node = markdown_node(&source, PartId(1), width);
            assert!(count_nodes(&node) < 160, "too many Markdown widgets");
            assert!(format!("{node:?}").contains("assistant-markdown-strong"));
        }
    }

    #[test]
    fn thinking_dot_motion_starts_once_and_stops_after_unmount() {
        let mut world = World::new();
        world.insert_resource(MotionPlayer::default());
        world.insert_resource(UiReducedMotion(true));
        let dots: Vec<_> = (0..3)
            .map(|index| world.spawn(UiKey(format!("thinking-dot-1-{index}"))).id())
            .collect();
        let root = world.spawn(UiChildren(dots.clone())).id();
        start_thinking_dots(&mut world, root);
        assert_eq!(world.resource::<MotionPlayer>().active_count(), 0);
        world.resource_mut::<UiReducedMotion>().0 = false;
        start_thinking_dots(&mut world, root);
        start_thinking_dots(&mut world, root);
        assert_eq!(world.resource::<MotionPlayer>().active_count(), 3);
        for dot in dots {
            world.despawn(dot);
        }
        bbui_motion::advance_motion_by(&mut world, Duration::from_millis(16));
        assert_eq!(world.resource::<MotionPlayer>().active_count(), 0);
    }

    #[test]
    fn part_index_tracks_replacement_addition_removal_and_snapshot() {
        let message = |id, part_id| Message {
            id: MessageId(id),
            role: MessageRole::User,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: None,
            parts: vec![MessagePart {
                id: PartId(part_id),
                content: PartContent::Text("value".into()),
            }],
        };
        let mut view = empty();
        push_change(&mut view, ConversationChange::UpsertMessage(message(1, 10))).unwrap();
        assert_eq!(view.part_index.get(&PartId(10)), Some(&(MessageId(1), 0)));
        push_change(&mut view, ConversationChange::UpsertMessage(message(1, 11))).unwrap();
        assert!(!view.part_index.contains_key(&PartId(10)));
        push_change(&mut view, ConversationChange::UpsertMessage(message(2, 10))).unwrap();
        push_change(
            &mut view,
            ConversationChange::UpsertPart {
                message_id: MessageId(2),
                part: MessagePart {
                    id: PartId(12),
                    content: PartContent::Text("next".into()),
                },
            },
        )
        .unwrap();
        assert_eq!(view.part_index.get(&PartId(12)), Some(&(MessageId(2), 1)));
        push_change(&mut view, ConversationChange::RemoveMessage(MessageId(2))).unwrap();
        assert!(!view.part_index.contains_key(&PartId(10)));
        assert!(!view.part_index.contains_key(&PartId(12)));
        view.apply(ConversationInput::Snapshot(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![message(3, 10)],
        }))
        .unwrap();
        assert_eq!(view.part_index.get(&PartId(10)), Some(&(MessageId(3), 0)));
        assert!(!view.part_index.contains_key(&PartId(11)));
    }

    #[test]
    fn custom_component_is_validated_rendered_and_routes_its_own_action() {
        let root = GeneratedUiNode {
            id: 1,
            catalog_key: "host.component".into(),
            kind: GeneratedNodeKind::Custom {
                props: serde_json::json!({"label": "Ready"}),
                children: vec![GeneratedUiNode {
                    id: 2,
                    catalog_key: "host.action".into(),
                    kind: GeneratedNodeKind::Action {
                        label: "Apply".into(),
                    },
                }],
            },
        };
        let mut catalog = GeneratedCatalog::default();
        catalog.register("host.component", TestGeneratedComponent);
        catalog.allow("host.action", GeneratedKind::Action);
        assert!(catalog.accepts_tree(&root));
        assert!(
            format!("{:?}", generated_tree_node(&root, PartId(10), &catalog))
                .contains("host-component")
        );
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(10),
                    content: PartContent::GeneratedTree(root.clone()),
                }],
            }],
        });
        assert_eq!(
            activate(&mut view, "g-10-1", &catalog),
            Some(ConversationAction::GeneratedNode {
                thread_id: ThreadId(1),
                message_id: MessageId(1),
                part_id: PartId(10),
                node_id: 1,
                value: GeneratedValue::Custom(serde_json::json!({"accepted": true})),
            })
        );
        assert!(matches!(
            activate(&mut view, "g-10-2", &catalog),
            Some(ConversationAction::GeneratedNode {
                node_id: 2,
                value: GeneratedValue::Action,
                ..
            })
        ));
        let mut world = World::new();
        view.widget_tree(&catalog).spawn(&mut world, None).unwrap();
        let inner = world
            .iter_entities()
            .find(|entity| {
                entity
                    .get::<UiKey>()
                    .is_some_and(|key| key.0 == "host-inner-action")
            })
            .map(|entity| entity.id())
            .unwrap();
        assert_eq!(
            view.route_event(&world, &WidgetEvent::Activated { target: inner }, &catalog),
            Some(ConversationAction::GeneratedNode {
                thread_id: ThreadId(1),
                message_id: MessageId(1),
                part_id: PartId(10),
                node_id: 1,
                value: GeneratedValue::Custom(serde_json::json!({"accepted": true})),
            })
        );
        world.entity_mut(inner).remove::<UiKey>();
        assert!(matches!(
            view.route_event(&world, &WidgetEvent::Activated { target: inner }, &catalog),
            Some(ConversationAction::GeneratedNode { node_id: 1, .. })
        ));
        assert!(!GeneratedCatalog::default().accepts_tree(&root));
        let mut invalid = root;
        if let GeneratedNodeKind::Custom { props, .. } = &mut invalid.kind {
            *props = serde_json::json!({"label": "Rejected"});
        }
        assert!(!catalog.accepts_tree(&invalid));
    }

    #[test]
    fn complete_media_part_renders_while_message_is_streaming() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(1)),
                parent_id: None,
                parts: vec![
                    MessagePart {
                        id: PartId(1),
                        content: PartContent::Text(String::new()),
                    },
                    MessagePart {
                        id: PartId(2),
                        content: PartContent::Math {
                            source: "E = mc^2".into(),
                            display: true,
                        },
                    },
                ],
            }],
        });
        let mut world = World::new();
        world.insert_resource(bbui_render::ImageRegistry::default());
        world.insert_resource(bevy_asset::Assets::<bevy_image::Image>::default());
        let mut cache = RichMediaCache::default();
        cache
            .render(RichMediaKind::DisplayMath, "E = mc^2")
            .unwrap();
        let tree =
            view.widget_tree_with_media(&GeneratedCatalog::default(), &mut cache, &mut world);
        assert!(format!("{tree:?}").contains("assistant-rich-media"));
        assert_eq!(cache.render_count, 1);
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::AppendText {
                    message_id: MessageId(1),
                    part_id: PartId(2),
                    run_id: RunId(1),
                    text: "invalid".into(),
                },
            ),
            Err(StreamError::InvalidTarget)
        );
    }

    #[test]
    fn empty_thread_centers_composer_then_docks_it_after_first_message() {
        let mut view = empty();
        let catalog = GeneratedCatalog::default();
        let tree = view.widget_tree(&catalog);
        let body = &tree.root.children[1];
        assert_eq!(body.key.as_deref(), Some("assistant-body"));
        assert_eq!(
            body.children[0].key.as_deref(),
            Some("assistant-empty-region")
        );
        assert_eq!(
            body.children[0].layout.unwrap().justify_content,
            UiJustify::End
        );
        assert_eq!(
            body.children[0].layout.unwrap().size.height,
            UiLength::Fill(1.0)
        );
        assert_eq!(
            body.children[2].layout.unwrap().size.height,
            UiLength::Fill(1.0)
        );
        assert_eq!(
            body.children[1].children[0].key.as_deref(),
            Some("composer")
        );
        assert!(format!("{:?}", body.children[0]).contains("Start a conversation"));

        push_change(
            &mut view,
            ConversationChange::UpsertMessage(Message {
                id: MessageId(1),
                role: MessageRole::User,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(1),
                    content: PartContent::Text("Hello".into()),
                }],
            }),
        )
        .unwrap();
        let tree = view.widget_tree(&catalog);
        let body = &tree.root.children[1];
        assert_eq!(body.layout.unwrap().justify_content, UiJustify::Start);
        assert_eq!(
            body.children[0].layout.unwrap().size.height,
            UiLength::Fill(1.0)
        );
        assert_eq!(
            body.children[1].children[0].key.as_deref(),
            Some("composer")
        );
        assert!(!format!("{:?}", body.children[0]).contains("Start a conversation"));
    }

    #[test]
    fn reasoning_summary_streams_independently_and_rejects_stale_run() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Streaming,
                run_id: Some(RunId(7)),
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(2),
                    content: PartContent::ReasoningSummary(ReasoningSummary {
                        summary: String::new(),
                        detail: String::new(),
                        status: ReasoningStatus::Thinking,
                    }),
                }],
            }],
        });
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::AppendReasoningSummary {
                    message_id: MessageId(1),
                    part_id: PartId(2),
                    run_id: RunId(7),
                    text: "Checking files".into(),
                },
            ),
            Ok(true)
        );
        let visible_revision = view.revision;
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::AppendReasoningDetail {
                    message_id: MessageId(1),
                    part_id: PartId(2),
                    run_id: RunId(7),
                    text: "Read the workspace tree".into(),
                },
            ),
            Ok(false)
        );
        assert_eq!(view.revision, visible_revision);
        let tree = format!("{:?}", view.widget_tree(&GeneratedCatalog::default()).root);
        assert!(tree.contains("Checking files"));
        assert!(!tree.contains("Read the workspace tree"));
        assert_eq!(
            activate(&mut view, "reasoning-2", &GeneratedCatalog::default()),
            None
        );
        let expanded = format!("{:?}", view.widget_tree(&GeneratedCatalog::default()).root);
        assert!(expanded.contains("Read the workspace tree"));
        let expanded_revision = view.revision;
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::AppendReasoningDetail {
                    message_id: MessageId(1),
                    part_id: PartId(2),
                    run_id: RunId(7),
                    text: " and tests".into(),
                },
            ),
            Ok(true)
        );
        assert!(view.revision > expanded_revision);
        assert!(
            format!("{:?}", view.widget_tree(&GeneratedCatalog::default()).root)
                .contains("Read the workspace tree and tests")
        );
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::SetReasoningStatus {
                    message_id: MessageId(1),
                    part_id: PartId(2),
                    run_id: RunId(7),
                    status: ReasoningStatus::Complete,
                },
            ),
            Ok(true)
        );
        assert!(
            format!("{:?}", view.widget_tree(&GeneratedCatalog::default()).root)
                .contains("Reasoning complete")
        );
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::AppendReasoningSummary {
                    message_id: MessageId(1),
                    part_id: PartId(2),
                    run_id: RunId(7),
                    text: "late".into(),
                },
            ),
            Ok(false)
        );
        assert!(!view.needs_snapshot());
        assert_eq!(view.snapshot().sequence, 5);
        assert_eq!(
            push_change(
                &mut view,
                ConversationChange::SetStatus {
                    message_id: MessageId(1),
                    run_id: Some(RunId(7)),
                    status: MessageStatus::Complete,
                },
            ),
            Ok(true)
        );
        let serialized = view.snapshot().to_json().unwrap();
        assert_eq!(
            ConversationSnapshot::from_json(&serialized).unwrap(),
            view.snapshot().clone()
        );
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
                    run_id: RunId(1),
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
    fn generated_tree_requires_approved_unique_nodes_and_routes_stable_child_ids() {
        let mut root = GeneratedUiNode {
            id: 1,
            catalog_key: "panel".into(),
            kind: GeneratedNodeKind::Panel {
                title: "Preferences".into(),
                children: vec![GeneratedUiNode {
                    id: 2,
                    catalog_key: "row".into(),
                    kind: GeneratedNodeKind::Row {
                        children: vec![
                            GeneratedUiNode {
                                id: 3,
                                catalog_key: "choice".into(),
                                kind: GeneratedNodeKind::Choice {
                                    label: "View mode".into(),
                                    options: vec!["Compact".into(), "Comfortable".into()],
                                    selected: Some(1),
                                },
                            },
                            GeneratedUiNode {
                                id: 4,
                                catalog_key: "toggle".into(),
                                kind: GeneratedNodeKind::Toggle {
                                    label: "Details".into(),
                                    value: false,
                                },
                            },
                        ],
                    },
                }],
            },
        };
        let mut catalog = GeneratedCatalog::default();
        catalog.allow("panel", GeneratedKind::Panel);
        catalog.allow("row", GeneratedKind::Row);
        catalog.allow("choice", GeneratedKind::Choice);
        catalog.allow("toggle", GeneratedKind::Toggle);
        assert!(catalog.accepts_tree(&root));
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::Assistant,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(8),
                    content: PartContent::GeneratedTree(root.clone()),
                }],
            }],
        });
        let tree = format!("{:?}", view.widget_tree(&catalog).root);
        assert!(tree.contains("Preferences"));
        assert!(tree.contains("g-8-3"));
        let mut world = World::new();
        let target = world.spawn(UiKey("g-8-3".into())).id();
        let change = WidgetEvent::ValueChanged {
            target,
            before: WidgetValue::Option(Some(1)),
            after: WidgetValue::Option(Some(0)),
        };
        assert_eq!(
            view.route_event(&world, &change, &catalog),
            Some(ConversationAction::GeneratedNode {
                thread_id: ThreadId(1),
                message_id: MessageId(1),
                part_id: PartId(8),
                node_id: 3,
                value: GeneratedValue::Choice {
                    options: vec!["Compact".into(), "Comfortable".into()],
                    selected: Some(0),
                },
            })
        );
        assert_eq!(
            view.route_event(
                &world,
                &WidgetEvent::ValueChanged {
                    target,
                    before: WidgetValue::Option(Some(1)),
                    after: WidgetValue::Option(Some(9)),
                },
                &catalog,
            ),
            None
        );
        let denied = GeneratedCatalog::default();
        assert!(!denied.accepts_tree(&root));
        assert!(
            format!("{:?}", view.widget_tree(&denied).root)
                .contains("Unavailable interactive content")
        );
        assert_eq!(view.route_event(&world, &change, &denied), None);

        if let GeneratedNodeKind::Row { children } = &mut root.kind.children_mut()[0].kind {
            children[1].id = 3;
        }
        assert!(!catalog.accepts_tree(&root));
    }

    #[test]
    fn snapshot_round_trip() {
        let snapshot = empty().snapshot;
        let json = snapshot.to_json().unwrap();
        assert_eq!(ConversationSnapshot::from_json(&json).unwrap(), snapshot);
    }

    #[test]
    fn rejects_duplicate_part_ids_in_restored_snapshot() {
        let mut snapshot = empty().snapshot;
        snapshot.messages.push(Message {
            id: MessageId(1),
            role: MessageRole::User,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: None,
            parts: vec![MessagePart {
                id: PartId(1),
                content: PartContent::Text("a".into()),
            }],
        });
        snapshot.messages.push(Message {
            id: MessageId(2),
            role: MessageRole::Assistant,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: Some(MessageId(1)),
            parts: vec![MessagePart {
                id: PartId(1),
                content: PartContent::Text("b".into()),
            }],
        });
        assert_eq!(snapshot.validate(), Err(StreamError::InvalidSnapshot));
        assert!(ConversationSnapshot::from_json(&snapshot.to_json().unwrap()).is_err());
    }

    #[test]
    fn rejects_part_id_collisions_in_updates() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![Message {
                id: MessageId(1),
                role: MessageRole::User,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: None,
                parts: vec![MessagePart {
                    id: PartId(1),
                    content: PartContent::Text("a".into()),
                }],
            }],
        });
        assert_eq!(
            view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence: 1,
                change: ConversationChange::UpsertMessage(Message {
                    id: MessageId(2),
                    role: MessageRole::Assistant,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: Some(MessageId(1)),
                    parts: vec![MessagePart {
                        id: PartId(1),
                        content: PartContent::Text("b".into())
                    }]
                }),
            })),
            Err(StreamError::InvalidTarget)
        );
        assert!(view.needs_snapshot());
    }

    #[test]
    fn removing_a_message_removes_its_descendants() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![
                Message {
                    id: MessageId(1),
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: None,
                    parts: vec![],
                },
                Message {
                    id: MessageId(2),
                    role: MessageRole::Assistant,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: Some(MessageId(1)),
                    parts: vec![],
                },
                Message {
                    id: MessageId(3),
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: Some(MessageId(2)),
                    parts: vec![],
                },
            ],
        });
        assert_eq!(
            view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence: 1,
                change: ConversationChange::RemoveMessage(MessageId(2))
            })),
            Ok(true)
        );
        assert_eq!(
            view.snapshot
                .messages
                .iter()
                .map(|message| message.id)
                .collect::<Vec<_>>(),
            vec![MessageId(1)]
        );
    }

    #[test]
    fn generated_actions_require_approval_and_valid_choice() {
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
                    catalog_key: "allowed.action".into(),
                    label: "Run".into(),
                    value: GeneratedValue::Action,
                }),
            }],
        });
        view.rebuild_indexes();
        assert_eq!(
            activate(&mut view, "part-2", &GeneratedCatalog::default()),
            None
        );
        let mut catalog = GeneratedCatalog::default();
        catalog.allow("allowed.action", GeneratedKind::Action);
        assert!(matches!(
            activate(&mut view, "part-2", &catalog),
            Some(ConversationAction::Generated { .. })
        ));
    }

    #[test]
    fn composer_edit_citation_and_reasoning_actions_route() {
        let mut view = ConversationView::new(ConversationSnapshot {
            thread_id: ThreadId(1),
            sequence: 0,
            messages: vec![
                Message {
                    id: MessageId(1),
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: None,
                    parts: vec![MessagePart {
                        id: PartId(1),
                        content: PartContent::Text("old".into()),
                    }],
                },
                Message {
                    id: MessageId(2),
                    role: MessageRole::Assistant,
                    status: MessageStatus::Complete,
                    run_id: None,
                    parent_id: Some(MessageId(1)),
                    parts: vec![
                        MessagePart {
                            id: PartId(2),
                            content: PartContent::Text("answer".into()),
                        },
                        MessagePart {
                            id: PartId(3),
                            content: PartContent::Source(Citation {
                                title: "Source".into(),
                                url: "https://example.test".into(),
                            }),
                        },
                        MessagePart {
                            id: PartId(4),
                            content: PartContent::Reasoning("thinking".into()),
                        },
                    ],
                },
            ],
        });
        let catalog = GeneratedCatalog::default();
        assert_eq!(
            activate(&mut view, "attach", &catalog),
            Some(ConversationAction::RequestAttachment {
                thread_id: ThreadId(1)
            })
        );
        view.set_composer_attachments(vec![Attachment {
            id: AttachmentId(9),
            name: "note.txt".into(),
            media_type: "text/plain".into(),
            status: AttachmentStatus::Ready,
        }]);
        view.draft = "question".into();
        assert_eq!(
            activate(&mut view, "send", &catalog),
            Some(ConversationAction::Send {
                thread_id: ThreadId(1),
                text: "question".into(),
                attachments: vec![AttachmentId(9)],
            })
        );
        assert!(view.composer_attachments().is_empty());
        view.draft = "keyboard question".into();
        assert_eq!(
            activate(&mut view, "draft", &catalog),
            Some(ConversationAction::Send {
                thread_id: ThreadId(1),
                text: "keyboard question".into(),
                attachments: vec![],
            })
        );
        assert_eq!(
            activate(&mut view, "source-3", &catalog),
            Some(ConversationAction::OpenSource {
                thread_id: ThreadId(1),
                message_id: MessageId(2),
                part_id: PartId(3),
                url: "https://example.test".into(),
            })
        );
        assert_eq!(activate(&mut view, "reasoning-4", &catalog), None);
        assert!(view.expanded_reasoning.contains(&PartId(4)));
        assert_eq!(activate(&mut view, "edit-1", &catalog), None);
        let mut world = World::new();
        let target = world.spawn(UiKey("edit-draft-1".into())).id();
        assert_eq!(
            view.route_event(
                &world,
                &WidgetEvent::TextChanged {
                    target,
                    text: "revised".into()
                },
                &catalog
            ),
            None
        );
        assert_eq!(
            activate(&mut view, "save-1", &catalog),
            Some(ConversationAction::Edit {
                thread_id: ThreadId(1),
                message_id: MessageId(1),
                text: "revised".into(),
            })
        );
    }

    #[test]
    fn completed_tool_cannot_be_approved_again() {
        let mut view = empty();
        view.snapshot.messages.push(Message {
            id: MessageId(1),
            role: MessageRole::Assistant,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: None,
            parts: vec![MessagePart {
                id: PartId(2),
                content: PartContent::Tool(ToolCall {
                    name: "Read".into(),
                    summary: "done".into(),
                    status: ToolStatus::Complete,
                }),
            }],
        });
        view.rebuild_indexes();
        assert_eq!(
            activate(&mut view, "approve-2", &GeneratedCatalog::default()),
            None
        );
    }

    #[test]
    fn voice_control_exposes_host_commands_without_audio_services() {
        let mut view = empty();
        let catalog = GeneratedCatalog::default();
        assert_eq!(activate(&mut view, "voice", &catalog), None);
        view.set_voice_state(VoiceState::Idle);
        assert_eq!(
            activate(&mut view, "voice", &catalog),
            Some(ConversationAction::Voice {
                thread_id: ThreadId(1),
                command: VoiceCommand::StartDictation
            })
        );
        view.set_voice_state(VoiceState::Listening);
        assert_eq!(
            activate(&mut view, "voice", &catalog),
            Some(ConversationAction::Voice {
                thread_id: ThreadId(1),
                command: VoiceCommand::StopDictation
            })
        );
        view.set_voice_state(VoiceState::Idle);
        view.snapshot.messages.push(Message {
            id: MessageId(1),
            role: MessageRole::Assistant,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: None,
            parts: vec![],
        });
        view.rebuild_indexes();
        assert_eq!(
            activate(&mut view, "speak-1", &catalog),
            Some(ConversationAction::Voice {
                thread_id: ThreadId(1),
                command: VoiceCommand::PlayMessage(MessageId(1))
            })
        );
    }

    #[test]
    fn retry_branches_are_selectable_and_history_is_bounded() {
        let mut view = empty();
        view.snapshot.messages.push(Message {
            id: MessageId(1),
            role: MessageRole::User,
            status: MessageStatus::Complete,
            run_id: None,
            parent_id: None,
            parts: vec![],
        });
        for id in 2..=3 {
            view.snapshot.messages.push(Message {
                id: MessageId(id),
                role: MessageRole::Assistant,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: Some(MessageId(1)),
                parts: vec![],
            });
        }
        view.branches = branch_index(&view.snapshot);
        view.rebuild_indexes();
        assert_eq!(
            view.displayed_messages()
                .iter()
                .map(|message| message.id)
                .collect::<Vec<_>>(),
            vec![MessageId(1), MessageId(3)]
        );
        assert_eq!(
            activate(&mut view, "branch-3", &GeneratedCatalog::default()),
            Some(ConversationAction::SelectBranch {
                thread_id: ThreadId(1),
                message_id: MessageId(2)
            })
        );
        assert_eq!(
            view.displayed_messages()
                .iter()
                .map(|message| message.id)
                .collect::<Vec<_>>(),
            vec![MessageId(1), MessageId(2)]
        );
        assert_eq!(
            view.apply(ConversationInput::Update(ConversationUpdate {
                thread_id: ThreadId(1),
                sequence: 1,
                change: ConversationChange::RemoveMessage(MessageId(2)),
            })),
            Ok(true)
        );
        assert_eq!(
            view.displayed_messages()
                .iter()
                .map(|message| message.id)
                .collect::<Vec<_>>(),
            vec![MessageId(1), MessageId(3)]
        );
        for id in 4..=1003 {
            view.snapshot.messages.push(Message {
                id: MessageId(id),
                role: MessageRole::User,
                status: MessageStatus::Complete,
                run_id: None,
                parent_id: None,
                parts: vec![],
            });
        }
        assert_eq!(view.visible_start(), 970);
        assert_eq!(
            activate(&mut view, "load-earlier", &GeneratedCatalog::default()),
            None
        );
        assert_eq!(view.visible_start(), 938);
    }
}
