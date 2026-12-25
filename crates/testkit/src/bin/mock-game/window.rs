//! The game in a window. It draws only when there is something new to see, like the better ones do.

use std::{
    num::NonZeroU32,
    rc::Rc,
    time::{Duration, Instant},
};

use locutura_core::{PIXEL, Picture};
use locutura_testkit::Playthrough;
use softbuffer::{Context, Surface};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Fullscreen, Window, WindowId},
};

use crate::{
    options::Options,
    puppet::{self, Order},
};

/// The pause of auto-play when it is switched on with a key.
const USUAL_PAUSE: Duration = Duration::from_millis(1500);

/// Plays the game until its window is closed.
pub fn open(options: Options) -> Result<(), String> {
    let no_window = |why: &dyn std::fmt::Display| format!("The window could not be opened: {why}");
    let events = EventLoop::with_user_event().build().map_err(|why| no_window(&why))?;
    if options.puppet {
        let proxy = events.create_proxy();
        // The game may have ended before its orders have. Then nobody is left to obey, which is fine.
        puppet::listen(move |order| {
            let _ = proxy.send_event(order);
        });
    }
    let game = Playthrough::new(options.stage(), options.auto);
    let mut app = App {
        shown: options.puppet.then_some((0, Duration::ZERO)),
        options,
        game,
        picture: Picture::default(),
        started: Instant::now(),
        view: None,
        trouble: None,
    };
    events.run_app(&mut app).map_err(|why| no_window(&why))?;
    app.trouble.map_or(Ok(()), |why| Err(no_window(&why)))
}

/// The window and the pixels behind it.
struct View {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
}

struct App {
    options: Options,
    game: Playthrough,
    /// The beat and the moment that a test wants to see, if a test is in charge.
    shown: Option<(usize, Duration)>,
    picture: Picture,
    started: Instant,
    view: Option<View>,
    trouble: Option<String>,
}

impl App {
    fn open_window(&self, events: &ActiveEventLoop) -> Result<View, String> {
        let attributes = Window::default_attributes()
            .with_title(&self.options.story.title)
            .with_inner_size(PhysicalSize::new(self.options.width, self.options.height))
            .with_fullscreen(self.options.borderless.then_some(Fullscreen::Borderless(None)));
        let window = Rc::new(events.create_window(attributes).map_err(|why| why.to_string())?);
        let context = Context::new(Rc::clone(&window)).map_err(|why| why.to_string())?;
        let surface = Surface::new(&context, Rc::clone(&window)).map_err(|why| why.to_string())?;
        Ok(View { window, surface })
    }

    fn draw(&mut self) -> Result<(), softbuffer::SoftBufferError> {
        let Some(view) = &mut self.view else { return Ok(()) };
        let size = view.window.inner_size();
        // A minimised window has no pixels.
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        if (self.picture.width(), self.picture.height()) != (size.width, size.height) {
            self.game.stage_mut().resize(size.width, size.height);
            view.surface.resize(width, height)?;
        }
        if let Some((beat, since)) = self.shown {
            self.game.stage_mut().draw(beat, since, &mut self.picture);
        } else {
            self.game.draw(self.started.elapsed(), &mut self.picture);
        }
        let mut pixels = view.surface.buffer_mut()?;
        for (pixel, bytes) in pixels.iter_mut().zip(self.picture.bytes().as_chunks::<PIXEL>().0) {
            *pixel = u32::from_le_bytes(*bytes) & 0x00FF_FFFF;
        }
        view.window.pre_present_notify();
        pixels.present()?;
        if let Some((beat, since)) = self.shown {
            say(&format!("drawn {beat} {} {} {}", since.as_millis(), size.width, size.height));
        }
        Ok(())
    }

    fn redraw(&self) {
        if let Some(view) = &self.view {
            view.window.request_redraw();
        }
    }

    fn press_next(&mut self) {
        if self.shown.is_some() {
            say("next");
            return;
        }
        self.game.press_next(self.started.elapsed());
        self.redraw();
    }

    fn key(&mut self, events: &ActiveEventLoop, key: &Key) {
        match key {
            Key::Named(NamedKey::Enter | NamedKey::Space) => self.press_next(),
            Key::Named(NamedKey::Escape) => events.exit(),
            Key::Character(letter) if letter.eq_ignore_ascii_case("a") => {
                let auto = if self.game.is_auto() { None } else { self.options.auto.or(Some(USUAL_PAUSE)) };
                self.game.set_auto(auto);
                self.redraw();
            }
            _ => {}
        }
    }
}

/// Tells a test what has happened.
#[expect(clippy::print_stdout, reason = "the test reads it")]
fn say(what: &str) {
    println!("{what}");
}

impl ApplicationHandler<Order> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match self.open_window(events) {
            Ok(view) => self.view = Some(view),
            Err(why) => {
                self.trouble = Some(why);
                events.exit();
            }
        }
        self.redraw();
    }

    fn user_event(&mut self, events: &ActiveEventLoop, order: Order) {
        let Some(view) = &self.view else { return };
        match order {
            Order::Show { beat, since } => self.shown = Some((beat % self.options.story.beats.len(), since)),
            // Some systems say at once what came of it, others send an event later. Both end in a redraw.
            Order::Size(width, height) => {
                let _ = view.window.request_inner_size(PhysicalSize::new(width, height));
            }
            Order::Maximise => view.window.set_maximized(true),
            Order::Minimise => view.window.set_minimized(true),
            Order::Restore => {
                view.window.set_minimized(false);
                view.window.set_fullscreen(None);
                view.window.set_maximized(false);
            }
            Order::Borderless => view.window.set_fullscreen(Some(Fullscreen::Borderless(None))),
            Order::Front => view.window.focus_window(),
            Order::End => events.exit(),
        }
        self.redraw();
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(why) = self.draw() {
                    self.trouble = Some(why.to_string());
                    events.exit();
                }
            }
            WindowEvent::Resized(_) => self.redraw(),
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => self.press_next(),
            WindowEvent::KeyboardInput {
                event: KeyEvent { logical_key, state: ElementState::Pressed, repeat: false, .. },
                ..
            } => self.key(events, &logical_key),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let now = self.started.elapsed();
        let next = if self.shown.is_none() { self.game.next_change(now) } else { None };
        events.set_control_flow(
            next.map_or(ControlFlow::Wait, |next| ControlFlow::WaitUntil(self.started + next)),
        );
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: winit::event::StartCause) {
        if matches!(cause, winit::event::StartCause::ResumeTimeReached { .. }) {
            self.redraw();
        }
    }
}
