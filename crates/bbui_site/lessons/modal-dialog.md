Open a dialog and try Tab, Escape and the action buttons. Use a dialog when the next step depends on a decision.

```bbui-example
modal-dialog
```

## Make the choice explicit

Give each action a stable ID. Keep the destructive choice distinct from Cancel and wait for the result before modifying data.

```rust
ModalDialog::new("Save changes?", "Keep your edits?", vec![
    ModalAction::new("save", "Save"),
    ModalAction::new("cancel", "Cancel"),
]).show(world, window)?;
```

```bbui-detail
Focus|The modal owns keyboard focus while open. Return to the initiating control when the decision is complete.
```
