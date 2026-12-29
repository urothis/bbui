Turn the panel and activate its control. In a scene the same UI can be a surface on a mesh.

```bbui-example
world-space
```

## Choose a texture size

Change the width and height to match the surface aspect. Scale the preview independently of pixel resolution.

```bbui-example
resolution
```

## Make a readable target

Enlarge the control and edit its accessible label before placing it on a distant surface.

```bbui-example
hint
```

## Map a hit back to pixels

Render a UI camera to an image. Use that image as the material on a plane and associate the plane with the camera and texture resolution.

```bbui-source
UiWorldSurface {
    target_camera: ui_camera,
    texture_asset_id: 1,
    world_size: Vec2::new(2.4, 1.2),
    resolution: UVec2::new(240, 120),
}
```

Rotate the panel and click near its edge. The hit target moves with the projected surface.

```bbui-detail
Full scene|Run cargo run -p bbui --example fps_world_ui to try camera movement, ray input and occlusion.
```
