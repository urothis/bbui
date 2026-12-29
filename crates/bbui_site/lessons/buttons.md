Activate a command with a click, Space or Enter. Try the counter below.

```bbui-example
buttons
```

## Toggle a saved state

Pin the item. Edit the two captions and try the disabled state.

```bbui-example
action
```

## Name an icon button

Hover or focus the star. Give it an accessible name and try a larger hit target.

```bbui-example
hint
```

## Give the action a name

Build a button with a visible caption. Give it a stable key so the app can still recognize it when the caption changes.

```bbui-source
let add = WidgetNode::button("Add 1").with_key("increment");
```

```bbui-detail
Try it|Change the label and increment together. The caption can say Grow 5 while the key stays increment.
```
