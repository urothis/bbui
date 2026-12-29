//! Bevy-facing event handlers and transaction records for reusable widgets.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use crate::visual_effects::switch_role_shape;
use crate::{
    Badge, BadgeContent, Button, Canvas, CenteredTextFit, Checkbox, CheckboxTreatment,
    CheckboxValue, ChoiceTabSemantics, ChoiceTabs, ChoiceTabsCorners, ChoiceTabsTreatment,
    ChoiceTabsVariant, ColorChannel, ColorRamp, Combobox, ControlFrameTreatment, CurveEditor,
    DataTable, Dropdown, DropdownOptionControl, DropdownPopupMetrics, DropdownPopupState,
    DropdownTreatment, FileBrowser, FileSort, FileView, HsvColorEditor, HsvColorEditorState,
    HsvColorField, IconButton, IconButtonAsset, IndicatorGradient, IndicatorTone, InputGroup,
    Interpolation, KeyboardHint, Label, LabelPaintColor, LinkEndpoint, ListModel, MenuControl,
    MenuDisplay, MenuItemControl, MeterValue, MeterValueText, NodeCategory, NodeGraph,
    NodeGraphError, NodeGraphTypeRegistry, NodeId, NodeModel, NodeSocket,
    NumericExpressionVariables, NumericField, NumericFieldKind, NumericValue, Panel, PanelGroup,
    PanelHeaderLayout, PopoverPanel, PreviewGrid, Progress, RadioGroup, RangeSlider, RangeThumb,
    Slider, SocketDirection, SocketId, SocketPlacement, SocketType, SwitchMotion,
    SwitchRoleRegistry, SwitchVisuals, Tag, TagAppearance, TextArea, TextField, Tooltip, TreeModel,
    UiEffectColor, UiVisualEffects, WidgetPaintOwner, WidgetTree,
    declarative::{
        CollectionEditorState, CollectionItemControl, CollectionItemKind, ColorRampEditorState,
        DataTableCellControl, DataTableHeaderControl, FileBrowserItem, FileBrowserViewState,
        NodeGraphEditorState, NodeGraphGesture, NodeGraphLinkControl, NodeGraphNodeControl,
        NodeGraphSocketControl, RadioOptionControl, TableHeaderFace,
    },
    gestures::{NumericGesture, NumericModifiers, NumericTarget},
    menus::{PopupSide, PopupState},
};
use bbui_core::{
    TextSelection, UiChildren, UiComponentSummaryCache, UiDirty, UiDirtyBatch, UiDirtyDomain,
    UiEnabled, UiFocus, UiFocusable, UiHitBox, UiKey, UiKeyCode, UiLiveRegion, UiModifiers, UiNode,
    UiParent, UiPointerButton, UiRect, UiRoutedEvent, UiRoutedEvents, UiSystems, UiTab, UiVisible,
    detach_from_parent, is_interactable, is_interactable_in_window, set_parent,
    ui_components_changed_since,
};
use bbui_layout::{
    Rect, UiContentReveal, UiFixedLayoutRoot, UiLayoutMode, UiLayoutNode, UiLayoutResult,
    UiLayoutRoot, UiWheelHandled, UiWrapRowsIntrinsic,
};
use bbui_render::{
    ClipRect, DisplayList, DrawItem, Primitive, TextEffectRender, TextRenderStyle,
    WidgetFragmentBatchGroup, WidgetRenderFragment,
};
use bbui_style::{
    EditorRole, Rgba, Theme, ThemeColorToken, ThemeMotionToken, UiClasses, UiComputedStyle,
    UiInlineStyle, UiRole, UiStylePaintOnlyOutputs, UiStyleProperty, UiStyleSheet, UiStyleState,
    UiStyleValue, set_ui_style_state,
};
use bbui_text::{
    BevyTextLayoutConfig, TextLayout, UiFontAsset, UiFontFace, UiReadOnly, UiSubmitOnEnter,
    UiTextLayout, resolve_text_font, ui_default_text_font,
};
use bbui_text_internal::TextBuffer;
use bevy_app::{App, Update};
use bevy_asset::Assets;
use bevy_ecs::change_detection::Mut;
use bevy_ecs::change_detection::Tick;
use bevy_ecs::component::ComponentId;
use bevy_ecs::lifecycle::{Add, Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::prelude::*;
use bevy_ecs::query::{QueryFilter, QueryState};
use bevy_ecs::system::SystemParam;
use bevy_text::{
    Font, FontCx, FontSize, LayoutCx, LetterSpacing, LineBreak, LineHeight, TextFont, TextPipeline,
};

mod keypad;
pub use keypad::KeypadKey;
mod records;
pub use records::*;

/// The resolved geometry and ordering shared by a registered widget painter.
/// A plugin reads this after `collect_widget_paint`, then publishes a keyed
/// `WidgetRenderFragment` without traversing the hierarchy itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidgetPaintContext {
    pub rect: Rect,
    pub clip: ClipRect,
    pub z: i32,
    pub order: u64,
    pub target_camera: Option<Entity>,
}

