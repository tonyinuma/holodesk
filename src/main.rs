#![cfg_attr(not(feature = "diagnostics"), windows_subsystem = "windows")]
#![deny(unsafe_code, unsafe_op_in_unsafe_fn)]

mod art;
mod capture;
mod controls;
mod filter;
mod interaction;
#[allow(unsafe_code)]
mod layout;
#[cfg(feature = "diagnostics")]
mod probe;
mod render;
mod scene;

use controls::{Appearance, Slider};
use glam::Vec2;
use render::Renderer;
use scene::Scene;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    platform::windows::WindowAttributesExtWindows,
    window::{CursorIcon, Fullscreen, Window, WindowId, WindowLevel},
};

const FRAME: Duration = Duration::from_millis(16);
const SEARCH_DELAY: Duration = Duration::from_millis(125);
const CAPTURE_INTERVAL: Duration = Duration::from_nanos(33_333_334);
const TITLE: &str =
    "HoloDesk  ·  Portable 0.4   |   F11 Ventanas y búsqueda   ·   Ctrl+Z Deshacer   ·   Esc Salir";

#[derive(Default)]
struct Sources {
    search: filter::Search,
    pending: Option<Instant>,
    targets: Vec<capture::Target>,
    excluded: Vec<capture::Target>,
    page: usize,
    worker: Option<capture::Worker>,
    frames: u64,
}

impl Sources {
    fn pages(&self) -> usize {
        self.targets.len().div_ceil(scene::PANELS).max(1)
    }
    fn slots(&self) -> capture::Page {
        capture::page(&self.targets, self.page)
    }
}

struct Preview {
    window: Arc<Window>,
    renderer: Renderer,
    scene: Scene,
    last_frame: Instant,
    dirty: bool,
    occluded: bool,
    sources: Sources,
    interaction: interaction::Interaction,
    appearance: Appearance,
    drag: Option<Slider>,
    next_capture: Instant,
}

