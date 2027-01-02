use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum WidgetActionKind {
    Activate,
    Toggle,
    SetBool(bool),
    SetNumber(f64),
    SetNumeric(crate::NumericValue),
    StepNumber(i32),
    ResetNumber,
    InsertText(String),
    ChooseOption(usize),
    FileNavigateUp,
    FileNavigateTo(PathBuf),
    FileRefresh,
    FileSetFilter(String),
    FileSetView(FileView),
    FileSetSort(FileSort, bool),
    FileOpenIndex(usize),
    FileBookmarkCurrent,
    FileRemoveBookmarkCurrent,
    FileCreateDirectory(String),
    FileRenameSelected(String),
    FileDeleteSelected,
    FileCopySelectedTo(PathBuf),
    FileMoveSelectedTo(PathBuf),
    TogglePanel,
    PanelReorderStep(i32),
    ChooseMenuCommand(String),
    ClearMenuHistory,
    ColorRampAddStop {
        position: f32,
    },
    ColorRampRemoveSelectedStop,
    ColorRampSelectStop(u64),
    ColorRampMoveStop {
        id: u64,
        position: f32,
    },
    ColorRampSetChannel {
        channel: ColorChannel,
        value: f32,
    },
    ColorRampSetInterpolation(Interpolation),
    HsvColorSet(Rgba),
    HsvColorSetHsv {
        field: HsvColorField,
        value: f32,
    },
    HsvColorSetRgb {
        field: HsvColorField,
        value: f32,
    },
    HsvColorSetHex(String),
    CurveEditorAddPoint {
        position: [f32; 2],
    },
    CurveEditorRemoveSelectedPoint,
    CurveEditorSelectPoint(u64),
    CurveEditorMovePoint {
        id: u64,
        position: [f32; 2],
    },
    CurveEditorSetInterpolation(Interpolation),
    CurveEditorResetView,
    CollectionSelect {
        id: u64,
        ctrl: bool,
        shift: bool,
    },
    CollectionSelectAll,
    CollectionBeginRename(u64),
    CollectionCommitRename,
    CollectionCancelRename,
    CollectionMove {
        id: u64,
        index: usize,
    },
    CollectionScroll(i32),
    TreeToggleExpanded(u64),
    TreeMoveNode {
        id: u64,
        parent: Option<u64>,
        index: usize,
    },
    DataTableSelectCell {
        row_id: u64,
        column: usize,
        ctrl: bool,
        shift: bool,
    },
    DataTableSelectAll,
    DataTableSortColumn(usize),
    DataTableResizeColumn {
        column: usize,
        width: f32,
    },
    DataTableMoveActiveRow {
        delta: i32,
        extend: bool,
    },
    DataTableMoveActiveColumn(i32),
    DataTableSetActiveColumn(usize),
    DataTableScrollRows(i32),
    DataTableActivateCell,
    NodeGraphSelectNode {
        id: NodeId,
        additive: bool,
    },
    NodeGraphSelectLink(u64),
    NodeGraphSelectAll,
    NodeGraphMoveSelected([f32; 2]),
    NodeGraphAddNode {
        title: String,
        position: [f32; 2],
        sockets: Vec<NodeSocket>,
    },
    NodeGraphCreateLink {
        from_node: NodeId,
        from_socket: usize,
        to_node: NodeId,
        to_socket: usize,
    },
    NodeGraphReconnectLink {
        link_id: u64,
        endpoint: LinkEndpoint,
        node_id: NodeId,
        socket_index: usize,
    },
    NodeGraphRemoveLink(u64),
    NodeGraphDeleteSelection,
    NodeGraphToggleCollapse,
    NodeGraphPanBy([f32; 2]),
    NodeGraphZoomBy(f32),
    CanvasSelectObject {
        id: u64,
        additive: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct WidgetAction {
    pub target: Entity,
    pub action: WidgetActionKind,
}

impl WidgetAction {
    pub fn new(target: Entity, action: WidgetActionKind) -> Self {
        Self { target, action }
    }
}

#[derive(Resource, Debug, Default)]
pub struct WidgetActionQueue(VecDeque<WidgetAction>);

impl WidgetActionQueue {
    pub fn push(&mut self, action: WidgetAction) {
        self.0.push_back(action);
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(super) fn drain(&mut self) -> impl Iterator<Item = WidgetAction> + '_ {
        self.0.drain(..)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WidgetValue {
    Bool(bool),
    Number(f64),
    Integer(i64),
    Unsigned(u64),
    Text,
    Option(Option<usize>),
}

impl From<crate::NumericValue> for WidgetValue {
    fn from(value: crate::NumericValue) -> Self {
        match value {
            crate::NumericValue::Integer(value) => Self::Integer(value),
            crate::NumericValue::Unsigned(value) => Self::Unsigned(value),
            crate::NumericValue::Float(value) => Self::Number(value),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckboxPaintChange {
    pub entity: Entity,
    pub before: CheckboxValue,
    pub after: CheckboxValue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WidgetEvent {
    /// Emitted whenever a range handle moves, including during a drag.
    RangeChanged {
        target: Entity,
        before: [f64; 2],
        after: [f64; 2],
    },
    /// One undoable transaction for a completed two-handle drag.
    RangeCommitted {
        target: Entity,
        before: [f64; 2],
        after: [f64; 2],
    },
    RangeCancelled {
        target: Entity,
        restored: [f64; 2],
    },
    /// A slider's live value during a pointer drag. History records only the
    /// final `NumericCommitted` transaction, not each intermediate sample.
    NumericChanging {
        target: Entity,
        before: crate::NumericValue,
        after: crate::NumericValue,
    },
    /// The host should publish a new controlled content-popover snapshot.
    PopoverOpenRequested {
        target: Entity,
        open: bool,
    },
    ComboboxSelectionChanged {
        target: Entity,
        before: Vec<usize>,
        after: Vec<usize>,
    },
    Activated {
        target: Entity,
    },
    ValueChanged {
        target: Entity,
        before: WidgetValue,
        after: WidgetValue,
    },
    TextChanged {
        target: Entity,
        text: String,
    },
    TextCommitted {
        target: Entity,
        window: Entity,
        before: String,
        after: String,
        before_selection: TextSelection,
        after_selection: TextSelection,
    },
    CheckboxPaintCommitted {
        changes: Vec<CheckboxPaintChange>,
    },
    CheckboxPaintCancelled {
        changes: Vec<CheckboxPaintChange>,
    },
    NumericCommitted {
        target: Entity,
        before: crate::NumericValue,
        after: crate::NumericValue,
    },
    NumericGroupCommitted {
        changes: Vec<(Entity, crate::NumericValue, crate::NumericValue)>,
    },
    NumericExpressionError {
        target: Entity,
        error: String,
    },
    ColorRampCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    HsvColorCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    CurveEditorCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    CanvasCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    CollectionCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    CollectionItemActivated {
        target: Entity,
        id: u64,
    },
    DataTableCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    NodeGraphCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    PanelGroupCommitted {
        changes: Vec<(Entity, bool, bool)>,
    },
    PanelOrderCommitted {
        group: Entity,
        persistence_key: String,
        before: Vec<String>,
        after: Vec<String>,
    },
    PanelOrderRestoreFailed {
        group: Entity,
        reason: String,
    },
    NodeGraphLinkFailed {
        target: Entity,
        error: NodeGraphError,
    },
    DataTableCellActivated {
        target: Entity,
        row_id: u64,
        column: usize,
    },
    NumericCancelled {
        target: Entity,
        restored: Vec<crate::NumericValue>,
    },
    ClipboardWrite {
        target: Entity,
        text: String,
    },
    ClipboardRead {
        target: Entity,
    },
    ImePreedit {
        target: Entity,
        text: String,
        cursor_range: Option<[usize; 2]>,
    },
    MenuCommand {
        target: Entity,
        command_id: String,
    },
    FileActivated {
        target: Entity,
        path: PathBuf,
    },
    FileSelected {
        target: Entity,
        path: PathBuf,
        selected: bool,
    },
    FileSelectionChanged {
        target: Entity,
        selected: Vec<PathBuf>,
    },
    FileBookmarksChanged {
        target: Entity,
        bookmarks: Vec<PathBuf>,
    },
    FileDirectoryChanged {
        target: Entity,
        path: PathBuf,
    },
    /// A reversible change to FileBrowser-owned UI state. Filesystem entries are refreshed when
    /// this snapshot is restored; actual file operations use `FileOperationCommitted` instead.
    FileBrowserCommitted {
        target: Entity,
        before: String,
        after: String,
    },
    /// A successful filesystem mutation is an external side effect and is not part of UI undo.
    FileOperationCommitted {
        target: Entity,
        operation: &'static str,
        paths: Vec<PathBuf>,
        irreversible: bool,
    },
    FileBrowserRestoreFailed {
        target: Entity,
        path: PathBuf,
        message: String,
    },
    FileOperationFailed {
        target: Entity,
        operation: &'static str,
        path: PathBuf,
        message: String,
        /// Paths changed before a non-atomic filesystem operation failed.
        partial_effects: Vec<PathBuf>,
    },
}

#[derive(Resource, Debug, Default)]
pub struct WidgetEventQueue(pub Vec<WidgetEvent>, u64);

impl WidgetEvent {
    pub fn for_each_target(&self, mut visit: impl FnMut(Entity)) {
        match self {
            Self::RangeChanged { target, .. }
            | Self::RangeCommitted { target, .. }
            | Self::RangeCancelled { target, .. }
            | Self::NumericChanging { target, .. }
            | Self::PopoverOpenRequested { target, .. }
            | Self::ComboboxSelectionChanged { target, .. }
            | Self::Activated { target, .. }
            | Self::ValueChanged { target, .. }
            | Self::TextChanged { target, .. }
            | Self::TextCommitted { target, .. }
            | Self::NumericCommitted { target, .. }
            | Self::NumericExpressionError { target, .. }
            | Self::ColorRampCommitted { target, .. }
            | Self::HsvColorCommitted { target, .. }
            | Self::CurveEditorCommitted { target, .. }
            | Self::CanvasCommitted { target, .. }
            | Self::CollectionCommitted { target, .. }
            | Self::CollectionItemActivated { target, .. }
            | Self::DataTableCommitted { target, .. }
            | Self::NodeGraphCommitted { target, .. }
            | Self::NodeGraphLinkFailed { target, .. }
            | Self::DataTableCellActivated { target, .. }
            | Self::NumericCancelled { target, .. }
            | Self::ClipboardWrite { target, .. }
            | Self::ClipboardRead { target, .. }
            | Self::ImePreedit { target, .. }
            | Self::MenuCommand { target, .. }
            | Self::FileActivated { target, .. }
            | Self::FileSelected { target, .. }
            | Self::FileSelectionChanged { target, .. }
            | Self::FileBookmarksChanged { target, .. }
            | Self::FileDirectoryChanged { target, .. }
            | Self::FileBrowserCommitted { target, .. }
            | Self::FileOperationCommitted { target, .. }
            | Self::FileBrowserRestoreFailed { target, .. }
            | Self::FileOperationFailed { target, .. } => visit(*target),
            Self::CheckboxPaintCommitted { changes } | Self::CheckboxPaintCancelled { changes } => {
                changes.iter().for_each(|c| visit(c.entity))
            }
            Self::NumericGroupCommitted { changes } => changes.iter().for_each(|c| visit(c.0)),
            Self::PanelGroupCommitted { changes } => changes.iter().for_each(|c| visit(c.0)),
            Self::PanelOrderCommitted { group, .. }
            | Self::PanelOrderRestoreFailed { group, .. } => visit(*group),
        }
    }
    /// Preserve transaction boundaries while excluding changes owned by other views.
    pub fn scoped(&self, includes: impl Fn(Entity) -> bool) -> Option<Self> {
        match self {
            Self::CheckboxPaintCommitted { changes } | Self::CheckboxPaintCancelled { changes } => {
                let selected: Vec<_> = changes
                    .iter()
                    .filter(|c| includes(c.entity))
                    .cloned()
                    .collect();
                if selected.is_empty() {
                    return None;
                }
                Some(if matches!(self, Self::CheckboxPaintCommitted { .. }) {
                    Self::CheckboxPaintCommitted { changes: selected }
                } else {
                    Self::CheckboxPaintCancelled { changes: selected }
                })
            }
            Self::NumericGroupCommitted { changes } => {
                let changes: Vec<_> = changes.iter().filter(|c| includes(c.0)).cloned().collect();
                (!changes.is_empty()).then_some(Self::NumericGroupCommitted { changes })
            }
            Self::PanelGroupCommitted { changes } => {
                let changes: Vec<_> = changes.iter().filter(|c| includes(c.0)).cloned().collect();
                (!changes.is_empty()).then_some(Self::PanelGroupCommitted { changes })
            }
            _ => {
                let mut found = false;
                self.for_each_target(|e| found = includes(e));
                found.then(|| self.clone())
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct EventCursor {
    generation: u64,
    offset: usize,
}
impl EventCursor {
    pub(crate) fn unread<'a>(&mut self, queue: &'a WidgetEventQueue) -> &'a [WidgetEvent] {
        if self.generation != queue.generation() || self.offset > queue.0.len() {
            self.generation = queue.generation();
            self.offset = 0;
        }
        let start = self.offset;
        self.offset = queue.0.len();
        &queue.0[start..]
    }
}

/// Independent per-system reader. This also supports schedules run more
/// than once within a frame and standalone hosts without the widget plugin.
#[derive(bevy_ecs::system::SystemParam)]
pub struct WidgetEventReader<'w, 's> {
    events: Res<'w, WidgetEventQueue>,
    cursor: bevy_ecs::prelude::Local<'s, EventCursor>,
}
impl WidgetEventReader<'_, '_> {
    pub fn read(&mut self) -> impl Iterator<Item = WidgetEvent> + '_ {
        self.cursor.unread(&self.events).iter().cloned()
    }
}

impl WidgetEventQueue {
    pub(super) fn retire(&mut self, count: usize) {
        self.0.drain(..count.min(self.0.len()));
        self.1 = self.1.wrapping_add(1);
    }

    /// Independent snapshot for readers that need mutable world access.
    pub fn snapshot(&self) -> Vec<WidgetEvent> {
        self.0.clone()
    }
    pub fn read(&self) -> impl Iterator<Item = WidgetEvent> + '_ {
        self.0.iter().cloned()
    }

    #[cfg(test)]
    pub(crate) fn take(&mut self) -> Vec<WidgetEvent> {
        self.1 = self.1.wrapping_add(1);
        std::mem::take(&mut self.0)
    }
    pub fn generation(&self) -> u64 {
        self.1
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardRequest {
    /// Acknowledge this write only once the platform reports its outcome.
    CopyCode {
        target: Entity,
        text: String,
    },
    Write(String),
    Read {
        target: Entity,
    },
}

/// One-shot platform clipboard requests, separate from the app-visible event history.
#[derive(Resource, Debug, Default)]
pub struct ClipboardRequestQueue(pub VecDeque<ClipboardRequest>);

impl ClipboardRequestQueue {
    pub fn push(&mut self, request: ClipboardRequest) {
        self.0.push_back(request);
    }
    pub fn drain(&mut self) -> impl Iterator<Item = ClipboardRequest> + '_ {
        self.0.drain(..)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorCaptureRequest {
    Begin {
        window: Entity,
        target: Entity,
        hide_cursor: bool,
        continuous: bool,
    },
    End {
        window: Entity,
        target: Entity,
        restore_position: bool,
    },
}

#[derive(Resource, Debug, Default)]
pub struct CursorCaptureRequestQueue(pub VecDeque<CursorCaptureRequest>);

impl CursorCaptureRequestQueue {
    pub fn drain(&mut self) -> impl Iterator<Item = CursorCaptureRequest> + '_ {
        self.0.drain(..)
    }
}
