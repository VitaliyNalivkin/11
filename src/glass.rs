//! Liquid Glass: системный acrylic Windows 11 через DWM (без задержки при перетаскивании).
//! kind: 1 = выключено, 2 = Mica, 3 = Acrylic, 4 = Tabbed.

#[cfg(windows)]
pub fn set_backdrop(hwnd: isize, kind: i32) {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
    use windows_sys::Win32::UI::Controls::MARGINS;

    unsafe {
        let h = hwnd as HWND;
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        DwmExtendFrameIntoClientArea(h, &m);
        let dark: i32 = 1;
        DwmSetWindowAttribute(h, 20, &dark as *const i32 as *const c_void, 4); // тёмная тема
        let round: i32 = 2;
        DwmSetWindowAttribute(h, 33, &round as *const i32 as *const c_void, 4); // скруглённые углы
        DwmSetWindowAttribute(h, 38, &kind as *const i32 as *const c_void, 4); // тип подложки
    }
}

#[cfg(not(windows))]
pub fn set_backdrop(_hwnd: isize, _kind: i32) {}
