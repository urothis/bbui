Change the accent, type size and corners of a small settings panel. The surrounding documentation keeps its own theme.

```bbui-example
theme
```

## Scope a theme

Apply a theme to a common parent. Descendants inherit the same tokens until a more local style overrides them.

```rust
theme.corner_radius = 12.;
panel.with_theme_scope(UiThemeScope::new(theme))
```

Change the accent in the example. Notice which controls inherit it and which keep the page theme.

```bbui-detail
Check both appearances|Switch the site between light and dark. Check labels, selected controls and disabled states against the panel.
```
