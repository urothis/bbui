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

const INITIAL: UVec2 = UVec2::new(1152, 1024);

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
            resolution: WindowResolution::new(INITIAL.x, INITIAL.y),
            desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
            ..default()
        },
        Backing,
    ));
    app.add_systems(PostStartup, attach)
        .add_systems(PreUpdate, (resize, close_child).chain());
}

// Bevy marks the primary for removal in Last and destroys it next frame.
// Release the child first so X11 cannot destroy its drawable mid-present.
fn close_child(
    mut commands: Commands,
    mut requests: MessageReader<bevy::window::WindowCloseRequested>,
    primary: Single<Entity, With<PrimaryWindow>>,
    child: Single<Entity, With<Backing>>,
) {
    if requests.read().any(|event| event.window == *primary) {
        commands.entity(*child).despawn();
    }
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
    clock: Res<Time<Real>>,
    mut changed: Local<std::time::Duration>,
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

    if camera
        .viewport
        .as_ref()
        .is_none_or(|v| v.physical_size != size)
    {
        *changed = clock.elapsed();
        camera.viewport = Some(Viewport {
            physical_size: size,
            ..default()
        });
    }
    // Keep headroom throughout a drag. Reclaim a large allocation only after
    // the viewport has settled, never in response to a minimized zero size.
    let mut next = capacity(old, size);
    if next == old
        && clock.elapsed().saturating_sub(*changed).as_secs() >= 1
        && window.resolution.physical_size().min_element() > 0
    {
        let fit = capacity(INITIAL, size);
        if old.x as u64 * old.y as u64 >= 2 * fit.x as u64 * fit.y as u64 {
            next = fit;
        }
    }
    if next != old {
        child.1.resolution.set_physical_resolution(next.x, next.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_backing_before_the_primary_window() {
        use bevy::window::{WindowCloseRequested, close_when_requested};
        let mut app = App::new();
        app.add_message::<WindowCloseRequested>()
            .add_systems(PreUpdate, close_child)
            .add_systems(Last, close_when_requested);
        let parent = app.world_mut().spawn(PrimaryWindow).id();
        let child = app.world_mut().spawn(Backing).id();
        app.world_mut()
            .write_message(WindowCloseRequested { window: parent });
        app.update();
        assert!(app.world().get_entity(child).is_err());
        assert!(app.world().get_entity(parent).is_ok());
        app.update();
        assert!(app.world().get_entity(parent).is_err());
    }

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

    #[test]
    fn viewport_tracks_physical_pixels_and_reclaims_after_restore() {
        use std::time::Duration;
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .add_systems(Update, resize);
        let primary = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let backing = app.world_mut().spawn((Window::default(), Backing)).id();
        let camera = app.world_mut().spawn(Camera2d).id();
        let resize_to = |app: &mut App, scale, w, h| {
            let mut window = app.world_mut().get_mut::<Window>(primary).unwrap();
            window.resolution.set_scale_factor(scale);
            window.resolution.set_physical_resolution(w, h);
            app.update();
            let viewport = app
                .world()
                .get::<Camera>(camera)
                .unwrap()
                .viewport
                .as_ref()
                .unwrap();
            assert_eq!(viewport.physical_size, UVec2::new(w.max(1), h.max(1)));
            assert_eq!(viewport.physical_position, UVec2::ZERO);
        };
        let allocated = |app: &App| {
            app.world()
                .get::<Window>(backing)
                .unwrap()
                .resolution
                .physical_size()
        };
        for scale in [1., 1.25, 1.5, 2.] {
            resize_to(&mut app, scale, 773, 617);
        }
        resize_to(&mut app, 2., 3840, 2160);
        let large = allocated(&app);
        assert!(large.cmpge(UVec2::new(3840, 2160)).all());
        resize_to(&mut app, 2., 0, 0);
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(2));
        app.update();
        assert_eq!(allocated(&app), large);
        resize_to(&mut app, 1., 853, 785);
        assert_eq!(allocated(&app), large);
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs(1));
        app.update();
        assert_eq!(allocated(&app), INITIAL);
        app.world_mut().despawn(primary);
        app.update();
        assert!(app.world().get_entity(backing).is_err());
    }
}
