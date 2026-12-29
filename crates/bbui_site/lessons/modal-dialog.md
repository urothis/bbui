Open a dialog and try Tab, Escape and the action buttons. Use a dialog when the next step depends on a decision.

```bbui-example
modal-dialog
```

## Avoid an unnecessary prompt

Try a reversible pin action. The user can undo it with the same control.

```bbui-example
action
```

## Explain the consequence

Draft the message for a destructive action. Check its wrapping at narrow widths.

```bbui-example
notice
```

## Make the choice explicit

Give each action a stable ID. Keep the destructive choice distinct from Cancel and wait for the result before modifying data.

```bbui-source
ModalDialog::new("Save changes?", "Keep your edits?", vec![
    ModalAction::new("save", "Save"),
    ModalAction::new("cancel", "Cancel"),
]).show(world, window)?;
```

```bbui-detail
Focus|The modal owns keyboard focus while open. Return to the initiating control when the decision is complete.
```
