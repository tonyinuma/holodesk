//! Exercise only this process's sink. No simulated keyboard input, desktop
//! enumeration, or capture. Synthetic mode is set before opening any view.
use super::*;
use crate::Preview;

pub struct Probe(u8);

fn post(tray: &Tray, message: u32, wp: usize, lp: isize) -> Result<(), String> {
    // SAFETY: only integer notifications to this probe's own message sink.
    unsafe { PostMessageW(tray.hwnd, message, WPARAM(wp), LPARAM(lp)) }.map_err(|e| e.to_string())
}

fn post_key(tray: &Tray) -> Result<(), String> {
    let (key, _, _) = tray.shortcut().binding().ok_or("Falta el atajo")?;
    post(tray, WM_HOTKEY, key as usize, 0)
}

impl Probe {
    pub fn start(tray: &mut Tray) -> Result<Self, String> {
        if tray.shortcut() != Shortcut::Space {
            return Err("El atajo principal no está disponible".into());
        }
        let _menu = Menu::new(tray.shortcut(), 0).map_err(|e| e.to_string())?;
        if !tray.notify(NIM_MODIFY) {
            return Err("Falta el icono".into());
        }
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: tray.hwnd,
            uID: ICON_ID,
            ..Default::default()
        };
        // SAFETY: valid identification of our own registered icon.
        println!(
            "Icono localizado por Explorer: {}",
            unsafe { Shell_NotifyIconGetRect(&id) }.is_ok()
        );
        if !tray.notify(NIM_DELETE) {
            return Err("No se pudo retirar el icono".into());
        }
        tray.restore_icon()?;
        let (_, mods, key) = Shortcut::F10.binding().unwrap();
        if register(tray.hwnd, 219, mods, key) {
            let conflict = !tray.change(Shortcut::F10) && tray.shortcut() == Shortcut::Space;
            // SAFETY: clean up the registration reserved by this test.
            unsafe { UnregisterHotKey(tray.hwnd, 219) }.map_err(|e| e.to_string())?;
            if !conflict {
                return Err("Conflicto de atajos sin resolver".into());
            }
            if !tray.change(Shortcut::F10) || tray.shortcut() != Shortcut::F10 {
                return Err("No se pudo cambiar al atajo disponible".into());
            }
            let _changed_menu = Menu::new(tray.shortcut(), 0).map_err(|e| e.to_string())?;
        }
        if !tray.change(Shortcut::Off) || !tray.change(Shortcut::Space) {
            return Err("No se pudo liberar y recuperar el atajo".into());
        }
        println!("Menú, recuperación del icono y registro de atajos verificados");
        post_key(tray)?;
        Ok(Self(0))
    }

    pub fn step(
        &mut self,
        cmd: Command,
        tray: &Tray,
        p: Option<&mut Preview>,
        exiting: bool,
    ) -> Result<(), String> {
        match (self.0, cmd, p) {
            (0, Command::Key(_), Some(view)) if view.synthetic => {
                if view.sources.worker.is_some() || view.renderer.active_count() != 0 {
                    return Err("Captura inesperada".into());
                }
                view.appearance.opacity = 60;
                view.sources.search.query = "prueba".into();
                view.sources.search.profile = crate::filter::Profile::Work;
                if view.scene.overlay {
                    post_key(tray)?;
                } else {
                    // A posted test message has no foreground privilege. Verify
                    // the safe fallback, then close just our diagnostic preview.
                    if view.interaction.notice.is_none() || view.window.is_visible() != Some(true) {
                        return Err("No se abrió la demostración segura".into());
                    }
                    println!("Foco denegado, demostración visible sin captura");
                    let hwnd = handle(&view.window).ok_or("Falta la ventana de prueba")?;
                    // SAFETY: only this process's temporary synthetic window.
                    unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) }
                        .map_err(|e| e.to_string())?;
                    post(tray, NOTIFY, 0, ((ICON_ID << 16) | NIN_SELECT) as isize)?;
                    self.0 += 1;
                }
            }
            (1, Command::Key(_), None) => {
                post(tray, NOTIFY, 0, ((ICON_ID << 16) | NIN_SELECT) as isize)?;
            }
            (2, Command::Toggle, Some(view)) if view.synthetic => {
                if view.appearance.opacity != 60
                    || !view.sources.search.query.is_empty()
                    || view.sources.search.profile != crate::filter::Profile::All
                {
                    return Err("La sesión no se restauró de forma segura".into());
                }
                post(tray, WM_HOTKEY, EXIT_ID as usize, 0)?;
            }
            (3, Command::Quit, _) if exiting => {
                println!("Mensajes de bandeja, sesión y salida de emergencia verificados");
            }
            _ => {
                return Err(format!(
                    "Secuencia de bandeja inesperada en paso {} con {cmd:?}",
                    self.0
                ))
            }
        }
        self.0 += 1;
        Ok(())
    }
}

pub fn released() -> Result<(), String> {
    for (id, mods, key) in [
        Shortcut::Space.binding().unwrap(),
        (EXIT_ID, MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_F11),
    ] {
        if !register(HWND::default(), id, mods, key) {
            return Err("El atajo no se liberó al salir".into());
        }
        // SAFETY: registration on this same thread, without a window.
        unsafe { UnregisterHotKey(None, id) }.map_err(|e| e.to_string())?;
    }
    println!("Ambos atajos se liberaron al salir");
    Ok(())
}
