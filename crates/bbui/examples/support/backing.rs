//! Keep X11 presentation surfaces stable while the outer window resizes.
//! X clips the child at the parent's edges. A top-left viewport draws one
//! framebuffer pixel per client pixel, with no scaling or resize increments.
use bevy::{
    camera::{RenderTarget, Viewport},
    prelude::*,
    render::pipelined_rendering::PipelinedRenderingPlugin,
    window::{Monitor, OnMonitor, PrimaryWindow, RawHandleWrapper, WindowRef, WindowResolution},
};
use raw_window_handle::RawWindowHandle;
use x11rb::protocol::{
    shape::{ConnectionExt as _, SK, SO},
    xproto::{ChangeWindowAttributesAux, ClipOrdering, ConnectionExt},
};

// The compact targets cover landscape and narrow layouts with fewer pixels
// to draw and present. Only the largest target can grow.
// Include 1080p client height in the initial allocation (64-pixel alignment).
const INITIAL: UVec2 = UVec2::new(1536, 1088);
const MEDIUM: UVec2 = UVec2::new(1376, 1088);
const LARGE: UVec2 = UVec2::new(1536, 1440);
const COMPACT: UVec2 = UVec2::new(1216, 896);
const TALL: UVec2 = UVec2::new(896, 960);

#[derive(Component)]
struct Fixed(UVec2);

#[derive(Component)]
struct Expandable;

type AnySurface = Or<(With<Expandable>, With<Fixed>)>;
type ClientWindow = (With<PrimaryWindow>, Without<Expandable>, Without<Fixed>);
type FixedWindow = (With<Fixed>, Without<Expandable>);

// These galleries have a single UI camera and many short, dependent systems.
// Keep the main and render threads pipelined, but avoid worker handoffs
// inside each stage. This policy is local to the X11 examples.
fn run_inline(schedule: &mut bevy::ecs::schedule::Schedule) {
    schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
}

pub(super) fn install(app: &mut App) {
    use bevy::render::{ExtractSchedule, Render, RenderApp};
    app.edit_schedule(PreUpdate, run_inline)
        .edit_schedule(Update, run_inline)
        .edit_schedule(PostUpdate, run_inline);
    app.sub_app_mut(RenderApp)
        .edit_schedule(ExtractSchedule, run_inline)
        .edit_schedule(Render, run_inline);
    if !app.is_plugin_added::<PipelinedRenderingPlugin>() {
        app.add_plugins(PipelinedRenderingPlugin);
    }
    // Configure the swapchains at startup. Bevy skips acquisition for the
    // inactive surfaces after their initial presentation. Keep them hidden
    // until X11 accepts reparenting and input passthrough.
    let cold = std::env::var("BBUI_RESIZE_MODE").as_deref() == Ok("cold");
    let fixed = if cold {
        &[COMPACT, TALL][..]
    } else {
        &[COMPACT, TALL, MEDIUM, LARGE][..]
    };
    for &size in fixed {
        app.world_mut().spawn((surface(size), Fixed(size)));
    }
    app.world_mut()
        .spawn((surface(INITIAL), Expandable, Reserve(INITIAL)));
    if !cold {
        app.add_systems(PreUpdate, prepare_hidden.after(resize).before(close_child));
    }
    app.add_systems(PostStartup, (attach, fix_physical_sizes).chain())
        .add_systems(PreUpdate, (resize, close_child).chain());
}

// Winit scales initial dimensions as logical units. Keep the camera's DPI
// but restore the backing sizes in physical pixels before extraction.
fn fix_physical_sizes(mut windows: Query<(&Fixed, &mut Window)>) {
    for (fixed, mut window) in &mut windows {
        if window.physical_size() != fixed.0 {
            window
                .resolution
                .set_physical_resolution(fixed.0.x, fixed.0.y);
        }
    }
}

fn surface(size: UVec2) -> Window {
    Window {
        visible: false,
        focused: false,
        decorations: false,
        title: "BBUI backing".into(),
        resolution: WindowResolution::new(size.x, size.y),
        desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
        ..default()
    }
}

