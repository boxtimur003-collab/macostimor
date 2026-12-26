use super::*;
pub const NOTIFY: u32 = WM_APP + 23;
pub const OPEN: u32 = WM_APP + 24;
pub unsafe fn icon(size: i32) -> HICON {
    LoadImageW(
        GetModuleHandleW(null()),
        101usize as *const u16,
        IMAGE_ICON,
        size,
        size,
        LR_SHARED,
    ) as _
}
pub fn logo(s: &mut Surface, x: i32, y: i32, n: i32) {
    unsafe {
        let px = s.px(n);
        DrawIconEx(
            s.dc,
            s.px(x),
            s.px(y),
            icon(px),
            px,
            px,
            0,
            null_mut(),
            DI_NORMAL,
        );
    }
}
pub unsafe fn set(hw: HWND, add: bool) -> bool {
    let mut item: NOTIFYICONDATAW = zeroed();
    item.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    item.hWnd = hw;
    item.uID = 101;
    item.uCallbackMessage = NOTIFY;
    item.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    item.hIcon = icon(GetSystemMetrics(SM_CXSMICON));
    let tip = wide(&format!(
        "Timor {} • Настройки и обновления",
        updates::VERSION
    ));
    item.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &item) != 0
}
pub unsafe fn callback(hw: HWND, event: u32) {
    match event {
        WM_LBUTTONUP => {
            PostMessageW(hw, OPEN, 0, 0);
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            for (id, text) in [
                (1, "Настройки Timor"),
                (2, "Обновления и копии"),
                (3, "Открыть папку копий"),
                (4, "Выйти из Timor"),
            ] {
                AppendMenuW(menu, MF_STRING, id, wide(text).as_ptr());
            }
            let mut pt = zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(hw);
            let k = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hw,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(hw, WM_NULL, 0, 0);
            match k {
                1 | 2 => {
                    PostMessageW(hw, OPEN, if k == 2 { 8 } else { 0 }, 0);
                }
                3 => {
                    let p = path().join("Backups");
                    let _ = fs::create_dir_all(&p);
                    launch(&p.to_string_lossy());
                }
                4 => {
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
        _ => {}
    }
}
