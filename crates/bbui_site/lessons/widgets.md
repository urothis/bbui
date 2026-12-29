Click Add twice. The count belongs to your app. A button reports what happened and your system decides what changes.

```bbui-example
buttons
```

## Read edits

After the widget systems run, drain the queue once. Match the target key and change your model.

```rust
for event in events.take() {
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
