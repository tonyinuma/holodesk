//! Test WGC with our own animated scene. Never enumerate other windows or save pixels.
use super::{capture, Preview, CAPTURE_INTERVAL};
use std::time::{Duration, Instant};
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

pub(super) fn run(p: &mut Preview, events: &ActiveEventLoop) -> Result<(), String> {
    p.window.set_title("HoloDesk · Prueba de movimiento");
    p.window.set_visible(true);
    let target = capture::Target::fixture(&p.window).ok_or("Ventana de prueba inválida")?;
    p.sources.worker = capture::Worker::start(p.renderer.gpu, [None, Some(target), None]);
    let mut received = 0;
    let mut changes = 0;
    let mut previous = Vec::new();
    let start = Instant::now();
    for step in 0..66 {
        let tick = Instant::now();
        p.scene.selected = (step / 12) % 3;
        p.scene.tick(CAPTURE_INTERVAL.as_secs_f32());
        p.renderer.draw(&p.scene, &p.window)?;
        p.sources
            .worker
            .as_ref()
            .ok_or("Error al iniciar captura")?
            .poll(|slot, frame| {
                if frame.pixels.is_empty() {
                    return;
                }
                let samples: Vec<_> = frame.pixels.iter().step_by(997).copied().collect();
                if received > 0 && previous != samples {
                    changes += 1;
                }
                previous = samples;
                p.renderer.upload(slot, frame);
                received += 1;
            })
            .map_err(|_| "Se cerró la captura")?;
        std::thread::sleep(CAPTURE_INTERVAL.saturating_sub(tick.elapsed()));
    }
    println!(
        "{received} fotogramas, {changes} cambios, {:.2} s",
        start.elapsed().as_secs_f32()
    );
    p.scene.overlay = true;
    p.handle(WindowEvent::Focused(false), events)?;
    if p.sources.worker.is_some() || p.renderer.active_count() != 0 || p.scene.overlay {
        return Err("La sesión o la textura sigue activa".into());
    }
    if received < 4 || changes < 2 || start.elapsed() > Duration::from_secs(10) {
        return Err("La fuente animada no se actualizó correctamente".into());
    }
    println!("Captura en movimiento y liberación por pérdida de foco verificadas");
    Ok(())
}
