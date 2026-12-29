Open the title bar menu. Change its spacing and title to see how a window can carry application commands.

```bbui-example
chrome
```

## Build the bar

Give the bar a command registry. Leave room for a title, drag area and platform controls.

```rust
DesktopChrome::new("Editor").view(&registry)
```

Try a longer title and increase the spacing. Check how much room is left for the window controls.

```bbui-detail
Native windows|Connect native drag and window actions in the host. This browser example keeps the browser in charge of its own window.
```
