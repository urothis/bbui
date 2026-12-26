//! Host-owned group state. Each key carries arbitrary presentation data.
//! Toggle presses invert membership. Checkbox events supply an absolute value.

use std::collections::HashSet;

/// Keyed buttons with single or multiple selection. Press again to deselect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToggleGroupState<T> {
    options: Vec<(String, T)>,
    pressed: Vec<String>,
    multiple: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleGroupError {
    DuplicateId,
    UnknownId,
    MultipleValuesInSingleMode,
}

impl<T> ToggleGroupState<T> {
    pub fn new(
        options: impl IntoIterator<Item = (String, T)>,
        pressed: impl IntoIterator<Item = String>,
        multiple: bool,
    ) -> Result<Self, ToggleGroupError> {
        let options: Vec<_> = options.into_iter().collect();
        let mut ids = HashSet::with_capacity(options.len());
        if options
            .iter()
            .any(|(id, _)| id.is_empty() || !ids.insert(id))
        {
            return Err(ToggleGroupError::DuplicateId);
        }
        let pressed: Vec<_> = pressed.into_iter().collect();
        if !multiple && pressed.len() > 1 {
            return Err(ToggleGroupError::MultipleValuesInSingleMode);
        }
        let mut selected = HashSet::with_capacity(pressed.len());
        if pressed
            .iter()
            .any(|id| !ids.contains(id) || !selected.insert(id))
        {
            return Err(ToggleGroupError::UnknownId);
        }
        Ok(Self {
            options,
            pressed,
            multiple,
        })
    }

    pub fn pressed(&self) -> &[String] {
        &self.pressed
    }

    pub fn multiple(&self) -> bool {
        self.multiple
    }

    /// Apply the ID from a BBUI button event and return the new controlled values.
    pub fn press(&mut self, id: &str) -> Result<&[String], ToggleGroupError> {
        if !self.options.iter().any(|(candidate, _)| candidate == id) {
            return Err(ToggleGroupError::UnknownId);
        }
        if let Some(at) = self.pressed.iter().position(|candidate| candidate == id) {
            self.pressed.remove(at);
        } else {
            if !self.multiple {
                self.pressed.clear();
            }
            self.pressed.push(id.to_owned());
        }
        Ok(&self.pressed)
    }

    pub fn options(&self) -> &[(String, T)] {
        &self.options
    }
}

/// Keyed checkboxes with idempotent updates and a group-wide enabled flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckboxGroupState<T> {
    options: Vec<(String, T)>,
    checked: Vec<String>,
    enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckboxGroupError {
    DuplicateId,
    DuplicateCheckedId,
    UnknownId,
    Disabled,
}

impl<T> CheckboxGroupState<T> {
    pub fn new(
        options: impl IntoIterator<Item = (String, T)>,
        checked: impl IntoIterator<Item = String>,
    ) -> Result<Self, CheckboxGroupError> {
        let options: Vec<_> = options.into_iter().collect();
        let mut ids = HashSet::with_capacity(options.len());
        if options.iter().any(|(id, _)| !ids.insert(id)) {
            return Err(CheckboxGroupError::DuplicateId);
        }
        let checked: Vec<_> = checked.into_iter().collect();
        let mut selected = HashSet::with_capacity(checked.len());
        for id in &checked {
            if !ids.contains(id) {
                return Err(CheckboxGroupError::UnknownId);
            }
            if !selected.insert(id) {
                return Err(CheckboxGroupError::DuplicateCheckedId);
            }
        }
        Ok(Self {
            options,
            checked,
            enabled: true,
        })
    }

    pub fn checked(&self) -> &[String] {
        &self.checked
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Applies one row's native checkbox event to the controlled value array.
    pub fn set_checked(
        &mut self,
        id: &str,
        checked: bool,
    ) -> Result<&[String], CheckboxGroupError> {
        if !self.enabled {
            return Err(CheckboxGroupError::Disabled);
        }
        if !self.options.iter().any(|(candidate, _)| candidate == id) {
            return Err(CheckboxGroupError::UnknownId);
        }
        if let Some(index) = self.checked.iter().position(|candidate| candidate == id) {
            if !checked {
                self.checked.remove(index);
            }
        } else if checked {
            self.checked.push(id.to_owned());
        }
        Ok(&self.checked)
    }

    pub fn options(&self) -> &[(String, T)] {
        &self.options
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> [(String, u8); 2] {
        [("a".into(), 1), ("b".into(), 2)]
    }

    #[test]
    fn toggle_presses_replace_or_accumulate_and_can_deselect() -> Result<(), ToggleGroupError> {
        let mut single = ToggleGroupState::new(rows(), ["a".into()], false)?;
        assert_eq!(single.press("b")?, ["b"]);
        assert!(single.press("b")?.is_empty());
        let mut multi = ToggleGroupState::new(rows(), ["b".into()], true)?;
        assert_eq!(multi.press("a")?, ["b", "a"]);
        assert_eq!(multi.press("bad"), Err(ToggleGroupError::UnknownId));
        assert_eq!(multi.pressed(), ["b", "a"]);
        assert_eq!(multi.press("b")?, ["a"]);
        Ok(())
    }

    #[test]
    fn checkbox_updates_are_absolute_and_respect_disabled_state() -> Result<(), CheckboxGroupError>
    {
        let mut state = CheckboxGroupState::new(rows(), [])?;
        for _ in 0..2 {
            assert_eq!(state.set_checked("a", true)?, ["a"]);
        }
        let mut state = state.with_enabled(false);
        assert_eq!(
            state.set_checked("a", false),
            Err(CheckboxGroupError::Disabled)
        );
        assert_eq!(state.checked(), ["a"]);
        let mut state = state.with_enabled(true);
        assert!(state.set_checked("a", false)?.is_empty());
        assert!(state.set_checked("a", false)?.is_empty());
        Ok(())
    }

    #[test]
    fn preserve_distinct_validation_rules() {
        let empty = [(String::new(), ())];
        assert_eq!(
            ToggleGroupState::new(empty.clone(), [], false),
            Err(ToggleGroupError::DuplicateId)
        );
        assert!(CheckboxGroupState::new(empty, [String::new()]).is_ok());
        let repeated = ["a".into(), "a".into()];
        assert_eq!(
            ToggleGroupState::new(rows(), repeated.clone(), true),
            Err(ToggleGroupError::UnknownId)
        );
        assert_eq!(
            CheckboxGroupState::new(rows(), repeated),
            Err(CheckboxGroupError::DuplicateCheckedId)
        );
    }
}
