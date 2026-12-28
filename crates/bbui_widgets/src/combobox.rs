//! A searchable selector built from BBUI's dropdown popup and text buffer.

use crate::{Dropdown, TextField};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength, UiWheelHandled};
use bbui_text::__private::TextBuffer;
use bbui_text::{UiExternalClipboard, UiTextLayout};
use bevy_ecs::prelude::{Changed, Component, Or, With};
use bevy_ecs::prelude::{Entity, World};

#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(summary_tick)]
pub struct Combobox {
    pub options: Vec<String>,
    /// Indices into `options`; single-selection instances contain at most one.
    pub selected: Vec<usize>,
    pub multiple: bool,
    pub placeholder: String,
    pub query: String,
    /// Indices into `options` for the current query, in source order.
    pub filtered_indices: Vec<usize>,
    pending_multi_selection: Option<Vec<usize>>,
}

impl crate::WidgetDefinition for Combobox {
    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(300.0), UiLength::Px(36.0))
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        let mut field = TextField::new("");
        field.placeholder = self.placeholder.clone();
        let mut layout = UiTextLayout::text_field("");
        layout.inset = [12.0, 7.0];
        world.entity_mut(entity).insert((
            self.clone(),
            Dropdown::new(self.options.clone(), None),
            field,
            bbui_text::TextDocument::editor_bundle(""),
            UiExternalClipboard,
            layout,
            UiWheelHandled,
            UiFocusable,
            UiTabIndex(0),
        ));
    }
}

