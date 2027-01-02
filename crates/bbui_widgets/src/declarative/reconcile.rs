use super::*;
use std::collections::{HashMap, HashSet};

/// Validate only new or changed controls; unchanged file-browser and graph declarations
/// must not rescan the filesystem or serialize large models during an idle reconciliation.
pub(super) fn preflight_reconcile(
    world: &World,
    entity: Entity,
    node: &WidgetNode,
) -> Result<(), WidgetTreeError> {
    validate_sibling_keys(node)?;
    validate_attachments(node)?;
    let previous = world
        .get::<WidgetElement>(entity)
        .ok_or(WidgetTreeError::MissingRoot)?;
    if previous.spec != node.spec {
        validate_spec(node)?;
        if let WidgetSpec::FileBrowser { directory } = &node.spec
            && let Some(root) = world
                .get::<FileBrowser>(entity)
                .and_then(FileBrowser::confinement_root)
        {
            let mut browser =
                FileBrowser::new(directory).map_err(|error| WidgetTreeError::FileBrowser {
                    operation: error.operation,
                    path: error.path,
                    message: error.source.to_string(),
                })?;
            browser
                .confine_to(root)
                .map_err(|error| WidgetTreeError::FileBrowser {
                    operation: error.operation,
                    path: error.path,
                    message: error.source.to_string(),
                })?;
        }
    }
    if node.children.is_empty() {
        return Ok(());
    }
    let old_children = world
        .get::<UiChildren>(entity)
        .map_or_else(Vec::new, |children| {
            children
                .0
                .iter()
                .copied()
                .filter(|child| world.get::<WidgetElement>(*child).is_some())
                .collect()
        });
    let keyed: HashMap<_, _> = old_children
        .iter()
        .filter_map(|child| {
            world
                .get::<UiKey>(*child)
                .map(|key| (key.0.as_str(), *child))
        })
        .collect();
    for (index, declaration) in node.children.iter().enumerate() {
        let existing = declaration
            .key
            .as_deref()
            .and_then(|key| keyed.get(key).copied())
            .or_else(|| {
                declaration
                    .key
                    .is_none()
                    .then(|| old_children.get(index).copied())
                    .flatten()
                    .filter(|child| world.get::<UiKey>(*child).is_none())
            });
        if let Some(child) = existing {
            preflight_reconcile(world, child, declaration)?;
        } else {
            validate_node(declaration)?;
        }
    }
    Ok(())
}

