//! Exercise only two windows created by this invocation. Never enumerate
//! desktop windows or accept a handle from the command line.
use super::*;
use crate::{art, capture::Frame, Preview};
use glam::Vec2;
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event_loop::ActiveEventLoop,
    keyboard::{Key, ModifiersState, NamedKey},
};

fn fixture(events: &ActiveEventLoop, title: &str, x: i32, y: i32) -> Result<Window> {
    let w = events
        .create_window(
            Window::default_attributes()
                .with_title(title)
                .with_active(false)
                .with_position(PhysicalPosition::new(x, y))
                .with_inner_size(PhysicalSize::new(486, 315)),
        )
        .map_err(|_| "Error al crear prueba")?;
    w.set_visible(true);
    Ok(w)
}

fn same(snapshot: &Snapshot) -> Result<()> {
    let current = Snapshot::read(snapshot.target)?;
    if current.placement.showCmd != snapshot.placement.showCmd
        || !close(snapshot.outer, current.outer)
        || !close(
            snapshot.placement.rcNormalPosition,
            current.placement.rcNormalPosition,
        )
    {
        println!(
            "Antes {:?} {:?}. Después {:?} {:?}",
            snapshot.placement, snapshot.outer, current.placement, current.outer
        );
        return Err("La geometría no coincide con el inicio");
    }
    Ok(())
}

fn prepare(p: &mut Preview, a: Target, b: Target) {
    p.dismiss = false;
    p.scene.overlay = true;
    p.sources.targets = vec![a, b];
    p.scene.slots = vec![true, true, false];
    let pixel = Frame {
        width: 1,
        height: 1,
        pixels: vec![0, 128, 255, 255],
        changed: true,
    };
    p.renderer.upload(1, &pixel);
    p.renderer.upload(0, &pixel);
    p.scene.pointer = Some(Vec2::ZERO);
}