// Bevy marks the primary for removal in Last and destroys it next frame.
// Release the children first so X11 cannot destroy a drawable mid-present.
fn close_child(
    mut commands: Commands,
    mut requests: MessageReader<bevy::window::WindowCloseRequested>,
    primary: Single<Entity, With<PrimaryWindow>>,
    children: Query<Entity, AnySurface>,
) {
    if requests.read().any(|event| event.window == *primary) {
        for id in &children {
            commands.entity(id).despawn();
        }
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
    child: Single<(Entity, &RawHandleWrapper, &mut Window), With<Expandable>>,
    small: Query<(Entity, &RawHandleWrapper), With<Fixed>>,
    target: Single<(Entity, &mut RenderTarget), With<Camera2d>>,
) {
    let (parent, ph) = *primary;
    let (back, bh, mut window) = child.into_inner();
    if let Err(error) =
        reparent(ph, bh).and_then(|_| small.iter().try_for_each(|(_, h)| reparent(ph, h)))
    {
        for (id, _) in &small {
            commands.entity(id).despawn();
        }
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

// Reserve space for the rest of a drag on the exhausted axis only.
// A large jump (e.g. maximize) already provides its own headroom.
fn grow_axis(old: u32, needed: u32) -> u32 {
    if needed <= old {
        return old;
    }
    needed.max(old + (old / 8).min(256)).next_multiple_of(64)
}

fn capacity(old: UVec2, size: UVec2) -> UVec2 {
    UVec2::new(grow_axis(old.x, size.x), grow_axis(old.y, size.y))
}

// Keep ordinary windowed drags and fullscreen inside a single monitor.
// Bound speculative allocation even on very large X11 virtual desktops.
fn reserve(display: UVec2) -> UVec2 {
    let limit = if display.y > display.x {
        UVec2::new(2160, 4096)
    } else {
        UVec2::new(4096, 2160)
    };
    display.clamp(INITIAL, limit)
}

// Bevy's pipelined render app configures the hidden window while the main
// app advances. Keep configuration serialized with GPU submissions. A worker
// calling Surface::configure concurrently can invalidate wgpu's idle wait.
fn prepare_hidden(
    primary: Single<Option<&OnMonitor>, With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    mut child: Single<(&mut Window, &mut Reserve), With<Expandable>>,
) {
    // Winit can publish the monitor list before it links the window.
    let Some(display) = primary
        .as_ref()
        .and_then(|link| monitors.get(link.0).ok())
        .or_else(|| monitors.single().ok())
    else {
        return;
    };
    let (window, floor) = &mut *child;
    let next = reserve(display.physical_size());
    if floor.0 != next {
        floor.0 = next;
    }
    if !window.visible {
        let old = window.resolution.physical_size();
        // Avoid combining the width of a landscape monitor with the
        // height of a portrait one after a monitor switch.
        let size = if !floor.is_added() && old.cmpge(next).all() {
            old
        } else {
            next
        };
        if old != size {
            window.resolution.set_physical_resolution(size.x, size.y);
        }
    }
}

#[derive(Component)]
struct Reserve(UVec2);

fn resize(
    mut commands: Commands,
    clock: Res<Time<Real>>,
    mut changed: Local<std::time::Duration>,
    primary: Query<&Window, ClientWindow>,
    mut small: Query<(Entity, &mut Window), FixedWindow>,
    mut child: Single<(Entity, &mut Window, &Reserve), With<Expandable>>,
    view: Single<(&mut Camera, &mut RenderTarget), With<Camera2d>>,
) {
    let Ok(window) = primary.single() else {
        commands.entity(child.0).despawn();
        for (id, _) in &small {
            commands.entity(id).despawn();
        }
        return;
    };
    let size = window.resolution.physical_size().max(UVec2::ONE);
    let old = child.1.resolution.physical_size();
    let (mut camera, mut target) = view.into_inner();
    let active = small
        .iter()
        .filter(|(_, w)| w.resolution.physical_size().cmpge(size).all())
        .min_by_key(|(_, w)| w.resolution.physical_size().element_product())
        .map_or(child.0, |(id, _)| id);
    if !matches!(&*target, RenderTarget::Window(WindowRef::Entity(id)) if *id == active) {
        for (id, mut w) in &mut small {
            w.visible = id == active;
        }
        child.1.visible = active == child.0;
        *target = RenderTarget::Window(WindowRef::Entity(active));
    }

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
    // A fixed target may be taller than the monitor (e.g. on 1080p).
    // Never grow an unused swapchain just because the client fits that target.
    let mut next = if active == child.0 {
        capacity(old, size)
    } else {
        old
    };
    // Reclaim only after a stable second. Rounding the fit or changing
    // monitor orientation must never turn reclamation into growth.
    if next == old
        && clock.elapsed().saturating_sub(*changed).as_secs() >= 1
        && window.resolution.physical_size().min_element() > 0
    {
        let fit = if active == child.0 {
            INITIAL.max(size.map(|axis| axis.next_multiple_of(64)))
        } else {
            INITIAL
        };
        if 2 * old.x as u64 * old.y as u64 >= 3 * fit.x as u64 * fit.y as u64 {
            next = fit.max(child.2.0).min(old);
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
        let child = app.world_mut().spawn(Expandable).id();
        let compact = app.world_mut().spawn(Fixed(COMPACT)).id();
        app.world_mut()
            .write_message(WindowCloseRequested { window: parent });
        app.update();
        assert!(app.world().get_entity(child).is_err());
        assert!(app.world().get_entity(compact).is_err());
        assert!(app.world().get_entity(parent).is_ok());
        app.update();
        assert!(app.world().get_entity(parent).is_err());
    }

    #[test]
    fn reserve_is_bounded_and_only_prepared_when_hidden() {
        assert_eq!(reserve(UVec2::new(1280, 720)), INITIAL);
        assert_eq!(reserve(UVec2::new(1920, 1080)), UVec2::new(1920, 1088));
        assert_eq!(reserve(UVec2::new(7680, 4320)), UVec2::new(4096, 2160));
        assert_eq!(reserve(UVec2::new(2160, 3840)), UVec2::new(2160, 3840));
        let mut app = App::new();
        app.add_systems(Update, prepare_hidden);
        app.world_mut().spawn(PrimaryWindow);
        app.world_mut().spawn(Monitor {
            name: None,
            physical_width: 1920,
            physical_height: 1440,
            physical_position: IVec2::ZERO,
            refresh_rate_millihertz: None,
            scale_factor: 2.,
            video_modes: vec![],
        });
        let mut window = surface(INITIAL);
        window.visible = true;
        let id = app
            .world_mut()
            .spawn((window, Expandable, Reserve(INITIAL)))
            .id();
        let size = |app: &App| {
            app.world()
                .get::<Window>(id)
                .unwrap()
                .resolution
                .physical_size()
        };
        app.update();
        assert_eq!(size(&app), INITIAL);
        app.world_mut().get_mut::<Window>(id).unwrap().visible = false;
        app.update();
        assert_eq!(size(&app), UVec2::new(1920, 1440));
        app.world_mut()
            .get_mut::<Window>(id)
            .unwrap()
            .resolution
            .set_physical_resolution(2048, 1600);
        app.update();
        assert_eq!(size(&app), UVec2::new(2048, 1600));
    }

    #[test]
    fn only_grow_the_exhausted_axis() {
        let mut surface = INITIAL;
        for i in 0..=120 {
            surface = capacity(surface, UVec2::new(1120 + 3 * i, 720 + 3 * i));
            assert_eq!(surface, INITIAL);
        }
        let wide = capacity(INITIAL, UVec2::new(1537, 720));
        assert_eq!(wide, UVec2::new(1728, 1088));
        assert_eq!(
            capacity(wide, UVec2::new(900, 1089)),
            UVec2::new(1728, 1280)
        );
        assert_eq!(
            capacity(wide, UVec2::new(3840, 2160)),
            UVec2::new(3840, 2176)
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
        let backing = app
            .world_mut()
            .spawn((surface(INITIAL), Expandable, Reserve(INITIAL)))
            .id();
        let small = app
            .world_mut()
            .spawn((surface(COMPACT), Fixed(COMPACT)))
            .id();
        let tall = app.world_mut().spawn((surface(TALL), Fixed(TALL))).id();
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
        for (width, height, active) in [
            (1120, 720, small),
            (896, 832, tall),
            (640, 960, tall),
            (1217, 833, backing),
            (1360, 960, backing),
            (1216, 896, small),
        ] {
            resize_to(&mut app, 1., width, height);
            assert_eq!(allocated(&app), INITIAL);
            for id in [backing, small, tall] {
                assert_eq!(app.world().get::<Window>(id).unwrap().visible, id == active);
            }
            assert!(matches!(
                app.world().get::<RenderTarget>(camera),
                Some(RenderTarget::Window(WindowRef::Entity(id))) if *id == active
            ));
        }
        let large_target = app.world_mut().spawn((surface(LARGE), Fixed(LARGE))).id();
        resize_to(&mut app, 1., 1480, 1320);
        assert!(app.world().get::<Window>(large_target).unwrap().visible);
        assert_eq!(allocated(&app), INITIAL);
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
        assert!(app.world().get_entity(small).is_err());
        assert!(app.world().get_entity(tall).is_err());
    }
}
