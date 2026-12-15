//! Cleanly owns its renderer and IPC. Only its hidden, PID-checked window is hosted here.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{io, process::{Child, Command}, time::{Duration, Instant}};
use windows::{core::{HSTRING, PCWSTR}, Win32::{Foundation::{HWND, RECT}, UI::WindowsAndMessaging::*}};

pub struct Host {
    parent: isize,
    child: Child,
    hwnd: Option<isize>,
    started: Instant,
    bounds: (i32, i32, i32),
    added_clip: bool,
}

impl Host {
    pub fn start(window: &gpui_kit::Window) -> io::Result<Self> {
        let Ok(RawWindowHandle::Win32(h)) = HasWindowHandle::window_handle(window).map(|h| h.as_raw()) else {
            return Err(io::Error::other("Missing Windows handle"));
        };
        let dir = std::env::current_exe()?.with_file_name("Cleanly");
        let child = Command::new(dir.join("Cleanly.exe")).current_dir(dir)
            .env_remove("ELECTRON_RUN_AS_NODE").env_remove("VITE_DEV_SERVER_URL")
            .arg("--atlas-embedded").spawn()?;
        Ok(Self { parent: h.hwnd.get(), child, hwnd: None, started: Instant::now(), bounds: (0,0,0), added_clip:false })
    }

    pub fn update(&mut self, scale: f32) -> Result<(), String> {
        if let Some(code) = self.child.try_wait().map_err(|e| e.to_string())? {
            return Err(format!("Cleanly stopped ({code})"));
        }
        let parent = HWND(self.parent as _);
        unsafe {
            if self.hwnd.is_none() {
                let title = HSTRING::from(format!("Atlas-Cleanly-{}", self.child.id()));
                let Ok(h) = FindWindowW(PCWSTR::null(), &title) else {
                    if self.started.elapsed() > Duration::from_secs(25) { return Err("Cleanly did not finish loading".into()); }
                    return Ok(());
                };
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid != self.child.id() { return Err("Unexpected window owner".into()); }
                let style = GetWindowLongW(h, GWL_STYLE) as u32;
                SetWindowLongW(h, GWL_STYLE, ((style & !(WS_POPUP | WS_CAPTION | WS_THICKFRAME).0) | WS_CHILD.0) as i32);
                let _ = SetParent(h, Some(parent));
                if GetParent(h).ok() != Some(parent) { return Err("Could not attach Cleanly".into()); }
                let style = GetWindowLongW(parent, GWL_STYLE);
                if style & WS_CLIPCHILDREN.0 as i32 == 0 {
                    SetWindowLongW(parent, GWL_STYLE, style | WS_CLIPCHILDREN.0 as i32);
                    self.added_clip = true;
                }
                self.hwnd = Some(h.0 as isize);
            }
            let h = HWND(self.hwnd.unwrap() as _);
            if GetParent(h).ok() != Some(parent) { return Err("Cleanly closed".into()); }
            let mut rect = RECT::default();
            GetClientRect(parent, &mut rect).map_err(|e| e.to_string())?;
            let bar = (48.0 * scale).round() as i32;
            let bounds = (rect.right, rect.bottom, bar);
            if bounds != self.bounds && rect.bottom > bar {
                SetWindowPos(h, Some(HWND_TOP), 0, bar, rect.right, rect.bottom - bar,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW).map_err(|e| e.to_string())?;
                if self.bounds == (0,0,0) {
                    // Let Electron mark its compositor active only after reparenting.
                    let _ = PostMessageW(Some(h), WM_APP + 41, Default::default(), Default::default());
                }
                self.bounds = bounds;
            }
        }
        Ok(())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(h) = self.hwnd {
            unsafe {
                let h = HWND(h as _);
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let parent = HWND(self.parent as _);
                if self.added_clip && GetParent(h).ok() == Some(parent) {
                    SetWindowLongW(parent, GWL_STYLE, GetWindowLongW(parent, GWL_STYLE) & !(WS_CLIPCHILDREN.0 as i32));
                }
                if pid == self.child.id() { let _ = PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default()); }
            }
        } else {
            let _ = self.child.kill(); // only our own hidden, not-yet-attached renderer
        }
    }
}
