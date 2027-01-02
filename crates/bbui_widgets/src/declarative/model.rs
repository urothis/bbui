use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetContainer {
    Row,
    Column,
    MenuBar,
    Overlay,
    Grid {
        columns: usize,
    },
    ResponsiveGrid {
        min_cell_width: u32,
        max_columns: usize,
    },
    BreakpointGrid {
        breakpoint: u32,
        narrow_columns: usize,
        wide_columns: usize,
    },
    Flex {
        direction: UiFlexDirection,
        wrap: bool,
    },
    Inline,
    Box,
    PropertyRow,
    Scroll,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WidgetSpec {
    Registered(RegisteredWidget),
    Container {
        kind: WidgetContainer,
        gap: f32,
    },
    Label {
        text: String,
        wrap: bool,
    },
    Image {
        asset_id: u64,
        width: f32,
        height: f32,
    },
    Button {
        label: String,
    },
    IconButton {
        icon: String,
        accessible_name: String,
    },
    IconButtonAsset {
        path: String,
        accessible_name: String,
    },
    Checkbox {
        label: String,
        checked: bool,
    },
    RadioGroup {
        label: String,
        group: RadioGroup,
    },
    Number {
        label: String,
        value: f64,
        min: Option<f64>,
        max: Option<f64>,
        step: f64,
        kind: NumericFieldKind,
    },
    ExactNumber {
        label: String,
        field: NumericField,
    },
    Slider {
        label: String,
        slider: Slider,
    },
    SliderRange {
        label: String,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        kind: NumericFieldKind,
        value_face: Option<UiFontFace>,
    },
    Panel {
        title: String,
        expanded: bool,
    },
    TextField {
        label: String,
        value: String,
        placeholder: String,
    },
    InputGroup {
        value: String,
        placeholder: String,
        group: InputGroup,
    },
    TextArea {
        label: String,
        value: String,
        placeholder: String,
    },
    Dropdown {
        label: String,
        options: Vec<String>,
        selected: Option<usize>,
    },
    Menu {
        label: String,
        tree: MenuTree,
        display: MenuDisplay,
    },
    Tooltip {
        text: String,
        options: TooltipOptions,
    },
    PopoverPanel {
        options: PopoverPanelOptions,
    },
    FileBrowser {
        directory: PathBuf,
    },
    ColorRamp {
        label: String,
        ramp: ColorRamp,
    },
    HsvColor {
        label: String,
        color: Rgba,
    },
    CurveEditor {
        label: String,
        editor: CurveEditor,
    },
    List {
        label: String,
        model: ListModel<String>,
    },
    Tree {
        label: String,
        model: TreeModel<String>,
    },
    PreviewGrid {
        label: String,
        model: PreviewGrid,
    },
    DataTable {
        label: String,
        model: DataTable,
    },
    NodeGraph {
        label: String,
        model: NodeGraph,
    },
    Canvas {
        label: String,
        model: Canvas,
    },
}

impl WidgetSpec {
    pub(crate) fn same_kind(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Registered(left), Self::Registered(right)) => left.type_id() == right.type_id(),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// Displays a registered `bbui_render::ImageRegistry` asset.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WidgetImage {
    pub asset_id: u64,
}

/// Pressed state for a host-controlled toggle button, exposed to AccessKit.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleButtonPressed(pub bool);

#[derive(Component, Debug, Clone, PartialEq)]
pub struct WidgetElement {
    pub key: Option<String>,
    pub spec: WidgetSpec,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WidgetNode {
    pub key: Option<String>,
    pub spec: WidgetSpec,
    pub children: Vec<WidgetNode>,
    pub attachments: Vec<WidgetAttachment>,
    pub switch_visuals: Option<SwitchVisuals>,
    pub palette_action_text: Option<crate::commands::PaletteActionText>,
    pub layout: Option<UiLayoutNode>,
    pub role: Option<String>,
    pub scrollable: bool,
    pub hit_test_exclude: bool,
    pub enabled: bool,
    pub style: Option<UiInlineStyle>,
    /// Font asset path relative to Bevy's asset root, inherited by descendants.
    pub font_asset: Option<String>,
    pub font_face: Option<UiFontFace>,
    /// Optional independent face for virtualized table headers.
    pub table_header_face: Option<UiFontFace>,
    /// Extra spacing between glyphs in logical pixels for text-bearing nodes.
    pub letter_spacing: Option<f32>,
    pub label_horizontal_scale: Option<f32>,
    pub text_inset: Option<[f32; 2]>,
    pub auto_animations: Option<UiAutoAnimations>,
    pub visual_effects: Option<UiVisualEffects>,
    pub accessible_name: Option<String>,
    pub live_region: Option<UiLiveRegion>,
    pub submit_on_enter: bool,
    pub tab_selected: Option<bool>,
    pub toggle_pressed: Option<bool>,
    pub tab_list: bool,
}

#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct WidgetProps {
    pub attachments: Vec<WidgetAttachment>,
    pub layout: Option<UiLayoutNode>,
    pub role: Option<String>,
    pub scrollable: bool,
    pub hit_test_exclude: bool,
    pub enabled: bool,
    pub style: Option<UiInlineStyle>,
    pub font_asset: Option<String>,
    pub font_face: Option<UiFontFace>,
    pub table_header_face: Option<UiFontFace>,
    pub letter_spacing: Option<f32>,
    pub label_horizontal_scale: Option<f32>,
    pub text_inset: Option<[f32; 2]>,
    pub auto_animations: Option<UiAutoAnimations>,
    pub visual_effects: Option<UiVisualEffects>,
    pub accessible_name: Option<String>,
    pub live_region: Option<UiLiveRegion>,
    pub submit_on_enter: bool,
    pub tab_selected: Option<bool>,
    pub toggle_pressed: Option<bool>,
    pub tab_list: bool,
}

#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
pub(crate) struct TableHeaderFace(pub UiFontFace);

impl From<&WidgetNode> for WidgetProps {
    fn from(node: &WidgetNode) -> Self {
        Self {
            attachments: node
                .attachments
                .iter()
                .cloned()
                .chain(node.switch_visuals.clone().map(WidgetAttachment::new))
                .chain(node.palette_action_text.clone().map(WidgetAttachment::new))
                .collect(),
            layout: node.layout,
            role: node.role.clone(),
            scrollable: node.scrollable,
            hit_test_exclude: node.hit_test_exclude,
            enabled: node.enabled,
            style: node.style.clone(),
            font_asset: node.font_asset.clone(),
            font_face: node.font_face.clone(),
            table_header_face: node.table_header_face.clone(),
            letter_spacing: node.letter_spacing,
            label_horizontal_scale: node.label_horizontal_scale,
            text_inset: node.text_inset,
            auto_animations: node.auto_animations.clone(),
            visual_effects: node.visual_effects.clone(),
            accessible_name: node.accessible_name.clone(),
            live_region: node.live_region,
            submit_on_enter: node.submit_on_enter,
            tab_selected: node.tab_selected,
            toggle_pressed: node.toggle_pressed,
            tab_list: node.tab_list,
        }
    }
}

impl WidgetNode {
    /// Declare a typed widget supplied by this crate or a widget plugin.
    pub fn widget<T: WidgetDefinition>(definition: T) -> Self {
        Self::new(WidgetSpec::Registered(RegisteredWidget::new(definition)))
    }
    pub fn new(spec: WidgetSpec) -> Self {
        let attachments = if let WidgetSpec::Label { text, .. } = &spec {
            vec![
                WidgetAttachment::new(bbui_text::TextDocument::new(text).declaration()),
                WidgetAttachment::new(crate::document::Projection(0)),
            ]
        } else {
            Vec::new()
        };
        Self {
            key: None,
            spec,
            children: Vec::new(),
            attachments,
            switch_visuals: None,
            palette_action_text: None,
            layout: None,
            role: None,
            scrollable: false,
            hit_test_exclude: false,
            enabled: true,
            style: None,
            font_asset: None,
            font_face: None,
            table_header_face: None,
            letter_spacing: None,
            label_horizontal_scale: None,
            text_inset: None,
            auto_animations: None,
            visual_effects: None,
            accessible_name: None,
            live_region: None,
            submit_on_enter: false,
            tab_selected: None,
            toggle_pressed: None,
            tab_list: false,
        }
    }
    /// Attach an extension component. Tree validation rejects duplicate types
    /// and components owned by the declaration (e.g. use `with_enabled` for UiEnabled).
    /// Reconciliation preserves the live component while its declaration is unchanged.
    pub fn with_component<T: Component + Clone + PartialEq + std::fmt::Debug>(
        mut self,
        component: T,
    ) -> Self {
        // These two public fields predate typed attachments. Keep one source
        // of truth for direct field edits, builder calls and typed access.
        if let Some(slot) = self.legacy_slot_mut::<T>() {
            *slot = Some(component);
            return self;
        }
        let attachment = WidgetAttachment::new(component);
        if let Some(existing) = self
            .attachments
            .iter_mut()
            .find(|entry| entry.type_id() == attachment.type_id())
        {
            *existing = attachment;
        } else {
            self.attachments.push(attachment);
        }
        self
    }
    fn legacy_slot_mut<T: Component>(&mut self) -> Option<&mut Option<T>> {
        (&mut self.switch_visuals as &mut dyn std::any::Any)
            .downcast_mut::<Option<T>>()
            .or_else(|| {
                (&mut self.palette_action_text as &mut dyn std::any::Any)
                    .downcast_mut::<Option<T>>()
            })
    }
    pub fn component<T: Component + 'static>(&self) -> Option<&T> {
        (&self.switch_visuals as &dyn std::any::Any)
            .downcast_ref::<Option<T>>()
            .or_else(|| {
                (&self.palette_action_text as &dyn std::any::Any).downcast_ref::<Option<T>>()
            })
            .and_then(Option::as_ref)
            .or_else(|| self.attachments.iter().find_map(WidgetAttachment::get::<T>))
    }
    pub fn component_mut<T: Component + 'static>(&mut self) -> Option<&mut T> {
        (&mut self.switch_visuals as &mut dyn std::any::Any)
            .downcast_mut::<Option<T>>()
            .or_else(|| {
                (&mut self.palette_action_text as &mut dyn std::any::Any)
                    .downcast_mut::<Option<T>>()
            })
            .and_then(Option::as_mut)
            .or_else(|| {
                self.attachments
                    .iter_mut()
                    .find_map(WidgetAttachment::get_mut::<T>)
            })
    }
    pub fn with_theme_scope(self, scope: UiThemeScope) -> Self {
        self.with_component(scope)
    }
    pub fn image(asset_id: u64, width: f32, height: f32) -> Self {
        Self::new(WidgetSpec::Image {
            asset_id,
            width,
            height,
        })
    }
    pub fn column(children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Column, children)
    }
    /// A single line of controls with vertically centered content and intrinsic height.
    pub fn toolbar(children: impl IntoIterator<Item = Self>) -> Self {
        Self::row(children)
            .with_gap(8.)
            .with_align_items(UiAlign::Center)
            .with_width(UiLength::Fill(1.))
    }
    pub fn row(children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Row, children)
    }
    pub fn menu_bar(menus: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::MenuBar, menus)
    }
    pub fn overlay(children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Overlay, children)
    }
    pub fn grid(columns: usize, children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Grid { columns }, children)
    }
    pub fn responsive_grid(
        min_cell_width: u32,
        max_columns: usize,
        children: impl IntoIterator<Item = Self>,
    ) -> Self {
        Self::container(
            WidgetContainer::ResponsiveGrid {
                min_cell_width,
                max_columns,
            },
            children,
        )
    }
    pub fn breakpoint_grid(
        breakpoint: u32,
        narrow_columns: usize,
        wide_columns: usize,
        children: impl IntoIterator<Item = Self>,
    ) -> Self {
        Self::container(
            WidgetContainer::BreakpointGrid {
                breakpoint,
                narrow_columns,
                wide_columns,
            },
            children,
        )
    }
    pub fn flex(
        direction: UiFlexDirection,
        wrap: bool,
        children: impl IntoIterator<Item = Self>,
    ) -> Self {
        Self::container(WidgetContainer::Flex { direction, wrap }, children)
    }
    /// Wrap actions at the parent boundary in source and keyboard order.
    pub fn action_row(children: impl IntoIterator<Item = Self>) -> Self {
        Self::inline(children)
            .with_gap(8.)
            .with_width(UiLength::Fill(1.))
    }
    pub fn inline(children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Inline, children)
    }
    pub fn boxed(children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Box, children)
            .with_role("box")
            .with_width(UiLength::Fill(1.0))
    }
    pub fn property_row(label: impl Into<String>, control: Self) -> Self {
        let label = label.into();
        Self::container(
            WidgetContainer::PropertyRow,
            [
                Self::label(label.clone()).with_role("property-label"),
                control
                    .with_property_accessible_name(&label, false)
                    .with_width(UiLength::Fill(1.0)),
            ],
        )
        .with_role("property-row")
        .with_width(UiLength::Fill(1.0))
    }
    /// A roomy preference row with a title, supporting text, and a trailing control.
    /// The control keeps its requested width; controls without one use 176 logical pixels.
    pub fn settings_row(
        title: impl Into<String>,
        description: impl Into<String>,
        mut control: Self,
    ) -> Self {
        let title = title.into();
        if control
            .layout
            .unwrap_or_else(|| layout_for(&control.spec))
            .size
            .width
            == UiLength::Auto
        {
            control = control.with_width(UiLength::Px(176.0));
        }
        Self::row([
            Self::column([
                Self::label(title.clone()).with_height(UiLength::Px(23.0)),
                Self::label(description)
                    .with_role("settings-description")
                    .with_height(UiLength::Px(22.0)),
            ])
            .with_width(UiLength::Fill(1.0)),
            control.with_property_accessible_name(&title, false),
        ])
        .with_role("settings-row")
        .with_gap(16.0)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(68.0))
        .with_padding(UiEdges::horizontal_vertical(0.0, 10.0))
    }
    /// A titled group of preference rows with restrained spacing.
    pub fn settings_section(
        title: impl Into<String>,
        rows: impl IntoIterator<Item = Self>,
    ) -> Self {
        Self::column([
            Self::label(title)
                .with_role("settings-section-title")
                .with_height(UiLength::Px(31.0)),
            Self::column(rows).with_width(UiLength::Fill(1.0)),
        ])
        .with_role("settings-section")
        .with_width(UiLength::Fill(1.0))
    }
    /// A sidebar heading aligned with item labels and search text.
    pub fn sidebar_heading(label: impl Into<String>) -> Self {
        Self::label(label)
            .with_role("sidebar-heading")
            .with_height(UiLength::Px(34.0))
    }
    /// A sidebar label with an optional selected surface.
    /// Navigation behavior remains with the host application.
    pub fn sidebar_label(label: impl Into<String>, selected: bool) -> Self {
        Self::label(label)
            .with_role(if selected {
                "sidebar-selected"
            } else {
                "sidebar-item"
            })
            .with_height(UiLength::Px(31.0))
    }
    /// A rounded switch presentation of the checkbox interaction and value model.
    pub fn switch(label: impl Into<String>, checked: bool) -> Self {
        let label = label.into();
        Self::checkbox("", checked)
            .with_role("switch")
            .with_accessible_name(label)
            .with_width(UiLength::Px(42.0))
            .with_height(UiLength::Px(24.0))
    }
    /// A switch with a softly squared track and thumb.
    /// It shares the rounded switch's interaction, accessibility, and motion.
    pub fn switch_square(label: impl Into<String>, checked: bool) -> Self {
        Self::switch(label, checked).with_role("switch-square")
    }
    /// A bounded numeric field with decrement and increment buttons.
    /// All three controls use the numeric field's normal action and event path.
    pub fn stepper(label: impl Into<String>, value: f64, min: f64, max: f64, step: f64) -> Self {
        let label = label.into();
        Self::row([
            Self::button("−")
                .with_key("decrease")
                .with_accessible_name(format!("Decrease {label}"))
                .with_role("stepper-decrease")
                .with_width(UiLength::Px(30.0))
                .with_height(UiLength::Px(27.0)),
            Self::number("", value, min, max, step)
                .with_key("value")
                .with_accessible_name(label.clone())
                .with_width(UiLength::Px(104.0))
                .with_height(UiLength::Px(27.0)),
            Self::button("+")
                .with_key("increase")
                .with_accessible_name(format!("Increase {label}"))
                .with_role("stepper-increase")
                .with_width(UiLength::Px(30.0))
                .with_height(UiLength::Px(27.0)),
        ])
        .with_gap(3.0)
        .with_width(UiLength::Px(170.0))
        .with_height(UiLength::Px(28.0))
    }
    /// Blender-style property split with a trailing keyframe decorator toggle.
    pub fn property_row_with_decorator(label: impl Into<String>, control: Self) -> Self {
        let label = label.into();
        Self::container(
            WidgetContainer::PropertyRow,
            [
                Self::label(label.clone()).with_role("property-label"),
                control
                    .with_property_accessible_name(&label, false)
                    .with_width(UiLength::Fill(1.0)),
                Self::checkbox("", false)
                    .with_accessible_name(format!("{label} keyframe"))
                    .with_role("property-decorator")
                    .with_width(UiLength::Px(16.0))
                    .with_height(UiLength::Px(20.0)),
            ],
        )
        .with_role("property-row")
        .with_width(UiLength::Fill(1.0))
    }
    fn with_property_accessible_name(mut self, label: &str, compound: bool) -> Self {
        if matches!(self.spec, WidgetSpec::Container { .. }) {
            for child in &mut self.children {
                let original = std::mem::replace(child, Self::label(""));
                *child = original.with_property_accessible_name(label, true);
            }
        } else if !matches!(self.spec, WidgetSpec::Label { .. }) && self.accessible_name.is_none() {
            let intrinsic = match &self.spec {
                WidgetSpec::Button { label, .. }
                | WidgetSpec::Checkbox { label, .. }
                | WidgetSpec::RadioGroup { label, .. }
                | WidgetSpec::Number { label, .. }
                | WidgetSpec::ExactNumber { label, .. }
                | WidgetSpec::Slider { label, .. }
                | WidgetSpec::SliderRange { label, .. }
                | WidgetSpec::TextField { label, .. }
                | WidgetSpec::TextArea { label, .. }
                | WidgetSpec::Dropdown { label, .. }
                | WidgetSpec::Menu { label, .. } => label.as_str(),
                WidgetSpec::IconButton {
                    accessible_name, ..
                }
                | WidgetSpec::IconButtonAsset {
                    accessible_name, ..
                } => accessible_name.as_str(),
                _ => "",
            };
            let name = if compound && !intrinsic.is_empty() && intrinsic != label {
                format!("{label} {intrinsic}")
            } else {
                label.to_owned()
            };
            self.accessible_name = Some(name);
        }
        self
    }
    pub fn scroll(children: impl IntoIterator<Item = Self>) -> Self {
        Self::container(WidgetContainer::Scroll, children)
            .with_role("scroll")
            .with_scroll()
            .with_width(UiLength::Fill(1.0))
    }
    pub fn tooltip(text: impl Into<String>, child: Self) -> Self {
        Self::tooltip_with_options(text, child, TooltipOptions::default())
    }
    /// An anchored, host-controlled panel containing an arbitrary BBUI subtree.
    pub fn popover_panel(trigger: Self, content: Self, options: PopoverPanelOptions) -> Self {
        fn raise_subtree(node: &mut WidgetNode) {
            let mut layout = node.layout.unwrap_or_else(|| layout_for(&node.spec));
            layout.z_index = layout.z_index.max(200);
            node.layout = Some(layout);
            for child in &mut node.children {
                raise_subtree(child);
            }
        }
        let trigger = trigger
            .with_width(UiLength::Px(f32::from(options.trigger_size[0])))
            .with_height(UiLength::Px(f32::from(options.trigger_size[1])));
        let mut content_layout = content.layout.unwrap_or_else(|| layout_for(&content.spec));
        content_layout.size.width = UiLength::Px(f32::from(options.content_size[0]));
        content_layout.size.height = UiLength::Px(f32::from(options.content_size[1]));
        content_layout.translation = [
            0.0,
            f32::from(options.trigger_size[1]) + f32::from(options.side_offset),
        ];
        content_layout.z_index = content_layout.z_index.max(200);
        let mut content = content.with_layout(content_layout);
        raise_subtree(&mut content);
        let mut node = Self::new(WidgetSpec::PopoverPanel { options });
        node.children = vec![trigger, content];
        node.role = Some("popover-host".into());
        node
    }
    pub fn tooltip_with_options(
        text: impl Into<String>,
        child: Self,
        options: TooltipOptions,
    ) -> Self {
        Self {
            key: None,
            spec: WidgetSpec::Tooltip {
                text: text.into(),
                options,
            },
            children: vec![child],
            attachments: Vec::new(),
            switch_visuals: None,
            palette_action_text: None,
            layout: None,
            role: None,
            scrollable: false,
            hit_test_exclude: false,
            enabled: true,
            style: None,
            font_asset: None,
            font_face: None,
            table_header_face: None,
            letter_spacing: None,
            label_horizontal_scale: None,
            text_inset: None,
            auto_animations: None,
            visual_effects: None,
            accessible_name: None,
            live_region: None,
            submit_on_enter: false,
            tab_selected: None,
            toggle_pressed: None,
            tab_list: false,
        }
    }
    pub fn container(kind: WidgetContainer, children: impl IntoIterator<Item = Self>) -> Self {
        let role = match kind {
            WidgetContainer::Row => Some("layout-row"),
            WidgetContainer::Column => Some("layout-column"),
            WidgetContainer::Grid { .. }
            | WidgetContainer::ResponsiveGrid { .. }
            | WidgetContainer::BreakpointGrid { .. } => Some("layout-grid"),
            WidgetContainer::Flex { .. } => Some("layout-flex"),
            WidgetContainer::Inline => Some("layout-inline"),
            WidgetContainer::MenuBar
            | WidgetContainer::Overlay
            | WidgetContainer::Box
            | WidgetContainer::PropertyRow
            | WidgetContainer::Scroll => None,
        };
        Self {
            key: None,
            spec: WidgetSpec::Container { kind, gap: 0.0 },
            children: children.into_iter().collect(),
            attachments: Vec::new(),
            switch_visuals: None,
            palette_action_text: None,
            layout: None,
            role: role.map(str::to_owned),
            scrollable: false,
            hit_test_exclude: false,
            enabled: true,
            style: None,
            font_asset: None,
            font_face: None,
            table_header_face: None,
            letter_spacing: None,
            label_horizontal_scale: None,
            text_inset: None,
            auto_animations: None,
            visual_effects: None,
            accessible_name: None,
            live_region: None,
            submit_on_enter: false,
            tab_selected: None,
            toggle_pressed: None,
            tab_list: false,
        }
    }
    pub fn label(text: impl Into<String>) -> Self {
        Self::new(WidgetSpec::Label {
            text: text.into(),
            wrap: false,
        })
    }

    pub fn wrapped_label(text: impl Into<String>) -> Self {
        Self::new(WidgetSpec::Label {
            text: text.into(),
            wrap: true,
        })
    }
    pub fn tag(tag: Tag) -> Self {
        Self::widget(tag)
    }
    pub fn badge(badge: Badge) -> Self {
        Self::widget(badge)
    }
    pub fn keyboard_hint(hint: KeyboardHint) -> Self {
        Self::widget(hint)
    }
    /// Explicitly request the default centered caption.
    pub fn centered_button(label: impl Into<String>) -> Self {
        Self::button(label).with_component(crate::ButtonCaptionAlign::Center)
    }

    /// Center the caption on both axes. Attach ButtonCaptionAlign::Start for a list row.
    pub fn button(label: impl Into<String>) -> Self {
        Self::new(WidgetSpec::Button {
            label: label.into(),
        })
    }
    pub fn icon_button(icon: impl Into<String>, accessible_name: impl Into<String>) -> Self {
        Self::new(WidgetSpec::IconButton {
            icon: icon.into(),
            accessible_name: accessible_name.into(),
        })
    }
    /// Declare an icon button backed by a Bevy image asset path, such as `icons/save.svg`.
    /// The visible control reports loading and failure status and releases its Bevy handle when
    /// it leaves the visible tree.
    pub fn icon_button_asset(path: impl Into<String>, accessible_name: impl Into<String>) -> Self {
        Self::new(WidgetSpec::IconButtonAsset {
            path: path.into(),
            accessible_name: accessible_name.into(),
        })
    }
    pub fn checkbox(label: impl Into<String>, checked: bool) -> Self {
        Self::new(WidgetSpec::Checkbox {
            label: label.into(),
            checked,
        })
    }
    pub fn radio_group(label: impl Into<String>, group: RadioGroup) -> Self {
        Self::new(WidgetSpec::RadioGroup {
            label: label.into(),
            group,
        })
    }
    pub fn number(label: impl Into<String>, value: f64, min: f64, max: f64, step: f64) -> Self {
        Self::new(WidgetSpec::Number {
            label: label.into(),
            value,
            min: Some(min),
            max: Some(max),
            step,
            kind: NumericFieldKind::Float,
        })
    }
    pub fn unbounded_number(label: impl Into<String>, value: f64, step: f64) -> Self {
        Self::new(WidgetSpec::Number {
            label: label.into(),
            value,
            min: None,
            max: None,
            step,
            kind: NumericFieldKind::Float,
        })
    }
    /// Retain the configured field's numeric type, limits, precision and units.
    pub fn numeric_field(label: impl Into<String>, field: NumericField) -> Self {
        Self::new(WidgetSpec::ExactNumber {
            label: label.into(),
            field,
        })
    }
    pub fn exact_i64(label: impl Into<String>, value: i64) -> Self {
        Self::numeric_field(label, NumericField::integer(value))
    }
    pub fn exact_u64(label: impl Into<String>, value: u64) -> Self {
        Self::numeric_field(label, NumericField::unsigned(value))
    }
    pub fn slider(label: impl Into<String>, slider: Slider) -> Self {
        Self::new(WidgetSpec::Slider {
            label: label.into(),
            slider,
        })
    }
    pub fn slider_range(
        label: impl Into<String>,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
    ) -> Self {
        Self::slider_range_kind(label, value, min, max, step, NumericFieldKind::Float)
    }
    pub fn integer_slider_range(
        label: impl Into<String>,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
    ) -> Self {
        Self::slider_range_kind(label, value, min, max, step, NumericFieldKind::Integer)
    }
    fn slider_range_kind(
        label: impl Into<String>,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        kind: NumericFieldKind,
    ) -> Self {
        Self::new(WidgetSpec::SliderRange {
            label: label.into(),
            value,
            min,
            max,
            step,
            kind,
            value_face: None,
        })
    }
    pub fn panel(
        title: impl Into<String>,
        expanded: bool,
        children: impl IntoIterator<Item = Self>,
    ) -> Self {
        Self {
            key: None,
            spec: WidgetSpec::Panel {
                title: title.into(),
                expanded,
            },
            children: children.into_iter().collect(),
            attachments: Vec::new(),
            switch_visuals: None,
            palette_action_text: None,
            layout: None,
            role: None,
            scrollable: false,
            hit_test_exclude: false,
            enabled: true,
            style: None,
            font_asset: None,
            font_face: None,
            table_header_face: None,
            letter_spacing: None,
            label_horizontal_scale: None,
            text_inset: None,
            auto_animations: None,
            visual_effects: None,
            accessible_name: None,
            live_region: None,
            submit_on_enter: false,
            tab_selected: None,
            toggle_pressed: None,
            tab_list: false,
        }
    }
    pub fn text_field(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(WidgetSpec::TextField {
            label: label.into(),
            value: value.into(),
            placeholder: String::new(),
        })
    }
    /// A text field with hint text that disappears when the user types.
    /// The hint also names the control for assistive technology.
    pub fn text_field_with_placeholder(
        placeholder: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        let placeholder = placeholder.into();
        Self::new(WidgetSpec::TextField {
            label: String::new(),
            value: value.into(),
            placeholder: placeholder.clone(),
        })
        .with_accessible_name(placeholder)
    }
    pub fn input_group(
        value: impl Into<String>,
        placeholder: impl Into<String>,
        group: InputGroup,
    ) -> Self {
        let clearable = group.clearable;
        let clear_label = group.clear_label.clone();
        let mut node = Self::new(WidgetSpec::InputGroup {
            value: value.into(),
            placeholder: placeholder.into(),
            group,
        });
        if clearable {
            node.children.push(
                Self::button(clear_label.as_deref().unwrap_or("Clear text"))
                    .with_key("clear")
                    .with_role("input-group-clear")
                    .with_accessible_name("Clear text")
                    .with_layout(UiLayoutNode {
                        z_index: 5,
                        ..UiLayoutNode::leaf(
                            UiLength::Px(if clear_label.is_some() { 40.0 } else { 20.0 }),
                            UiLength::Px(28.0),
                        )
                    }),
            );
        }
        node
    }
    /// Keep the owner role in sync with the semantics of its generated options.
    pub fn choice_tabs(tabs: ChoiceTabs) -> Self {
        let is_tab_list = tabs.semantics == crate::ChoiceTabSemantics::Tabs;
        let mut node = Self::widget(tabs);
        node.tab_list = is_tab_list;
        node
    }
    pub fn text_area(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::text_area_with_placeholder(label, value, "")
    }

    pub fn text_area_with_placeholder(
        label: impl Into<String>,
        value: impl Into<String>,
        placeholder: impl Into<String>,
    ) -> Self {
        Self::new(WidgetSpec::TextArea {
            label: label.into(),
            value: value.into(),
            placeholder: placeholder.into(),
        })
    }
    /// Native dropdown with a framed trigger and a separately measured popup.
    pub fn framed_dropdown(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: Option<usize>,
        subtle: bool,
    ) -> Self {
        Self::widget(
            crate::Dropdown::new(options, selected)
                .with_treatment(crate::DropdownTreatment::Framed { subtle }),
        )
        .with_component(crate::Label::new(label))
    }
    pub fn dropdown(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: Option<usize>,
    ) -> Self {
        Self::new(WidgetSpec::Dropdown {
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
        })
    }
    pub fn combobox(combo: Combobox) -> Self {
        Self::widget(combo)
    }
    pub fn menu(label: impl Into<String>, entries: impl IntoIterator<Item = MenuEntry>) -> Self {
        Self::new(WidgetSpec::Menu {
            label: label.into(),
            tree: MenuTree::new(entries.into_iter().collect()),
            display: MenuDisplay::Dropdown,
        })
    }
    pub fn pie_menu(
        label: impl Into<String>,
        entries: impl IntoIterator<Item = MenuEntry>,
    ) -> Self {
        Self::new(WidgetSpec::Menu {
            label: label.into(),
            tree: MenuTree::new(entries.into_iter().collect()),
            display: MenuDisplay::Pie,
        })
    }
    pub fn popover(label: impl Into<String>, entries: impl IntoIterator<Item = MenuEntry>) -> Self {
        Self::new(WidgetSpec::Menu {
            label: label.into(),
            tree: MenuTree::new(entries.into_iter().collect()),
            display: MenuDisplay::Popover,
        })
    }
    pub fn context_menu(
        label: impl Into<String>,
        entries: impl IntoIterator<Item = MenuEntry>,
    ) -> Self {
        Self::new(WidgetSpec::Menu {
            label: label.into(),
            tree: MenuTree::new(entries.into_iter().collect()),
            display: MenuDisplay::Context,
        })
    }
    pub fn progress(value: f32) -> Self {
        Self::widget(Progress::new(value))
    }
    pub fn indeterminate_progress() -> Self {
        Self::widget(Progress::indeterminate())
    }
    pub fn with_progress_style(mut self, style: crate::ProgressStyle) -> Self {
        if let WidgetSpec::Registered(definition) = &mut self.spec
            && let Some(progress) = definition.get_mut::<Progress>()
        {
            progress.style = style;
        }
        self
    }
    /// Caller-owned gradient palette phase, measured in turns.
    pub fn with_progress_palette_phase(mut self, phase: f32) -> Self {
        if let WidgetSpec::Registered(definition) = &mut self.spec
            && let Some(progress) = definition.get_mut::<Progress>()
            && phase.is_finite()
        {
            progress.palette_phase = phase.rem_euclid(1.0);
        }
        self
    }
    /// Caller-owned indeterminate sweep phase, measured in turns.
    pub fn with_progress_phase(mut self, phase: f32) -> Self {
        if let WidgetSpec::Registered(definition) = &mut self.spec
            && let Some(progress) = definition.get_mut::<Progress>()
            && phase.is_finite()
        {
            progress.phase = phase.rem_euclid(1.0);
            progress.manual_phase = true;
        }
        self
    }
    pub fn file_browser(directory: impl Into<PathBuf>) -> Self {
        Self::new(WidgetSpec::FileBrowser {
            directory: directory.into(),
        })
    }
    pub fn color_ramp(label: impl Into<String>, ramp: ColorRamp) -> Self {
        Self::new(WidgetSpec::ColorRamp {
            label: label.into(),
            ramp,
        })
    }
    pub fn color_ramp_default(label: impl Into<String>) -> Self {
        Self::color_ramp(label, ColorRamp::default())
    }
    pub fn hsv_color(label: impl Into<String>, color: Rgba) -> Self {
        Self::new(WidgetSpec::HsvColor {
            label: label.into(),
            color,
        })
    }
    pub fn hsv_color_default(label: impl Into<String>) -> Self {
        Self::hsv_color(label, Rgba(1.0, 0.0, 0.0, 1.0))
    }
    pub fn curve_editor(label: impl Into<String>, editor: CurveEditor) -> Self {
        Self::new(WidgetSpec::CurveEditor {
            label: label.into(),
            editor,
        })
    }
    pub fn curve_editor_default(label: impl Into<String>) -> Self {
        Self::curve_editor(label, CurveEditor::default())
    }
    pub fn list(label: impl Into<String>, model: ListModel<String>) -> Self {
        Self::new(WidgetSpec::List {
            label: label.into(),
            model,
        })
    }
    pub fn list_default(label: impl Into<String>) -> Self {
        Self::list(label, ListModel::default())
    }
    pub fn tree(label: impl Into<String>, model: TreeModel<String>) -> Self {
        Self::new(WidgetSpec::Tree {
            label: label.into(),
            model,
        })
    }
    pub fn tree_default(label: impl Into<String>) -> Self {
        Self::tree(label, TreeModel::default())
    }
    pub fn preview_grid(label: impl Into<String>, model: PreviewGrid) -> Self {
        Self::new(WidgetSpec::PreviewGrid {
            label: label.into(),
            model,
        })
    }
    pub fn preview_grid_default(label: impl Into<String>) -> Self {
        Self::preview_grid(label, PreviewGrid::default())
    }
    pub fn data_table(label: impl Into<String>, model: DataTable) -> Self {
        Self::new(WidgetSpec::DataTable {
            label: label.into(),
            model,
        })
    }
    pub fn data_table_default(label: impl Into<String>) -> Self {
        Self::data_table(
            label,
            DataTable {
                columns: vec![crate::TableColumn::new("Column", 180.0)],
                ..DataTable::default()
            },
        )
    }
    pub fn node_graph(label: impl Into<String>, model: NodeGraph) -> Self {
        Self::new(WidgetSpec::NodeGraph {
            label: label.into(),
            model,
        })
    }
    pub fn node_graph_default(label: impl Into<String>) -> Self {
        Self::node_graph(label, NodeGraph::default())
    }
    pub fn canvas(label: impl Into<String>, model: Canvas) -> Self {
        Self::new(WidgetSpec::Canvas {
            label: label.into(),
            model,
        })
    }
    pub fn canvas_default(label: impl Into<String>) -> Self {
        Self::canvas(label, Canvas::default())
    }
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn with_layout(mut self, layout: UiLayoutNode) -> Self {
        self.layout = Some(layout);
        self
    }
    pub fn with_width(mut self, width: UiLength) -> Self {
        let mut layout = self.layout.unwrap_or_else(|| layout_for(&self.spec));
        layout.size.width = width;
        self.layout = Some(layout);
        self.style
            .get_or_insert_with(UiInlineStyle::default)
            .set(UiStyleProperty::Width, UiStyleValue::Length(width));
        self
    }
    pub fn with_height(mut self, height: UiLength) -> Self {
        let mut layout = self.layout.unwrap_or_else(|| layout_for(&self.spec));
        layout.size.height = height;
        self.layout = Some(layout);
        self.style
            .get_or_insert_with(UiInlineStyle::default)
            .set(UiStyleProperty::Height, UiStyleValue::Length(height));
        self
    }
    pub fn with_gap(mut self, gap: f32) -> Self {
        let gap = if gap.is_finite() { gap.max(0.0) } else { 0.0 };
        let mut layout = self.layout.unwrap_or_else(|| layout_for(&self.spec));
        layout.gap = gap;
        self.layout = Some(layout);
        self.style
            .get_or_insert_with(UiInlineStyle::default)
            .set(UiStyleProperty::Gap, UiStyleValue::Scalar(gap));
        self
    }
    /// Align children on the cross axis without changing their content sizes.
    pub fn with_align_items(mut self, align: UiAlign) -> Self {
        let mut layout = self.layout.unwrap_or_else(|| layout_for(&self.spec));
        layout.align_items = align;
        self.layout = Some(layout);
        self.style
            .get_or_insert_with(UiInlineStyle::default)
            .set(UiStyleProperty::AlignItems, UiStyleValue::Align(align));
        self
    }
    pub fn with_padding(mut self, padding: UiEdges) -> Self {
        let mut layout = self.layout.unwrap_or_else(|| layout_for(&self.spec));
        layout.padding = padding;
        self.layout = Some(layout);
        self.style
            .get_or_insert_with(UiInlineStyle::default)
            .set(UiStyleProperty::Padding, UiStyleValue::Edges(padding));
        self
    }
    pub fn with_style(mut self, style: UiInlineStyle) -> Self {
        self.style = Some(style);
        self
    }
    /// Use a font asset for this node and its descendants while it is visible.
    pub fn with_font_asset(mut self, path: impl Into<String>) -> Self {
        self.font_asset = Some(path.into());
        self
    }
    /// Use a registered family and weight for this node and its descendants.
    pub fn with_font_face(mut self, face: UiFontFace) -> Self {
        self.font_face = Some(face);
        self
    }
    /// Use an independent font face for virtualized data-table headers.
    pub fn with_table_header_face(mut self, face: UiFontFace) -> Self {
        self.table_header_face = Some(face);
        self
    }
    /// Center the rail and thumb, leaving the value and label to the parent.
    pub fn track_only(self) -> Self {
        self.with_role("slider-track")
    }
    /// Use an independent font face for a slider's numeric readout.
    pub fn with_slider_value_face(mut self, face: UiFontFace) -> Self {
        match &mut self.spec {
            WidgetSpec::Slider { slider, .. } => slider.value_face = Some(face),
            WidgetSpec::SliderRange { value_face, .. } => *value_face = Some(face),
            _ => {}
        }
        self
    }
    /// Set text tracking without changing the accessible label text.
    pub fn with_letter_spacing(mut self, pixels: f32) -> Self {
        if pixels.is_finite() {
            self.letter_spacing = Some(pixels);
        }
        self
    }
    /// Scale a display label's glyphs horizontally without changing its layout width.
    pub fn with_label_horizontal_scale(mut self, scale: f32) -> Self {
        if matches!(self.spec, WidgetSpec::Label { .. }) && scale.is_finite() && scale > 0.0 {
            self.label_horizontal_scale = Some(scale);
        }
        self
    }
    /// Set the native editor's text inset without changing its outer layout.
    pub fn with_text_inset(mut self, horizontal: f32, vertical: f32) -> Self {
        if horizontal.is_finite() && vertical.is_finite() {
            self.text_inset = Some([horizontal.max(0.0), vertical.max(0.0)]);
        }
        self
    }
    pub fn with_auto_animations(mut self, animations: UiAutoAnimations) -> Self {
        self.auto_animations = Some(animations);
        self
    }
    pub fn with_visual_effects(mut self, effects: UiVisualEffects) -> Self {
        self.visual_effects = Some(effects);
        self
    }
    /// Fill this node's layout bounds behind its children, without changing hit testing.
    pub fn with_rect_fill(self, color: Rgba, radius: f32) -> Self {
        self.with_paint(Primitive::RoundedRect {
            rect: bbui_render::ClipRect {
                x: 0.,
                y: 0.,
                width: 1.,
                height: 1.,
            },
            radius: radius.max(0.),
            color,
        })
    }

    /// Paint a native primitive behind this node's children.
    pub fn with_paint(self, paint: Primitive) -> Self {
        self.with_component(UiPaint(paint))
    }
    pub fn with_text_effects(mut self, effects: crate::UiTextEffects) -> Self {
        self.visual_effects
            .get_or_insert_with(UiVisualEffects::default)
            .text = Some(effects);
        self
    }
    /// Attach state-aware track and thumb effects to either switch shape.
    pub fn with_switch_visuals(self, visuals: SwitchVisuals) -> Self {
        self.with_component(visuals)
    }

    pub fn with_palette_action_text(self, text: crate::commands::PaletteActionText) -> Self {
        self.with_component(text)
    }
    pub fn with_role(mut self, role: impl Into<String>) -> Self {
        self.role = Some(role.into());
        self
    }
    /// Keep this painted node out of pointer hit testing so its parent can receive the hit.
    pub fn with_hit_test_excluded(mut self) -> Self {
        self.hit_test_exclude = true;
        self
    }
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    /// Set the name announced by assistive technology without changing the painted text.
    pub fn with_accessible_name(mut self, name: impl Into<String>) -> Self {
        self.accessible_name = Some(name.into());
        self
    }
    /// Attach a numeric meter reading to this node's visible presentation.
    pub fn with_meter_value(self, value: MeterValue) -> Self {
        self.with_component(value)
    }
    /// Announce changes to this node using the host accessibility bridge.
    pub fn with_live_region(mut self, region: UiLiveRegion) -> Self {
        self.live_region = Some(region);
        self
    }
    pub fn with_submit_on_enter(mut self) -> Self {
        self.submit_on_enter = true;
        self
    }
    /// Mark this control as a selectable tab.
    pub fn with_tab_selected(mut self, selected: bool) -> Self {
        self.tab_selected = Some(selected);
        self
    }
    /// Expose a host-controlled toggle button's pressed state to assistive technology.
    pub fn with_toggle_pressed(mut self, pressed: bool) -> Self {
        self.toggle_pressed = Some(pressed);
        self
    }
    /// Mark a container as a tab list.
    pub fn with_tab_list(mut self) -> Self {
        self.tab_list = true;
        self
    }
    pub fn with_scroll(mut self) -> Self {
        self.scrollable = true;
        self
    }
    pub fn with_child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }
}
