Click Add twice. The count belongs to your app. A button reports what happened and your system decides what changes.

```bbui-example
buttons
```

## Store a toggle

Click twice. The button keeps its identity while the label and state change.

```bbui-example
action
```

## Handle two input paths

Click the action. While it has focus, use the displayed key to update the same count.

```bbui-example
keycap
```

## Read edits

Read events after the widget systems run. Each view sees its own controls, and other readers can still observe the same interaction.

```bbui-source
for event in mount.events(world) {
    if let WidgetEvent::Activated { target } = event
        && keys.get(target).is_ok_and(|k| k.0 == "increment")
    {
        count += 1;
    }
}
```

```bbui-detail
Keep focus during updates|Build the next tree from the updated model and call reconcile on the original mount. Keep the same key on each logical control so a focused field survives the update.
```

## Update a declared tree

Compare this handler with the complete window below. Look for the call to reconcile after the count changes.

```bbui-program
counter
```
