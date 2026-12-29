Change the accent, type size and corners of a small settings panel. The surrounding documentation keeps its own theme.

```bbui-example
theme
```

## Establish a type scale

Compare bold text with a larger font. Switch to the theme accent to test emphasis.

```bbui-example
typography
```

## Group related content

Change the card padding and title gap. Compare the highlighted and plain surfaces.

```bbui-example
notice
```

## Scope a theme

Apply a theme to a common parent. Descendants inherit the same tokens until a more local style overrides them.

```bbui-source
theme.corner_radius = 12.;
panel.with_theme_scope(UiThemeScope::new(theme))
```

Change the accent in the example. Notice which controls inherit it and which keep the page theme.

```bbui-detail
Check both appearances|Switch the site between light and dark. Check labels, selected controls and disabled states against the panel.
```
