//! A see-through window of our own over the game, so nothing of the game's or
//! VODKA's drawing is touched. It never takes the focus or the mouse.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, ClientToScreen, HDC};
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, HWND_TOPMOST, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows_sys::w;

/// Used by one thread, which also handles its messages.
pub struct Layer {
    module: usize,
    window: HWND,
}

impl Layer {
    pub const fn new(module: usize) -> Layer {
        Layer { module, window: null_mut() }
    }

    /// Hands Windows the picture in `dc`. False if Windows refuses.
    pub fn put(&mut self, dc: HDC, size: SIZE, place: POINT, alpha: u8) -> bool {
        if self.window.is_null() {
            self.window = create(self.module);
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let origin = POINT { x: 0, y: 0 };
        // SAFETY: our own window and bitmap, of the size given.
        !self.window.is_null()
            && unsafe {
                UpdateLayeredWindow(self.window, null_mut(), &place, &size, dc, &origin, 0, &blend, ULW_ALPHA) != 0
            }
    }

    pub fn show(&self) {
        let how = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        // SAFETY: our own window; null does nothing.
        unsafe { SetWindowPos(self.window, HWND_TOPMOST, 0, 0, 0, 0, how) };
    }

    pub fn hide(&self) {
        // SAFETY: as above.
        unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    #[cfg(test)]
    pub fn visible(&self) -> bool {
        // SAFETY: a plain call.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.window) != 0 }
    }
}

/// Where the picture of the game is on the screen: its corner and its size.
pub fn game_area(game: HWND) -> Option<(POINT, SIZE)> {
    real_pixels();
    let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut corner = POINT { x: 0, y: 0 };
    // SAFETY: plain calls with our own buffers.
    let known = unsafe { GetClientRect(game, &mut area) != 0 && ClientToScreen(game, &mut corner) != 0 };
    (known && area.right > 0 && area.bottom > 0).then_some((corner, SIZE { cx: area.right, cy: area.bottom }))
}

/// Real pixels on this thread: else Windows stretches the picture, and blurs
/// it, where the display is scaled.
fn real_pixels() {
    // SAFETY: a plain call.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The hidden window; null if Windows refuses.
fn create(module: usize) -> HWND {
    real_pixels();
    let class = w!("TrophycaseLayer");
    // SAFETY: plain calls; the class lives as long as the DLL.
    unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = module as _;
        wc.lpszClassName = class;
        // The second time it is there already, which is fine.
        RegisterClassW(&wc);
        // Clicks go through it, and it is in neither the taskbar nor Alt+Tab.
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let name = w!("Trophycase");
        CreateWindowExW(style, class, name, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), module as _, null())
    }
}
