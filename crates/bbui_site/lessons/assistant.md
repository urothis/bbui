```bbui-example
assistant
```

## Handle a message

The composer produces a Send action. Add a user message to your conversation, then append a reply when your application has one.

```rust
if let Some(ConversationAction::Send { text, .. }) =
    chat.route_event(world, &event, &catalog)
{
    pending.push(text);
}
```

```bbui-detail
Streaming|Use stable message and part IDs for each update. Keep transport, tools and persistence in the host app.
```

## Format a reply

Edit the Markdown and drag across its styled text to select it.

```bbui-example
selection-surface
```

## Include a code sample

Set the language and source. Copy just the code without selecting the rest of the message.

```bbui-example
snippet
```
