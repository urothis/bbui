//! AppKit pointer and trackpad events behind a safe sampling API.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacInputSample {
    /// AppKit's source window number. Samples from another window must not be
    /// interpreted in the primary window's local coordinate space.
    pub window_number: isize,
    pub kind: MacInputKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MacInputKind {
    Trackpad(TrackpadSample),
    MouseUp(u8),
    MouseDrag { button: u8, position: [f64; 2] },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackpadSample {
    Scroll {
        /// AppKit window-local position in points, origin at the bottom left.
        position: [f64; 2],
        delta: [f64; 2],
        began: bool,
        ended: bool,
        cancelled: bool,
        momentum: bool,
        momentum_began: bool,
        momentum_ended: bool,
        phased: bool,
        command: bool,
    },
    Magnify {
        position: [f64; 2],
        delta: f64,
        began: bool,
        ended: bool,
        cancelled: bool,
        phased: bool,
    },
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{MacInputKind, MacInputSample, TrackpadSample};
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{
        NSEvent, NSEventMask, NSEventModifierFlags, NSEventPhase, NSEventType, NSView,
    };
    use raw_window_handle::RawWindowHandle;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{
        Arc,
        atomic::{AtomicIsize, Ordering},
    };

    const NO_WINDOW: isize = isize::MIN;

    #[derive(Default)]
    pub struct TrackpadMonitor {
        receiver: Option<Receiver<MacInputSample>>,
        token: Option<Retained<AnyObject>>,
        attempted: bool,
        target_window: Arc<AtomicIsize>,
        waker: Option<Arc<dyn Fn() + Send + Sync>>,
    }

    impl TrackpadMonitor {
        /// Resolve the AppKit source window for a Bevy raw window handle.
        /// Call on the main thread while the window handle is live.
        pub fn window_number(handle: RawWindowHandle) -> Option<isize> {
            let RawWindowHandle::AppKit(handle) = handle else {
                return None;
            };
            // SAFETY: Bevy's live AppKit window handle stores an NSView pointer,
            // and this bridge runs on the AppKit main thread.
            let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
            view.window().map(|window| window.windowNumber())
        }

        pub fn available(&self) -> bool {
            self.receiver.is_some()
        }

        /// Wake a reactive host after a captured AppKit event. Set before the
        /// first drain, which installs the local event monitor.
        pub fn set_waker(&mut self, wake: impl Fn() + Send + Sync + 'static) {
            if !self.attempted {
                self.waker = Some(Arc::new(wake));
            }
        }

        /// Install on the main thread and drain samples in AppKit event order.
        pub fn drain(&mut self, window_number: Option<isize>) -> Vec<MacInputSample> {
            self.target_window
                .store(window_number.unwrap_or(NO_WINDOW), Ordering::Relaxed);
            if !self.attempted {
                self.install();
            }
            self.receiver
                .as_ref()
                .map_or_else(Vec::new, |receiver| receiver.try_iter().collect())
        }

        /// Button snapshot used only when AppKit's local monitor could not be installed.
        pub fn pressed_mouse_buttons() -> usize {
            NSEvent::pressedMouseButtons()
        }

        fn install(&mut self) {
            self.attempted = true;
            let (sender, receiver) = channel();
            let target_window = Arc::clone(&self.target_window);
            let waker = self.waker.clone();
            let block = block2::RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| {
                // SAFETY: AppKit invokes the monitor with a live NSEvent for the callback's duration.
                let event = unsafe { event.as_ref() };
                let location = event.locationInWindow();
                let position = [location.x, location.y];
                let window_number = event.windowNumber();
                if event.r#type() == NSEventType::ScrollWheel
                    && event.hasPreciseScrollingDeltas()
                    && window_number == target_window.load(Ordering::Relaxed)
                    && position.into_iter().all(f64::is_finite)
                    && event.scrollingDeltaX().is_finite()
                    && event.scrollingDeltaY().is_finite()
                {
                    let phase = event.phase();
                    let momentum = event.momentumPhase();
                    let ended = phase.intersects(NSEventPhase::Ended);
                    let cancelled = phase.intersects(NSEventPhase::Cancelled)
                        || momentum.intersects(NSEventPhase::Cancelled);
                    let momentum_ended = momentum.intersects(NSEventPhase::Ended);
                    let captured = sender
                        .send(MacInputSample {
                            window_number,
                            kind: MacInputKind::Trackpad(TrackpadSample::Scroll {
                                position,
                                delta: [event.scrollingDeltaX(), event.scrollingDeltaY()],
                                began: phase
                                    .intersects(NSEventPhase::Began | NSEventPhase::MayBegin),
                                ended,
                                cancelled,
                                momentum: momentum != NSEventPhase::None,
                                momentum_began: momentum
                                    .intersects(NSEventPhase::Began | NSEventPhase::MayBegin),
                                momentum_ended,
                                phased: phase != NSEventPhase::None
                                    || momentum != NSEventPhase::None,
                                command: event.modifierFlags().intersects(
                                    NSEventModifierFlags::Command | NSEventModifierFlags::Control,
                                ),
                            }),
                        })
                        .is_ok();
                    // This window's precise scroll has one owner: BBUI's positioned
                    // AppKit input path. Suppress its duplicate Winit wheel event.
                    if captured {
                        if let Some(wake) = &waker {
                            wake();
                        }
                        return std::ptr::null_mut();
                    }
                } else if event.r#type() == NSEventType::Magnify {
                    let phase = event.phase();
                    let captured = sender
                        .send(MacInputSample {
                            window_number,
                            kind: MacInputKind::Trackpad(TrackpadSample::Magnify {
                                position,
                                delta: event.magnification(),
                                began: phase.intersects(NSEventPhase::Began),
                                ended: phase.intersects(NSEventPhase::Ended),
                                cancelled: phase.intersects(NSEventPhase::Cancelled),
                                phased: phase != NSEventPhase::None,
                            }),
                        })
                        .is_ok();
                    if captured {
                        if let Some(wake) = &waker {
                            wake();
                        }
                    }
                } else if matches!(
                    event.r#type(),
                    NSEventType::LeftMouseDragged
                        | NSEventType::RightMouseDragged
                        | NSEventType::OtherMouseDragged
                ) {
                    let button = event.buttonNumber();
                    if (0..=2).contains(&button) {
                        let _ = sender.send(MacInputSample {
                            window_number,
                            kind: MacInputKind::MouseDrag {
                                button: button as u8,
                                position,
                            },
                        });
                    }
                } else if matches!(
                    event.r#type(),
                    NSEventType::LeftMouseUp
                        | NSEventType::RightMouseUp
                        | NSEventType::OtherMouseUp
                ) {
                    let button = event.buttonNumber();
                    if (0..=2).contains(&button) {
                        let _ = sender.send(MacInputSample {
                            window_number,
                            kind: MacInputKind::MouseUp(button as u8),
                        });
                    }
                }
                event as *const NSEvent as *mut NSEvent
            });
            let mask = NSEventMask::ScrollWheel
                | NSEventMask::Magnify
                | NSEventMask::LeftMouseUp
                | NSEventMask::RightMouseUp
                | NSEventMask::OtherMouseUp
                | NSEventMask::LeftMouseDragged
                | NSEventMask::RightMouseDragged
                | NSEventMask::OtherMouseDragged;
            // SAFETY: This local monitor is installed and later removed on AppKit's main thread.
            if let Some(token) =
                unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) }
            {
                self.receiver = Some(receiver);
                self.token = Some(token);
            }
        }
    }

    impl Drop for TrackpadMonitor {
        fn drop(&mut self) {
            if let Some(token) = self.token.take() {
                // SAFETY: The token belongs to this local monitor and is removed on its owner thread.
                unsafe { NSEvent::removeMonitor(&token) };
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::TrackpadMonitor;
