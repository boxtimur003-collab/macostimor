use super::*;
use std::collections::HashMap;
pub fn mix(a: u32, b: u32, v: f32) -> u32 {
    let n = (v.clamp(0., 1.) * 256.) as u32;
    let ch = |mask| (((a & mask) * (256 - n) + (b & mask) * n) >> 8) & mask;
    ch(0xff00ff) | ch(0xff00)
}
/// Marks pixels no widget has painted, see Desk::paint.
pub const EMPTY: u32 = 0x55112233;
fn blend(p: &mut u32, c: u32, a: f32) {
    if *p == EMPTY {
        // Nothing to smooth against: avoid a coloured fringe.
        if a >= 0.5 {
            *p = c;
        }
    } else if a >= 1. {
        *p = c;
    } else if a > 0. {
        *p = mix(*p, c, a);
    }
}
fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    ptr: *mut u32,
    pub w: i32,
    pub h: i32,
    fonts: HashMap<(i32, i32), HFONT>,
    pub scale: f32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
            for f in self.fonts.values() {
                DeleteObject(*f);
            }
        }
    }
}
impl Surface {
    pub unsafe fn new(w: i32, h: i32) -> Self {
        let mut info: BITMAPINFO = zeroed();
        let hd = &mut info.bmiHeader;
        hd.biSize = size_of::<BITMAPINFOHEADER>() as _;
        hd.biWidth = w;
        hd.biHeight = -h;
        hd.biPlanes = 1;
        hd.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        let mut raw = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
        assert!(!raw.is_null());
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as _);
        Self {
            w,
            h,
            dc,
            bmp,
            old,
            ptr: raw.cast(),
            fonts: HashMap::new(),
            scale: (w as f32 / 1440.).min(h as f32 / 860.).clamp(0.58, 2.),
        }
    }
    pub fn px(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }
    pub fn data(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, (self.w * self.h) as usize) }
    }
    pub fn png(&mut self, path: &str) {
        unsafe {
            GdiFlush();
        }
        let (w, h) = (self.w, self.h);
        let mut rgb = Vec::new();
        for p in self.data() {
            rgb.extend_from_slice(&p.to_be_bytes()[1..]);
        }
        image::save_buffer(path, &rgb, w as _, h as _, image::ColorType::Rgb8).unwrap();
    }
    pub fn rect(&mut self, r: R, c: u32, rad: i32) {
        self.rounded(r, c, c, rad as f32);
    }
    /// Rounded tile with a vertical gradient, as dock icons on macOS.
    pub fn squircle(&mut self, r: R, top: u32, bottom: u32) {
        self.rounded(r, top, bottom, r[2] as f32 * 0.23);
    }
    // Anti-aliased: GDI's RoundRect leaves jagged corners.
    fn rounded(&mut self, r: R, top: u32, bottom: u32, rad: f32) {
        unsafe {
            GdiFlush();
        }
        let [x, y, w, h] = r.map(|n| self.px(n));
        if w <= 0 || h <= 0 {
            return;
        }
        let radius = (rad * self.scale).min(w.min(h) as f32 / 2.);
        let (sw, sh) = (self.w, self.h);
        let buf = self.data();
        for j in (-y).max(0)..h.min(sh - y) {
            let color = mix(top, bottom, j as f32 / h as f32);
            let dy = (radius - (j.min(h - 1 - j) as f32 + 0.5)).max(0.);
            for i in (-x).max(0)..w.min(sw - x) {
                let dx = (radius - (i.min(w - 1 - i) as f32 + 0.5)).max(0.);
                let cover = if dx > 0. && dy > 0. {
                    (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.)
                } else {
                    1.
                };
                blend(&mut buf[((y + j) * sw + x + i) as usize], color, cover);
            }
        }
    }
    /// Draws a premultiplied icon scaled with a good filter.
    pub fn image(&mut self, r: R, icon: &mut icons::Icon) {
        unsafe {
            GdiFlush();
        }
        let [x, y, w, _] = r.map(|n| self.px(n));
        if w <= 0 {
            return;
        }
        let picture = icon.sized(w as u32);
        let (sw, sh) = (self.w, self.h);
        let buf = self.data();
        for (i, j, p) in picture.enumerate_pixels() {
            let (dx, dy) = (x + i as i32, y + j as i32);
            let [red, green, blue, alpha] = p.0.map(u32::from);
            if alpha == 0 || dx < 0 || dy < 0 || dx >= sw || dy >= sh {
                continue;
            }
            let dst = &mut buf[(dy * sw + dx) as usize];
            let keep = 255 - alpha;
            let under = if *dst == EMPTY { 0 } else { *dst };
            let channel =
                |c: u32, shift: u32| (c + ((under >> shift) & 255) * keep / 255).min(255) << shift;
            *dst = channel(red, 16) | channel(green, 8) | channel(blue, 0);
        }
    }
    pub fn card(&mut self, r: R) {
        let [x, y, w, h] = r;
        self.rect(r, 0x41434c, 18);
        self.rect([x + 1, y + 1, w - 2, h - 2], 0x12141a, 17);
    }
    pub fn text(&mut self, r: R, s: &str, size: i32, c: u32, center: bool, bold: bool) {
        let weight = if bold { 650 } else { 400 };
        self.draw_text(r, s, size, c, center, weight);
    }
    /// An icon from the system icon font (Windows 10 and 11).
    pub fn glyph(&mut self, r: R, code: char, size: i32, c: u32) {
        self.draw_text(r, code.encode_utf8(&mut [0; 4]), size, c, true, 0);
    }
    // Weight 0 selects the icon font.
    fn draw_text(&mut self, r: R, s: &str, size: i32, c: u32, center: bool, weight: i32) {
        unsafe {
            let [x, y, w, h] = r.map(|n| self.px(n));
            let n = self.px(size);
            let f = *self.fonts.entry((n, weight)).or_insert_with(|| {
                CreateFontW(
                    -n,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as _,
                    0,
                    0,
                    CLEARTYPE_QUALITY as _,
                    0,
                    wide(if weight == 0 {
                        "Segoe MDL2 Assets"
                    } else {
                        "Segoe UI"
                    })
                    .as_ptr(),
                )
            });
            let prev = SelectObject(self.dc, f);
            SetTextColor(self.dc, bgr(c));
            let txt = wide(s);
            DrawTextW(
                self.dc,
                txt.as_ptr(),
                (txt.len() - 1) as i32,
                &mut RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX
                    | if center { DT_CENTER } else { 0 },
            );
            SelectObject(self.dc, prev);
        }
    }
    pub fn label(&mut self, r: R, s: &str, n: i32, c: u32) {
        self.text(r, s, n, c, true, true)
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: u32) {
        let l = (x - r) as i32;
        let t = (y - r) as i32;
        let b = (y + r) as i32;
        let right = (x + r) as i32;
        if l < 0 || t < 0 || right >= self.w || b >= self.h {
            return;
        }
        let w = self.w;
        let buf = self.data();
        let rr = r * r;
        let inside = (r - 1.).max(0.).powi(2);
        let inv = 1. / (rr - inside).max(0.01);
        for j in t..=b {
            let dy = (j as f32 - y).powi(2);
            let start = (j * w + l) as usize;
            for (ix, p) in buf[start..start + (right - l + 1) as usize]
                .iter_mut()
                .enumerate()
            {
                let dist = ((ix as i32 + l) as f32 - x).powi(2) + dy;
                if dist <= inside {
                    *p = c;
                } else if dist < rr {
                    *p = mix(*p, c, (rr - dist) * inv);
                }
            }
        }
    }
    pub fn scene(&mut self, mode: usize, accent: u32, t: f32, peak: f32) {
        use std::f32::consts::TAU;
        let (x, y) = (self.w as f32 * 0.5, self.h as f32 * 0.49);
        let u = (x * 0.965).min(y * 1.68);
        let light = mix(accent, 0xffffff, 0.87);
        let v = 1. + peak * 0.09;
        match mode {
            0 => {
                let rad = u * 0.119 * v;
                let lo = (x - rad).max(0.) as i32;
                let hi = ((x + rad) as i32).min(self.w);
                let w = self.w;
                let h = self.h;
                let buf = self.data();
                for j in ((y - rad).max(0.) as i32)..((y + rad) as i32).min(h) {
                    let dy = (j as f32 - y).powi(2);
                    for i in lo..hi {
                        let q = 1. - ((i as f32 - x).powi(2) + dy).sqrt() / rad;
                        if q > 0. {
                            let k = (j * w + i) as usize;
                            buf[k] = mix(buf[k], accent, 0.80 * q.powi(4));
                        }
                    }
                }
                self.dot(x, y, u * 0.015 * v, accent);
                self.dot(x, y, u * 0.011 * v, mix(accent, 0xffffff, 0.44));
                // Rotate a unit vector once per sample. Share harmonics between the
                // radius, tilt and colour terms rather than recomputing each angle.
                let (ds, dc) = (TAU / 148.).sin_cos();
                let (st, ct) = t.sin_cos();
                for j in 0..27 {
                    let f = j as f32 / 26.;
                    let edge = (0.13 + f * 2.88).sin().sqrt();
                    let (mut sa, mut ca) = (f * 0.19 + t * 0.06).sin_cos();
                    let (s1, c1) = (t + f * 1.52).sin_cos();
                    let (s2, c2) = (t + f * 3.32).sin_cos();
                    let (s3, c3) = (f * 6. - t * 2.).sin_cos();
                    for _ in 0..148 {
                        let ss = 2. * sa * ca;
                        let cc = ca * ca - sa * sa;
                        let sn = ss * ca + cc * sa;
                        let cs = cc * ca - ss * sa;
                        let r = (0.174
                            + 0.251 * f
                            + 0.05 * (sn * c1 + cs * s1)
                            + 0.024 * (cc * ct + ss * st))
                            * v;
                        let (sd, cd) = (t - 0.48 * f + 1.6 * (sa * ct + ca * st)).sin_cos();
                        let z = edge * (0.78 + 0.22 * (cs * cd - sn * sd));
                        let c = if ss * c3 + cc * s3 > 0.968 || j == 8 && z > 0.71 {
                            accent
                        } else {
                            light
                        };
                        self.dot(
                            x + r * ca * u * 1.12,
                            y + (r * sa * 0.92 + 0.031 * (cs * c2 - sn * s2)) * u,
                            0.56 + u * 0.00356 * z,
                            mix(0, c, z * z * 1.23),
                        );
                        (sa, ca) = (sa * dc + ca * ds, ca * dc - sa * ds);
                    }
                }
            }
            1 | 2 | 3 => {
                for j in 0..32 {
                    let f = j as f32 / 32.;
                    for i in 0..390 {
                        let a = i as f32 / 390.;
                        let q = TAU * a;
                        let (dx, dy) = match mode {
                            1 => (
                                x * 2. * a,
                                y + u
                                    * (0.27 * (f - 0.5)
                                        + 0.13 * (q + t + f * 2.).sin()
                                        + 0.078 * (q * 2. - t - f).cos())
                                    * v,
                            ),
                            2 => (
                                x + u * 0.43 * (q * 3. + t + f * 0.49).sin(),
                                y + u * 0.3 * v * (q * 4. + t * 0.67 + f * 0.6).cos(),
                            ),
                            _ => (
                                x + u * (q + f + t).cos() * f * 0.61,
                                y + u * (q + f + t).sin() * f * 0.39 * v,
                            ),
                        };
                        self.dot(
                            dx,
                            dy,
                            1. + self.scale,
                            mix(0, mix(accent, light, a), 0.18 + 0.77 * (f * 3.14).sin()),
                        );
                    }
                }
            }
            4 | 5 | 6 => {
                for i in 0..if mode == 5 { 400 } else { 1700 } {
                    let a = (i as f32 * 2.39996) + t * 0.1;
                    let p = (i as f32 * 0.38197 + t * (0.05 + (i % 7) as f32 * 0.014)).fract();
                    let (dx, dy) = match mode {
                        4 => (x + u * p * p * a.cos() * 1.14, y + u * p * p * a.sin()),
                        5 => {
                            let seed = (i as u32).wrapping_mul(2654435761);
                            let xx = ((seed ^ (seed >> 15)) % 10007) as f32 / 10007.;
                            let yy = ((seed.wrapping_mul(19349663) >> 8) % 8191) as f32 / 8191.;
                            (
                                2. * x * xx + 8. * (t * 0.68 + a).sin(),
                                2.04 * y * (yy + t * (0.024 + 0.07 * p)).fract(),
                            )
                        }
                        _ => (
                            x + u * p.sqrt() * (a + p * 7.).cos() * 0.68,
                            y + u * p.sqrt() * (a + p * 7.).sin() * 0.28 * v,
                        ),
                    };
                    self.dot(
                        dx,
                        dy,
                        0.9 + self.scale * p * 1.6,
                        if mode == 5 {
                            mix(0x647d9f, 0xffffff, p)
                        } else {
                            mix(0, mix(accent, light, (i % 8) as f32 / 8.), 0.12 + p * 0.88)
                        },
                    );
                }
            }
            7..=10 => {
                for i in 0..144 {
                    let a = TAU * i as f32 / 144.;
                    let n = 6.
                        + (10. + peak * 16.) * (a * 5. + t).sin().abs()
                        + 6. * (a * 11. - t).cos();
                    for j in 0..n as i32 {
                        let f = j as f32 / 32.;
                        let r = u * (0.21 + f * 0.23);
                        let (dx, dy) = match mode {
                            7 => (x + r * a.cos(), y + r * a.sin()),
                            8 => (x * i as f32 / 72., y + u * (0.2 - f * 0.43)),
                            9 => (
                                x + u * (a + t + f * 3.).cos() * 0.5,
                                y + u * (a + f).sin() * 0.31,
                            ),
                            _ => (
                                x + u * (i as f32 / 144. - 0.5),
                                y + u * (0.08 * (a * 3. + t).sin() - 0.15 * f),
                            ),
                        };
                        self.dot(dx, dy, 1. + self.scale * 1.6, mix(accent, light, 1. - f));
                    }
                }
            }
            _ => {}
        }
    }
}
