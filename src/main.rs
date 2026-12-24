#![cfg_attr(not(feature = "diagnostics"), windows_subsystem = "windows")]
#![deny(unsafe_code, unsafe_op_in_unsafe_fn)]

mod app;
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
#[cfg(feature = "installed")]
mod settings;
#[allow(unsafe_code)]
mod tray;

use controls::{Appearance, Slider};
use glam::Vec2;
use render::Renderer;
use scene::Scene;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, NamedKey},
    platform::windows::WindowAttributesExtWindows,
    window::{CursorIcon, Fullscreen, Window, WindowLevel},
};

const FRAME: Duration = Duration::from_millis(16);
const SEARCH_DELAY: Duration = Duration::from_millis(125);
const CAPTURE_INTERVAL: Duration = Duration::from_nanos(33_333_334);
#[cfg(feature = "installed")]
const TITLE: &str = concat!("HoloDesk  ·  ", env!("CARGO_PKG_VERSION"));
#[cfg(not(feature = "installed"))]
const TITLE: &str = concat!("HoloDesk  ·  Portable ", env!("CARGO_PKG_VERSION"));

#[derive(Default)]
struct Sources {
    search: filter::Search,
    pending: Option<Instant>,
    targets: Vec<capture::Target>,
    excluded: Vec<capture::Target>,
    groups: Vec<Vec<usize>>,
    streaming: Vec<usize>,
    minimized: Vec<bool>,
    advance: Option<Instant>,
    check_state: Option<Instant>,
    worker: Option<capture::Worker>,
    frames: u64,
}

