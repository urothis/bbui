Use the menu to navigate to another lesson. A command gives one action a name that menus and shortcuts can share.

```bbui-example
commands
```

## Put commands beside a control

Rename either destination. The command ID still routes to the same lesson.

```bbui-example
popover
```

## Bind an action to a key

Focus the button and press its assigned letter. Both inputs use the same action.

```bbui-example
keycap
```

## Route by ID

Display a readable label and use the command ID to choose a destination.

```bbui-source
WidgetNode::menu("Navigate to", [
    MenuEntry::command("inputs", "Text inputs"),
    MenuEntry::command("selection", "Selection"),
])
```

Try the same destination through the menu and the page search. Both should take you to the same lesson.

```bbui-detail
Organize a larger app|Register commands once and use the same IDs in menus, keyboard bindings and a command palette.
```