impl Combobox {
    pub fn new(options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let options: Vec<String> = options.into_iter().map(Into::into).collect();
        Self {
            filtered_indices: (0..options.len()).collect(),
            options,
            selected: Vec::new(),
            multiple: false,
            placeholder: "Search options…".into(),
            query: String::new(),
            pending_multi_selection: None,
        }
    }

    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        if let Some(selected) = self.pending_multi_selection.take() {
            self.selected = selected;
        }
        self
    }

    pub fn with_selected(mut self, selected: impl IntoIterator<Item = usize>) -> Self {
        self.selected = selected
            .into_iter()
            .filter(|index| *index < self.options.len())
            .collect();
        self.selected.sort_unstable();
        self.selected.dedup();
        if !self.multiple {
            self.pending_multi_selection = (self.selected.len() > 1).then(|| self.selected.clone());
            self.selected.truncate(1);
        }
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn filtered(&self) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        self.options
            .iter()
            .enumerate()
            .filter_map(|(index, option)| option.to_lowercase().contains(&query).then_some(index))
            .collect()
    }

    pub fn choose(&mut self, filtered_index: usize) -> bool {
        let Some(&index) = self.filtered_indices.get(filtered_index) else {
            return false;
        };
        if self.multiple {
            if let Some(at) = self.selected.iter().position(|selected| *selected == index) {
                self.selected.remove(at);
            } else {
                self.selected.push(index);
                self.selected.sort_unstable();
            }
            true
        } else if self.selected.as_slice() != [index] {
            self.selected = vec![index];
            true
        } else {
            false
        }
    }

    pub fn selection_label(&self) -> String {
        if self.selected.is_empty() {
            return self.placeholder.clone();
        }
        if self.multiple && self.selected.len() > 2 {
            return format!("{} selected", self.selected.len());
        }
        self.selected
            .iter()
            .filter_map(|index| self.options.get(*index))
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn dirty_comboboxes(world: &mut World) -> Vec<Entity> {
    // Filtering allocates for every option. Only visit controls whose model or
    // search buffer changed; opening, painting, and idle frames need no work.
    let mut dirty = world.query_filtered::<Entity, (
        With<Combobox>,
        With<TextBuffer>,
        Or<(Changed<Combobox>, Changed<TextBuffer>)>,
    )>();
    dirty.iter(world).collect()
}

pub(crate) fn sync_combobox(world: &mut World) {
    for entity in dirty_comboboxes(world) {
        let Some((mut combo, text)) = world
            .get::<Combobox>(entity)
            .zip(world.get::<TextBuffer>(entity))
            .map(|(combo, buffer)| (combo.clone(), buffer.as_str().to_owned()))
        else {
            continue;
        };
        let query_changed = combo.query != text;
        if query_changed {
            combo.query = text;
        }
        let selected_before = combo.selected.clone();
        combo.selected.retain(|index| *index < combo.options.len());
        let selected_changed = combo.selected != selected_before;
        let filtered = combo.filtered();
        let filter_changed = combo.filtered_indices != filtered;
        if filter_changed || query_changed || selected_changed {
            combo.filtered_indices = filtered;
            world.entity_mut(entity).insert(combo.clone());
        }
        let labels: Vec<String> = if combo.filtered_indices.is_empty() {
            vec!["No matches".into()]
        } else {
            combo
                .filtered_indices
                .iter()
                .filter_map(|index| combo.options.get(*index).cloned())
                .collect()
        };
        let selected = if combo.multiple {
            None
        } else {
            combo.selected.first().and_then(|selected| {
                combo
                    .filtered_indices
                    .iter()
                    .position(|index| index == selected)
            })
        };
        if let Some(mut dropdown) = world.get_mut::<Dropdown>(entity)
            && (dropdown.options != labels
                || dropdown.selected != selected
                || query_changed
                || filter_changed
                || selected_changed)
        {
            dropdown.options = labels;
            dropdown.selected = selected;
            dropdown.highlighted = if dropdown.options.is_empty() {
                None
            } else {
                Some(0)
            };
            if query_changed && !combo.query.is_empty() {
                dropdown.open();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_preserves_source_indices_for_selection() {
        let mut combo = Combobox::new(["Red", "Green", "Blue"]).multiple();
        combo.query = "re".into();
        combo.filtered_indices = combo.filtered();
        assert_eq!(combo.filtered_indices, vec![0, 1]);
        assert!(combo.choose(1));
        assert_eq!(combo.selected, vec![1]);
        assert!(combo.choose(1));
        assert!(combo.selected.is_empty());
    }

    #[test]
    fn a_missing_query_has_no_selectable_result() {
        let mut combo = Combobox::new(["Red", "Blue"]);
        combo.query = "violet".into();
        combo.filtered_indices = combo.filtered();
        assert!(combo.filtered_indices.is_empty());
        assert!(!combo.choose(0));
    }

    #[test]
    fn initial_multi_selection_is_independent_of_builder_order() {
        let options = ["Red", "Green", "Blue"];
        assert_eq!(
            Combobox::new(options)
                .with_selected([0, 2])
                .multiple()
                .selected,
            vec![0, 2]
        );
        assert_eq!(
            Combobox::new(options)
                .multiple()
                .with_selected([0, 2])
                .selected,
            vec![0, 2]
        );
    }

    #[test]
    fn unchanged_combobox_is_not_synchronized_on_idle_frames() {
        let mut world = World::new();
        let entity = world
            .spawn((
                Combobox::new(["Red", "Green", "Blue"]),
                TextBuffer::new(""),
                Dropdown::new(["Red", "Green", "Blue"], None),
            ))
            .id();
        assert_eq!(dirty_comboboxes(&mut world), vec![entity]);
        sync_combobox(&mut world);
        world.clear_trackers();
        assert!(dirty_comboboxes(&mut world).is_empty());
        world
            .get_mut::<TextBuffer>(entity)
            .unwrap()
            .insert_text("re");
        assert_eq!(dirty_comboboxes(&mut world), vec![entity]);
        sync_combobox(&mut world);
        assert_eq!(
            world.get::<Combobox>(entity).unwrap().filtered_indices,
            [0, 1]
        );
        world.clear_trackers();
        world
            .get_mut::<Combobox>(entity)
            .unwrap()
            .options
            .push("Cream".into());
        assert_eq!(dirty_comboboxes(&mut world), vec![entity]);
        sync_combobox(&mut world);
        assert_eq!(
            world.get::<Combobox>(entity).unwrap().filtered_indices,
            [0, 1, 3]
        );
    }
}
