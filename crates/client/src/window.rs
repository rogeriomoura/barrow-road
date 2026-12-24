//! The window of the software client: it passes what happens in the window on
//! to the `App`, and puts each painted frame on the screen.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::app::{App, Screen};
use crate::frame::paint;
use crate::hud::widgets::Canvas;
use crate::layout::{layout, window_size};
use crate::render::composite::{composite, upscale};
use crate::render::raster::{scene_scale, SceneBuffer};
use crate::text::flush_text;
use crate::theme::BG;

pub(crate) const FRAME: Duration = Duration::from_micros(16_667);
const BACKGROUND_FRAME: Duration = Duration::from_millis(50);

struct Pane {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
}

struct Shell {
    app: App,
    pane: Option<Pane>,
    title: String,
    next_frame: Instant,
    focused: bool,
    occluded: bool,
    epoch: Instant,
    frame: Vec<u32>,
    scene: SceneBuffer,
}

/// Opens the window, and returns once it is closed.
pub(crate) fn run(app: App) {
    let event_loop = EventLoop::new().expect("event loop");
    let mut shell = Shell {
        title: app.title(),
        app,
        pane: None,
        next_frame: Instant::now(),
        focused: true,
        occluded: false,
        epoch: Instant::now(),
        frame: Vec::new(),
        scene: SceneBuffer::new(),
    };
    event_loop.run_app(&mut shell).expect("window");
}

impl Shell {
    fn redraw(&mut self) {
        let now = Instant::now();
        self.app.advance(now, |_| {});
        let Some(pane) = self.pane.as_mut() else {
            return;
        };
        let title = self.app.title();
        if title != self.title {
            pane.window.set_title(&title);
            self.title = title;
        }
        let Some(size) = self.app.frame_size() else {
            return;
        };
        let (Some(width), Some(height)) = (
            NonZeroU32::new(size.screen_w),
            NonZeroU32::new(size.screen_h),
        ) else {
            return;
        };
        if pane.surface.resize(width, height).is_err() {
            return;
        }
        let Ok(mut buffer) = pane.surface.buffer_mut() else {
            return;
        };
        let frame_pixels = (size.width * size.height) as usize;
        if self.frame.len() != frame_pixels {
            self.frame.resize(frame_pixels, BG);
        }
        self.scene.scale = scene_scale(size);
        let time_secs = now.saturating_duration_since(self.epoch).as_secs_f32();
        let mut canvas = Canvas {
            buffer: &mut self.frame,
            width: size.width,
            height: size.height,
        };
        let (view, camera, hud) = self.app.sitting();
        paint(
            &mut canvas,
            &mut self.scene,
            view,
            camera,
            hud,
            now,
            time_secs,
        );
        if self.scene.live {
            let layout = layout(size.width, size.height);
            composite(&self.frame, size, Some((&self.scene, &layout)), &mut buffer);
        } else {
            upscale(&self.frame, size, &mut buffer);
        }
        flush_text(&mut buffer, size);
        let _ = buffer.present();
    }

    fn measure(&mut self) {
        self.app.screen = self.pane.as_ref().map(|pane| {
            let size = pane.window.inner_size();
            Screen {
                width: size.width,
                height: size.height,
                density: pane.window.scale_factor(),
            }
        });
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.pane.is_some() {
            return;
        }
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next())
            .map(|monitor| monitor.size().to_logical::<f64>(monitor.scale_factor()));
        let (win_w, win_h) = monitor
            .map(|size| window_size(size.width, size.height))
            .unwrap_or((1100.0, 760.0));
        let attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(win_w, win_h))
            .with_min_inner_size(LogicalSize::new(720.0, 480.0));
        let window = Rc::new(event_loop.create_window(attributes).expect("open window"));
        let context = Context::new(window.clone()).expect("graphics context");
        let surface = Surface::new(&context, window.clone()).expect("graphics surface");
        self.pane = Some(Pane { window, surface });
        self.measure();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                self.measure();
                self.redraw();
            }
            WindowEvent::CursorMoved { position, .. } => self.app.point(position),
            WindowEvent::MouseWheel { delta, .. } => self.app.wheel(delta),
            WindowEvent::PinchGesture { delta, .. } => self.app.pinch(delta),
            WindowEvent::RotationGesture { delta, .. } => self.app.rotate(delta),
            WindowEvent::MouseInput { state, button, .. } => {
                self.app.press(button, state == ElementState::Pressed);
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.app.lose_focus();
                }
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = occluded;
                self.app.sound.hide(occluded);
                self.next_frame = Instant::now();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.app
                    .hold(state.super_key() || state.control_key(), state.shift_key());
            }
            WindowEvent::KeyboardInput { event, .. } => self.app.key(
                &event.logical_key,
                event.state == ElementState::Pressed,
                event.repeat,
            ),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.occluded {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let now = Instant::now();
        if now >= self.next_frame {
            if let Some(pane) = &self.pane {
                pane.window.request_redraw();
            }
            let interval = if self.focused {
                FRAME
            } else {
                BACKGROUND_FRAME
            };
            self.next_frame = next_deadline(self.next_frame, now, interval);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

pub(crate) fn next_deadline(previous: Instant, now: Instant, interval: Duration) -> Instant {
    let next = previous + interval;
    if next <= now {
        now + interval
    } else {
        next
    }
}
