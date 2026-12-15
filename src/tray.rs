//! Windows notification area. Keep shell callbacks on the window thread.
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
static ACTIVE: AtomicBool = AtomicBool::new(false);
static QUITTING: AtomicBool = AtomicBool::new(false);
const MESSAGE: u32 = WM_APP + 174;
pub fn hide_on_close() -> bool {
    ACTIVE.load(Ordering::Relaxed)
        && !QUITTING.load(Ordering::Relaxed)
        && !super::home().join("exit-on-close").exists()
}
unsafe fn show(h: HWND) {
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
}
pub fn activate() -> bool {
    unsafe {
        let mut h = null_mut();
        loop {
            h = FindWindowExW(null_mut(), h, null(), w!("VRC Shelf"));
            if h.is_null() {
                return false;
            }
            if !GetPropW(h, w!("VRCShelf.Tray")).is_null() {
                show(h);
                return true;
            }
        }
    }
}
unsafe fn icon(h: HWND, action: u32) -> bool {
    let mut info = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: MESSAGE,
        hIcon: LoadIconW(GetModuleHandleW(null()), 1usize as _),
        ..Default::default()
    };
    for (to, c) in info.szTip.iter_mut().zip("VRC Shelf".encode_utf16()) {
        *to = c
    }
    Shell_NotifyIconW(action, &info) != 0
}
pub fn notify(hwnd: isize, message: &str) {
    let mut info = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd as HWND,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    for (to, c) in info.szInfoTitle.iter_mut().zip("VRC Shelf".encode_utf16()) {
        *to = c
    }
    for (to, c) in info.szInfo.iter_mut().take(255).zip(message.encode_utf16()) {
        *to = c
    }
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &info);
    }
}
pub fn install(hwnd: isize) {
    unsafe {
        let h = hwnd as HWND;
        SetPropW(h, w!("VRCShelf.Tray"), h);
        let restart = RegisterWindowMessageW(w!("TaskbarCreated"));
        if SetWindowSubclass(h, Some(callback), 1, restart as usize) != 0 {
            ACTIVE.store(icon(h, NIM_ADD), Ordering::Relaxed);
        }
    }
}
unsafe extern "system" fn callback(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    restart: usize,
) -> LRESULT {
    if msg == MESSAGE {
        match lp as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => show(h),
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, 1, w!("Открыть VRC Shelf"));
                AppendMenuW(menu, MF_STRING, 2, w!("Папка библиотеки"));
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, 3, w!("Выйти"));
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                SetForegroundWindow(h);
                let cmd = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    0,
                    h,
                    null(),
                );
                DestroyMenu(menu);
                match cmd {
                    1 => show(h),
                    2 => {
                        let _ = std::process::Command::new("explorer.exe")
                            .arg(super::managed())
                            .spawn();
                    }
                    3 => {
                        QUITTING.store(true, Ordering::Relaxed);
                        PostMessageW(h, WM_CLOSE, 0, 0);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        return 0;
    }
    if msg == WM_DESTROY {
        icon(h, NIM_DELETE);
        RemovePropW(h, w!("VRCShelf.Tray"));
    }
    if restart != 0 && msg as usize == restart {
        let ready = icon(h, NIM_ADD);
        ACTIVE.store(ready, Ordering::Relaxed);
        if !ready {
            show(h);
        }
    }
    DefSubclassProc(h, msg, wp, lp)
}