pub fn widget_paint_context(world: &World, entity: Entity) -> Option<WidgetPaintContext> {
    let layout = world.get::<UiLayoutResult>(entity)?;
    let order = world.get_resource::<WidgetPaintCache>()?.order(entity)?;
    let target_camera = world
        .get::<bevy_camera::Camera>(layout.window)
        .map(|_| layout.window);
    WidgetPaintContext::from_layout(layout, order, target_camera)
}

/// Resolve the inherited theme and entity style for a package-owned painter.
/// Call this only when rebuilding a dirty fragment.
pub fn widget_paint_theme(world: &World, entity: Entity) -> Theme {
    styled_theme(world, entity, bbui_style::theme_for_entity(world, entity))
}

impl WidgetPaintContext {
    pub fn from_layout(
        layout: &UiLayoutResult,
        order: u64,
        target_camera: Option<Entity>,
    ) -> Option<Self> {
        let clip = layout
            .clip
            .map_or(Some(layout.rect), |clip| clip.intersection(layout.rect))?;
        Some(Self {
            rect: layout.rect,
            clip: ClipRect::from(clip),
            z: layout.z,
            order,
            target_camera,
        })
    }

    pub fn fragment(self, entity: Entity, items: Vec<DrawItem>) -> WidgetRenderFragment {
        WidgetRenderFragment {
            entity,
            order: self.order,
            target_camera: self.target_camera,
            items,
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct TextEditDraft {
    window: Entity,
    before: String,
    before_selection: TextSelection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TextSnapshot {
    text: String,
    selection: TextSelection,
}

mod checkbox_paint;
use checkbox_paint::*;
mod input_group;
use input_group::*;

mod switches;
use switches::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumericScrubPhase {
    Selecting,
    Scrubbing,
}

#[derive(Debug)]
struct NumericScrub {
    entity: Entity,
    targets: Vec<Entity>,
    starts: Vec<NumericValue>,
    engine: NumericScrubEngine,
    phase: NumericScrubPhase,
    last_position: [f32; 2],
    pending_x: f64,
    kind: NumericFieldKind,
    unit: Option<String>,
}

#[derive(Debug)]
enum NumericScrubEngine {
    Float {
        target_specs: Vec<NumericTarget>,
        gesture: NumericGesture,
        pending_moves: Vec<(f64, NumericModifiers)>,
    },
    Exact {
        motion: f64,
    },
}

#[derive(Debug, Clone, Copy)]
struct SliderDrag {
    target: Entity,
    before: NumericValue,
    min: Option<NumericValue>,
    max: Option<NumericValue>,
    track_left: f32,
    track_right: f32,
}

#[derive(Debug, Clone, Copy)]
struct RangeSliderDrag {
    target: Entity,
    before: [f64; 2],
    bounds: [f64; 2],
    thumb: RangeThumb,
    track_left: f32,
    track_right: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorRampDragKind {
    Stop(u64),
    Channel { stop: u64, channel: ColorChannel },
}

#[derive(Debug)]
struct ColorRampDrag {
    target: Entity,
    before: ColorRamp,
    kind: ColorRampDragKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HsvColorDragKind {
    Wheel,
    Value,
    Alpha,
}

#[derive(Debug)]
struct HsvColorDrag {
    target: Entity,
    before: HsvColorEditor,
    kind: HsvColorDragKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CurveEditorDragKind {
    Point(u64),
    LeftHandle(u64),
    RightHandle(u64),
    Pan,
}

#[derive(Debug)]
struct CurveEditorDrag {
    target: Entity,
    before: CurveEditor,
    kind: CurveEditorDragKind,
}

#[derive(Debug)]
struct CollectionDrag {
    owner: Entity,
    id: u64,
    kind: CollectionItemKind,
    source: Entity,
    start: [f32; 2],
    before: String,
    dragging: bool,
}

#[derive(Debug)]
struct DataTableResizeDrag {
    owner: Entity,
    source: Entity,
    column: usize,
    start_x: f32,
    start_width: f32,
    before: String,
    changed: bool,
}

#[derive(Debug)]
struct PanelReorderGesture {
    group: Entity,
    source: Entity,
    persistence_key: String,
    moving_key: String,
    before: Vec<String>,
    current: Vec<String>,
    slots: Vec<(String, f32)>,
}

#[derive(Resource, Debug, Default)]
pub struct WidgetInteractionState {
    selections: HashMap<Entity, selection::SelectionModel>,
    link_presses: HashMap<Entity, events::InlinePress>,
    modifiers: HashMap<Entity, UiModifiers>,
    pressed_buttons: HashMap<Entity, Entity>,
    checkbox_paints: HashMap<Entity, PaintTransaction>,
    numeric_scrubs: HashMap<Entity, NumericScrub>,
    slider_drags: HashMap<Entity, SliderDrag>,
    range_slider_drags: HashMap<Entity, RangeSliderDrag>,
    color_ramp_drags: HashMap<Entity, ColorRampDrag>,
    hsv_color_drags: HashMap<Entity, HsvColorDrag>,
    curve_editor_drags: HashMap<Entity, CurveEditorDrag>,
    collection_drags: HashMap<Entity, CollectionDrag>,
    data_table_resize_drags: HashMap<Entity, DataTableResizeDrag>,
    panel_reorders: HashMap<Entity, PanelReorderGesture>,
}

impl WidgetInteractionState {
    fn paint_targets(&self) -> HashSet<Entity> {
        let mut targets = HashSet::new();
        for transaction in self.checkbox_paints.values() {
            targets.extend(transaction.visited.iter().copied());
        }
        for scrub in self.numeric_scrubs.values() {
            targets.extend(scrub.targets.iter().copied());
            targets.insert(scrub.entity);
        }
        targets.extend(self.slider_drags.values().map(|drag| drag.target));
        targets.extend(self.range_slider_drags.values().map(|drag| drag.target));
        targets.extend(self.color_ramp_drags.values().map(|drag| drag.target));
        targets.extend(self.hsv_color_drags.values().map(|drag| drag.target));
        targets.extend(self.curve_editor_drags.values().map(|drag| drag.target));
        for drag in self.collection_drags.values() {
            targets.extend([drag.owner, drag.source]);
        }
        for drag in self.data_table_resize_drags.values() {
            targets.extend([drag.owner, drag.source]);
        }
        for drag in self.panel_reorders.values() {
            targets.extend([drag.group, drag.source]);
        }
        targets
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FocusTargetSnapshot {
    window: Entity,
    focused: Option<Entity>,
    hovered: Option<Entity>,
    captured: Option<Entity>,
}

struct PaintFragmentGuard<'a> {
    fragment_entities: &'a mut HashSet<Entity>,
    changed_outputs: &'a mut HashMap<Entity, WidgetRenderFragment>,
    removed_fragments: &'a mut HashSet<Entity>,
    entity: Entity,
    fragment: Option<WidgetRenderFragment>,
}

#[derive(Debug, Clone, PartialEq)]
struct NodeGraphChromeStamp {
    graph_counts: (usize, usize),
    pan: [u32; 2],
    zoom: u32,
    gesture: NodeGraphEditorState,
    label: String,
    rect: [u32; 4],
    clip: Option<[u32; 4]>,
    z: i32,
    dpi_scale: u32,
    camera: Option<Entity>,
    theme: String,
    canvas_surface: [u32; 4],
}

#[derive(Debug, Clone)]
struct NodeGraphOutputLabelMeasurements {
    signature: String,
    widths: HashMap<usize, f32>,
}

fn node_graph_chrome_stamp(
    graph: &NodeGraph,
    state: &NodeGraphEditorState,
    label: &str,
    layout: UiLayoutResult,
    camera: Option<Entity>,
    theme: &Theme,
    canvas_surface: Rgba,
) -> NodeGraphChromeStamp {
    let rect_bits = |rect: Rect| {
        [
            rect.x.to_bits(),
            rect.y.to_bits(),
            rect.width.to_bits(),
            rect.height.to_bits(),
        ]
    };
    NodeGraphChromeStamp {
        graph_counts: (graph.nodes.len(), graph.links.len()),
        pan: [graph.pan[0].to_bits(), graph.pan[1].to_bits()],
        zoom: graph.zoom.to_bits(),
        gesture: state.clone(),
        label: label.to_owned(),
        rect: rect_bits(layout.rect),
        clip: layout.clip.map(rect_bits),
        z: layout.z,
        dpi_scale: layout.dpi_scale.to_bits(),
        camera,
        theme: format!("{theme:?}"),
        canvas_surface: [
            canvas_surface.0.to_bits(),
            canvas_surface.1.to_bits(),
            canvas_surface.2.to_bits(),
            canvas_surface.3.to_bits(),
        ],
    }
}

impl Drop for PaintFragmentGuard<'_> {
    fn drop(&mut self) {
        let Some(fragment) = self.fragment.take() else {
            return;
        };
        if !fragment.items.is_empty() {
            self.removed_fragments.remove(&self.entity);
            self.fragment_entities.insert(self.entity);
            self.changed_outputs.insert(self.entity, fragment);
        }
    }
}

#[derive(Resource, Debug, Default)]
pub struct WidgetPaintCache {
    prepared: bool,
    focus_active_window: Option<Entity>,
    focus_targets: Vec<FocusTargetSnapshot>,
    interaction_targets: HashSet<Entity>,
    node_graph_chrome_stamps: HashMap<Entity, NodeGraphChromeStamp>,
    node_graph_output_measurements:
        HashMap<Entity, HashMap<NodeId, NodeGraphOutputLabelMeasurements>>,
    text_measurements: HashMap<Entity, (String, f32)>,
    shared_text_measurements: HashMap<String, f32>,
    shared_text_measurement_order: VecDeque<String>,
    fragments: HashSet<Entity>,
    checkbox_static_stamps: HashMap<Entity, CheckboxPaintStaticStamp>,
    paint_ranks: HashMap<Entity, u64>,
    paint_order_keys: BTreeMap<u64, Entity>,
    paint_children: HashMap<Entity, Vec<Entity>>,
    paint_roots: BTreeMap<u32, Entity>,
    paint_parents: HashMap<Entity, Entity>,
    pending_parent_changes: HashSet<Entity>,
    pending_children_changes: HashSet<Entity>,
    skipped_frames: u64,
    rebuilt_frames: u64,
    repainted_entities: usize,
    recolored_fragments: usize,
    published_fragments: usize,
}

impl WidgetPaintCache {
    pub fn order(&self, entity: Entity) -> Option<u64> {
        self.paint_ranks.get(&entity).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CheckboxPaintStaticStamp {
    checkbox: Tick,
    layout: Tick,
    theme: Tick,
    effective_enabled: bool,
    order: u64,
    camera: Option<Entity>,
}

#[derive(Resource, Debug, Default)]
struct WidgetPaintSummaryGate {
    components: Vec<ComponentId>,
    summary: UiComponentSummaryCache,
    removal_components: Vec<ComponentId>,
    last: Tick,
    initialized: bool,
}

#[derive(Resource, Debug, Default)]
struct WidgetFileBrowserItems {
    items: HashMap<Entity, HashMap<PathBuf, Entity>>,
    stamps: HashMap<Entity, FileBrowserVirtualStamp>,
}

#[derive(Resource, Debug, Default)]
struct WidgetFileBrowserFilterEdits {
    active: HashMap<Entity, String>,
    redo: HashMap<Entity, String>,
}

#[derive(Resource, Debug, Default)]
struct WidgetCollectionItems {
    items: HashMap<Entity, HashMap<u64, Entity>>,
    stamps: HashMap<Entity, CollectionVirtualStamp>,
}

#[derive(Resource, Debug, Default)]
struct WidgetControlOptionItems {
    dropdowns: HashMap<Entity, Vec<Entity>>,
    radios: HashMap<Entity, Vec<Entity>>,
    choice_tabs: HashMap<Entity, Vec<Entity>>,
    ancestors: HashSet<Entity>,
    dropdown_stamps: HashMap<Entity, ControlOptionStamp>,
    radio_stamps: HashMap<Entity, ControlOptionStamp>,
    choice_tab_stamps: HashMap<Entity, ChoiceTabOptionStamp>,
}

#[derive(Debug, Clone, PartialEq)]
struct ChoiceTabOptionStamp {
    model_changed: Option<u32>,
    font_face_changed: Option<u32>,
    text_layout_changed: Option<u32>,
    computed_style_changed: Option<u32>,
    theme_changed: Option<u32>,
    options_len: usize,
    selected: usize,
    enabled: bool,
    owner_enabled: bool,
    owner_visible: bool,
    layout: UiLayoutResult,
}

#[derive(Resource, Debug, Default)]
struct WidgetMenuPopupStamps {
    stamps: HashMap<Entity, MenuPopupSyncStamp>,
}

#[derive(Resource, Default)]
struct WidgetMenuPopupGate {
    components: Vec<ComponentId>,
    last: Tick,
    initialized: bool,
}

#[derive(Resource, Debug, Default)]
struct WidgetPanelSyncCache {
    stamps: HashMap<Entity, PanelSyncStamp>,
    clips: HashMap<Entity, PanelDescendantClip>,
}

#[derive(Resource, Debug, Default)]
struct WidgetPanelSyncInvalidations {
    panels: HashSet<Entity>,
    topology_changed: bool,
}

#[derive(Resource, Default)]
struct WidgetPanelSyncGate {
    last: Tick,
    initialized: bool,
}

#[derive(Resource, Default)]
struct WidgetPanelInvalidationGate {
    components: Vec<ComponentId>,
    last: Tick,
    initialized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum DataTableItemKey {
    Header(usize),
    Cell { row_id: u64, column: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VirtualViewStamp {
    model_changed: u32,
    layout_changed: Option<u32>,
    theme_changed: Option<u32>,
    style_changed: Option<u32>,
    key_changed: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileBrowserVirtualStamp {
    model_changed: u32,
    layout_changed: Option<u32>,
    view_changed: Option<u32>,
    theme_changed: Option<u32>,
    key_changed: Option<u32>,
    visible_changed: Option<u32>,
    enabled_changed: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CollectionVirtualStamp {
    kind: u8,
    stamp: VirtualViewStamp,
    visible_changed: Option<u32>,
    enabled_changed: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ControlOptionStamp {
    kind: u8,
    model_changed: u32,
    layout_changed: Option<u32>,
    popup_changed: Option<u32>,
    theme_changed: Option<u32>,
    viewport_changed: Option<u32>,
    viewport: Rect,
    owner_visible: bool,
    owner_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct MenuPopupSyncStamp {
    menu_changed: u32,
    layout_changed: u32,
    viewport_changed: Option<u32>,
    viewport: Rect,
    theme_changed: Option<u32>,
    owner_visible: bool,
    owner_enabled: bool,
    item_ticks: HashMap<Entity, Option<u32>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PanelSyncStamp {
    panel_changed: u32,
    children_changed: Option<u32>,
    layout_changed: Option<u32>,
    theme_changed: Option<u32>,
    progress_bits: u32,
}

#[derive(Debug, Default, Clone, Copy)]
struct PanelDescendantClip {
    base_layout: Option<Rect>,
    applied_layout: Option<Option<Rect>>,
    base_hit: Option<UiRect>,
    applied_hit: Option<Option<UiRect>>,
}

#[derive(Resource, Debug, Default)]
struct WidgetDataTableItems {
    items: HashMap<Entity, HashMap<DataTableItemKey, Entity>>,
    stamps: HashMap<Entity, VirtualViewStamp>,
    viewport_ticks: HashMap<Entity, u32>,
    active_row_positions: HashMap<Entity, Option<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum NodeGraphItemKey {
    Node(NodeId),
    Socket(NodeId, usize),
    Link(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NodeGraphNodeGeometrySignature {
    position: [u32; 2],
    size: [u32; 2],
    collapsed: bool,
    socket_layout: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NodeGraphNodeSignature {
    paint: u64,
    geometry: NodeGraphNodeGeometrySignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NodeGraphLinkSignature {
    from_node: NodeId,
    from_socket: usize,
    to_node: NodeId,
    to_socket: usize,
    from_geometry: Option<NodeGraphNodeGeometrySignature>,
    to_geometry: Option<NodeGraphNodeGeometrySignature>,
    source_socket_type: Option<SocketType>,
    selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NodeGraphTransformSignature {
    pan: [u32; 2],
    zoom: u32,
}

struct NodeGraphSignatureSnapshot {
    node_indices: HashMap<NodeId, usize>,
    node_signatures: HashMap<NodeId, NodeGraphNodeSignature>,
    node_order: Vec<NodeId>,
    link_indices: HashMap<u64, usize>,
    link_signatures: HashMap<u64, NodeGraphLinkSignature>,
    link_order: Vec<u64>,
    incident_links: HashMap<NodeId, Vec<u64>>,
    transform: NodeGraphTransformSignature,
}

type GraphSpatialCells = HashMap<(u8, i32, i32), Vec<NodeGraphItemKey>>;
type GraphSpatialMembership = HashMap<NodeGraphItemKey, Vec<(u8, i32, i32)>>;

#[derive(Resource, Debug, Default)]
struct WidgetNodeGraphItems {
    items: HashMap<Entity, HashMap<NodeGraphItemKey, Entity>>,
    stamps: HashMap<Entity, VirtualViewStamp>,
    node_indices: HashMap<Entity, HashMap<NodeId, usize>>,
    link_indices: HashMap<Entity, HashMap<u64, usize>>,
    incident_links: HashMap<Entity, HashMap<NodeId, Vec<u64>>>,
    node_signatures: HashMap<Entity, HashMap<NodeId, NodeGraphNodeSignature>>,
    node_order: HashMap<Entity, Vec<NodeId>>,
    link_signatures: HashMap<Entity, HashMap<u64, NodeGraphLinkSignature>>,
    link_order: HashMap<Entity, Vec<u64>>,
    transforms: HashMap<Entity, NodeGraphTransformSignature>,
    journaled_ticks: HashMap<Entity, u32>,
    viewport_ticks: HashMap<Entity, u32>,
    spatial_cells: HashMap<Entity, GraphSpatialCells>,
    spatial_overflow: HashMap<Entity, Vec<NodeGraphItemKey>>,
    spatial_membership: HashMap<Entity, GraphSpatialMembership>,
    spatial_levels: HashMap<Entity, HashSet<u8>>,
}

#[derive(Resource, Default)]
struct WidgetNodeGraphBodies {
    bodies: HashMap<Entity, Entity>,
    editors: HashMap<(Entity, SocketId), Entity>,
    roots: HashSet<Entity>,
    owners: HashSet<Entity>,
    stamps: HashMap<Entity, GraphBodySyncStamp>,
    models: HashMap<Entity, NodeModel>,
    socket_models: HashMap<(Entity, SocketId), NodeSocket>,
    event_generation: u64,
    event_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct GraphBodySyncStamp {
    node_clip: Option<Rect>,
    node_z: i32,
    registry_changed: Option<u32>,
    theme_changed: Option<u32>,
}

#[derive(Resource, Default)]
struct GraphBodySyncGate {
    components: Vec<ComponentId>,
    layout_changes: Option<QueryState<Entity, With<NodeGraphNodeControl>>>,
    last: Tick,
    clip_last: Tick,
    clip_dirty: HashSet<Entity>,
    initialized: bool,
    removed: bool,
    registry_changed: Option<u32>,
    theme_changed: Option<u32>,
    #[cfg(test)]
    clip_roots: u64,
}

fn widget_owner_layout_changed<F: QueryFilter>(
    world: &World,
    owners: &mut QueryState<Entity, F>,
    last: Tick,
) -> bool {
    let Some(layout_id) = world.components().component_id::<UiLayoutResult>() else {
        return false;
    };
    if !ui_components_changed_since(world, &[layout_id], last) {
        return false;
    }
    let now = world.read_change_tick();
    owners.iter(world).any(|entity| {
        world
            .get_entity(entity)
            .ok()
            .and_then(|entity| entity.get_change_ticks::<UiLayoutResult>())
            .is_some_and(|ticks| ticks.changed.is_newer_than(last, now))
    })
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
struct NodeGraphSocketEditorBinding {
    owner: Entity,
    node_id: NodeId,
    socket_id: SocketId,
}

#[derive(Component, Clone, Copy)]
struct GraphBodyClipOwner(Entity);

#[derive(Resource, Debug, Default)]
struct WidgetNodeGraphDeltas(HashMap<Entity, HashSet<NodeId>>, HashSet<Entity>);

#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
struct NodeGraphLinkPaintGeometry {
    points: [[u32; 2]; 4],
    source_socket_type: Option<SocketType>,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(summary_tick)]
struct NodeGraphNodePaintState {
    signature: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TooltipHover {
    trigger: Entity,
    owner: Entity,
    elapsed_seconds: f32,
}

#[derive(Resource, Debug, Default)]
struct WidgetTooltips(HashMap<Entity, TooltipHover>);

#[derive(Debug, Clone, Copy, PartialEq)]
struct MenuAnimationState {
    /// Raw transition progress from the trigger bounds to the popup bounds.
    progress: f32,
    target_open: bool,
    anchor: Rect,
    popup: Rect,
}

#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct WidgetMenuAnimations(HashMap<Entity, MenuAnimationState>);

#[derive(Resource, Default)]
struct WidgetMenuAnimationGate {
    components: Vec<ComponentId>,
    last: Tick,
    initialized: bool,
}

struct NodeGraphViewItem {
    key: NodeGraphItemKey,
    node: Option<NodeGraphNodeControl>,
    node_paint_state: Option<NodeGraphNodePaintState>,
    socket: Option<NodeGraphSocketControl>,
    link: Option<NodeGraphLinkControl>,
    link_geometry: Option<NodeGraphLinkPaintGeometry>,
    rect: Rect,
    clip: Rect,
    z: i32,
}

struct NodeGraphView {
    owner: Entity,
    items: Vec<NodeGraphViewItem>,
    replaced_keys: HashSet<NodeGraphItemKey>,
    replace_all: bool,
}

struct DataTableViewItem {
    key: DataTableItemKey,
    header: Option<DataTableHeaderControl>,
    cell: Option<DataTableCellControl>,
    rect: Rect,
    clip: Rect,
}

struct DataTableView {
    owner: Entity,
    items: Vec<DataTableViewItem>,
}

struct CollectionView {
    owner: Entity,
    stamp: CollectionVirtualStamp,
    items: Vec<(CollectionItemControl, Rect)>,
}

mod install;
pub use install::install_widget_systems;
use install::*;

/// Handle routed pointer/key/text/IME events and update Bevy widget components.
mod events;
mod selection;
#[cfg(test)]
use events::advance_tooltips_by;
pub use events::{advance_tooltips, process_routed_widget_events};
pub use selection::{touch_drag, touch_handle, touch_release, touch_select};

mod color_ramp;
use color_ramp::*;

mod hsv_color;
use hsv_color::*;

mod curve_editor;
use curve_editor::*;

mod data_table;
pub use data_table::set_data_table_viewport;
use data_table::*;

mod collections;
use collections::*;

mod menus;
pub(crate) use menus::refresh_text_edit_draft_after_history_restore;
use menus::*;

mod file_click;
use file_click::*;

mod options;
use options::*;

mod choice_tab_geometry;
use choice_tab_geometry::*;

mod file_browser;
use file_browser::*;
pub(crate) use file_browser::{redo_file_browser_filter_draft, undo_file_browser_filter_draft};

mod numeric_gestures;
use numeric_gestures::*;

mod keyboard;
use keyboard::*;

mod editor_keys;
use editor_keys::*;

mod apply;
pub use apply::apply_widget_actions;
use apply::*;

mod graph_geometry;
use graph_geometry::*;

mod graph_math;
use graph_math::*;

mod canvas;
use canvas::*;

mod node_graph;
use node_graph::*;
pub use node_graph::{move_node_graph_node, pan_node_graph};

mod panels;
use panels::*;

mod panel_sync;
pub use panel_sync::sync_panel_children;
use panel_sync::*;
pub use panels::{
    menu_progress_binding, panel_header_contains, panel_progress_binding, sync_menu_animations,
    sync_panel_animations,
};

mod menu_sync;
pub use menu_sync::sync_menu_popups;

mod option_sync;
pub use option_sync::sync_control_option_views;
use option_sync::*;

mod file_sync;
pub use file_sync::sync_file_browser_items;

mod collection_sync;
pub use collection_sync::sync_collection_views;
use collection_sync::*;

mod table_sync;
pub use table_sync::sync_data_table_views;

mod graph_sync;
pub use graph_sync::{
    sync_node_graph_bodies, sync_node_graph_socket_values, sync_node_graph_views,
};

mod text_sync;
pub use text_sync::sync_text_controls;
use text_sync::*;

mod paint;
pub use paint::collect_widget_paint;
pub use paint::text::{measured_text_width_with_font, styled_text_primitive};
use paint::*;
pub use paint::{FittedText, paint_fitted_text, paint_fitted_text_with_measured_width};

#[cfg(test)]
#[path = "actions/tests.rs"]
mod tests;
