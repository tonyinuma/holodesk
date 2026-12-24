//! Narrow Win32 boundary for the notification area. The message sink owns no
//! GPU state and never reads keyboard input outside registered combinations.
use std::{cell::RefCell, mem::size_of};
use windows::{
    core::{w, Owned, PCWSTR},
    Win32::{
        Foundation::{
            GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
            WPARAM,
        },
        System::Threading::CreateMutexW,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
use winit::{
    event_loop::{ActiveEventLoop, EventLoopProxy},
    platform::windows::WindowAttributesExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Icon, Window},
};

const ICON_ID: u32 = 5;
const NOTIFY: u32 = WM_APP + 121;
const SHOW_DEMO: u32 = WM_APP + 122;
const EXIT_ID: i32 = 110;
const EXIT_LABEL: &str = "Ctrl+Alt+Mayús+F11";
#[cfg(not(feature = "installed"))]
const SINK_CLASS: &str = "HoloDesk.Portable.Tray.v5";
#[cfg(feature = "installed")]
const SINK_CLASS: &str = "HoloDesk.Installed.Tray";
const SUBCLASS_ID: usize = 0x4844;

#[cfg(feature = "diagnostics")]
#[path = "tray_probe.rs"]
pub mod probe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "installed", derive(serde::Serialize, serde::Deserialize))]
pub enum Shortcut {
    Space,
    ShiftSpace,
    F10,
    Off,
}

impl Shortcut {
    const OPTIONS: [Self; 4] = [Self::Space, Self::ShiftSpace, Self::F10, Self::Off];

    pub fn next(self) -> Self {
        match self {
            Self::Space => Self::ShiftSpace,
            Self::ShiftSpace => Self::F10,
            Self::F10 => Self::Off,
            Self::Off => Self::Space,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Space => "Ctrl+Alt+Espacio",
            Self::ShiftSpace => "Ctrl+Mayús+Espacio",
            Self::F10 => "Ctrl+Alt+F10",
            Self::Off => "Sin atajo",
        }
    }

