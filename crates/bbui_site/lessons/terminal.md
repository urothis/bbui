Change the rows, columns and font of a recorded session. Editing the command changes the displayed text only.

```bbui-example
terminal
```

## Change terminal attributes

Choose foreground and background codes. The next line resets to the normal style.

```bbui-example
ansi
```

## Fill a scrollback buffer

Generate more lines than fit in the viewport. Change the warning frequency and scroll back through the output.

```bbui-example
log
```

## Display output

Create the grid in character cells and feed it bytes. The view uses cell metrics to draw that grid.

```bbui-source
let mut terminal = Terminal::new(60, 7)?;
terminal.feed(b"Hello from BBUI\r\n");
```

```bbui-detail
Connecting a real process|The host must supply a process, transport and authorization. The browser lesson runs no shell.
```