impl Sources {
    fn slots(&self) -> Vec<Option<capture::Target>> {
        if self.targets.len() <= scene::PANELS {
            capture::page(&self.targets, 0).to_vec()
        } else {
            self.targets.iter().copied().map(Some).collect()
        }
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
    dismiss: bool,
    settings: bool,
    request_menu: bool,
    cycle_shortcut: bool,
    shortcut: tray::Shortcut,
    #[cfg(feature = "diagnostics")]
    synthetic: bool,
}

impl Preview {
    fn open(events: &ActiveEventLoop) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_window_icon(tray::window_icon())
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
            dismiss: false,
            settings: false,
            request_menu: false,
            cycle_shortcut: false,
            shortcut: tray::Shortcut::Off,
            #[cfg(feature = "diagnostics")]
            synthetic: false,
        })
    }

    fn stop_capture(&mut self) {
        self.sources.pending = None;
        self.sources.worker = None;
        self.sources.groups.clear();
        self.sources.streaming.clear();
        self.sources.minimized.clear();
        self.sources.advance = None;
        self.sources.check_state = None;
        self.renderer.clear_live();
    }

    fn refresh(&mut self) {
        self.interaction.reset();
        self.stop_capture();
        #[cfg(feature = "diagnostics")]
        if self.synthetic {
            self.sources.search.entries.clear();
            self.sources.targets.clear();
            self.start_page(false);
            return;
        }
        self.sources.search.entries = capture::catalog(&self.sources.excluded);
        self.sources.targets = self.sources.search.results(&self.sources.excluded);
        self.start_page(false);
    }

    fn refilter(&mut self) {
        self.interaction.reset();
        let old = self.sources.slots();
        self.sources.targets = self.sources.search.results(&self.sources.excluded);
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

    fn next_panel(&mut self) {
        let n = self.scene.slots.len();
        for d in 1..=n {
            let i = (self.scene.selected + d) % n;
            if self.scene.slots[i] {
                self.scene.selected = i;
                break;
            }
        }
    }

    fn start_page(&mut self, defer: bool) {
        self.interaction.notice = None;
        let slots = self.sources.slots();
        let pointer = self.scene.pointer;
        self.scene = Scene::default();
        self.scene.pointer = pointer;
        self.scene.overlay = true;
        self.scene.slots = slots.iter().map(Option::is_some).collect();
        self.scene.marks = vec![0; slots.len()];
        if slots.len() > scene::PANELS {
            self.scene.selected = 0;
        }
        self.sources.minimized = slots
            .iter()
            .map(|t| t.is_some_and(|t| t.minimized()))
            .collect();
        if self.sources.targets.is_empty() {
            self.sources.check_state = None;
        } else {
            self.sources.check_state = Some(Instant::now() + Duration::from_millis(450));
            if defer {
                self.sources.pending = Some(Instant::now() + SEARCH_DELAY);
            } else {
                self.open_streams();
            }
        }
        self.sources.frames = 0;
        self.status();
        self.dirty = true;
    }

    fn open_streams(&mut self) {
        self.sources.pending = None;
        let mut eligible = Vec::new();
        for (i, t) in self.sources.slots().into_iter().enumerate() {
            let Some(t) = t else { continue };
            let minimized = self.sources.minimized[i];
            if let Some(entry) = self.sources.search.entries.iter().find(|e| e.target == t) {
                self.renderer.card(i, &entry.title, &entry.app, minimized);
            }
            if !minimized {
                eligible.push(i);
            }
        }
        // Collect a small still from each background group first. Only the
        // first three unminimized sources keep their streams open.
        self.sources.groups = eligible.chunks(scene::PANELS).map(|g| g.to_vec()).collect();
        self.start_group();
        self.dirty = true;
    }

    fn start_group(&mut self) {
        self.sources.worker = None;
        self.sources.advance = None;
        let slots = self.sources.slots();
        while let Some(group) = self.sources.groups.pop() {
            let targets = std::array::from_fn(|i| group.get(i).and_then(|&slot| slots[slot]));
            if let Some(worker) = capture::Worker::start(self.renderer.gpu, targets) {
                self.sources.streaming = group;
                self.sources.worker = Some(worker);
                if !self.sources.groups.is_empty() {
                    self.sources.advance = Some(Instant::now() + Duration::from_millis(600));
                }
                break;
            }
        }
        self.next_capture = Instant::now();
    }

    fn check_windows(&mut self) {
        let changed = self.sources.slots().iter().enumerate().any(|(i, t)| {
            t.is_some_and(|t| !t.listable() || t.minimized() != self.sources.minimized[i])
        });
        if changed {
            self.refresh();
        } else {
            self.sources.check_state = Some(Instant::now() + Duration::from_millis(450));
        }
    }

    fn status(&self) {
        if !self.scene.overlay {
            self.window.set_title(&format!(
                "{TITLE}   |   {}   ·   F11 Ventanas   ·   Esc Bandeja   ·   Ctrl+Q Salir",
                self.shortcut.label()
            ));
            return;
        }
        self.window.set_title(&format!(
            "HoloDesk  ·  {}  ·  Resultados {}  ·  Activas {}  ·  Minimizadas {}  ·  Cuadros {}  ·  F11 Volver",
            self.sources.search.profile.label(),
            self.sources.targets.len(),
            self.renderer.active_count(),
            self.sources.minimized.iter().filter(|m|**m).count(),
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
                self.renderer.upload(self.sources.streaming[i], frame);
                self.dirty = true;
            })
            .is_err()
        {
            self.sources.worker = None;
            self.start_group();
            self.dirty = true;
        } else if self.sources.advance.is_some_and(|end| {
            Instant::now() >= end
                || self
                    .sources
                    .streaming
                    .iter()
                    .all(|&i| self.renderer.available(i))
        }) {
            for &slot in &self.sources.streaming {
                self.renderer.freeze(slot);
            }
            self.start_group();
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
        self.settings = false;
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
            self.sources.search.profile = filter::Profile::All;
            self.interaction.reset();
            self.scene = Scene::default();
            self.sync_controls();
            self.status();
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
        if self.interaction.modifiers.alt_key() && key == Key::Named(NamedKey::F4) {
            events.exit();
            return;
        }
        if self.interaction.modifiers.alt_key() || self.interaction.modifiers.super_key() {
            return;
        }
        let typing = live && !ctrl;
        match key {
            Key::Named(NamedKey::Escape) if repeat => (),
            Key::Named(NamedKey::Escape) if self.settings => {
                self.settings = false;
                self.drag = None;
            }
            Key::Named(NamedKey::Enter) if self.settings => (),
            Key::Named(NamedKey::Escape) if live && !self.sources.search.query.is_empty() => {
                self.clear_query()
            }
            Key::Named(NamedKey::Escape) => self.dismiss = true,
            Key::Character("q" | "Q") if ctrl && !repeat => events.exit(),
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
            Key::Named(NamedKey::Tab) if live && !repeat => self.next_panel(),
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
                let (overlay, slots) = (self.scene.overlay, std::mem::take(&mut self.scene.slots));
                self.scene = Scene::default();
                self.scene.overlay = overlay;
                self.scene.marks = vec![0; slots.len()];
                if slots.len() > scene::PANELS {
                    self.scene.selected = 0;
                }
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
        self.scene.pointer = at(1542., 57.);
        self.click();
        if !self.settings {
            return Err("No se abrieron los ajustes".into());
        }
        self.scene.pointer = at(1190., 243.);
        self.click();
        self.scene.pointer = at(1560., 243.);
        self.drag_slider();
        self.drag = None;
        self.scene.pointer = at(1358., 308.);
        self.click();
        self.drag = None;
        self.scene.pointer = at(1250., 365.);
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
        self.scene.pointer = at(1450., 365.);
        self.click();
        self.scene.pointer = at(400., 400.);
        self.click();
        if self.settings || self.dismiss {
            return Err("No se cerraron los ajustes".into());
        }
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
        if !self.dismiss || self.scene.selected != 1 {
            return Err("Falló la prueba de centrado o salida".into());
        }
        #[cfg(feature = "diagnostics")]
        println!("Navegación, pérdida de foco, centrado, redimensionado y Esc verificados");
        events.exit();
        Ok(())
    }

    fn handle(&mut self, event: WindowEvent, events: &ActiveEventLoop) -> Result<(), String> {
        match event {
            WindowEvent::CloseRequested => self.dismiss = true,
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
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } if self.on(art::GEAR) => self.request_menu = true,
            WindowEvent::MouseWheel { delta, .. } if !self.settings => {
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
        !self.dismiss
            && !self.occluded
            && size.width > 0
            && size.height > 0
            && self.window.is_minimized() != Some(true)
    }
}

fn main() -> Result<(), String> {
    app::run()
}
