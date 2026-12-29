use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{Dwm::*, Gdi::*},
    Media::Audio::*,
    UI::{Controls::MARGINS, Shell::*, WindowsAndMessaging::*},
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
const TRAY: u32 = WM_APP + 93;
pub struct Desktop {
    icon: NOTIFYICONDATAW,
    pub registered: bool,
    blur: bool,
}
fn wide(dst: &mut [u16], text: &str) {
    for (out, c) in dst.iter_mut().zip(text.encode_utf16()) {
        *out = c
    }
}
unsafe extern "system" fn handler(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    unsafe {
        if msg == TRAY {
            if matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP | NIN_BALLOONUSERCLICK) {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            return 0;
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
impl Desktop {
    pub fn new(window: &Window) -> Self {
        let RawWindowHandle::Win32(handle) = window.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let hwnd = handle.hwnd.get() as HWND;
        let mut pixels = [0u32; 1024];
        for (i, p) in pixels.iter_mut().enumerate() {
            let x = (i % 32) as f32 - 15.5;
            let y = (i / 32) as f32 - 15.5;
            let r = x.hypot(y);
            *p = if r > 15.5 {
                0
            } else if (10.0..13.5).contains(&r)
                || (x.abs() < 1.5 && (-8.0..1.).contains(&y))
                || (y.abs() < 1.5 && (0.0..7.).contains(&x))
            {
                0xff7cf6e0
            } else {
                0xff101d33
            };
        }
        // The subclass and notification icon are owned by this window's UI thread.
        unsafe {
            let h = CreateIcon(
                null_mut(),
                32,
                32,
                1,
                32,
                [0u8; 128].as_ptr(),
                pixels.as_ptr().cast(),
            );
            let mut icon = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: TRAY,
                hIcon: h,
                ..Default::default()
            };
            wide(&mut icon.szTip, "Lumen • Show timer");
            let registered = SetWindowSubclass(hwnd, Some(handler), 1, 0) != 0
                && Shell_NotifyIconW(NIM_ADD, &icon) != 0;
            let backdrop = DWMSBT_TRANSIENTWINDOW;
            let blur = cfg!(feature = "gpu")
                && DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE as u32,
                    (&backdrop as *const i32).cast(),
                    4,
                ) >= 0;
            if blur {
                DwmExtendFrameIntoClientArea(
                    hwnd,
                    &MARGINS {
                        cxLeftWidth: -1,
                        cxRightWidth: -1,
                        cyTopHeight: -1,
                        cyBottomHeight: -1,
                    },
                );
            }
            eprintln!("Tray registered: {registered}, acrylic supported: {blur}");
            Self {
                icon,
                registered,
                blur,
            }
        }
    }
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.icon.hWnd, SW_HIDE);
        }
    }
    pub fn resize(&self, w: &Window) {
        if !self.blur {
            return;
        }
        let size = w.inner_size();
        let pad = (8. * w.scale_factor()).round() as i32;
        let d = 6 * pad;
        unsafe {
            let region = CreateRoundRectRgn(
                pad,
                pad,
                size.width as i32 - pad + 1,
                size.height as i32 - pad + 1,
                d,
                d,
            );
            if !region.is_null() && SetWindowRgn(self.icon.hWnd, region, 1) == 0 {
                DeleteObject(region);
            }
        }
    }
    pub fn notify(&self, focus: bool) {
        let mut n = self.icon;
        n.uFlags = NIF_INFO;
        n.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
        wide(&mut n.szInfoTitle, "Lumen");
        wide(
            &mut n.szInfo,
            if focus {
                "Focus complete. Time for a break."
            } else {
                "Break complete. Ready to focus?"
            },
        );
        unsafe {
            let sent = Shell_NotifyIconW(NIM_MODIFY, &n);
            let sound = PlaySoundW(
                windows_sys::core::w!("SystemAsterisk"),
                null_mut(),
                SND_ALIAS | SND_ASYNC,
            );
            eprintln!("Notification: {sent}, sound: {sound}");
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.icon);
            RemoveWindowSubclass(self.icon.hWnd, Some(handler), 1);
            DestroyIcon(self.icon.hIcon);
        }
    }
}