pub(crate) fn verify(p: &mut Preview, events: &ActiveEventLoop) -> Result<()> {
    let area = work_area(&p.window)?;
    let wa = fixture(
        events,
        "HoloDesk · Ventana de prueba A",
        area.left + 100,
        area.top + 90,
    )?;
    let wb = fixture(
        events,
        "HoloDesk · Ventana de prueba B",
        area.left + 265,
        area.top + 180,
    )?;
    let a = Target::fixture(&wa).ok_or(MISSING)?;
    let b = Target::fixture(&wb).ok_or(MISSING)?;
    let original_a = Snapshot::read(a)?;
    let original_b = Snapshot::read(b)?;
    prepare(p, a, b);
    p.sources.search.entries = vec![
        crate::filter::Entry::new(a, "Proyecto", "Code.exe"),
        crate::filter::Entry::new(b, "Exploración XR", "firefox.exe"),
    ];
    p.toggle_mark(1);
    p.key(Key::Character("x"), false, events);
    p.key(Key::Character("r"), false, events);
    if p.sources.targets != [b]
        || !p.interaction.marks.is_empty()
        || p.renderer.active_count() != 0
        || p.sources.pending.is_none()
        || !p.sources.excluded.is_empty()
    {
        return Err("Filtro, marcas o sesiones incorrectas");
    }
    p.key(Key::Named(NamedKey::Enter), false, events);
    p.key(Key::Character("ñ"), false, events);
    if !p.sources.targets.is_empty()
        || p.scene.slots.iter().any(|s| *s)
        || p.sources.pending.is_some()
    {
        return Err("Quedaron resultados o capturas");
    }
    p.key(Key::Named(NamedKey::Backspace), false, events);
    if p.sources.targets != [b] {
        return Err("Retroceso incorrecto");
    }
    p.key(Key::Named(NamedKey::Escape), false, events);
    if p.sources.targets != [a, b] || !p.scene.overlay {
        return Err("Esc no limpió la consulta");
    }
    p.key(Key::Named(NamedKey::F2), false, events);
    p.key(Key::Named(NamedKey::F2), false, events);
    if p.sources.targets != [b] {
        return Err("Perfil incorrecto");
    }
    p.key(Key::Character("fire"), false, events);
    p.sync_controls();
    p.overlay(false);
    if p.sources.pending.is_some()
        || !p.sources.search.entries.is_empty()
        || !p.sources.search.query.is_empty()
        || p.interaction.history.len() != 0
    {
        return Err("Sesión pendiente después de salir");
    }
    p.sources.search.profile = Default::default();
    same(&original_a)?;
    same(&original_b)?;
    println!("Búsqueda, filtros, cancelación, marcas y Enter sin captura verificados.");
    prepare(p, a, b);
    p.interaction.modifiers = ModifiersState::CONTROL;
    p.click();
    p.key(Key::Named(NamedKey::Enter), false, events);
    if p.interaction.history.len() != 0 || !p.scene.overlay {
        return Err("Confirmación incompleta");
    }
    p.key(Key::Named(NamedKey::Escape), false, events);
    if !p.dismiss {
        return Err("Esc no solicitó volver a la bandeja");
    }
    p.overlay(false);
    same(&original_a)?;
    same(&original_b)?;
    println!("Selección incompleta y cancelación sin movimientos verificadas.");

    prepare(p, a, b);
    p.interaction.modifiers = ModifiersState::empty();
    p.click();
    let maximized = Snapshot::read(a)?;
    if maximized.placement.showCmd != SW_SHOWMAXIMIZED.0 as u32 || p.interaction.history.len() != 1
    {
        return Err(p
            .interaction
            .notice
            .unwrap_or("No se maximizó la ventana A"));
    }
    println!("Maximización por clic verificada.");
    prepare(p, a, b);
    p.interaction.modifiers = ModifiersState::CONTROL;
    p.click();
    p.scene.pointer = Some(Vec2::new(-0.7, 0.));
    p.click();
    p.sync_controls();
    if p.scene.marks != [2, 1, 0] {
        return Err("Orden de selección incorrecto");
    }
    p.interaction.modifiers = ModifiersState::empty();
    p.key(Key::Named(NamedKey::Enter), false, events);
    let halves = split(area)?;
    let actual = [visible(a.hwnd())?, visible(b.hwnd())?];
    println!("Objetivo {halves:?}, resultado {actual:?}");
    if !close(actual[0], halves[0])
        || !close(actual[1], halves[1])
        || p.interaction.history.len() != 2
    {
        return Err(p.interaction.notice.unwrap_or("Falló el reparto"));
    }
    p.interaction.modifiers = ModifiersState::CONTROL;
    p.key(Key::Character("z"), false, events);
    same(&maximized)?;
    same(&original_b)?;
    p.settings = true;
    let [x, y, width, height] = art::UNDO;
    let scale = crate::scene::Scene::hud_scale(p.renderer.aspect());
    p.scene.pointer =
        Some(Vec2::new((x + width / 2.) / 800. - 1., 1. - (y + height / 2.) / 450.) / scale);
    p.click();
    if p.interaction.history.len() != 0 {
        return Err("Falló el botón Deshacer");
    }
    same(&original_a)?;
    same(&original_b)?;
    println!("Deshacer con Ctrl+Z y con el botón restauró tamaño, posición y estado.");
    // Only exercise our disposable windows. A minimized target must never
    // become a WGC source and may only be restored on explicit selection.
    unsafe {
        let _ = ShowWindow(a.hwnd(), SW_MINIMIZE);
        let _ = DwmFlush();
    }
    if !a.minimized() || !a.manageable() || a.allowed() {
        return Err("Estado minimizado incorrecto");
    }
    prepare(p, a, b);
    p.sources.minimized = vec![false, true, false];
    p.renderer.clear_live();
    p.interaction.modifiers = ModifiersState::empty();
    p.click();
    if !unsafe { IsZoomed(a.hwnd()) }.as_bool() {
        return Err("No se maximizó la minimizada");
    }
    p.interaction.history.undo()?;
    if !a.minimized() {
        return Err("Deshacer no recuperó el estado minimizado");
    }
    p.interaction.history.apply(Request::Split(a, b), area)?;
    if !close(visible(a.hwnd())?, halves[0]) {
        return Err("La minimizada no ocupó su mitad");
    }
    p.interaction.history.undo()?;
    if !a.minimized() {
        return Err("Deshacer reparto no minimizó");
    }
    original_a.restore()?;
    same(&original_b)?;
    println!("Minimizada sin captura, maximización, reparto y deshacer verificados.");
    let failure = p
        .interaction
        .history
        .transaction(vec![original_a, original_b], |i, target| {
            if i == 0 {
                tile(target, halves[0])
            } else {
                Err("segundo fallo de prueba")
            }
        });
    if failure != Err("segundo fallo de prueba") || p.interaction.history.len() != 0 {
        return Err("Fallo parcial no recuperado");
    }
    same(&original_a)?;
    same(&original_b)?;
    println!("Reversión tras fallo simulado de la segunda ventana verificada.");
    p.interaction.history.apply(Request::Split(a, b), area)?;
    drop(wb);
    // winit posts destruction to the creating thread. Pump only the test
    // window's queued messages and prove the HWND is gone before trying undo.
    for _ in 0..64 {
        if !b.still_exists() {
            break;
        }
        let mut msg = MSG::default();
        // SAFETY: this HWND was created by this test on the current thread.
        unsafe {
            if !PeekMessageW(&mut msg, b.hwnd(), 0, 0, PM_REMOVE).as_bool() {
                break;
            }
            if msg.hwnd == b.hwnd() {
                DispatchMessageW(&msg);
            }
        }
    }
    if b.still_exists() {
        return Err("El HWND de prueba todavía existe");
    }
    if p.interaction.history.undo().is_ok() || p.interaction.history.len() != 0 {
        return Err("No se detectó el cierre parcial");
    }
    same(&original_a)?;
    if p.interaction
        .history
        .apply(Request::Split(a, b), area)
        .is_ok()
    {
        return Err("Se aceptó una selección obsoleta");
    }
    same(&original_a)?;
    println!("Restauración de la ventana superviviente verificada.");
    Ok(())
}
