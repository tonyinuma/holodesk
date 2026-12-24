//! Keep only the native tray and a small session when the view is closed.
use crate::{
    capture, layout,
    tray::{self, Action, Command, Tray},
    Appearance, Preview, FRAME,
};
use std::{mem, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop, EventLoopProxy},
    window::WindowId,
};

#[derive(Default)]
struct Session {
    appearance: Appearance,
    history: layout::History,
    excluded: Vec<capture::Target>,
}

#[derive(Default)]
struct App {
    #[cfg(feature = "installed")]
    settings: Option<crate::settings::Store>,
    proxy: Option<EventLoopProxy<Command>>,
    tray: Option<Tray>,
    preview: Option<Preview>,
    session: Session,
    error: Option<String>,
    #[cfg(feature = "diagnostics")]
    probe: Option<tray::probe::Probe>,
}

impl App {
    fn start(
        &mut self,
        events: &ActiveEventLoop,
        proxy: EventLoopProxy<Command>,
    ) -> Result<(), String> {
        events.listen_device_events(DeviceEvents::Never);
        let option = |name: &str| std::env::args_os().any(|arg| arg == name);
        if option("--self-test") {
            return Preview::open(events)?.self_test(events);
        }
        #[cfg(feature = "diagnostics")]
        {
            if option("--test-layout") {
                let mut p = Preview::open(events)?;
                let result = layout::verify(&mut p, events).map_err(str::to_owned);
                events.exit();
                return result;
            }
            if option("--test-motion") {
                let mut p = Preview::open(events)?;
                let result = crate::probe::run(&mut p, events);
                events.exit();
                return result;
            }
        }
        #[cfg(not(feature = "installed"))]
        let shortcut = tray::Shortcut::Space;
        #[cfg(feature = "installed")]
        let shortcut = {
            if !cfg!(feature = "diagnostics") {
                self.settings = crate::settings::Store::open();
            }
            self.settings
                .as_ref()
                .map_or(tray::Shortcut::Space, |store| {
                    self.session.appearance = store.data.appearance;
                    store.data.shortcut
                })
        };
        let Some(tray) = Tray::start(events, proxy, shortcut)? else {
            events.exit();
            #[cfg(feature = "diagnostics")]
            if option("--test-tray") {
                return Err("Ya hay una instancia en la bandeja".into());
            }
            return Ok(());
        };
        self.tray = Some(tray);
        #[cfg(feature = "diagnostics")]
        if option("--test-tray") {
            self.probe = Some(tray::probe::Probe::start(self.tray.as_mut().unwrap())?);
            return Ok(());
        }
        if option("--demo") {
            self.show(events, false)?;
        }
        Ok(())
    }

    fn show(&mut self, events: &ActiveEventLoop, live: bool) -> Result<(), String> {
        if self.preview.is_none() {
            let mut p = Preview::open(events)?;
            let session = mem::take(&mut self.session);
            p.appearance = session.appearance;
            p.interaction.history = session.history;
            p.sources.excluded = session.excluded;
            #[cfg(feature = "diagnostics")]
            {
                p.synthetic = self.probe.is_some();
            }
            self.preview = Some(p);
        }
        let Some(p) = self.preview.as_mut() else {
            return Ok(());
        };
        if let Some(tray) = &self.tray {
            p.shortcut = tray.shortcut();
        }
        p.interaction.notice = None;
        if !live {
            p.overlay(false);
        }
        p.status();
        let active = tray::activate(&p.window);
        #[cfg(feature = "diagnostics")]
        println!(
            "Activación en primer plano {active}, foco {}, visible {:?}",
            p.window.has_focus(),
            p.window.is_visible()
        );
        if live && active {
            p.overlay(true);
        } else if live {
            // Leave the demo visible when Windows denies the focus request.
            p.overlay(false);
            p.interaction.notice = Some("Activa HoloDesk y pulsa F11 para ver tus ventanas.");
        }
        p.dirty = true;
        p.window.request_redraw();
        Ok(())
    }

    fn park(&mut self) {
        if let Some(mut p) = self.preview.take() {
            p.window.set_visible(false);
            p.stop_capture();
            self.session = Session {
                appearance: p.appearance,
                history: p.interaction.history,
                excluded: p.sources.excluded,
            };
            #[cfg(feature = "installed")]
            if let Some(store) = &mut self.settings {
                store.data.appearance = p.appearance;
                store.save();
            }
            // Dropping Preview releases the window, GPU resources, query and catalog.
        }
    }

    fn handle_action(&mut self, events: &ActiveEventLoop, action: Action) -> Result<(), String> {
        match action {
            Action::Open => self.show(events, true)?,
            Action::Demo => self.show(events, false)?,
            Action::Undo => {
                self.park();
                if let Err(e) = self.session.history.undo() {
                    tray::alert(e);
                }
            }
            Action::Change(key) => {
                if let Some(tray) = self.tray.as_mut() {
                    if tray.change(key) {
                        #[cfg(feature = "installed")]
                        if let Some(store) = &mut self.settings {
                            store.data.shortcut = key;
                            store.save();
                        }
                        if let Some(p) = self.preview.as_mut() {
                            p.shortcut = key;
                            p.dirty = true;
                            p.status();
                        }
                    } else {
                        tray::alert("Atajo no disponible. Se conserva la opción anterior.");
                    }
                }
            }
            Action::Quit => events.exit(),
        }
        Ok(())
    }

