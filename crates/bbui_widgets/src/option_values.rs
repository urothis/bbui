//! Stable host values for controls that emit positional option indices.

use bevy_ecs::component::Component;
use std::collections::HashSet;

/// Ordered, unique host IDs for a native option control, independent of its labels.
///
/// Attach this component to the control with `WidgetNode::with_component`.
/// Resolve pending option events before changing the order of the options.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct OptionValues(Vec<String>);

impl OptionValues {
    /// Pair native display content with its host IDs in one pass. This also
    /// works for rich labels such as a caption plus a secondary annotation.
    pub fn from_pairs<T>(
        options: impl IntoIterator<Item = (impl Into<String>, T)>,
    ) -> Result<(Self, Vec<T>), OptionError> {
        let (ids, labels) = options
            .into_iter()
            .map(|(id, label)| (id.into(), label))
            .unzip();
        Ok((Self::new(ids)?, labels))
    }

    /// Attach the same ordered IDs used to resolve the initial selection.
    pub fn bind_optional<T>(
        options: impl IntoIterator<Item = (impl Into<String>, T)>,
        selected: Option<&str>,
        build: impl FnOnce(Vec<T>, Option<usize>) -> crate::WidgetNode,
    ) -> Result<crate::WidgetNode, OptionError> {
        let (ids, labels) = Self::from_pairs(options)?;
        Ok(build(labels, ids.selected_index(selected)?).with_component(ids))
    }

    /// Keep IDs in display order. Duplicate labels are allowed.
    pub fn new(values: Vec<String>) -> Result<Self, OptionError> {
        let mut seen = HashSet::with_capacity(values.len());
        for value in &values {
            if !seen.insert(value.as_str()) {
                return Err(OptionError::DuplicateValue(value.clone()));
            }
        }
        Ok(Self(values))
    }

    /// Resolve a required selection, rejecting stale IDs instead of selecting index zero.
    pub fn index_of(&self, value: &str) -> Result<usize, OptionError> {
        self.0
            .iter()
            .position(|candidate| candidate == value)
            .ok_or_else(|| OptionError::UnknownSelection(value.to_owned()))
    }

    /// Resolve an optional selection. A cleared selection remains cleared.
    pub fn selected_index(&self, selected: Option<&str>) -> Result<Option<usize>, OptionError> {
        selected.map(|value| self.index_of(value)).transpose()
    }

    pub fn values(&self) -> &[String] {
        &self.0
    }

    pub fn value_at(&self, index: Option<usize>) -> Option<&str> {
        index.and_then(|index| self.0.get(index).map(String::as_str))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionError {
    DuplicateValue(String),
    UnknownSelection(String),
}

impl std::fmt::Display for OptionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateValue(value) => write!(f, "duplicate option value: {value}"),
            Self::UnknownSelection(value) => write!(f, "unknown option value: {value}"),
        }
    }
}

impl std::error::Error for OptionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_and_missing_values() -> Result<(), OptionError> {
        assert_eq!(
            OptionValues::new(vec!["a".into(), "a".into()]),
            Err(OptionError::DuplicateValue("a".into()))
        );
        let empty = OptionValues::new(vec![])?;
        assert_eq!(empty.selected_index(None)?, None);
        assert_eq!(empty.value_at(Some(0)), None);
        assert_eq!(
            empty.selected_index(Some("a")),
            Err(OptionError::UnknownSelection("a".into()))
        );
        Ok(())
    }

    #[test]
    fn resolve_events_before_reordering() -> Result<(), OptionError> {
        let old = OptionValues::new(vec!["log".into(), "map".into()])?;
        let selected = old.value_at(Some(1));
        let new = OptionValues::new(vec!["map".into(), "log".into()])?;
        assert_eq!(new.selected_index(selected)?, Some(0));
        assert_eq!(new.value_at(Some(0)), Some("map"));
        assert_eq!(new.value_at(None), None);
        assert_eq!(new.value_at(Some(2)), None);
        Ok(())
    }
}
