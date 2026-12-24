//! Win32 access is confined to discovery and read-only policy checks.
use super::Target;
use crate::filter::Entry;
use windows::{
    core::{Owned, PWSTR},
    Win32::{
        Foundation::{BOOL, HANDLE, HWND, LPARAM, RECT},
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{
            OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::*,
    },
};

fn excluded(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("holodesk")
        || matches!(
            name.as_str(),
            "logonui.exe"
                | "lockapp.exe"
                | "credentialuibroker.exe"
                | "consent.exe"
                | "securityhealthsystray.exe"
                | "sechealthui.exe"
                | "shellexperiencehost.exe"
                | "startmenuexperiencehost.exe"
                | "searchhost.exe"
                | "searchapp.exe"
                | "textinputhost.exe"
                | "systemsettings.exe"
                | "1password.exe"
                | "bitwarden.exe"
                | "keepass.exe"
                | "keepassxc.exe"
                | "dashlane.exe"
                | "protonpass.exe"
                | "lastpass.exe"
                | "enpass.exe"
        )
}

fn process_name(pid: u32) -> windows::core::Result<Option<String>> {
    // SAFETY: each successful Open returns a new owned handle, closed by Owned.
    // The OS writes only to fixed buffers with the supplied byte/character counts.
    unsafe {
        let process = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?);
        let mut token = HANDLE::default();
        OpenProcessToken(*process, TOKEN_QUERY, &mut token)?;
        let token = Owned::new(token);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0;
        GetTokenInformation(
            *token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )?;
        if elevation.TokenIsElevated != 0 {
            return Ok(None);
        }
        let mut name = [0u16; 1024];
        let mut len = name.len() as u32;
        QueryFullProcessImageNameW(
            *process,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut len,
        )?;
        let base = name[..len as usize]
            .rsplit(|&c| c == 92)
            .next()
            .unwrap_or_default();
        let base = String::from_utf16_lossy(base);
        Ok((!base.is_empty() && !excluded(&base)).then_some(base))
    }
}

impl Target {
    pub(crate) fn hwnd(self) -> HWND {
        HWND(self.handle as *mut _)
    }

    pub(crate) fn still_exists(self) -> bool {
        let mut pid = 0;
        // SAFETY: the OS checks the HWND and writes the current owner PID.
        let thread = unsafe { GetWindowThreadProcessId(self.hwnd(), Some(&mut pid)) };
        thread != 0 && thread == self.thread && pid == self.pid
    }

    pub(crate) fn minimized(self) -> bool {
        // SAFETY: only inspect an existing window with the recorded identity.
        self.still_exists() && unsafe { IsIconic(self.hwnd()).as_bool() }
    }

    pub(super) fn usable(self) -> bool {
        self.listable() && !self.minimized()
    }

    pub(crate) fn listable(self) -> bool {
        let hwnd = self.hwnd();
        // SAFETY: no handle is dereferenced by us. Recheck the owner as a window
        // may have been closed and its numeric handle reused between frames.
        unsafe {
            if !self.still_exists() || !IsWindowVisible(hwnd).as_bool() {
                return false;
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4).is_err()
                || cloaked != 0
            {
                return false;
            }
            let mut affinity = 0;
            // Some regular, non-layered windows do not expose affinity. WGC
            // remains authoritative. Never use a fallback for protected surfaces.
            if GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok() && affinity != WDA_NONE.0 {
                return false;
            }
        }
        true
    }

    pub(crate) fn allowed(self) -> bool {
        self.manageable() && !self.minimized()
    }

    pub(crate) fn manageable(self) -> bool {
        // Only the diagnostic fixture can construct a same-process target.
        // The catalog always rejects this process.
        #[cfg(feature = "diagnostics")]
        if self.pid == std::process::id() {
            return self.listable();
        }
        self.pid != std::process::id()
            && self.listable()
            && matches!(process_name(self.pid), Ok(Some(_)))
    }

    #[cfg(feature = "diagnostics")]
    pub fn fixture(window: &winit::window::Window) -> Option<Self> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let mut pid = 0;
        let handle = h.hwnd.get();
        // SAFETY: winit owns the live window throughout the diagnostic.
        let thread = unsafe { GetWindowThreadProcessId(HWND(handle as *mut _), Some(&mut pid)) };
        (pid == std::process::id() && thread != 0).then_some(Self {
            thread,
            pid,
            handle,
        })
    }
}

fn candidate(hwnd: HWND, hidden: &[Target]) -> Option<Entry> {
    // SAFETY: EnumWindows supplies the HWND. All output buffers are owned by this
    // stack frame. Only read the caption after all exclusions and policy checks.
    unsafe {
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if thread == 0 || pid == 0 || pid == std::process::id() || hwnd == GetShellWindow() {
            return None;
        }
        let target = Target {
            handle: hwnd.0 as isize,
            thread,
            pid,
        };
        if hidden.contains(&target) || !target.listable() {
            return None;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0
            || (style & WS_EX_APPWINDOW.0 == 0 && GetWindow(hwnd, GW_OWNER).is_ok())
        {
            return None;
        }
        let mut class = [0u16; 256];
        let n = GetClassNameW(hwnd, &mut class) as usize;
        if n == 0
            || matches!(
                String::from_utf16_lossy(&class[..n]).as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "MultitaskingViewFrame"
                    | "#32770"
                    | "Windows.UI.Core.CoreWindow"
            )
        {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).ok()?;
        if !target.minimized() && (r.right <= r.left || r.bottom <= r.top) {
            return None;
        }
        let exe = process_name(pid).ok()??;
        let mut buf = [0u16; 1024];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n <= 0 || !target.still_exists() {
            return None;
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        (!title.trim().is_empty()).then(|| Entry::new(target, &title, &exe))
    }
}

pub fn catalog(hidden: &[Target]) -> Vec<Entry> {
    struct Catalog<'a> {
        hidden: &'a [Target],
        entries: Vec<Entry>,
    }
    unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: synchronous callback, with a unique pointer valid for the
        // duration of EnumWindows. No borrows cross another Win32 call.
        let state = param.0 as *mut Catalog<'_>;
        let hidden = unsafe { (*state).hidden };
        if let Some(entry) = candidate(hwnd, hidden) {
            unsafe { (*state).entries.push(entry) };
        }
        BOOL(1)
    }
    let mut result = Catalog {
        hidden,
        entries: Vec::new(),
    };
    // SAFETY: EnumWindows calls collect synchronously on this thread.
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM((&raw mut result) as isize));
    }
    result.entries
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_drops_our_own_previews_and_known_secret_stores() {
        for app in [
            "HoloDesk-Portable.exe",
            "HoloDesk-Live-Portable.exe",
            "KeePassXC.exe",
            "Bitwarden.exe",
            "CredentialUIBroker.exe",
        ] {
            assert!(excluded(app));
        }
        assert!(!excluded("notepad.exe"));
    }
}
