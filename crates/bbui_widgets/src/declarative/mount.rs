use super::*;

pub(super) fn validate_node(node: &WidgetNode) -> Result<(), WidgetTreeError> {
    validate_node_shallow(node)?;
    for child in &node.children {
        validate_node(child)?;
    }
    Ok(())
}

pub(super) fn validate_node_shallow(node: &WidgetNode) -> Result<(), WidgetTreeError> {
    validate_sibling_keys(node)?;
    validate_spec(node)
}

pub(super) fn validate_sibling_keys(node: &WidgetNode) -> Result<(), WidgetTreeError> {
    let mut sibling_keys = std::collections::HashSet::new();
    for child in &node.children {
        if let Some(key) = &child.key
            && !sibling_keys.insert(key)
        {
            return Err(WidgetTreeError::DuplicateKey(key.clone()));
        }
    }
    Ok(())
}

pub(super) fn validate_spec(node: &WidgetNode) -> Result<(), WidgetTreeError> {
    if let WidgetSpec::EvaChart { chart } = &node.spec {
        chart
            .validate()
            .map_err(|error| WidgetTreeError::InvalidEvaChart {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaSyncView { view } = &node.spec {
        view.validate()
            .map_err(|error| WidgetTreeError::InvalidEvaSyncView {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaWaveform { waveform } = &node.spec {
        waveform
            .validate()
            .map_err(|error| WidgetTreeError::InvalidEvaWaveform {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaSolenoidGraph { graph } = &node.spec {
        graph
            .validate()
            .map_err(|error| WidgetTreeError::InvalidEvaSolenoidGraph {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaHexField { field } = &node.spec {
        field
            .validate()
            .map_err(|error| WidgetTreeError::InvalidEvaHexField {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaConnectors { wall } = &node.spec {
        wall.validate()
            .map_err(|error| WidgetTreeError::InvalidEvaConnectors {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaLogicFlow { flow } = &node.spec {
        flow.validate()
            .map_err(|error| WidgetTreeError::InvalidEvaLogicFlow {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::EvaSystemMap { map } = &node.spec {
        map.validate()
            .map_err(|error| WidgetTreeError::InvalidEvaSystemMap {
                key: node.key.clone(),
                error,
            })?;
    }
    if let WidgetSpec::Image {
        asset_id,
        width,
        height,
    } = &node.spec
        && (*asset_id == 0
            || !width.is_finite()
            || *width <= 0.0
            || !height.is_finite()
            || *height <= 0.0)
    {
        return Err(WidgetTreeError::InvalidLayout {
            key: node.key.clone(),
            message: "image asset and dimensions must be positive and finite",
        });
    }
    if let WidgetSpec::Container { kind, .. } = &node.spec {
        let invalid = match kind {
            WidgetContainer::Grid { columns: 0 } => Some("grid columns must be positive"),
            WidgetContainer::ResponsiveGrid {
                min_cell_width: 0, ..
            } => Some("responsive grid minimum cell width must be positive"),
            WidgetContainer::ResponsiveGrid { max_columns: 0, .. } => {
                Some("responsive grid maximum columns must be positive")
            }
            _ => None,
        };
        if let Some(message) = invalid {
            return Err(WidgetTreeError::InvalidLayout {
                key: node.key.clone(),
                message,
            });
        }
    }
    if let WidgetSpec::PopoverPanel { options } = &node.spec
        && (node.children.len() != 2
            || options.trigger_size.contains(&0)
            || options.content_size.contains(&0))
    {
        return Err(WidgetTreeError::InvalidLayout {
            key: node.key.clone(),
            message: "content popover requires a trigger, content, and positive dimensions",
        });
    }
    if let WidgetSpec::Number {
        value,
        min,
        max,
        step,
        kind,
        ..
    } = &node.spec
    {
        NumericField::new(*value, *min, *max, *step, *kind).map_err(|_| {
            WidgetTreeError::InvalidNumberField {
                key: node.key.clone(),
            }
        })?;
    }
    if let WidgetSpec::Slider { slider, .. } = &node.spec {
        Slider::from_field(slider.field.clone()).map_err(|message| {
            WidgetTreeError::InvalidSlider {
                key: node.key.clone(),
                message,
            }
        })?;
    }
    if let WidgetSpec::SliderRange {
        value,
        min,
        max,
        step,
        kind,
        ..
    } = &node.spec
    {
        Slider::with_kind(*value, *min, *max, *step, *kind).map_err(|message| {
            WidgetTreeError::InvalidSlider {
                key: node.key.clone(),
                message,
            }
        })?;
    }
    if let WidgetSpec::FileBrowser { directory } = &node.spec {
        FileBrowser::new(directory).map_err(|error| WidgetTreeError::FileBrowser {
            operation: error.operation,
            path: error.path,
            message: error.source.to_string(),
        })?;
    }
    if let WidgetSpec::ColorRamp { ramp, .. } = &node.spec {
        ramp.validate()
            .map_err(|message| WidgetTreeError::InvalidColorRamp {
                key: node.key.clone(),
                message,
            })?;
    }
    if let WidgetSpec::HsvColor { color, .. } = &node.spec {
        HsvColorEditor::from_rgba(*color).map_err(|message| WidgetTreeError::InvalidHsvColor {
            key: node.key.clone(),
            message,
        })?;
    }
    if let WidgetSpec::CurveEditor { editor, .. } = &node.spec {
        editor
            .validate()
            .map_err(|message| WidgetTreeError::InvalidCurveEditor {
                key: node.key.clone(),
                message,
            })?;
    }
    let collection_validation = match &node.spec {
        WidgetSpec::List { model, .. } => model.validate(),
        WidgetSpec::Tree { model, .. } => model.validate(),
        WidgetSpec::PreviewGrid { model, .. } => model.validate(),
        _ => Ok(()),
    };
    collection_validation.map_err(|message| WidgetTreeError::InvalidCollection {
        key: node.key.clone(),
        message,
    })?;
    if let WidgetSpec::DataTable { model, .. } = &node.spec {
        model
            .validate()
            .map_err(|message| WidgetTreeError::InvalidDataTable {
                key: node.key.clone(),
                message,
            })?;
    }
    if let WidgetSpec::NodeGraph { model, .. } = &node.spec {
        model
            .validate()
            .map_err(|message| WidgetTreeError::InvalidNodeGraph {
                key: node.key.clone(),
                message,
            })?;
    }
    if let WidgetSpec::Canvas { model, .. } = &node.spec {
        let json = model
            .to_json()
            .map_err(|error| WidgetTreeError::InvalidCanvas {
                key: node.key.clone(),
                message: error.to_string(),
            })?;
        Canvas::from_json(&json).map_err(|message| WidgetTreeError::InvalidCanvas {
            key: node.key.clone(),
            message,
        })?;
    }
    if let WidgetSpec::Menu { tree, .. } = &node.spec {
        tree.validate()
            .map_err(|message| WidgetTreeError::InvalidMenu {
                key: node.key.clone(),
                message: message.to_owned(),
            })?;
    }
    Ok(())
}

pub(super) fn spawn_node(
    world: &mut World,
    node: &WidgetNode,
    parent: Option<Entity>,
) -> Result<Entity, WidgetTreeError> {
    if let Some(face) = &node.font_face {
        crate::eva::fonts::register_if_used(world, face);
    }
    if let Some(face) = &node.table_header_face {
        crate::eva::fonts::register_if_used(world, face);
    }
    let mut layout = node.layout.unwrap_or_else(|| layout_for(&node.spec));
    if node.scrollable {
        layout.clip_contents = true;
    }
    let mut entity = world.spawn((
        UiNode,
        UiEnabled(node.enabled),
        UiVisible(true),
        layout,
        WidgetElement {
            key: node.key.clone(),
            spec: node.spec.clone(),
        },
        WidgetProps::from(node),
    ));
    if let Some(key) = &node.key {
        entity.insert(UiKey(key.clone()));
    }
    if let Some(text) = &node.palette_action_text {
        entity.insert(text.clone());
    }
    if let Some(name) = &node.accessible_name {
        entity.insert(UiAccessibleName(name.clone()));
    }
    if let Some(region) = node.live_region {
        entity.insert(region);
    }
    if node.submit_on_enter {
        entity.insert(UiSubmitOnEnter);
    }
    if let Some(selected) = node.tab_selected {
        entity.insert(UiTab { selected });
    }
    if let Some(pressed) = node.toggle_pressed {
        entity.insert(ToggleButtonPressed(pressed));
    }
    if let Some(readout) = node.seven_segment {
        entity.insert(readout);
    }
    if let Some(bars) = node.level_bars_paint {
        entity.insert(bars);
    }
    if let Some(meter) = node.meter_value {
        entity.insert(meter);
    }
    if node.tab_list {
        entity.insert(UiTabList);
    }
    if matches!(
        &node.spec,
        WidgetSpec::Container {
            kind: WidgetContainer::MenuBar,
            ..
        }
    ) {
        entity.insert(UiRole::new("menu-bar"));
    }
    if matches!(&node.spec, WidgetSpec::Tooltip { .. }) {
        entity.insert(UiRole::new("tooltip-host"));
    }
    if let Some(style) = &node.style {
        entity.insert(style.clone());
    }
    if let Some(path) = &node.font_asset {
        entity.insert(UiFontAsset::new(path.clone()));
    }
    if let Some(face) = &node.font_face {
        entity.insert(face.clone());
    }
    if let Some(face) = &node.table_header_face {
        entity.insert(TableHeaderFace(face.clone()));
    }
    if let Some(animations) = &node.auto_animations {
        entity.insert(animations.clone());
    }
    if let Some(effects) = &node.visual_effects {
        entity.insert(effects.clone());
    }
    if let Some(paint) = &node.paint {
        entity.insert(paint.clone());
    }
    if let Some(visuals) = &node.switch_visuals {
        entity.insert(visuals.clone());
    }
    if node.scrollable {
        entity.insert(UiScroll::new());
    }
    if node.hit_test_exclude {
        entity.insert(UiHitTestExclude);
    }
    if matches!(
        &node.spec,
        WidgetSpec::Button { .. }
            | WidgetSpec::IconButton { .. }
            | WidgetSpec::IconButtonAsset { .. }
            | WidgetSpec::Checkbox { .. }
            | WidgetSpec::RadioGroup { .. }
            | WidgetSpec::ChoiceTabs { .. }
            | WidgetSpec::Number { .. }
            | WidgetSpec::ExactNumber { .. }
            | WidgetSpec::Slider { .. }
            | WidgetSpec::SliderRange { .. }
            | WidgetSpec::Panel { .. }
            | WidgetSpec::TextField { .. }
            | WidgetSpec::InputGroup { .. }
            | WidgetSpec::TextArea { .. }
            | WidgetSpec::Dropdown { .. }
            | WidgetSpec::Combobox { .. }
            | WidgetSpec::Menu { .. }
            | WidgetSpec::FileBrowser { .. }
            | WidgetSpec::ColorRamp { .. }
            | WidgetSpec::HsvColor { .. }
            | WidgetSpec::CurveEditor { .. }
            | WidgetSpec::List { .. }
            | WidgetSpec::Tree { .. }
            | WidgetSpec::PreviewGrid { .. }
            | WidgetSpec::DataTable { .. }
            | WidgetSpec::NodeGraph { .. }
            | WidgetSpec::Canvas { .. }
    ) || matches!(&node.spec, WidgetSpec::EvaChart { chart } if !chart.range_options.is_empty())
        || matches!(&node.spec, WidgetSpec::EvaShowCard { card } if card.interactive())
        || matches!(&node.spec, WidgetSpec::EvaConnectors { wall } if wall.interactive)
        || matches!(&node.spec, WidgetSpec::EvaLogicFlow { flow } if flow.interactive)
        || matches!(&node.spec, WidgetSpec::EvaSystemMap { map } if map.interactive)
    {
        entity.insert((UiFocusable, UiTabIndex(0)));
    }
    let id = entity.id();
    if let Some(parent) = parent {
        set_parent(world, id, parent).map_err(WidgetTreeError::Hierarchy)?;
    }
    insert_control(world, id, &node.spec)?;
    sync_eva_disclosure(world, id, node);
    if let Some(pixels) = node.letter_spacing {
        if let Some(mut layout) = world.get_mut::<UiTextLayout>(id) {
            layout.letter_spacing = LetterSpacing::Px(pixels);
        } else {
            let mut layout = UiTextLayout::default();
            layout.letter_spacing = LetterSpacing::Px(pixels);
            world.entity_mut(id).insert(layout);
        }
    }
    if let Some(scale) = node.label_horizontal_scale
        && let Some(mut layout) = world.get_mut::<UiTextLayout>(id)
    {
        layout.horizontal_scale = scale;
    }
    if let Some(inset) = node.text_inset
        && let Some(mut layout) = world.get_mut::<UiTextLayout>(id)
    {
        layout.inset = inset;
    }
    // An explicit role describes the caller's chosen presentation. Control defaults must not
    // replace it when the node is mounted.
    if let Some(role) = &node.role {
        world.entity_mut(id).insert(UiRole::new(role.clone()));
    }
    if let WidgetSpec::Menu { tree, .. } = &node.spec {
        spawn_menu_items(world, id, tree);
    }
    for child in &node.children {
        let child_id = spawn_node(world, child, Some(id))?;
        if matches!(
            &node.spec,
            WidgetSpec::Panel {
                expanded: false,
                ..
            }
        ) {
            world.entity_mut(child_id).insert(UiVisible(false));
        }
        if matches!(&node.spec, WidgetSpec::PopoverPanel { .. })
            && world
                .get::<UiChildren>(id)
                .is_some_and(|children| children.0.len() == 2)
        {
            world.entity_mut(child_id).insert(UiVisible(false));
        }
    }
    Ok(id)
}

pub(super) fn sync_eva_disclosure(world: &mut World, entity: Entity, node: &WidgetNode) {
    let Some(disclosure) = &node.eva_disclosure else {
        world.entity_mut(entity).remove::<EvaDisclosure>();
        return;
    };
    for face in [
        &disclosure.theme.typography.action,
        &disclosure.theme.typography.mono,
        &disclosure.theme.typography.mincho,
    ] {
        crate::eva::fonts::register_if_used(world, face);
    }
    if world.get::<EvaDisclosure>(entity) != Some(disclosure) {
        world.entity_mut(entity).insert(disclosure.clone());
    }
    if let Some(mut panel) = world.get_mut::<Panel>(entity) {
        panel.exclusive = disclosure.exclusive;
        panel.persistence_key.clone_from(&node.key);
    }
}

pub(super) fn spawn_menu_items(world: &mut World, owner: Entity, tree: &MenuTree) {
    let mut item_entities = Vec::new();
    for (parent_path, index, entry) in tree.flattened() {
        let item = world
            .spawn((
                UiNode,
                UiEnabled(entry.enabled && !entry.separator),
                UiVisible(false),
                UiRole::new("menu-item"),
                MenuItemControl {
                    owner,
                    id: entry.id.clone(),
                    label: entry.label.clone(),
                    parent_path,
                    index,
                    enabled: entry.enabled,
                    separator: entry.separator,
                    has_submenu: !entry.children.is_empty(),
                    shortcut: entry.shortcut.clone(),
                },
            ))
            .id();
        let _ = set_parent(world, item, owner);
        item_entities.push(item);
    }
    if let Some(mut menu) = world.get_mut::<MenuControl>(owner) {
        menu.items = item_entities;
    }
}

pub(super) fn layout_for(spec: &WidgetSpec) -> UiLayoutNode {
    match spec {
        WidgetSpec::Container { kind, gap } => UiLayoutNode {
            mode: match kind {
                WidgetContainer::Row | WidgetContainer::MenuBar => UiLayoutMode::Row,
                WidgetContainer::Column => UiLayoutMode::Column,
                WidgetContainer::Overlay => UiLayoutMode::Overlay,
                WidgetContainer::Grid { columns } => UiLayoutMode::Grid { columns: *columns },
                WidgetContainer::ResponsiveGrid {
                    min_cell_width,
                    max_columns,
                } => UiLayoutMode::ResponsiveGrid {
                    min_cell_width: *min_cell_width,
                    max_columns: *max_columns,
                },
                WidgetContainer::Flex { direction, wrap } => UiLayoutMode::Flex {
                    direction: *direction,
                    wrap: *wrap,
                },
                WidgetContainer::Inline => UiLayoutMode::Inline,
                WidgetContainer::Box | WidgetContainer::Scroll => UiLayoutMode::Column,
                WidgetContainer::PropertyRow => UiLayoutMode::Row,
            },
            gap: if gap.is_finite() { gap.max(0.0) } else { 0.0 },
            ..UiLayoutNode::default()
        },
        WidgetSpec::Label { wrap: true, .. } => {
            UiLayoutNode::leaf(UiLength::Fill(1.0), UiLength::Auto)
        }
        WidgetSpec::Label { .. } => UiLayoutNode::leaf(UiLength::Auto, UiLength::Px(24.0)),
        WidgetSpec::Image { width, height, .. } => {
            UiLayoutNode::leaf(UiLength::Px(*width), UiLength::Px(*height))
        }
        WidgetSpec::Tag { tag } => UiLayoutNode::leaf(
            UiLength::Px((tag.text.chars().count() as f32 * 8.0 + 20.0).max(32.0)),
            UiLength::Px(22.0),
        ),
        WidgetSpec::Badge { badge } => UiLayoutNode::leaf(
            UiLength::Px(if matches!(badge.content, crate::BadgeContent::Count(0)) {
                0.0
            } else {
                (badge.label().chars().count() as f32 * 8.0 + 12.0).max(18.0)
            }),
            UiLength::Px(18.0),
        ),
        WidgetSpec::KeyboardHint { hint } => UiLayoutNode::leaf(
            UiLength::Px((hint.display().chars().count() as f32 * 8.0 + 16.0).max(24.0)),
            UiLength::Px(22.0),
        ),
        WidgetSpec::Tooltip { .. } => UiLayoutNode::column(0.0),
        WidgetSpec::PopoverPanel { options } => UiLayoutNode {
            mode: UiLayoutMode::Overlay,
            size: bbui_layout::UiSize {
                width: UiLength::Px(f32::from(options.trigger_size[0])),
                height: UiLength::Px(f32::from(options.trigger_size[1])),
            },
            ..UiLayoutNode::default()
        },
        WidgetSpec::Panel { .. } => UiLayoutNode {
            mode: UiLayoutMode::Column,
            gap: 4.0,
            padding: UiEdges {
                left: 8.0,
                top: 28.0,
                right: 8.0,
                bottom: 8.0,
            },
            ..UiLayoutNode::default()
        },
        WidgetSpec::RadioGroup { group, .. } => UiLayoutNode::leaf(
            UiLength::Px(220.0),
            UiLength::Px(24.0 * (group.options.len().max(1) as f32 + 1.0)),
        ),
        WidgetSpec::ChoiceTabs { .. } => {
            UiLayoutNode::leaf(UiLength::Px(300.0), UiLength::Px(34.0))
        }
        WidgetSpec::EvaChart { .. } => UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0)),
        WidgetSpec::EvaShowCard { .. } => {
            UiLayoutNode::leaf(UiLength::Px(220.0), UiLength::Px(196.0))
        }
        WidgetSpec::EvaSyncView { .. } => {
            UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
        }
        WidgetSpec::EvaWaveform { .. } => {
            UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
        }
        WidgetSpec::EvaSolenoidGraph { .. } => {
            UiLayoutNode::leaf(UiLength::Px(440.0), UiLength::Px(720.0))
        }
        WidgetSpec::EvaHexField { .. } => {
            UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
        }
        WidgetSpec::EvaConnectors { .. } => {
            UiLayoutNode::leaf(UiLength::Px(1060.0), UiLength::Px(520.0))
        }
        WidgetSpec::EvaLogicFlow { .. } => {
            UiLayoutNode::leaf(UiLength::Px(900.0), UiLength::Px(560.0))
        }
        WidgetSpec::EvaSystemMap { .. } => {
            UiLayoutNode::leaf(UiLength::Px(900.0), UiLength::Px(560.0))
        }
        WidgetSpec::Slider { slider, .. } if slider.value_text().chars().count() > 14 => {
            UiLayoutNode::leaf(UiLength::Px(260.0), UiLength::Px(48.0))
        }
        WidgetSpec::Slider { .. } | WidgetSpec::SliderRange { .. } => {
            UiLayoutNode::leaf(UiLength::Px(260.0), UiLength::Px(32.0))
        }
        WidgetSpec::IconButton { .. } => UiLayoutNode::leaf(UiLength::Px(32.0), UiLength::Px(28.0)),
        WidgetSpec::IconButtonAsset { .. } => {
            UiLayoutNode::leaf(UiLength::Px(32.0), UiLength::Px(28.0))
        }
        WidgetSpec::TextArea { .. } => UiLayoutNode::leaf(UiLength::Px(220.0), UiLength::Px(96.0)),
        WidgetSpec::InputGroup { .. } => UiLayoutNode {
            size: bbui_layout::UiSize {
                width: UiLength::Px(300.0),
                height: UiLength::Px(36.0),
            },
            justify_content: bbui_layout::UiJustify::End,
            align_items: bbui_layout::UiAlign::Center,
            ..UiLayoutNode::row(0.0)
        },
        WidgetSpec::Combobox { .. } => UiLayoutNode::leaf(UiLength::Px(300.0), UiLength::Px(36.0)),
        WidgetSpec::FileBrowser { .. } => {
            UiLayoutNode::leaf(UiLength::Px(480.0), UiLength::Px(320.0))
        }
        WidgetSpec::ColorRamp { .. } => {
            UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(220.0))
        }
        WidgetSpec::HsvColor { .. } => UiLayoutNode::leaf(UiLength::Px(448.0), UiLength::Px(236.0)),
        WidgetSpec::CurveEditor { .. } => {
            UiLayoutNode::leaf(UiLength::Px(440.0), UiLength::Px(280.0))
        }
        WidgetSpec::List { .. } => UiLayoutNode::leaf(UiLength::Px(300.0), UiLength::Px(300.0)),
        WidgetSpec::Tree { .. } => UiLayoutNode::leaf(UiLength::Px(320.0), UiLength::Px(340.0)),
        WidgetSpec::PreviewGrid { .. } => {
            UiLayoutNode::leaf(UiLength::Px(440.0), UiLength::Px(340.0))
        }
        WidgetSpec::DataTable { .. } => {
            UiLayoutNode::leaf(UiLength::Px(620.0), UiLength::Px(360.0))
        }
        WidgetSpec::NodeGraph { .. } => {
            UiLayoutNode::leaf(UiLength::Px(620.0), UiLength::Px(440.0))
        }
        WidgetSpec::Canvas { .. } => UiLayoutNode::leaf(UiLength::Px(640.0), UiLength::Px(420.0)),
        _ => UiLayoutNode::leaf(UiLength::Px(160.0), UiLength::Px(24.0)),
    }
}

pub(super) fn insert_control(
    world: &mut World,
    entity: Entity,
    spec: &WidgetSpec,
) -> Result<(), WidgetTreeError> {
    match spec {
        WidgetSpec::Container { .. } => {}
        WidgetSpec::Tooltip { text, options } => {
            world
                .entity_mut(entity)
                .insert(TooltipControl::new(text.clone()).with_options(*options));
        }
        WidgetSpec::PopoverPanel { options } => {
            world.entity_mut(entity).insert(PopoverPanel::new(*options));
        }
        WidgetSpec::Label { text, wrap } => {
            let mut text_layout = UiTextLayout::default();
            // Labels paint from their layout origin, so intrinsic measurement should not reserve
            // the editor inset used by text fields.
            text_layout.inset = [0.0, 0.0];
            text_layout.multiline = *wrap;
            text_layout.wrap = *wrap;
            world.entity_mut(entity).insert((
                Label::new(text.clone()),
                TextBuffer::new(text.clone()),
                text_layout,
                IntrinsicLabelText,
            ));
        }
        WidgetSpec::Image { asset_id, .. } => {
            world.entity_mut(entity).insert(WidgetImage {
                asset_id: *asset_id,
            });
        }
        WidgetSpec::Tag { tag } => {
            world
                .entity_mut(entity)
                .insert((tag.clone(), UiRole::new("tag")));
            if world.get::<UiAccessibleName>(entity).is_none() {
                world.entity_mut(entity).insert((
                    UiAccessibleName(tag.text.clone()),
                    crate::indicators::IndicatorAutoName,
                ));
            }
        }
        WidgetSpec::Badge { badge } => {
            world
                .entity_mut(entity)
                .insert((badge.clone(), UiRole::new("badge")));
            if world.get::<UiAccessibleName>(entity).is_none() {
                world.entity_mut(entity).insert((
                    UiAccessibleName(badge.accessible_name()),
                    crate::indicators::IndicatorAutoName,
                ));
            }
        }
        WidgetSpec::KeyboardHint { hint } => {
            world
                .entity_mut(entity)
                .insert((hint.clone(), UiRole::new("keyboard-hint")));
            if world.get::<UiAccessibleName>(entity).is_none() {
                world.entity_mut(entity).insert((
                    UiAccessibleName(hint.display()),
                    crate::indicators::IndicatorAutoName,
                ));
            }
        }
        WidgetSpec::Button { label } => {
            world.entity_mut(entity).insert(Button::new(label.clone()));
        }
        WidgetSpec::IconButton {
            icon,
            accessible_name,
        } => {
            world.entity_mut(entity).insert((
                IconButton::new(icon.clone(), accessible_name.clone()),
                UiRole::new("button"),
            ));
        }
        WidgetSpec::IconButtonAsset {
            path,
            accessible_name,
        } => {
            world.entity_mut(entity).insert((
                IconButton::new("", accessible_name.clone()),
                IconButtonAsset::new(path.clone()),
                IconButtonAssetState::default(),
                UiRole::new("button"),
            ));
        }
        WidgetSpec::Checkbox { label, checked } => {
            world
                .entity_mut(entity)
                .insert(Checkbox::new(label.clone(), *checked));
        }
        WidgetSpec::RadioGroup { label, group } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                group.clone(),
                UiRole::new("radio-group"),
            ));
        }
        WidgetSpec::ChoiceTabs { tabs } => {
            world.entity_mut(entity).insert(tabs.clone());
        }
        WidgetSpec::Number {
            label,
            value,
            min,
            max,
            step,
            kind,
        } => {
            let field = NumericField::new(*value, *min, *max, *step, *kind)
                .map_err(|_| WidgetTreeError::InvalidNumberField { key: None })?;
            world
                .entity_mut(entity)
                .insert((Label::new(label.clone()), field));
        }
        WidgetSpec::ExactNumber { label, field } => {
            world
                .entity_mut(entity)
                .insert((Label::new(label.clone()), field.clone()));
        }
        WidgetSpec::Slider { label, slider } => {
            if let Some(face) = &slider.value_face {
                crate::eva::fonts::register_if_used(world, face);
            }
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                slider.clone(),
                UiRole::new("slider"),
            ));
        }
        WidgetSpec::SliderRange {
            label,
            value,
            min,
            max,
            step,
            kind,
            value_face,
        } => {
            let mut slider = Slider::with_kind(*value, *min, *max, *step, *kind)
                .map_err(|message| WidgetTreeError::InvalidSlider { key: None, message })?;
            if let Some(face) = value_face {
                crate::eva::fonts::register_if_used(world, face);
                slider.value_face = Some(face.clone());
            }
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                slider,
                UiRole::new("slider"),
            ));
        }
        WidgetSpec::Panel { title, expanded } => {
            world.entity_mut(entity).insert((
                Panel::new(title.clone(), *expanded),
                UiContentReveal::new(if *expanded { 1.0 } else { 0.0 }),
            ));
        }
        WidgetSpec::TextField {
            label,
            value,
            placeholder,
        } => {
            let mut field = TextField::new(value.clone());
            field.placeholder.clone_from(placeholder);
            let mut text_layout = UiTextLayout::text_field(label.clone());
            text_layout.placeholder.clone_from(placeholder);
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                field,
                TextBuffer::new(value.clone()),
                UiExternalClipboard,
                text_layout,
            ));
        }
        WidgetSpec::InputGroup {
            value,
            placeholder,
            group,
        } => {
            let mut field = TextField::new(value.clone());
            field.placeholder = placeholder.clone();
            let mut text_layout = UiTextLayout::text_field("");
            text_layout.inset = [
                if group.leading_icon.is_some() {
                    34.0
                } else {
                    12.0
                },
                7.0,
            ];
            world.entity_mut(entity).insert((
                field,
                group.clone(),
                TextBuffer::new(value.clone()),
                UiExternalClipboard,
                text_layout,
            ));
        }
        WidgetSpec::TextArea { label, value } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                TextArea::new(value.clone()),
                TextBuffer::new(value.clone()),
                UiExternalClipboard,
                UiMultiline,
                UiTextLayout::text_area(label.clone(), true),
                UiWheelHandled,
            ));
        }
        WidgetSpec::Dropdown {
            label,
            options,
            selected,
        } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                Dropdown::new(options.clone(), *selected),
                UiWheelHandled,
            ));
        }
        WidgetSpec::Combobox { combo } => {
            let mut field = TextField::new("");
            field.placeholder = combo.placeholder.clone();
            let mut layout = UiTextLayout::text_field("");
            layout.inset = [12.0, 7.0];
            world.entity_mut(entity).insert((
                combo.clone(),
                Dropdown::new(combo.options.clone(), None),
                field,
                TextBuffer::new(""),
                UiExternalClipboard,
                layout,
                UiWheelHandled,
            ));
        }
        WidgetSpec::Menu {
            label,
            tree,
            display,
        } => {
            let role = match display {
                MenuDisplay::Dropdown => "menu-trigger",
                MenuDisplay::Popover => "popover-trigger",
                MenuDisplay::Context => "context-menu-trigger",
                MenuDisplay::Pie => "pie-menu-trigger",
            };
            world.entity_mut(entity).insert((
                MenuControl::new(label.clone(), tree.clone(), *display),
                UiRole::new(role),
            ));
        }
        WidgetSpec::Progress { progress } => {
            world.entity_mut(entity).insert(progress.clone());
        }
        WidgetSpec::EvaChart { chart } => {
            for face in [
                &chart.theme.typography.action,
                &chart.theme.typography.mincho,
                &chart.theme.typography.mono,
                &chart.theme.typography.wide,
            ] {
                crate::eva::fonts::register_if_used(world, face);
            }
            world.entity_mut(entity).insert(chart.as_ref().clone());
        }
        WidgetSpec::EvaShowCard { card } => {
            for face in [
                &card.theme.typography.action,
                &card.theme.typography.display,
                &card.theme.typography.mincho,
                &card.theme.typography.mono,
                &card.theme.typography.serif,
            ] {
                crate::eva::fonts::register_if_used(world, face);
            }
            if card.interactive() {
                world
                    .entity_mut(entity)
                    .insert(Button::new(card.accessible_label()));
            } else {
                world.entity_mut(entity).remove::<Button>();
            }
            world.entity_mut(entity).insert(card.as_ref().clone());
        }
        WidgetSpec::EvaSyncView { view } => {
            world.entity_mut(entity).insert(view.as_ref().clone());
        }
        WidgetSpec::EvaWaveform { waveform } => {
            world.entity_mut(entity).insert(waveform.as_ref().clone());
        }
        WidgetSpec::EvaSolenoidGraph { graph } => {
            world.entity_mut(entity).insert(graph.as_ref().clone());
        }
        WidgetSpec::EvaHexField { field } => {
            world.entity_mut(entity).insert(field.as_ref().clone());
        }
        WidgetSpec::EvaConnectors { wall } => {
            world.entity_mut(entity).insert(wall.as_ref().clone());
        }
        WidgetSpec::EvaLogicFlow { flow } => {
            world.entity_mut(entity).insert(flow.as_ref().clone());
        }
        WidgetSpec::EvaSystemMap { map } => {
            world.entity_mut(entity).insert(map.as_ref().clone());
        }
        WidgetSpec::FileBrowser { directory } => {
            let mut browser =
                FileBrowser::new(directory).map_err(|error| WidgetTreeError::FileBrowser {
                    operation: error.operation,
                    path: error.path,
                    message: error.source.to_string(),
                })?;
            if let Some(root) = world
                .get::<FileBrowser>(entity)
                .and_then(|browser| browser.confinement_root())
                .map(PathBuf::from)
            {
                browser
                    .confine_to(&root)
                    .map_err(|error| WidgetTreeError::FileBrowser {
                        operation: error.operation,
                        path: error.path,
                        message: error.source.to_string(),
                    })?;
            }
            world.entity_mut(entity).insert((
                browser,
                FileBrowserViewState::default(),
                UiWheelHandled,
            ));
        }
        WidgetSpec::ColorRamp { label, ramp } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                ramp.clone(),
                ColorRampEditorState::default(),
            ));
        }
        WidgetSpec::HsvColor { label, color } => {
            let editor = HsvColorEditor::from_rgba(*color)
                .map_err(|message| WidgetTreeError::InvalidHsvColor { key: None, message })?;
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                editor,
                HsvColorEditorState::default(),
            ));
        }
        WidgetSpec::CurveEditor { label, editor } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                editor.clone(),
                UiWheelHandled,
            ));
        }
        WidgetSpec::List { label, model } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                model.clone(),
                CollectionEditorState::default(),
                UiWheelHandled,
            ));
        }
        WidgetSpec::Tree { label, model } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                model.clone(),
                CollectionEditorState::default(),
                UiWheelHandled,
            ));
        }
        WidgetSpec::PreviewGrid { label, model } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                model.clone(),
                CollectionEditorState::default(),
                UiWheelHandled,
            ));
        }
        WidgetSpec::DataTable { label, model } => {
            if world
                .get::<Label>(entity)
                .is_none_or(|current| current.text != *label)
            {
                world.entity_mut(entity).insert(Label::new(label.clone()));
            }
            world.entity_mut(entity).insert(model.clone());
            if world.get::<UiRole>(entity).is_none() {
                world.entity_mut(entity).insert(UiRole::new("table"));
            }
            if world.get::<UiWheelHandled>(entity).is_none() {
                world.entity_mut(entity).insert(UiWheelHandled);
            }
        }
        WidgetSpec::NodeGraph { label, model } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                model.clone(),
                NodeGraphEditorState::default(),
                UiRole::new("node-graph"),
                UiWheelHandled,
            ));
        }
        WidgetSpec::Canvas { label, model } => {
            world.entity_mut(entity).insert((
                Label::new(label.clone()),
                model.clone(),
                UiRole::new("canvas"),
                UiWheelHandled,
            ));
        }
    }
    Ok(())
}

/// Keep the private measurement buffer for plain labels in sync before TextMeasure.
/// Label entities are deliberately not focusable, so this buffer only feeds shaping and
/// intrinsic layout; it does not make labels editable.
#[expect(
    clippy::type_complexity,
    reason = "The query combines the mount marker with direct label and buffer edits"
)]
pub(crate) fn sync_intrinsic_label_text(
    mut labels: Query<
        (Entity, &Label, &mut TextBuffer),
        (
            With<IntrinsicLabelText>,
            Or<(
                Changed<IntrinsicLabelText>,
                Changed<Label>,
                Changed<TextBuffer>,
            )>,
        ),
    >,
    mut dirty: Option<ResMut<UiDirty>>,
) {
    for (entity, label, mut buffer) in &mut labels {
        if buffer.as_str() != label.text {
            *buffer = TextBuffer::new(label.text.clone());
            if let Some(dirty) = dirty.as_deref_mut() {
                dirty.mark(UiDirtyDomain::TextMeasure, entity);
                dirty.mark(UiDirtyDomain::TextLayout, entity);
                dirty.mark(UiDirtyDomain::TextSync, entity);
            }
        }
    }
}