    fn binding(self) -> Option<(i32, HOT_KEY_MODIFIERS, VIRTUAL_KEY)> {
        match self {
            Self::Space => Some((101, MOD_CONTROL | MOD_ALT, VK_SPACE)),
            Self::ShiftSpace => Some((102, MOD_CONTROL | MOD_SHIFT, VK_SPACE)),
            Self::F10 => Some((103, MOD_CONTROL | MOD_ALT, VK_F10)),
            Self::Off => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Key(i32),
    Demo,
    Menu(i32, i32),
    RestoreIcon,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    Demo,
    Undo,
    Change(Shortcut),
    Quit,
}

fn menu_item(id: usize) -> Option<Action> {
    match id {
        1 => Some(Action::Open),
        2 => Some(Action::Demo),
        3 => Some(Action::Undo),
        4 => Some(Action::Quit),
        10..=13 => Some(Action::Change(Shortcut::OPTIONS[id - 10])),
        _ => None,
    }
}

fn decode(msg: u32, wp: usize, lp: isize, taskbar: u32) -> Option<Command> {
    match msg {
        SHOW_DEMO => Some(Command::Demo),
        WM_HOTKEY if wp == EXIT_ID as usize => Some(Command::Quit),
        WM_HOTKEY => Some(Command::Key(wp as i32)),
        NOTIFY if (lp as u32 >> 16) == ICON_ID => {
            let event = lp as u32 & 0xffff;
            if event == NIN_SELECT || event == (NIN_SELECT | NINF_KEY) {
                Some(Command::Toggle)
            } else if event == WM_CONTEXTMENU {
                Some(Command::Menu(wp as i16 as i32, (wp >> 16) as i16 as i32))
            } else {
                None
            }
        }
        _ if taskbar != 0 && msg == taskbar => Some(Command::RestoreIcon),
        _ => None,
    }
}

thread_local! {
    static EVENTS: RefCell<Option<EventLoopProxy<Command>>> = const { RefCell::new(None) };
}

// No pointer to App crosses the Win32 callback. Nested menu messages only
// enqueue commands, so reentrant delivery cannot alias the renderer.
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    if let Some(command) = decode(msg, wp.0, lp.0, data as u32) {
        if msg == WM_HOTKEY {
            // SAFETY: cancels a modal tracking loop on this thread, if any.
            let _ = unsafe { EndMenu() };
        }
        let _ = EVENTS.try_with(|cell| {
            if let Ok(Some(proxy)) = cell.try_borrow().as_deref() {
                let _ = proxy.send_event(command);
            }
        });
        return LRESULT(0);
    }
    // SAFETY: forward the original arguments down the subclass chain.
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

fn handle(window: &Window) -> Option<HWND> {
    let RawWindowHandle::Win32(raw) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(HWND(raw.hwnd.get() as *mut _))
}

pub fn foreground(window: &Window) -> bool {
    // SAFETY: compare handles only. Never inspect any other window's contents.
    handle(window).is_some_and(|hwnd| unsafe { GetForegroundWindow() == hwnd })
}

pub fn activate(window: &Window) -> bool {
    window.set_visible(true);
    if let Some(hwnd) = handle(window) {
        // SAFETY: request foreground for our own live window. Respect denial.
        unsafe {
            // A hidden launcher can suppress the first ShowWindow call.
            // This path only runs on an explicit request to show the view.
            if !IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
    foreground(window)
}

pub fn alert(text: &str) {
    let text = wide(text);
    // SAFETY: both strings remain terminated and live for the whole call.
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(wide(crate::TITLE).as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

// Three luminous panes on a navy tile. Supply the same RGBA mark to winit
// and to the shell (BGRA with an AND mask for the transparent corners).
fn pixels() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(4096);
    for y in 0i32..32 {
        for x in 0i32..32 {
            let dx = (x.min(31 - x) - 7).min(0);
            let dy = (y.min(31 - y) - 7).min(0);
            let inset = (x - 16).abs() / 4;
            let color = if dx * dx + dy * dy > 49 {
                [0, 0, 0, 0]
            } else if (12..20).contains(&x) && (6..26).contains(&y) {
                [102, 255, 218, 255]
            } else if ((4..10).contains(&x) || (22..28).contains(&x))
                && (6 + inset..26 - inset).contains(&y)
            {
                [77, 192, 241, 255]
            } else {
                [9, 30, 47, 255]
            };
            rgba.extend_from_slice(&color);
        }
    }
    rgba
}

pub fn window_icon() -> Option<Icon> {
    Icon::from_rgba(pixels(), 32, 32).ok()
}

fn create_icon() -> Result<HICON, &'static str> {
    let mut bgra = pixels();
    let mut mask = [0u8; 128];
    for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        px.swap(0, 2);
        if px[3] == 0 {
            mask[i / 8] |= 0x80 >> (i % 8);
        }
    }
    // SAFETY: the mask contains 32 aligned rows of 32 bits, the color plane
    // contains 32 x 32 BGRA pixels. CreateIcon copies both synchronously.
    unsafe {
        CreateIcon(
            HINSTANCE::default(),
            32,
            32,
            1,
            32,
            mask.as_ptr(),
            bgra.as_ptr(),
        )
    }
    .map_err(|_| "No se pudo crear el icono de HoloDesk.")
}

fn register(hwnd: HWND, id: i32, mods: HOT_KEY_MODIFIERS, key: VIRTUAL_KEY) -> bool {
    // SAFETY: registration is tied to this UI thread and its own sink.
    unsafe { RegisterHotKey(hwnd, id, mods | MOD_NOREPEAT, u32::from(key.0)).is_ok() }
}

pub struct Tray {
    _instance: Owned<HANDLE>,
    _sink: Window,
    hwnd: HWND,
    icon: HICON,
    key: Shortcut,
    emergency: bool,
}

impl Tray {
    pub fn start(
        events: &ActiveEventLoop,
        proxy: EventLoopProxy<Command>,
        shortcut: Shortcut,
    ) -> Result<Option<Self>, &'static str> {
        let name = wide(&format!("Local\\{SINK_CLASS}"));
        // SAFETY: the mutex is an existence marker, not a lock. Owned closes
        // the newly returned handle even when a second invocation exits.
        let (instance, duplicate) = unsafe {
            let mutex = CreateMutexW(None, false, PCWSTR(name.as_ptr()))
                .map_err(|_| "No se pudo comprobar si HoloDesk ya está abierto.")?;
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            (Owned::new(mutex), exists)
        };
        if duplicate {
            let class = wide(SINK_CLASS);
            // SAFETY: this sends a non-data notification requesting the demo only.
            unsafe {
                if let Ok(sink) = FindWindowW(PCWSTR(class.as_ptr()), None) {
                    let _ = PostMessageW(sink, SHOW_DEMO, WPARAM(0), LPARAM(0));
                }
            }
            return Ok(None);
        }
        let sink = events
            .create_window(
                Window::default_attributes()
                    .with_class_name(SINK_CLASS)
                    .with_title("HoloDesk · Bandeja")
                    .with_visible(false)
                    .with_active(false),
            )
            .map_err(|_| "No se pudo iniciar la bandeja de HoloDesk.")?;
        let hwnd = handle(&sink).ok_or("Ventana de bandeja no disponible.")?;
        let icon = create_icon()?;
        let mut tray = Self {
            _instance: instance,
            _sink: sink,
            hwnd,
            icon,
            key: Shortcut::Off,
            emergency: false,
        };
        // SAFETY: only the owned sink is subclassed, on its creating thread.
        // dwRefData stores the numeric taskbar broadcast, never a pointer.
        unsafe {
            let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
            if taskbar == 0
                || !SetWindowSubclass(hwnd, Some(callback), SUBCLASS_ID, taskbar as usize).as_bool()
            {
                return Err("No se pudo conectar la bandeja de HoloDesk.");
            }
        }
        EVENTS.with(|slot| slot.replace(Some(proxy)));
        tray.emergency = register(hwnd, EXIT_ID, MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_F11);
        if !tray.emergency {
            return Err("Ctrl+Alt+Mayús+F11 no está disponible. HoloDesk se cerró para evitar quedarse en segundo plano sin salida de emergencia.");
        }
        tray.add_icon()?;
        if !tray.change(shortcut) {
            alert("El atajo elegido no está disponible. HoloDesk sigue en la bandeja. Haz clic derecho en su icono y elige otro atajo.");
        }
        Ok(Some(tray))
    }

    pub fn shortcut(&self) -> Shortcut {
        self.key
    }

    pub fn matches(&self, id: i32) -> bool {
        self.key
            .binding()
            .is_some_and(|(registered, _, _)| registered == id)
    }

    pub fn change(&mut self, next: Shortcut) -> bool {
        if self.key == next {
            return true;
        }
        // Try the new combination first so a conflict leaves the old one intact.
        if let Some((id, mods, key)) = next.binding() {
            if !register(self.hwnd, id, mods, key) {
                return false;
            }
        }
        if let Some((old, _, _)) = self.key.binding() {
            // SAFETY: this registration belongs to our live message sink.
            if unsafe { UnregisterHotKey(self.hwnd, old) }.is_err() {
                if let Some((id, _, _)) = next.binding() {
                    let _ = unsafe { UnregisterHotKey(self.hwnd, id) };
                }
                return false;
            }
        }
        self.key = next;
        self.notify(NIM_MODIFY);
        true
    }

    fn notify(&self, op: NOTIFY_ICON_MESSAGE) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: NOTIFY,
            hIcon: self.icon,
            Anonymous: NOTIFYICONDATAW_0 {
                uVersion: NOTIFYICON_VERSION_4,
            },
            ..Default::default()
        };
        let tip = format!(
            "HoloDesk · {} · Clic derecho para opciones",
            self.key.label()
        );
        for (unit, ch) in data.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *unit = ch;
        }
        // SAFETY: all fields are initialized and the icon lives until NIM_DELETE.
        unsafe { Shell_NotifyIconW(op, &data).as_bool() }
    }

    fn add_icon(&self) -> Result<(), &'static str> {
        if (self.notify(NIM_ADD) || self.notify(NIM_MODIFY)) && self.notify(NIM_SETVERSION) {
            Ok(())
        } else {
            Err("No se pudo mostrar el icono en la bandeja. HoloDesk se cerró.")
        }
    }

    pub fn restore_icon(&self) -> Result<(), &'static str> {
        if self.notify(NIM_MODIFY) {
            Ok(())
        } else {
            self.add_icon()
        }
    }
    pub fn menu(
        &self,
        x: i32,
        y: i32,
        history: usize,
        owner: Option<&Window>,
    ) -> Result<Option<Action>, &'static str> {
        let menu =
            Menu::new(self.key, history).map_err(|_| "No se pudo crear el menú de HoloDesk.")?;
        let hwnd = owner.and_then(handle).unwrap_or(self.hwnd);
        let mut pos = POINT { x, y };
        // SAFETY: the menu and its hidden owner remain alive during the modal
        // call. The shell expects a foreground owner and a trailing WM_NULL.
        unsafe {
            if x == -1 && y == -1 {
                let _ = GetCursorPos(&mut pos);
            }
            let _ = SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu.0,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                pos.x,
                pos.y,
                0,
                hwnd,
                None,
            )
            .0;
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            Ok(menu_item(choice as usize))
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        EVENTS.with(|slot| slot.replace(None));
        // SAFETY: teardown runs on the creating thread before _sink is dropped.
        unsafe {
            if let Some((id, _, _)) = self.key.binding() {
                let _ = UnregisterHotKey(self.hwnd, id);
            }
            if self.emergency {
                let _ = UnregisterHotKey(self.hwnd, EXIT_ID);
            }
            self.notify(NIM_DELETE);
            let _ = RemoveWindowSubclass(self.hwnd, Some(callback), SUBCLASS_ID);
            let _ = DestroyIcon(self.icon);
        }
    }
}

