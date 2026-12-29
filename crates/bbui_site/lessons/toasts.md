Post a notification, then try another severity. Use a toast when someone can continue working without answering.

```bbui-example
toasts
```

## Keep important feedback visible

Edit a persistent confirmation card. Compare it with the timed notification above.

```bbui-example
notice
```

## Report a task in progress

Set the message while the task runs. Turn Busy off to show completion.

```bbui-example
pending
```

## Choose a lifetime

Give short confirmations a timeout. Keep a message visible if it contains an action the reader might need later.

```bbui-source
toasts.post(window, ToastSeverity::Success, Some("Export".into()),
    "Preview saved", ToastLifetime::For(Duration::from_secs(4)));
```

Post two different severities in quick succession. Watch how the stack changes as messages expire.

```bbui-detail
Drive the timer|Advance the toast center with elapsed time, pass it widget events and redraw when its generation changes.
```
