Open the title bar menu. Change its spacing and title to see how a window can carry application commands.

```bbui-example
chrome
```

## Build the bar

Give the bar a command registry. Leave room for a title, drag area and platform controls.

```rust
DesktopChrome::new("Editor").view(&registry)
```

![Desktop chrome with application controls.](chrome-desktop-dark)

```bbui-detail
Native windows|Connect native drag and window actions in the host. This browser example keeps the browser in charge of its own window.
```