impl Preview {
    fn open(events: &ActiveEventLoop) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(LogicalSize::new(1120, 630))
            .with_min_inner_size(LogicalSize::new(640, 360))
            .with_visible(false)
            .with_active(
                !cfg!(feature = "diagnostics")
                    || !std::env::args_os().any(|s| s == "--test-motion"),
            )
            .with_transparent(true)
            .with_no_redirection_bitmap(true);
        let window = Arc::new(
            events
                .create_window(attributes)
                .map_err(|e| e.to_string())?,
        );
        let renderer = pollster::block_on(Renderer::new(window.clone()))?;
        let scene = Scene::default();
        renderer.draw(&scene, &window)?;
        Ok(Self {
            window,
            renderer,
            scene,
            last_frame: Instant::now(),
            dirty: true,
            occluded: false,
            sources: Sources::default(),
            interaction: interaction::Interaction::default(),
            appearance: Appearance::default(),
            drag: None,
            next_capture: Instant::now(),
        })
    }

    fn stop_capture(&mut self) {
        self.sources.pending = None;
        self.sources.worker = None;
        self.renderer.clear_live();
    }

    fn refresh(&mut self) {
        self.interaction.reset();
        self.stop_capture();
        self.sources.search.entries = capture::catalog(&self.sources.excluded);
        self.sources.targets = self.sources.search.results(&self.sources.excluded);
        self.sources.page = 0;
        self.start_page(false);
    }

    fn refilter(&mut self) {
        self.interaction.reset();
        let old = self.sources.slots();
        self.sources.targets = self.sources.search.results(&self.sources.excluded);
        self.sources.page = 0;
        if old != self.sources.slots() {
            self.stop_capture();
            self.start_page(true);
        } else {
            if self.sources.pending.is_some() {
                self.sources.pending = Some(Instant::now() + SEARCH_DELAY);
            }
            self.status();
        }
    }

    fn clear_query(&mut self) {
        if !self.sources.search.query.is_empty() {
            self.sources.search.query = String::new();
            self.refilter();
        }
    }

    fn next_profile(&mut self) {
        self.sources.search.profile = self.sources.search.profile.next();
        self.refilter();
    }

    fn next_page(&mut self) {
        if self.sources.pages() > 1 {
            self.stop_capture();
            self.sources.page = (self.sources.page + 1) % self.sources.pages();
            self.start_page(false);
        }
    }

    fn start_page(&mut self, defer: bool) {
        self.interaction.notice = None;
        let slots = self.sources.slots();
        let pointer = self.scene.pointer;
        self.scene = Scene::default();
        self.scene.pointer = pointer;
        self.scene.overlay = true;
        self.scene.slots = slots.map(|s| s.is_some());
        if defer && !self.sources.targets.is_empty() {
            self.sources.pending = Some(Instant::now() + SEARCH_DELAY);
        } else {
            self.open_streams();
        }
        self.sources.frames = 0;
        self.status();
        self.dirty = true;
    }

    fn open_streams(&mut self) {
        self.sources.pending = None;
        self.sources.worker = capture::Worker::start(self.renderer.gpu, self.sources.slots());
        self.next_capture = Instant::now();
    }

    fn status(&self) {
        self.window.set_title(&format!(
            "HoloDesk  ·  {}  ·  Resultados {}  ·  Activas {}  ·  Grupo {}/{}  ·  Cuadros {}  ·  F11 Volver",
            self.sources.search.profile.label(),
            self.sources.targets.len(),
            self.renderer.active_count(),
            self.sources.page + 1,
            self.sources.pages(),
            self.sources.frames
        ));
    }

    fn poll_capture(&mut self) {
        let Some(worker) = self.sources.worker.as_ref() else {
            return;
        };
        let count = self.renderer.active_count();
        let previous = self.sources.frames;
        if worker
            .poll(|i, frame| {
                if !frame.pixels.is_empty() {
                    self.sources.frames += 1;
                }
                self.renderer.upload(i, frame);
                self.dirty = true;
            })
            .is_err()
        {
            self.stop_capture();
            self.dirty = true;
        }
        if self.renderer.active_count() != count || self.sources.frames / 30 != previous / 30 {
            self.status();
        }
        self.next_capture = Instant::now() + CAPTURE_INTERVAL;
    }

    fn overlay(&mut self, enabled: bool) {
        if enabled == self.scene.overlay {
            return;
        }
        self.scene.overlay = enabled;
        self.drag = None;
        self.scene.pointer = None;
        if enabled {
            self.refresh();
            self.window
                .set_fullscreen(Some(Fullscreen::Borderless(self.window.current_monitor())));
            self.window.set_window_level(WindowLevel::AlwaysOnTop);
        } else {
            self.stop_capture();
            self.sources.search.entries.clear();
            self.sources.search.query = String::new();
            self.sources.targets.clear();
            self.sources.page = 0;
            self.interaction.reset();
            self.scene = Scene::default();
            self.sync_controls();
            self.window.set_title(TITLE);
            self.window.set_window_level(WindowLevel::Normal);
            self.window.set_fullscreen(None);
        }
        self.dirty = true;
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.renderer.resize(size);
        self.drag = None;
        self.scene.pointer = None;
    }

    fn key(&mut self, key: Key<&str>, repeat: bool, events: &ActiveEventLoop) {
        let ctrl = self.interaction.modifiers.control_key();
        let live = self.scene.overlay;
        if self.interaction.modifiers.alt_key() || self.interaction.modifiers.super_key() {
            return;
        }
        let typing = live && !ctrl;
        match key {
            Key::Named(NamedKey::Escape) if repeat => (),
            Key::Named(NamedKey::Escape) if live && !self.sources.search.query.is_empty() => {
                self.clear_query()
            }
            Key::Named(NamedKey::Escape) if self.scene.overlay => self.overlay(false),
            Key::Named(NamedKey::Escape) => events.exit(),
            Key::Character("z" | "Z")
                if ctrl && !repeat && !self.interaction.modifiers.shift_key() =>
            {
                self.undo()
            }
            Key::Named(NamedKey::Enter) if self.scene.overlay && !repeat => {
                self.confirm(self.scene.selected)
            }
            Key::Named(NamedKey::Space) if self.scene.overlay && ctrl && !repeat => {
                self.toggle_mark(self.scene.selected)
            }
            Key::Named(NamedKey::F11) if !repeat => self.overlay(!self.scene.overlay),
            Key::Named(NamedKey::F5) if self.scene.overlay && !repeat => self.refresh(),
            Key::Named(NamedKey::Tab) if live && !repeat => self.next_page(),
            Key::Named(NamedKey::F2) if live && !repeat => self.next_profile(),
            Key::Named(NamedKey::F3) if !repeat => self.appearance.glass = !self.appearance.glass,
            Key::Named(NamedKey::F4) => self.appearance = Appearance::default(),
            Key::Named(NamedKey::ArrowLeft) if ctrl => {
                Slider::Opacity.step(&mut self.appearance, -5)
            }
            Key::Named(NamedKey::ArrowRight) if ctrl => {
                Slider::Opacity.step(&mut self.appearance, 5)
            }
            Key::Named(NamedKey::ArrowDown) if ctrl => {
                Slider::Sharpness.step(&mut self.appearance, -5)
            }
            Key::Named(NamedKey::ArrowUp) if ctrl => {
                Slider::Sharpness.step(&mut self.appearance, 5)
            }
            Key::Named(NamedKey::Backspace) if live && ctrl => self.clear_query(),
            Key::Named(NamedKey::Backspace) if typing => {
                if self.sources.search.query.pop().is_some() {
                    self.refilter();
                }
            }
            Key::Named(NamedKey::Space) if typing => {
                if self.sources.search.append(" ") {
                    self.refilter();
                }
            }
            Key::Character(input) if typing => {
                if self.sources.search.append(input) {
                    self.refilter();
                }
            }
            Key::Named(NamedKey::F8) if live && !repeat => {
                if let Some(t) = self.sources.slots()[self.scene.selected] {
                    if self.sources.pending.is_some() {
                        return;
                    }
                    self.sources.excluded.push(t);
                    self.sources.search.entries.retain(|item| item.target != t);
                    self.refilter();
                }
            }
            Key::Named(NamedKey::ArrowLeft) => self.scene.step(-1),
            Key::Named(NamedKey::ArrowRight) => self.scene.step(1),
            Key::Named(NamedKey::ArrowUp) => self.scene.zoom_by(1.),
            Key::Named(NamedKey::ArrowDown) => self.scene.zoom_by(-1.),
            Key::Named(NamedKey::Home) | Key::Character("r" | "R") if !ctrl => {
                let (overlay, slots) = (self.scene.overlay, self.scene.slots);
                self.scene = Scene::default();
                self.scene.overlay = overlay;
                self.scene.slots = slots;
            }
            _ => {}
        }
    }

    /// Exercise the same handlers as the interactive preview without taking focus
    /// or switching a real monitor to fullscreen.
    fn self_test(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        #[cfg(feature = "diagnostics")]
        self.renderer.verify()?;
        let scale = Scene::hud_scale(self.renderer.aspect());
        let at = |x: f32, y: f32| Some(Vec2::new(x / 800. - 1., 1. - y / 450.) / scale);
        self.scene.pointer = at(150., 785.);
        self.click();
        self.scene.pointer = at(520., 785.);
        self.drag_slider();
        self.drag = None;
        self.scene.pointer = at(741., 785.);
        self.click();
        self.drag = None;
        self.scene.pointer = at(1040., 774.);
        self.click();
        self.sync_controls();
        if self.appearance.uniform() != [1., 0.5, 1., 1.] {
            return Err("Error al ajustar la apariencia con el ratón".into());
        }
        self.key(Key::Named(NamedKey::F4), false, events);
        self.interaction.modifiers = winit::keyboard::ModifiersState::CONTROL;
        self.key(Key::Named(NamedKey::ArrowLeft), false, events);
        self.key(Key::Named(NamedKey::ArrowUp), false, events);
        self.interaction.modifiers = Default::default();
        self.key(Key::Named(NamedKey::F3), false, events);
        if self.appearance.uniform() != [0.8, 0.4, 1., 1.] || self.scene.selected != 1 {
            return Err("Error en los atajos de apariencia".into());
        }
        self.scene.pointer = at(1360., 774.);
        self.click();
        self.scene.pointer = None;
        self.sync_controls();
        if self.appearance != Appearance::default() {
            return Err("No se restablecieron los ajustes".into());
        }
        #[cfg(feature = "diagnostics")]
        println!("Deslizadores, arrastre, cristal, atajos y restablecimiento verificados");
        self.scene.overlay = true;
        self.key(Key::Named(NamedKey::ArrowRight), false, events);
        if self.scene.selected != 2 {
            return Err("Falló la navegación".into());
        }
        self.scene.tick(1.0);
        self.renderer.draw(&self.scene, &self.window)?;
        self.handle(WindowEvent::Focused(false), events)?;
        if self.scene.overlay || self.sources.worker.is_some() || self.renderer.active_count() != 0
        {
            return Err("No se restauró la vista tras perder el foco".into());
        }
        self.key(Key::Character("r"), false, events);
        self.resize(PhysicalSize::new(960, 540));
        self.renderer.draw(&self.scene, &self.window)?;
        self.key(Key::Named(NamedKey::Escape), false, events);
        if !events.exiting() || self.scene.selected != 1 {
            return Err("Falló la prueba de centrado o salida".into());
        }
        #[cfg(feature = "diagnostics")]
        println!("Navegación, pérdida de foco, centrado, redimensionado y Esc verificados");
        Ok(())
    }

    fn handle(&mut self, event: WindowEvent, events: &ActiveEventLoop) -> Result<(), String> {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(false) => {
                self.drag = None;
                self.interaction.modifiers = Default::default();
                self.overlay(false);
                self.scene.pointer = None;
            }
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                if hidden {
                    self.overlay(false);
                }
            }
            WindowEvent::Resized(size) => {
                if size.width == 0 || size.height == 0 {
                    self.overlay(false);
                }
                self.resize(size);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed() && self.window.has_focus() => {
                self.key(event.logical_key.as_ref(), event.repeat, events);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.interaction.modifiers = modifiers.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let size = self.window.inner_size();
                self.scene.pointer = Some(Vec2::new(
                    2. * position.x as f32 / size.width.max(1) as f32 - 1.,
                    1. - 2. * position.y as f32 / size.height.max(1) as f32,
                ));
                self.drag_slider();
            }
            WindowEvent::CursorLeft { .. } => {
                self.scene.pointer = None;
                self.drag = None;
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.drag = None;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.click();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.scene.zoom_by(match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 80.,
                });
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                self.dirty = self
                    .scene
                    .tick((now - self.last_frame).as_secs_f32().min(0.05));
                self.last_frame = now;
                let cursor = if self.actionable() {
                    CursorIcon::Pointer
                } else {
                    CursorIcon::Default
                };
                self.window.set_cursor(cursor);
                if self.visible() {
                    self.sync_controls();
                    self.renderer.draw(&self.scene, &self.window)?;
                }
                return Ok(());
            }
            _ => return Ok(()),
        }
        self.dirty = true;
        Ok(())
    }

    fn visible(&self) -> bool {
        let size = self.window.inner_size();
        !self.occluded
            && size.width > 0
            && size.height > 0
            && self.window.is_minimized() != Some(true)
    }
}

