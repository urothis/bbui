# Widget packages

BBUI widgets are retained ECS components. A widget package can live in a
separate crate and install its own input, state, accessibility, and paint
systems with a Bevy plugin. `bbui_ext_fixture` is a small working example.

## One component in both declaration styles

Implement `WidgetDefinition` on the widget component. It supplies a default
layout, optional validation, and insertion. `WidgetNode::widget(value)` and
`bbui! { widget(value) }` use that definition. Direct ECS insertion uses the
same component and the package's same systems.

Call `app.register_widget::<MyWidget>()` in the package plugin. This installs
the fragment cleanup hook when the component is removed. Use
`WidgetNode::with_component(value)` for supporting components, such as typed
theme scopes or package-owned metadata. Reconciliation leaves a live
component alone while its declaration is unchanged, updates it when its
declared value changes, and removes it when the declaration drops it.

## Input and host-owned state

The package reads `UiRoutedEvents` in `UiSystems::Widgets`. The host owns any
application data and consumes requests emitted by the package. The fixture
publishes `LampActivationRequests` on a primary click; it does not silently
change the host's lamp model.

## Themes and fonts

Attach `UiThemeScope` to a subtree. Its semantic `Theme` is inherited by
styles, text measurement, and widget paint. A semantic boundary starts new
text-color inheritance. Packages can add typed tokens with
`UiThemeScope::with_tokens` and read the nearest value through
`theme_tokens_for_entity::<T>`. Token types belong to their package; they do
not extend BBUI's global `Theme` struct.

Packages can call `register_embedded_ui_font` during plugin setup. The bytes
enter Bevy's font database only when a matching `UiFontFace` is used. Direct
ECS face insertion also triggers registration.

## GPU paint

`WidgetPaintContext` supplies clipping, layer order, camera routing, and a
fragment builder for an entity with a resolved layout. Publish a fragment to
`DisplayList` when widget data or layout changes. A package can use BBUI's
standard primitives or register a Bevy `UiMaterial` through
`register_ui_paint_material::<T>` and submit a `Primitive::CustomMaterial`.
Updating that material's asset parameters does not require rebuilding the
widget fragment. The fixture demonstrates a package-owned shader and typed
material handle.

Do not run text shaping or rebuild large geometry on an idle frame. Keep
animation parameters in retained GPU materials where possible, and benchmark
idle, one-change, and animated workloads before shipping a package.
