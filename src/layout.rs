//! User-confirmed window placement. Never use WINDOWPLACEMENT workspace
//! coordinates in SetWindowPos, which takes screen coordinates.
use crate::capture::Target;
use std::collections::VecDeque;
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    Graphics::{
        Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::{
            GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, HMONITOR, MONITORINFOEXW,
            MONITOR_DEFAULTTONULL,
        },
    },
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

type Result<T> = std::result::Result<T, &'static str>;
const MISSING: &str = "La ventana ya no está disponible. Pulsa F5 para actualizar.";
const REJECTED: &str = "La aplicación no admite esta distribución.";
const SCREEN: &str = "Cambió el monitor o el área de trabajo.";
const LIMIT: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Maximize(Target),
    Split(Target, Target),
}

#[derive(Default)]
pub struct History {
    changes: VecDeque<Vec<Snapshot>>,
}

#[derive(Clone, Copy)]
struct Snapshot {
    target: Target,
    placement: WINDOWPLACEMENT,
    outer: RECT,
    monitor: MONITORINFOEXW,
    dpi: u32,
}

fn split(work: RECT) -> Result<[RECT; 2]> {
    if work.right <= work.left.saturating_add(1) || work.bottom <= work.top {
        return Err(SCREEN);
    }
    let middle = work.left + (work.right - work.left) / 2;
    Ok([
        RECT {
            right: middle,
            ..work
        },
        RECT {
            left: middle,
            ..work
        },
    ])
}

fn close(a: RECT, b: RECT) -> bool {
    [
        a.left.abs_diff(b.left),
        a.top.abs_diff(b.top),
        a.right.abs_diff(b.right),
        a.bottom.abs_diff(b.bottom),
    ]
    .into_iter()
    .all(|v| v <= 2)
}

fn monitor(h: HMONITOR) -> Result<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: monitorInfo is the first field of repr(C) MONITORINFOEXW.
    if h.is_invalid() || !unsafe { GetMonitorInfoW(h, &mut info.monitorInfo) }.as_bool() {
        return Err(SCREEN);
    }
    Ok(info)
}

fn monitor_for(hwnd: HWND) -> Result<MONITORINFOEXW> {
    // SAFETY: Windows checks the borrowed window handle.
    monitor(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL) })
}

pub fn work_area(window: &Window) -> Result<RECT> {
    let RawWindowHandle::Win32(raw) = window.window_handle().map_err(|_| SCREEN)?.as_raw() else {
        return Err(SCREEN);
    };
    Ok(monitor_for(HWND(raw.hwnd.get() as *mut _))?
        .monitorInfo
        .rcWork)
}

fn check(target: Target) -> Result<u32> {
    if !target.manageable() {
        return Err(MISSING);
    }
    let hwnd = target.hwnd();
    // SAFETY: read-only checks on the revalidated target. WM_NULL carries no
    // pointers and the timeout avoids waiting on an already hung application.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        if style & WS_DISABLED.0 != 0
            || IsHungAppWindow(hwnd).as_bool()
            || SendMessageTimeoutW(
                hwnd,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                300,
                None,
            )
            .0 == 0
        {
            return Err("La ventana está ocupada. Inténtalo de nuevo.");
        }
        Ok(style)
    }
}

fn placement(hwnd: HWND) -> Result<WINDOWPLACEMENT> {
    let mut state = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: correctly initialized WINDOWPLACEMENT for this ABI.
    unsafe { GetWindowPlacement(hwnd, &mut state) }.map_err(|_| MISSING)?;
    Ok(state)
}

fn outer(hwnd: HWND) -> Result<RECT> {
    let mut rect = RECT::default();
    // SAFETY: valid RECT output for a top-level window.
    unsafe { GetWindowRect(hwnd, &mut rect) }.map_err(|_| MISSING)?;
    Ok(rect)
}

fn visible(hwnd: HWND) -> Result<RECT> {
    let mut bounds = RECT::default();
    // SAFETY: DWM writes a RECT for this attribute. winit runs per-monitor DPI aware.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut bounds).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .map_err(|_| REJECTED)?;
    if bounds.left >= bounds.right || bounds.top >= bounds.bottom {
        return Err(REJECTED);
    }
    Ok(bounds)
}

