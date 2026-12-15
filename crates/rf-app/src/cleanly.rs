//! Cleanly owns its renderer and IPC. Only its hidden, PID-checked window is hosted here.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{io, process::{Child, Command}, time::{Duration, Instant}};
use windows::{core::{HSTRING, PCWSTR}, Win32::{Foundation::{HWND, RECT, POINT, LPARAM, WPARAM, LRESULT},
    Graphics::Gdi::ClientToScreen,
    UI::{WindowsAndMessaging::*, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}}}};

pub struct Host {
    parent: isize,
    child: Child,
    hwnd: Option<isize>,
    started: Instant,
    bar: i32,
}

// GPUI uses a topmost DirectComposition visual, which covers WS_CHILD windows.
// Keep Electron owned by Atlas but above that visual, without making it always-on-top.
fn place(parent: HWND, panel: HWND, bar: i32) -> windows::core::Result<()> {
    unsafe {
        if IsIconic(parent).as_bool() { return Ok(()); }
        let mut rect = RECT::default();
        GetClientRect(parent, &mut rect)?;
        let mut offset = POINT { x: 0, y: bar };
        ClientToScreen(parent, &mut offset).ok()?;
        if rect.right > 0 && rect.bottom > bar {
            SetWindowPos(panel, None, offset.x, offset.y, rect.right, rect.bottom - bar,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS)?;
        }
        Ok(())
    }
}

// Use only value data in the callback: a move can re-enter the window procedure.
unsafe extern "system" fn follow(parent: HWND, msg: u32, w: WPARAM, l: LPARAM, id: usize, bar: usize) -> LRESULT {
    unsafe {
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(parent, Some(follow), id);
        } else if msg == WM_WINDOWPOSCHANGED {
            let panel = HWND(id as _);
            if GetWindow(panel, GW_OWNER).ok() == Some(parent) {
                let _ = place(parent, panel, bar as i32);
            }
        }
        DefSubclassProc(parent, msg, w, l)
    }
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
        Ok(Self { parent: h.hwnd.get(), child, hwnd: None, started: Instant::now(), bar: 0 })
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
                SetWindowLongW(h, GWL_STYLE, ((style & !(WS_CHILD | WS_CAPTION | WS_THICKFRAME).0) | WS_POPUP.0) as i32);
                SetWindowLongPtrW(h, GWLP_HWNDPARENT, self.parent);
                if GetWindow(h, GW_OWNER).ok() != Some(parent) { return Err("Could not attach Cleanly".into()); }
                self.hwnd = Some(h.0 as isize);
            }
            let h = HWND(self.hwnd.unwrap() as _);
            if GetWindow(h, GW_OWNER).ok() != Some(parent) { return Err("Cleanly closed".into()); }
            let bar = (48.0 * scale).round() as i32;
            if self.bar != bar {
                if !SetWindowSubclass(parent, Some(follow), h.0 as usize, bar as usize).as_bool() {
                    return Err("Could not track the Atlas window".into());
                }
                place(parent, h, bar).map_err(|e| e.to_string())?;
                if self.bar == 0 {
                    PostMessageW(Some(h), WM_APP + 41, Default::default(), Default::default()).map_err(|e| e.to_string())?;
                }
                self.bar = bar;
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
                let _ = RemoveWindowSubclass(parent, Some(follow), h.0 as usize);
                if pid == self.child.id() { let _ = PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default()); }
            }
        } else {
            let _ = self.child.kill(); // only our own hidden, not-yet-attached renderer
        }
    }
}
