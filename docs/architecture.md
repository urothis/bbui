# Architecture

`bbui` is the application-facing Bevy plugin and prelude. Install `BbuiPlugin`, mount a `WidgetTree` below a `UiLayoutRoot`, and use `WidgetEventReader` after `UiSystems::Widgets`. The [getting-started guide](getting-started.md) has a complete host setup.

| Crate | Responsibility |
| --- | --- |
| `bbui_core` | Logical hierarchy, focus, input routing, history, and dirty journal |
| `bbui_layout` | Measurement, scrolling, clipping, and hit boxes |
| `bbui_style` | Dark/Light themes, semantic tokens, and style cascade |
| `bbui_text` | Public documents, text metrics, editor state and numeric expressions |
| `bbui_text_internal` | Shared implementation of shaping, live anchors, IME and local history for the text and widget plugins |
| `bbui_motion` | Typed keyframe clips and bindings |
| `bbui_widgets` | Controls, editors, declarative trees, and actions |
| `bbui_render` | GPU draw data, Bevy UI entities, image ownership, and world surfaces |
| `bbui_media` | Raster, SVG, animated image, and video decoding |
| `bbui_macros` | `bbui!` declaration macro |

## Mounted views

Use `BbuiPlugin` for defaults or configure the same resources with
`BbuiPlugin.configure().with_theme(theme).with_scroll_physics(physics).with_world_input(false)`.
Motion inherits the closest semantic theme. Reduced motion applies across all scopes.

Every tree mounted with `WidgetTree::spawn` establishes a view boundary.
`ViewMount(root)` scopes key lookup and events to that boundary. Nested mounts keep
their own actions. Move a mounted view with `move_to` and release it with `close`.
A window tracks its viewport automatically. Use `ViewMount::surface` for a fixed
viewport on a camera that the host owns.

The [counter](../crates/bbui_site/examples/counter.rs), website, and Assistant
implement `ViewModel`. Register the type with `app.register_view::<M>()`, then
use `model.bind(world, mount)` to connect it to the mounted tree. The returned
entity identifies the model. Resources use their unique Bevy entity, while
ordinary components support independent instances.

Each `ViewFrame` contains only its mount's input. Use `frame.actions` for typed
action components. Resource models can use `frame.scope` to borrow their state
alongside the world. In `Last`, BBUI processes input before refreshing changed
views, so actions targeting a shared model are coalesced. Set `CONTINUOUS` for
animation or streams. Return true from `update` to request an explicit refresh.
The default refresh reconciles the declaration. The Assistant overrides it to
patch changed messages. Removing the model releases its mounts.

To share a model, embed `bound_view::<M>(world, model)` in another tree, use
`Workspace::register_view_pane`, or pass the model and destination window to
`ModalDialog::show_view`. Each mount keeps its own widget state.
Independent systems can observe interactions through `WidgetEventReader`.
Exclusive systems running repeatedly within a frame can use
`mount.read_for(world, handler)` with a named function as the reader identity.

## Frame flow

`UiSystems` runs style, text measurement, layout, input, the post-input layout/style passes, text, widgets, and render in that order. Widget values and application events settle before paint and AccessKit synchronization. A single `UiLayoutResult` drives clipping, hit testing, paint placement, and accessible bounds. For a 3D panel, the accessible bounds are projected from that result through its `UiWorldSurface` and physical view camera.

The [invalidation contract](invalidation.md) explains how changes reach only affected consumers. `WidgetTree::reconcile` retains unchanged keyed entities; direct component edits enter the same change journal. Internal menu choices and visible collection rows are virtual child entities owned by their control.

## Ownership boundaries

Widgets own values and transient editing state. The host owns the application model, physical window and cameras, 3D meshes, and external filesystem decisions. BBUI uses Bevy's GPU UI renderer and asset handles; it does not maintain a second software rasterizer. The [world-space guide](world-space.md) shows the camera/image/mesh contract, and [performance](performance.md) lists the measured workloads.