pub(super) fn reconcile_node(
    world: &mut World,
    entity: Entity,
    node: &WidgetNode,
) -> Result<Entity, WidgetTreeError> {
    // An unchanged control retains its live state. Compare before cloning
    // the previous spec and its erased attachments, but still visit children.
    let props = WidgetProps::from(node);
    if world
        .get::<WidgetElement>(entity)
        .is_some_and(|old| old.key == node.key && old.spec == node.spec)
        && world.get::<WidgetProps>(entity) == Some(&props)
    {
        return reconcile_children(world, entity, node);
    }
    let Some(previous) = world.get::<WidgetElement>(entity).cloned() else {
        return Err(WidgetTreeError::MissingRoot);
    };
    if !previous.spec.same_kind(&node.spec) {
        let parent = world
            .get::<bbui_core::UiParent>(entity)
            .map(|parent| parent.0);
        let replacement = spawn_node(world, node, parent)?;
        remove_subtree(world, entity);
        return Ok(replacement);
    }

    let old_props = world.get::<WidgetProps>(entity).cloned();
    let spec_changed = previous.spec != node.spec;
    let inferred_layout_changed = spec_changed
        && props.layout.is_none()
        && layout_for(&previous.spec) != layout_for(&node.spec);
    if previous.key != node.key || spec_changed {
        if spec_changed {
            // A changed declaration is an explicit replacement of the control's value and
            // configuration. An unchanged declaration leaves live interaction state untouched.
            if matches!(previous.spec, WidgetSpec::Menu { .. }) {
                let virtual_children =
                    world
                        .get::<UiChildren>(entity)
                        .map_or_else(Vec::new, |children| {
                            children
                                .0
                                .iter()
                                .copied()
                                .filter(|child| world.get::<MenuItemControl>(*child).is_some())
                                .collect()
                        });
                for child in virtual_children {
                    remove_subtree(world, child);
                }
            }
            insert_control(world, entity, &node.spec)?;
            if matches!(
                node.spec,
                WidgetSpec::Container {
                    kind: WidgetContainer::MenuBar,
                    ..
                }
            ) {
                world.entity_mut(entity).insert(UiRole::new("menu-bar"));
            } else if matches!(
                previous.spec,
                WidgetSpec::Container {
                    kind: WidgetContainer::MenuBar,
                    ..
                }
            ) && node.role.is_none()
            {
                world.entity_mut(entity).remove::<UiRole>();
            }
            if let Some(role) = &node.role {
                world.entity_mut(entity).insert(UiRole::new(role.clone()));
            }
            if let WidgetSpec::Menu { tree, .. } = &node.spec {
                spawn_menu_items(world, entity, tree);
            }
        }
        world.entity_mut(entity).insert(WidgetElement {
            key: node.key.clone(),
            spec: node.spec.clone(),
        });
        if previous.key != node.key {
            match &node.key {
                Some(key) => {
                    world.entity_mut(entity).insert(UiKey(key.clone()));
                }
                None => {
                    world.entity_mut(entity).remove::<UiKey>();
                }
            }
        }
    }
    if old_props.as_ref() != Some(&props) || inferred_layout_changed {
        if old_props
            .as_ref()
            .is_none_or(|old| old.enabled != props.enabled)
        {
            world.entity_mut(entity).insert(UiEnabled(props.enabled));
        }
        let mut layout = props.layout.unwrap_or_else(|| layout_for(&node.spec));
        if props.scrollable {
            layout.clip_contents = true;
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.layout != props.layout || old.scrollable != props.scrollable)
            || inferred_layout_changed
        {
            if world.get::<UiBaseLayoutNode>(entity).is_some() {
                world.entity_mut(entity).insert(UiBaseLayoutNode(layout));
            }
            world.entity_mut(entity).insert(layout);
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.style != props.style)
        {
            match &props.style {
                Some(style) => {
                    world.entity_mut(entity).insert(style.clone());
                }
                None => {
                    world.entity_mut(entity).remove::<UiInlineStyle>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.font_asset != props.font_asset)
        {
            match &props.font_asset {
                Some(path) => {
                    world
                        .entity_mut(entity)
                        .insert(UiFontAsset::new(path.clone()));
                }
                None => {
                    world.entity_mut(entity).remove::<UiFontAsset>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.font_face != props.font_face)
        {
            match &props.font_face {
                Some(face) => {
                    bbui_text::register_ui_font_face_if_used(world, face);
                    world.entity_mut(entity).insert(face.clone());
                }
                None => {
                    world.entity_mut(entity).remove::<UiFontFace>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.table_header_face != props.table_header_face)
        {
            match &props.table_header_face {
                Some(face) => {
                    bbui_text::register_ui_font_face_if_used(world, face);
                    world
                        .entity_mut(entity)
                        .insert(TableHeaderFace(face.clone()));
                }
                None => {
                    world.entity_mut(entity).remove::<TableHeaderFace>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.auto_animations != props.auto_animations)
        {
            match &props.auto_animations {
                Some(animations) => {
                    world.entity_mut(entity).insert(animations.clone());
                }
                None => {
                    world.entity_mut(entity).remove::<UiAutoAnimations>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.visual_effects != props.visual_effects)
        {
            match &props.visual_effects {
                Some(effects) => {
                    world.entity_mut(entity).insert(effects.clone());
                }
                None => {
                    world.entity_mut(entity).remove::<UiVisualEffects>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.accessible_name != props.accessible_name)
        {
            match &props.accessible_name {
                Some(name) => {
                    world
                        .entity_mut(entity)
                        .insert(UiAccessibleName(name.clone()));
                }
                None => {
                    world.entity_mut(entity).remove::<UiAccessibleName>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.live_region != props.live_region)
        {
            match props.live_region {
                Some(region) => {
                    world.entity_mut(entity).insert(region);
                }
                None => {
                    world.entity_mut(entity).remove::<UiLiveRegion>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.submit_on_enter != props.submit_on_enter)
        {
            if props.submit_on_enter {
                world.entity_mut(entity).insert(UiSubmitOnEnter);
            } else {
                world.entity_mut(entity).remove::<UiSubmitOnEnter>();
            }
        }
        if old_props.as_ref().is_none_or(|old| old.role != props.role) {
            match &props.role {
                Some(role) => {
                    world.entity_mut(entity).insert(UiRole::new(role.clone()));
                }
                None => {
                    world.entity_mut(entity).remove::<UiRole>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.tab_selected != props.tab_selected)
        {
            match props.tab_selected {
                Some(selected) => {
                    world.entity_mut(entity).insert(UiTab { selected });
                }
                None => {
                    world.entity_mut(entity).remove::<UiTab>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.toggle_pressed != props.toggle_pressed)
        {
            match props.toggle_pressed {
                Some(pressed) => {
                    world
                        .entity_mut(entity)
                        .insert(ToggleButtonPressed(pressed));
                }
                None => {
                    world.entity_mut(entity).remove::<ToggleButtonPressed>();
                }
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.tab_list != props.tab_list)
        {
            if props.tab_list {
                world.entity_mut(entity).insert(UiTabList);
            } else {
                world.entity_mut(entity).remove::<UiTabList>();
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.scrollable != props.scrollable)
        {
            if props.scrollable {
                world.entity_mut(entity).insert(UiScroll::new());
            } else {
                world.entity_mut(entity).remove::<UiScroll>();
            }
        }
        if old_props
            .as_ref()
            .is_none_or(|old| old.hit_test_exclude != props.hit_test_exclude)
        {
            if props.hit_test_exclude {
                world.entity_mut(entity).insert(UiHitTestExclude);
            } else {
                world.entity_mut(entity).remove::<UiHitTestExclude>();
            }
        }
        world.entity_mut(entity).insert(props.clone());
    }

    if spec_changed
        || old_props
            .as_ref()
            .is_none_or(|old| old.letter_spacing != props.letter_spacing)
    {
        if let Some(mut layout) = world.get_mut::<UiTextLayout>(entity) {
            layout.letter_spacing = props
                .letter_spacing
                .map(LetterSpacing::Px)
                .unwrap_or_default();
        } else if let Some(pixels) = props.letter_spacing {
            let mut layout = UiTextLayout::default();
            layout.letter_spacing = LetterSpacing::Px(pixels);
            world.entity_mut(entity).insert(layout);
        }
    }
    if (spec_changed
        || old_props
            .as_ref()
            .is_none_or(|old| old.label_horizontal_scale != props.label_horizontal_scale))
        && let Some(mut layout) = world.get_mut::<UiTextLayout>(entity)
    {
        layout.horizontal_scale = props.label_horizontal_scale.unwrap_or(1.0);
    }
    if (spec_changed
        || old_props
            .as_ref()
            .is_none_or(|old| old.text_inset != props.text_inset))
        && let Some(mut layout) = world.get_mut::<UiTextLayout>(entity)
    {
        layout.inset = props.text_inset.unwrap_or_else(|| match &node.spec {
            WidgetSpec::InputGroup { group, .. } => [
                if group.leading_icon.is_some() {
                    34.0
                } else {
                    12.0
                },
                7.0,
            ],
            _ => UiTextLayout::default().inset,
        });
    }

    if let Some(old) = &old_props {
        for attachment in &old.attachments {
            if !props
                .attachments
                .iter()
                .any(|new| new.type_id() == attachment.type_id())
            {
                attachment.remove(world, entity);
            }
        }
    }
    for attachment in &props.attachments {
        if previous.key != node.key
            || old_props.as_ref().is_none_or(|old| {
                old.attachments
                    .iter()
                    .find(|previous| previous.type_id() == attachment.type_id())
                    != Some(attachment)
            })
        {
            attachment.insert(world, entity);
        }
    }

    reconcile_children(world, entity, node)
}

pub(crate) fn refresh_children(
    world: &mut World,
    entity: Entity,
    node: &WidgetNode,
) -> Result<Entity, WidgetTreeError> {
    preflight_reconcile(world, entity, node)?;
    reconcile_children(world, entity, node)
}
fn reconcile_children(
    world: &mut World,
    entity: Entity,
    node: &WidgetNode,
) -> Result<Entity, WidgetTreeError> {
    reconcile_child_slice(world, entity, &node.children, 0)
}

/// A parser checkpoint owns the prefix. In the common append case
/// only the final paragraph needs reconciliation, without copying siblings.
pub(crate) fn refresh_blocks(
    world: &mut World,
    root: Entity,
    first: usize,
    blocks: &[WidgetNode],
    isolated: bool,
) -> Result<Entity, WidgetTreeError> {
    if let [block] = blocks
        && let Some(children) = world.get::<UiChildren>(root)
        && (isolated || children.0.len() == first + 1)
        && let Some(&last) = children.0.get(first)
        && world
            .get::<WidgetElement>(last)
            .is_some_and(|old| old.spec.same_kind(&block.spec))
        && world.get::<UiKey>(last).map(|key| &key.0) == block.key.as_ref()
    {
        preflight_reconcile(world, last, block)?;
        reconcile_node(world, last, block)?;
        return Ok(root);
    }
    if isolated {
        return Err(WidgetTreeError::MissingRoot);
    }
    reconcile_child_slice(world, root, blocks, first)
}

// Keep the live text projection at the start of a linked paragraph.
pub(crate) fn refresh_link_targets(
    world: &mut World,
    root: Entity,
    targets: Vec<WidgetNode>,
) -> Result<Entity, WidgetTreeError> {
    reconcile_child_slice(world, root, &targets, 1)
}

fn reconcile_child_slice(
    world: &mut World,
    entity: Entity,
    declarations: &[WidgetNode],
    preserve: usize,
) -> Result<Entity, WidgetTreeError> {
    // Common case: the declaration only changes values. No key map,
    // ordering buffers or removal set are needed if the slots still match.
    if preserve == 0 && world.get::<Panel>(entity).is_none() {
        let children = world
            .get::<UiChildren>(entity)
            .map_or(&[][..], |children| children.0.as_slice());
        if children.len() == declarations.len()
            && children.iter().zip(declarations).all(|(&id, node)| {
                world
                    .get::<WidgetElement>(id)
                    .is_some_and(|old| old.spec.same_kind(&node.spec))
                    && world.get::<UiKey>(id).map(|key| &key.0) == node.key.as_ref()
            })
        {
            for (index, node) in declarations.iter().enumerate() {
                let child = world
                    .get::<UiChildren>(entity)
                    .and_then(|c| c.0.get(index))
                    .copied()
                    .ok_or(WidgetTreeError::MissingRoot)?;
                reconcile_node(world, child, node)?;
            }
            return Ok(entity);
        }
    }
    let old_children = world
        .get::<UiChildren>(entity)
        .map_or_else(Vec::new, |children| {
            children
                .0
                .iter()
                .copied()
                .filter(|child| world.get::<WidgetElement>(*child).is_some())
                .collect()
        });
    if old_children.len() < preserve {
        return Err(WidgetTreeError::MissingRoot);
    }
    let mut ordered = Vec::with_capacity(preserve + declarations.len());
    ordered.extend_from_slice(&old_children[..preserve]);
    let old_children = &old_children[preserve..];
    let mut keyed = HashMap::new();
    for child in old_children {
        if let Some(key) = world.get::<UiKey>(*child) {
            keyed.insert(key.0.clone(), *child);
        }
    }
    let mut used = HashSet::new();
    for (index, declaration) in declarations.iter().enumerate() {
        let existing = declaration
            .key
            .as_ref()
            .and_then(|key| keyed.get(key).copied())
            .or_else(|| {
                declaration
                    .key
                    .is_none()
                    .then(|| old_children.get(index).copied())
                    .flatten()
                    .filter(|child| world.get::<UiKey>(*child).is_none())
            })
            .filter(|child| used.insert(*child));
        let child = match existing {
            Some(child) => reconcile_node(world, child, declaration)?,
            None => spawn_node(world, declaration, Some(entity))?,
        };
        if world
            .get::<Panel>(entity)
            .is_some_and(|panel| !panel.state.expanded)
            && world
                .get::<UiVisible>(child)
                .is_some_and(|visible| visible.0)
        {
            world.entity_mut(child).insert(UiVisible(false));
        }
        ordered.push(child);
    }
    for &old in old_children {
        if !used.contains(&old) {
            remove_subtree(world, old);
        }
    }
    let virtual_children = world
        .get::<UiChildren>(entity)
        .map_or_else(Vec::new, |children| {
            children
                .0
                .iter()
                .copied()
                .filter(|child| world.get::<WidgetElement>(*child).is_none())
                .collect()
        });
    ordered.extend(virtual_children);
    if world
        .get::<UiChildren>(entity)
        .is_none_or(|children| children.0 != ordered)
    {
        world.entity_mut(entity).insert(UiChildren(ordered));
        // A structural edit can replace several nested subtrees in one pass.
        // Rebuild their paint order together instead of assigning local ranks
        // against sibling ranks that were removed earlier in this reconcile.
        if let Some(mut dirty) = world.get_resource_mut::<UiDirty>() {
            dirty.mark_all(UiDirtyDomain::Paint);
        }
    }
    Ok(entity)
}

pub(super) fn remove_subtree(world: &mut World, entity: Entity) {
    let children = world
        .get::<UiChildren>(entity)
        .map_or_else(Vec::new, |children| children.0.clone());
    for child in children {
        remove_subtree(world, child);
    }
    if world.get_entity(entity).is_ok() {
        cleanup_removed_node(world, entity);
        world.despawn(entity);
    }
}