#[derive(Default)]
struct App {
    preview: Option<Preview>,
    error: Option<String>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.preview.is_some() {
            return;
        }
        match Preview::open(events) {
            Ok(mut preview) => {
                #[cfg(feature = "diagnostics")]
                if std::env::args_os().any(|a| a == "--test-layout") {
                    self.error = layout::verify(&mut preview, events)
                        .err()
                        .map(str::to_owned);
                    events.exit();
                    return;
                }
                #[cfg(feature = "diagnostics")]
                if std::env::args_os().any(|a| a == "--test-motion") {
                    self.error = probe::run(&mut preview, events).err();
                    events.exit();
                    return;
                }
                if std::env::args_os().any(|a| a == "--self-test") {
                    self.error = preview.self_test(events).err();
                    events.exit();
                    return;
                }
                preview.window.set_visible(true);
                self.preview = Some(preview);
            }
            Err(e) => {
                self.error = Some(e);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(preview) = self.preview.as_mut() {
            if let Err(e) = preview.handle(event, events) {
                preview.window.set_visible(false);
                self.error = Some(e);
                events.exit();
            }
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(p) = self.preview.as_mut() {
            p.stop_capture();
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        events.set_control_flow(ControlFlow::Wait);
        let Some(p) = self.preview.as_mut() else {
            return;
        };
        if !p.visible() || events.exiting() {
            if p.scene.overlay {
                p.overlay(false);
            }
            return;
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

fn main() -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = App::default();
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
