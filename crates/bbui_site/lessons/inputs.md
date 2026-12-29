Type a project name, then write two lines of notes. Use a field for a short value and a text area when line breaks matter.

```bbui-example
inputs
```

## Keep the draft

Read TextChanged while typing. Commit the value when the user submits or leaves the field.

```rust
WidgetNode::text_field_with_placeholder("Project name", "")
    .with_key("project")
```

```bbui-detail
Avoid lost edits|Keep the field key stable. Only replace the draft when you intend to load another value.
```
