use super::*;
// An independent overlay. Explorer stays intact, even if the app terminates.
pub struct Bar {
    pub hw: HWND,
    s: Box<Surface>,
    pub hits: Vec<(R, Act)>,
    stamp: u64,
}
impl Bar {
    pub unsafe fn create(class: *const u16, instance: HINSTANCE) -> Option<Self> {
        let hw = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            wide("Timor • Dock").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hw.is_null() {
            return None;
        }
        let mut s = Box::new(Surface::new(1, 1));
        s.scale = 1.;
        SetWindowLongPtrW(hw, GWLP_USERDATA, &*s as *const _ as _);
        Some(Self {
            hw,
            s,
            hits: vec![],
            stamp: 0,
        })
    }
    pub unsafe fn update(&mut self, d: &Desk) {
        if !d.system_bar {
            if IsWindowVisible(self.hw) != 0 {
                ShowWindow(self.hw, SW_HIDE);
            }
            return;
        }
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let mut t: RECT = zeroed();
        let tray = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
        GetWindowRect(tray, &mut t);
        let h = if t.bottom == sh && t.top > sh / 2 && (32..=112).contains(&(t.bottom - t.top)) {
            t.bottom - t.top
        } else {
            48
        };
        let fg = GetForegroundWindow();
        let mut f: RECT = zeroed();
        GetWindowRect(fg, &mut f);
        if !is_desktop(fg)
            && IsZoomed(fg) == 0
            && f.top <= 0
            && f.left <= 0
            && f.right >= sw
            && f.bottom >= sh
        {
            ShowWindow(self.hw, SW_HIDE);
            return;
        }
        let stamp = d.stamp
            ^ (sw as u64) << 16
            ^ h as u64
            ^ (d.c.pins.len() as u64) << 32
            ^ (d.profile().color as u64) << 45
            ^ (fg as u64);
        if self.stamp == stamp && IsWindowVisible(self.hw) != 0 {
            return;
        }
        self.stamp = stamp;
        if (self.s.w, self.s.h) != (sw, h) {
            *self.s = Surface::new(sw, h);
            self.s.scale = 1.;
        }
        self.hits.clear();
        let s = &mut self.s;
        GdiFlush();
        s.data().fill(0x0d0f15);
        let color = THEMES[d.profile().color];
        let n = h.min(48) - 8;
        let y = (h - n) / 2;
        let mut x = 10;
        for (label, a) in [
            ("⊞", Act::Key(91)),
            ("▰", Act::App(0)),
            ("♫", Act::Key(179)),
        ] {
            let r = [x, y, n, n];
            s.rect(r, 0x21242d, 8);
            s.label(r, label, n / 2, color);
            self.hits.push((r, a));
            x += n + 6;
        }
        for (i, ic) in d.icons.iter().enumerate() {
            let r = [x, y, n, n];
            s.rect(r, 0x21242d, 8);
            DrawIconEx(
                s.dc,
                x + 6,
                y + 6,
                *ic,
                n - 12,
                n - 12,
                0,
                null_mut(),
                DI_NORMAL,
            );
            self.hits.push((r, Act::User(i)));
            x += n + 6;
        }
        x += 12;
        let step = ((sw - x - 230) / (d.tasks.len() as i32).max(1)).clamp(36, 168);
        for (hw, title) in &d.tasks {
            if x + step > sw - 210 {
                break;
            }
            let r = [x, y, step - 5, n];
            s.rect(
                r,
                if fg == *hw {
                    mix(0x101217, color, 0.28)
                } else {
                    0x1e202a
                },
                8,
            );
            s.text([x + 9, y, step - 22, n], title, 13, 0xf5f6ff, false, true);
            if fg == *hw {
                s.rect([x + 12, y + n - 3, step - 30, 2], color, 1);
            }
            self.hits.push((r, Act::Window(*hw)));
            x += step;
        }
        let r = [sw - 202, y, 105, n];
        s.rect(r, 0x222732, 8);
        s.label(r, "Windows", 13, 0xedf1ff);
        self.hits.push((r, Act::Dock));
        s.label(
            [sw - 94, y, 90, n],
            &format!("{:02}:{:02}", d.now.wHour, d.now.wMinute),
            16,
            color,
        );
        SetWindowPos(
            self.hw,
            HWND_TOPMOST,
            0,
            sh - h,
            sw,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        InvalidateRect(self.hw, null(), 0);
        UpdateWindow(self.hw);
    }
}
impl Drop for Bar {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hw, GWLP_USERDATA, 0);
            DestroyWindow(self.hw);
        }
    }
}