    fn command(&mut self, events: &ActiveEventLoop, command: Command) -> Result<(), String> {
        let Some(tray) = self.tray.as_ref() else {
            return Ok(());
        };
        match command {
            Command::Key(id) if !tray.matches(id) => (),
            Command::Key(_) | Command::Toggle => {
                if self.preview.as_ref().is_some_and(|p| p.scene.overlay) {
                    self.park();
                } else {
                    self.show(events, true)?;
                }
            }
            Command::Menu(x, y) => {
                let history = self.preview.as_ref().map_or_else(
                    || self.session.history.len(),
                    |p| p.interaction.history.len(),
                );
                if let Some(action) = tray.menu(
                    x,
                    y,
                    history,
                    self.preview.as_ref().map(|p| p.window.as_ref()),
                )? {
                    self.handle_action(events, action)?;
                }
            }
            Command::Demo => self.show(events, false)?,
            Command::RestoreIcon => tray.restore_icon()?,
            Command::Quit => events.exit(),
        }
        Ok(())
    }

    fn fail(&mut self, events: &ActiveEventLoop, error: String) {
        self.park();
        self.tray = None;
        self.error = Some(error);
        events.exit();
    }
}

impl ApplicationHandler<Command> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Some(proxy) = self.proxy.take() {
            if let Err(e) = self.start(events, proxy) {
                self.fail(events, e);
            }
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, cmd: Command) {
        if events.exiting() {
            return;
        }
        if let Err(e) = self.command(events, cmd) {
            self.fail(events, e);
            #[cfg(feature = "diagnostics")]
            return;
        }
        #[cfg(feature = "diagnostics")]
        if let Some(probe) = self.probe.as_mut() {
            if let Err(e) = probe.step(
                cmd,
                self.tray.as_ref().unwrap(),
                self.preview.as_mut(),
                events.exiting(),
            ) {
                self.fail(events, e);
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(p) = self.preview.as_mut().filter(|p| p.window.id() == id) else {
            return;
        };
        if p.scene.overlay
            && matches!(
                event,
                WindowEvent::Focused(false) | WindowEvent::Occluded(true)
            )
        {
            self.park();
            return;
        }
        if let Err(e) = p.handle(event, events) {
            self.fail(events, e);
        } else if p.dismiss || p.window.is_minimized() == Some(true) {
            self.park();
        } else if mem::take(&mut p.request_menu) {
            if let Err(e) = self.command(events, Command::Menu(-1, -1)) {
                self.fail(events, e);
            }
        } else if mem::take(&mut p.cycle_shortcut) {
            let key = p.shortcut.next();
            if let Err(e) = self.handle_action(events, Action::Change(key)) {
                self.fail(events, e);
            }
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.park();
        self.tray = None;
        #[cfg(feature = "diagnostics")]
        if self.probe.is_some() && self.error.is_none() {
            self.error = tray::probe::released().err();
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        events.set_control_flow(ControlFlow::Wait);
        let Some(p) = self.preview.as_mut() else {
            return;
        };
        if events.exiting()
            || p.dismiss
            || p.window.is_minimized() == Some(true)
            || (p.scene.overlay && (!p.visible() || !tray::foreground(&p.window)))
        {
            self.park();
            return;
        }
        if !p.visible() {
            return;
        }
        if p.scene.overlay && p.sources.check_state.is_some_and(|t| Instant::now() >= t) {
            p.check_windows();
        }
        if p.sources.pending.is_some_and(|t| Instant::now() >= t) && p.scene.overlay {
            p.open_streams();
        }
        if p.sources.worker.is_some() && Instant::now() >= p.next_capture {
            p.poll_capture();
        }
        let mut deadline = p
            .sources
            .worker
            .as_ref()
            .map(|_| p.next_capture)
            .or(p.sources.pending);
        if let Some(next) = p.sources.check_state {
            deadline = Some(deadline.map_or(next, |t| t.min(next)));
        }
        if p.dirty {
            let draw_at = p.last_frame + FRAME;
            if Instant::now() >= draw_at {
                p.window.request_redraw();
            } else {
                deadline = Some(deadline.map_or(draw_at, |t| t.min(draw_at)));
            }
        }
        if let Some(next) = deadline {
            events.set_control_flow(ControlFlow::WaitUntil(next));
        }
    }
}

pub fn run() -> Result<(), String> {
    let events = EventLoop::<Command>::with_user_event()
        .build()
        .map_err(|e| e.to_string())?;
    let mut app = App {
        proxy: Some(events.create_proxy()),
        ..Default::default()
    };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(e) = app.error {
        #[cfg(not(feature = "diagnostics"))]
        if !std::env::args_os().any(|s| s == "--self-test") {
            tray::alert(&e);
        }
        return Err(e);
    }
    Ok(())
}