fn position(target: Target, bounds: RECT, raise: bool) -> Result<()> {
    check(target)?;
    let flags = SWP_NOACTIVATE
        | SWP_NOOWNERZORDER
        | if raise {
            SET_WINDOW_POS_FLAGS(0)
        } else {
            SWP_NOZORDER
        };
    // SAFETY: only the user-selected, validated window is changed. HWND_TOP
    // raises within its band and never grants permanent topmost status.
    unsafe {
        SetWindowPos(
            target.hwnd(),
            HWND_TOP,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            flags,
        )
    }
    .map_err(|_| REJECTED)
}

fn tile(target: Target, desired: RECT) -> Result<()> {
    let hwnd = target.hwnd();
    if check(target)? & WS_THICKFRAME.0 == 0 {
        return Err(REJECTED);
    }
    // SAFETY: restore only a confirmed target after snapshotting its state.
    // A window minimized from maximized may need a second restore.
    // ShowWindow returns prior visibility, so verify the resulting state.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            if IsIconic(hwnd).as_bool() {
                return Err(REJECTED);
            }
        }
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = DwmFlush();
            if IsZoomed(hwnd).as_bool() {
                return Err(REJECTED);
            }
        }
    }
    // First move to the target monitor. Then compensate for invisible resize
    // borders measured there, including after a change in display scaling.
    position(target, desired, true)?;
    for _ in 0..2 {
        // SAFETY: synchronization with DWM, no pointer arguments.
        unsafe {
            let _ = DwmFlush();
        }
        let frame = visible(hwnd)?;
        if close(frame, desired) {
            return Ok(());
        }
        let r = outer(hwnd)?;
        let inset = [
            frame.left - r.left,
            frame.top - r.top,
            r.right - frame.right,
            r.bottom - frame.bottom,
        ];
        if inset.iter().any(|v| !(-4..=128).contains(v)) {
            return Err(REJECTED);
        }
        position(
            target,
            RECT {
                left: desired.left - inset[0],
                top: desired.top - inset[1],
                right: desired.right + inset[2],
                bottom: desired.bottom + inset[3],
            },
            false,
        )?;
    }
    // SAFETY: wait for the last committed frame before checking constraints.
    unsafe {
        let _ = DwmFlush();
    }
    if close(visible(hwnd)?, desired) {
        Ok(())
    } else {
        Err(REJECTED)
    }
}

