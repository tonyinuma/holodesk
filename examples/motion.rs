#![windows_subsystem = "windows"]
//! Standalone, short-lived WGC input for the production portable. No capture.
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

struct Pattern {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    start: Instant,
}

impl Pattern {
    async fn new(events: &ActiveEventLoop) -> Self {
        let window = Arc::new(
            events
                .create_window(
                    Window::default_attributes()
                        .with_inner_size(LogicalSize::new(480, 280))
                        .with_active(false)
                        .with_title("Prueba de movimiento · Se cierra en 30 s"),
                )
                .unwrap(),
        );
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        });
        let surface = instance.create_surface(window.clone()).unwrap();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .unwrap();
        let (device, queue) = adapter.request_device(&Default::default()).await.unwrap();
        let size = window.inner_size();
        let config = surface
            .get_default_config(&adapter, size.width, size.height)
            .unwrap();
        surface.configure(&device, &config);
        Self {
            window,
            surface,
            device,
            queue,
            start: Instant::now(),
        }
    }

    fn draw(&self) {
        let t = self.start.elapsed().as_secs_f64() * 2.;
        let frame = self.surface.get_current_texture().unwrap();
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let color = wgpu::Color {
            r: 0.38 + 0.3 * t.cos(),
            g: 0.55 + 0.25 * t.sin(),
            b: 0.75,
            a: 1.,
        };
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        self.queue.submit([encoder.finish()]);
        frame.present();
    }
}

#[derive(Default)]
struct App(Option<Pattern>);

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        self.0 = Some(pollster::block_on(Pattern::new(events)));
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            events.exit();
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(p) = &self.0 else { return };
        if p.start.elapsed() >= Duration::from_secs(30) {
            events.exit();
            return;
        }
        if p.window.is_minimized() != Some(true) {
            p.draw();
        }
        events.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(40),
        ));
    }
}

fn main() {
    EventLoop::new()
        .unwrap()
        .run_app(&mut App::default())
        .unwrap();
}