struct Menu(HMENU);

impl Menu {
    fn new(key: Shortcut, history: usize) -> windows::core::Result<Self> {
        // SAFETY: owned menu, destroyed immediately on error or after tracking.
        let menu = Self(unsafe { CreatePopupMenu()? });
        let item = |id, flags, title: &str| {
            let title = wide(title);
            // SAFETY: AppendMenu copies the terminated string before returning.
            unsafe { AppendMenuW(menu.0, flags, id, PCWSTR(title.as_ptr())) }
        };
        item(1, MF_STRING, &format!("Abrir &ventanas\t{}", key.label()))?;
        item(2, MF_STRING, "&Demostración y ajustes")?;
        item(
            3,
            if history > 0 { MF_STRING } else { MF_GRAYED },
            &format!("Des&hacer distribución ({history})"),
        )?;
        item(0, MF_SEPARATOR, "")?;
        item(0, MF_GRAYED, "Atajo global de esta sesión")?;
        for (i, choice) in Shortcut::OPTIONS.into_iter().enumerate() {
            item(
                10 + i,
                if key == choice { MF_CHECKED } else { MF_STRING },
                &format!("&{}  {}", i + 1, choice.label()),
            )?;
        }
        item(0, MF_SEPARATOR, "")?;
        item(4, MF_STRING, &format!("&Salir de HoloDesk\t{EXIT_LABEL}"))?;
        Ok(menu)
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: single owner, no submenus or outstanding tracking calls.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_v4_decodes_keyboard_clicks_and_negative_screen_positions() {
        let icon = (ICON_ID << 16) as isize;
        assert_eq!(
            decode(NOTIFY, 0, icon | NIN_SELECT as isize, 0),
            Some(Command::Toggle)
        );
        assert_eq!(
            decode(NOTIFY, 0, icon | (NIN_SELECT | NINF_KEY) as isize, 0),
            Some(Command::Toggle)
        );
        assert_eq!(
            decode(NOTIFY, 0x000bfffb, icon | WM_CONTEXTMENU as isize, 0),
            Some(Command::Menu(-5, 11))
        );
        assert_eq!(decode(NOTIFY, 0, icon | WM_LBUTTONUP as isize, 0), None);
        assert_eq!(decode(NOTIFY, 0, NIN_SELECT as isize, 0), None);
        assert_eq!(decode(0xc002, 0, 0, 0xc002), Some(Command::RestoreIcon));
        assert_eq!(
            decode(WM_HOTKEY, EXIT_ID as usize, 0, 0),
            Some(Command::Quit)
        );
    }

    #[test]
    fn cancel_is_inert_and_accelerators_are_distinct() {
        assert_eq!(menu_item(0), None);
        assert_eq!(menu_item(4), Some(Action::Quit));
        let mut seen = Vec::new();
        for (i, key) in Shortcut::OPTIONS.into_iter().enumerate() {
            assert_eq!(menu_item(10 + i), Some(Action::Change(key)));
            if let Some((id, mods, vk)) = key.binding() {
                assert_ne!(id, EXIT_ID);
                assert!(!seen.contains(&id));
                seen.push(id);
                assert!(!mods.contains(MOD_WIN));
                assert!(mods.contains(MOD_CONTROL));
                assert_ne!(vk, VK_F12);
            }
        }
        assert_eq!(pixels().len(), 4096);
    }
}
