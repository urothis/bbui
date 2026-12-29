Tab between the controls and activate them with Space. Watch the focus readout as you move.

```bbui-example
accessibility
```

## Label a symbol

Give the star a name that explains its action. Enlarge the target without changing the symbol.

```bbui-example
hint
```

## Offer a keyboard path

Tab to the button. Press the displayed letter, then disable it and try again.

```bbui-example
keycap
```

## Name the action

A short label works visually. An accessible name can add the context a listener needs.

```bbui-source
WidgetNode::button("Add")
    .with_accessible_name("Add one to the count")
```

```bbui-detail
Test without a pointer|Disable the action and check the tab order. The readout describes the demo controls. Test the finished application with a screen reader too.
```
