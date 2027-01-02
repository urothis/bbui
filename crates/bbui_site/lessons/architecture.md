Dispatch an event and follow it from input through state to the next frame. Each step has one job.

```bbui-example
architecture
```

## Route a key to an action

Focus the button and press its key to deliver an action through the focused context.

```bbui-example
keycap
```

## Reconcile changed state

Pin the item. Only its label, color and status need to change.

```bbui-example
action
```

## Separate state and rendering

The widget reports an activation. Your system changes a resource. Reconcile the tree from that resource and let layout and paint reflect the result.

```bbui-source
app.add_systems(Update, handle_ui.after(UiSystems::Widgets));
```

```bbui-detail
Why ordering matters|Read events after the widget systems produce them. Each WidgetEventReader has its own position. Reading a click in one system leaves it available to other systems.
```
