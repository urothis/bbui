//! Keep the X11 presentation surface stable while the outer window resizes.
//! X clips the child at the parent's edges. A top-left viewport draws one
//! framebuffer pixel per client pixel, with no scaling or resize increments.
use bevy::{
    camera::{RenderTarget, Viewport},
    prelude::*,
    render::pipelined_rendering::PipelinedRenderingPlugin,
    window::{PrimaryWindow, RawHandleWrapper, WindowRef, WindowResolution},
};
use raw_window_handle::RawWindowHandle;
use x11rb::protocol::{
    shape::{ConnectionExt as _, SK, SO},
    xproto::{ChangeWindowAttributesAux, ClipOrdering, ConnectionExt},
};

#[derive(Component)]
struct Backing;

pub(super) fn install(app: &mut App) {
    if !app.is_plugin_added::<PipelinedRenderingPlugin>() {
        app.add_plugins(PipelinedRenderingPlugin);
    }
    // The child stays unmapped until X11 has accepted both parenting and
    // input passthrough. It must never become a separate desktop window.
    app.world_mut().spawn((
        Window {
            visible: false,
            focused: false,
            decorations: false,
            title: "BBUI backing".into(),
            resolution: WindowResolution::new(1152, 1024),
            desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
            ..default()
        },
        Backing,
    ));
    app.add_systems(PostStartup, attach)
        .add_systems(PreUpdate, resize);
}

fn xid(handle: &RawHandleWrapper) -> Result<u32> {
    Ok(match handle.get_window_handle() {
        RawWindowHandle::Xlib(h) => u32::try_from(h.window)?,
        RawWindowHandle::Xcb(h) => h.window.get(),
        _ => return Err("X11 required".into()),
    })
}

fn reparent(parent: &RawHandleWrapper, child: &RawHandleWrapper) -> Result {
    let parent = xid(parent)?;
    let id = xid(child)?;
    let (conn, _) = x11rb::connect(None)?;
    conn.change_window_attributes(id, &ChangeWindowAttributesAux::new().override_redirect(1))?
        .check()?;
    conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?
        .check()?;
    conn.reparent_window(id, parent, 0, 0)?.check()?;
    Ok(())
}

fn attach(
    mut commands: Commands,
    primary: Single<(Entity, &RawHandleWrapper), With<PrimaryWindow>>,
    child: Single<(Entity, &RawHandleWrapper, &mut Window), With<Backing>>,
    target: Single<(Entity, &mut RenderTarget), With<Camera2d>>,
) {
    let (parent, ph) = *primary;
    let (back, bh, mut window) = child.into_inner();
    if let Err(error) = reparent(ph, bh) {
        warn!("Using direct window rendering: {error}");
        commands.entity(back).despawn();
        return;
    }
    window.visible = true;
    // Keep input and layout on the primary window, but prevent Bevy from
    // creating a second, unused swapchain on its frequently changing handle.
    commands.entity(parent).remove::<RawHandleWrapper>();
    let (cam, mut target) = target.into_inner();
    commands
        .entity(cam)
        .insert((bevy::ui::IsDefaultUiCamera, Msaa::Off));
    *target = RenderTarget::Window(WindowRef::Entity(back));
}

fn capacity(old: UVec2, size: UVec2) -> UVec2 {
    old.max(size.map(|axis| axis.div_ceil(128) * 128))
}

fn resize(
    mut commands: Commands,
    primary: Query<&Window, (With<PrimaryWindow>, Without<Backing>)>,
    mut child: Single<(Entity, &mut Window), With<Backing>>,
    mut camera: Single<&mut Camera, With<Camera2d>>,
) {
    let Ok(window) = primary.single() else {
        commands.entity(child.0).despawn();
        return;
    };
    let size = window.resolution.physical_size().max(UVec2::ONE);
    let old = child.1.resolution.physical_size();
    if size.cmpgt(old).any() {
        let grow = capacity(old, size);
        child.1.resolution.set_physical_resolution(grow.x, grow.y);
    }
    if camera
        .viewport
        .as_ref()
        .is_none_or(|v| v.physical_size != size)
    {
        camera.viewport = Some(Viewport {
            physical_size: size,
            ..default()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_grow_the_exhausted_axis() {
        let initial = UVec2::new(1152, 1024);
        assert_eq!(capacity(initial, UVec2::new(773, 617)), initial);
        let wide = capacity(initial, UVec2::new(1153, 700));
        assert_eq!(wide, UVec2::new(1280, 1024));
        assert_eq!(
            capacity(wide, UVec2::new(901, 1025)),
            UVec2::new(1280, 1152)
        );
    }
}
