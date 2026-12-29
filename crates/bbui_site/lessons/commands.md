Use the menu to navigate to another lesson. A command gives one action a name that menus and shortcuts can share.

```bbui-example
commands
```

## Route by ID

Display a readable label and use the command ID to choose a destination.

```rust
WidgetNode::menu("Navigate to", [
    MenuEntry::command("inputs", "Text inputs"),
    MenuEntry::command("selection", "Selection"),
])
```

![A searchable command palette for larger applications.](command-palette-dark)

```bbui-detail
Organize a larger app|Register commands once and use the same IDs in menus, keyboard bindings and a command palette.
```
