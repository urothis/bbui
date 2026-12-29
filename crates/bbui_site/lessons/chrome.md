Open the title bar menu. Change its spacing and title to see how a window can carry application commands.

```bbui-example
chrome
```

## Build a document strip

Switch between views and compare pill, outline and underline selection styles.

```bbui-example
tabs
```

## Add a compact menu

Change the visible menu labels and try opening another lesson.

```bbui-example
popover
```

## Build the bar

Give the bar a command registry. Leave room for a title, drag area and platform controls.

```bbui-source
DesktopChrome::new("Editor").view(&registry)
```

Try a longer title and increase the spacing. Check how much room is left for the window controls.

```bbui-detail
Native windows|Connect native drag and window actions in the host. This browser example keeps the browser in charge of its own window.
```