fn maximize(target: Target) -> Result<()> {
    let hwnd = target.hwnd();
    let style = check(target)?;
    // SAFETY: revalidated HWND, no child windows or fallback input injection.
    unsafe {
        if IsIconic(hwnd).as_bool() || !IsZoomed(hwnd).as_bool() {
            if style & WS_MAXIMIZEBOX.0 == 0 {
                return Err(REJECTED);
            }
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
        if IsIconic(hwnd).as_bool() || !IsZoomed(hwnd).as_bool() {
            return Err(REJECTED);
        }
    }
    Ok(())
}

impl Snapshot {
    fn read(target: Target) -> Result<Self> {
        check(target)?;
        let hwnd = target.hwnd();
        // SAFETY: the target was validated above. Zero indicates an invalid HWND.
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 {
            return Err(MISSING);
        }
        Ok(Self {
            target,
            placement: placement(hwnd)?,
            outer: outer(hwnd)?,
            monitor: monitor_for(hwnd)?,
            dpi,
        })
    }

    fn restore(&self) -> Result<()> {
        check(self.target)?;
        let original = self.monitor.monitorInfo;
        // SAFETY: a saved physical display rectangle, not a workspace position.
        let current =
            monitor(unsafe { MonitorFromRect(&original.rcMonitor, MONITOR_DEFAULTTONULL) })?;
        if current.szDevice != self.monitor.szDevice
            || current.monitorInfo.rcWork != original.rcWork
        {
            return Err(SCREEN);
        }
        let hwnd = self.target.hwnd();
        // SAFETY: state came from GetWindowPlacement on this same target.
        unsafe {
            SetWindowPlacement(hwnd, &self.placement).map_err(|_| REJECTED)?;
            let _ = DwmFlush();
        }
        let now = placement(hwnd)?;
        if now.showCmd != self.placement.showCmd {
            return Err(REJECTED);
        }
        // Snapped windows can have a different normal rectangle. Only use
        // physical saved bounds when the original monitor scale still applies.
        if now.showCmd == SW_SHOWNORMAL.0 as u32 && !close(outer(hwnd)?, self.outer) {
            // SAFETY: scale query for the target we just restored.
            if unsafe { GetDpiForWindow(hwnd) } != self.dpi {
                return Err(SCREEN);
            }
            position(self.target, self.outer, false)?;
            if !close(outer(hwnd)?, self.outer) {
                return Err(REJECTED);
            }
        }
        Ok(())
    }
}

impl History {
    pub fn len(&self) -> usize {
        self.changes.len()
    }

    fn remember(&mut self, items: Vec<Snapshot>) {
        if items.is_empty() {
            return;
        }
        if self.len() == LIMIT {
            self.changes.pop_front();
        }
        self.changes.push_back(items);
    }

    pub fn apply(&mut self, request: Request, area: RECT) -> Result<()> {
        let (primary, targets) = match request {
            Request::Maximize(t) => (t, vec![t]),
            Request::Split(a, b) if a != b => (a, vec![a, b]),
            _ => return Err("Elige dos ventanas diferentes."),
        };
        let halves = split(area)?;
        // Snapshot all targets and validate resize permissions before any move.
        let states = targets
            .iter()
            .copied()
            .map(Snapshot::read)
            .collect::<Result<Vec<_>>>()?;
        if targets.len() == 2 {
            for &target in &targets {
                if check(target)? & WS_THICKFRAME.0 == 0 {
                    return Err(REJECTED);
                }
            }
        }
        let is_pair = targets.len() == 2;
        self.transaction(states, |i, target| {
            if is_pair {
                tile(target, halves[i])
            } else {
                maximize(target)
            }
        })?;
        // A denied focus request does not invalidate a successful layout.
        if primary.allowed() {
            // SAFETY: normal foreground request, no attachment of input queues.
            unsafe {
                let _ = SetForegroundWindow(primary.hwnd());
            }
        }
        Ok(())
    }

    fn transaction(
        &mut self,
        mut states: Vec<Snapshot>,
        mut perform: impl FnMut(usize, Target) -> Result<()>,
    ) -> Result<()> {
        for i in 0..states.len() {
            if let Err(error) = perform(i, states[i].target) {
                // A failing resize can still have moved the window.
                states.truncate(i + 1);
                let mut pending = Vec::new();
                for s in states.into_iter().rev() {
                    if s.restore().is_err() {
                        pending.push(s);
                    }
                }
                if pending.is_empty() {
                    return Err(error);
                }
                self.remember(pending);
                return Err("Restauración incompleta. Usa Deshacer para reintentar.");
            }
        }
        self.remember(states);
        Ok(())
    }

    pub fn undo(&mut self) -> Result<()> {
        let Some(mut states) = self.changes.pop_back() else {
            return Err("No quedan cambios por deshacer.");
        };
        let mut gone = false;
        states.retain(|s| {
            if s.restore().is_ok() {
                return false;
            }
            if !s.target.still_exists() {
                gone = true;
                return false;
            }
            true
        });
        if !states.is_empty() {
            self.remember(states);
            return Err("Quedan ventanas sin restaurar. Revisa su estado y vuelve a intentar.");
        }
        if gone {
            return Err("Se omitió una ventana que ya se cerró.");
        }
        Ok(())
    }
}

#[cfg(feature = "diagnostics")]
#[path = "layout_probe.rs"]
mod probe;
#[cfg(feature = "diagnostics")]
pub(crate) use probe::verify;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn halves_cover_negative_monitor_and_odd_width_without_gaps() {
        let area = RECT {
            left: -1919,
            top: 40,
            right: 0,
            bottom: 1080,
        };
        let [a, b] = split(area).unwrap();
        assert_eq!(a.right, b.left);
        assert_eq!(a.right - a.left, 959);
        assert_eq!(b.right - b.left, 960);
        assert_eq!(a.top, 40);
        assert_eq!(b.bottom, 1080);
        assert!(split(RECT::default()).is_err());
    }
}
