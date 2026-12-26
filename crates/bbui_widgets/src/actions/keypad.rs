//! On-screen keys for native numeric fields. Hosts choose which field to target.
use super::*;

/// The action attached to a keypad button, independent of its displayed caption.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeypadKey {
    Digit(u8),
    Backspace,
    Enter,
}

impl KeypadKey {
    pub const ROWS: [[Self; 3]; 4] = [
        [Self::Digit(1), Self::Digit(2), Self::Digit(3)],
        [Self::Digit(4), Self::Digit(5), Self::Digit(6)],
        [Self::Digit(7), Self::Digit(8), Self::Digit(9)],
        [Self::Backspace, Self::Digit(0), Self::Enter],
    ];

    /// Apply an activation to an editable numeric field. Enter uses the same
    /// expression parsing, bounds and events as a physical keyboard.
    pub fn apply(self, world: &mut World, target: Entity) {
        if !is_interactable(world, target)
            || world.get::<UiReadOnly>(target).is_some()
            || !world
                .get::<NumericField>(target)
                .is_some_and(|f| f.enabled && !f.read_only)
        {
            return;
        }
        let mut events = Vec::new();
        match self {
            Self::Digit(d @ 0..=9) => insert_text(world, target, &d.to_string(), &mut events),
            Self::Digit(_) => return,
            Self::Backspace => {
                // A physical backspace outside edit mode resets to the default.
                // On a keypad it should remove the last displayed digit.
                if let Some(mut field) = world.get_mut::<NumericField>(target) {
                    if field.editing.is_none() {
                        field.begin_edit();
                        field.replace_on_input = false;
                    }
                    field.edit_backspace();
                }
            }
            Self::Enter => handle_key(
                world,
                target,
                UiKeyCode::Enter,
                UiModifiers::default(),
                &mut events,
            ),
        }
        world
            .get_resource_or_init::<WidgetEventQueue>()
            .0
            .extend(events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keypad_respects_editability_and_preserves_exact_unsigned_values() {
        let mut world = World::new();
        let target = world
            .spawn((UiNode, NumericField::unsigned(7), UiReadOnly))
            .id();
        KeypadKey::Digit(1).apply(&mut world, target);
        world
            .entity_mut(target)
            .remove::<UiReadOnly>()
            .insert(UiEnabled(false));
        KeypadKey::Backspace.apply(&mut world, target);
        world.entity_mut(target).insert(UiEnabled(true));
        KeypadKey::Digit(10).apply(&mut world, target);
        assert!(world.get::<NumericField>(target).unwrap().editing.is_none());
        for digit in u64::MAX.to_string().bytes() {
            KeypadKey::Digit(digit - b'0').apply(&mut world, target);
        }
        KeypadKey::Enter.apply(&mut world, target);
        assert_eq!(
            world.get::<NumericField>(target).unwrap().typed_value(),
            NumericValue::Unsigned(u64::MAX)
        );
    }
}
