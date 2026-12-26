use super::*;
fn noise(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    ((n ^ (n >> 16)) & 65535) as f32 / 65535.
}
fn band(p: f32) -> f32 {
    let q = p.floor() as i32 as u32;
    let t = p - p.floor();
    let k = t * t * (3. - 2. * t);
    noise(q) * (1. - k) + noise(q.wrapping_add(1)) * k
}
pub fn sky(style: usize, w: i32, h: i32) -> Vec<u32> {
    let mut pixels = vec![0; (w * h) as usize];
    let cols: Vec<_> = (0..w)
        .map(|i| {
            let x = i as f32 / w as f32;
            let cur = 0.37
                + 0.12 * (8.2 * x - 0.8).cos()
                + 0.084 * (14. * x + 0.9).sin()
                + 0.027 * (37. * x).sin();
            let light = 0.27 + 0.33 * band(x * 38.) + 0.31 * band(x * 136.) + 0.11 * band(x * 390.);
            let ridge = 0.60
                + 0.055 * (x * 9. - 1.).sin()
                + 0.06 * band(x * 8.)
                + 0.028 * band(x * 41.)
                + 0.014 * band(x * 158.)
                + 0.003 * band(x * 793.);
            (x, cur, light, ridge)
        })
        .collect();
    for j in 0..h {
        let y = j as f32 / h as f32;
        let water = y > 0.745;
        let v = if water {
            0.745 - (y - 0.745) * 1.47 + noise(j as u32) * 0.012
        } else {
            y
        };
        let shift = if water {
            ((noise(j as u32 * 37) - 0.5) * w as f32 * (0.003 + (y - 0.745) * 0.16)) as i32
        } else {
            0
        };
        for i in 0..w {
            let (x, cur, k, ridge) = cols[(i + shift).clamp(0, w - 1) as usize];
            let grain = noise((j * w + i) as u32);
            let c = match style {
                1 => {
                    let mut c = mix(0x060f29, 0x414c95, v * 1.29 + 0.12 * (x * 6.).sin());
                    let p = cur - v;
                    let bright = if p < 0. {
                        1. / (1. + p * p * 680.)
                    } else {
                        1. / (1. + p * p * 21.)
                    };
                    let hue = mix(
                        0x57ffda,
                        0x8874ff,
                        (p.max(0.) * 2.7 + 0.25 * (x * 10.).sin()).clamp(0., 1.),
                    );
                    c = mix(
                        c,
                        hue,
                        k * bright * (0.6 + 0.35 * (x * 7. + 3.).sin().abs()),
                    );
                    c = mix(c, 0xb6fff2, 0.44 * k / (1. + p * p * 2000.));
                    if grain > 0.9991 {
                        c = mix(c, 0xffffff, 0.32 + 0.55 * noise((i + 11 * j) as u32));
                    }
                    if v > ridge {
                        c = mix(0x0f1837, 0x273c59, ((0.71 - v) * 7.).max(0.));
                        if v - ridge < 0.008 * band(x * 130.) {
                            c = mix(c, 0x869bbd, 0.41);
                        }
                    }
                    if v > 0.676
                        + 0.031 * (x * 11.).sin()
                        + 0.009 * band(x * 90.)
                        + 0.007 * band(x * 900.)
                    {
                        c = 0x060e20;
                    }
                    if water {
                        c = mix(
                            0x030916,
                            c,
                            (0.31 + 0.20 * noise(j as u32)) * (1. - (y - 0.74) * 2.),
                        );
                    }
                    c
                }
                2 | 3 => {
                    let (xa, ya) = if style == 2 {
                        (x + 0.01, y + 0.43)
                    } else {
                        (x - 0.22, y + 0.3)
                    };
                    let r = (xa * xa * 2.3 + ya * ya).sqrt();
                    let b = (((x - 1.08).powi(2) * 2.3 + (y - 1.32).powi(2)).sqrt() - 0.94).abs();
                    let mut c = mix(
                        0x060a18,
                        0x28275c,
                        0.5 / (1. + (r - 1.).powi(2) * 13.) + 0.5 / (1. + b * b * 12.),
                    );
                    for (d, col) in [
                        ((r - 0.94).abs(), 0x649dff),
                        (b, 0xb77bff),
                        ((r - 1.06).abs(), 0x3569dd),
                    ] {
                        c = mix(c, col, 0.57 / (1. + d * d * 395.));
                        c = mix(c, 0xe3efff, 0.92 / (1. + d * d * 99000.));
                    }
                    c
                }
                4 => {
                    let dx = x - 0.51;
                    let dy = y - 0.5;
                    let r = dx * dx * 2.7 + dy * dy;
                    let q = dy + dx * 0.18 + 0.025 * (16. * dx).sin();
                    let mut c = mix(
                        0x020208,
                        0xa65e3b,
                        0.66 / (1. + q * q * 350.) / (1. + r * 3.),
                    );
                    c = mix(c, 0xffdbaf, 0.9 / (1. + q * q * 13900.) / (1. + r * 4.));
                    c = mix(c, 0xffdfa8, 0.87 / (1. + (r - 0.056).powi(2) * 13600.));
                    if r < 0.053 && q < 0.015 {
                        c = 0x020104;
                    }
                    if grain > 0.9995 && r > 0.06 {
                        c = mix(c, 0xffffff, 0.52);
                    }
                    c
                }
                _ => 0x020203,
            };
            pixels[(j * w + i) as usize] = c;
        }
    }
    pixels
}
impl Surface {
    pub fn bitmap(&mut self, r: R, pix: &[u32], w: i32, h: i32) {
        if pix.len() < (w * h) as usize {
            return;
        }
        let [x, y, a, b] = r.map(|n| self.px(n));
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            let hd = &mut info.bmiHeader;
            hd.biSize = size_of::<BITMAPINFOHEADER>() as _;
            hd.biWidth = w;
            hd.biHeight = -h;
            hd.biPlanes = 1;
            hd.biBitCount = 32;
            let _previous = SetStretchBltMode(self.dc, HALFTONE as i32);
            SetBrushOrgEx(self.dc, 0, 0, null_mut());
            StretchDIBits(
                self.dc,
                x,
                y,
                a,
                b,
                0,
                0,
                w,
                h,
                pix.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            SetStretchBltMode(self.dc, _previous);
        }
    }
    pub fn glass(&mut self, r: R, tint: u32, rad: i32) {
        unsafe {
            GdiFlush();
        }
        let [x, y, w, h] = r.map(|n| self.px(n));
        let radius = self.px(rad).max(1) as f32;
        let sw = self.w;
        let sh = self.h;
        let buf = self.data();
        for j in 0..h {
            if y + j < 0 || y + j >= sh {
                continue;
            }
            let v = j as f32 / h as f32;
            let d = (radius - (j.min(h - j - 1) as f32 + 0.5)).max(0.);
            let off = (radius - (radius * radius - d * d).max(0.).sqrt()).round() as i32;
            let c = mix(mix(0x202126, tint, 0.12), 0x08090c, v.sqrt() * 0.92);
            let border = mix(0x65656b, 0x2d2e35, v);
            for i in off..w - off {
                if x + i < 0 || x + i >= sw {
                    continue;
                }
                let edge = i == off || i == w - off - 1 || j == 0 || j == h - 1;
                let col = if edge {
                    border
                } else if j < 3 {
                    mix(c, 0xffffff, 0.055)
                } else {
                    c
                };
                buf[((y + j) * sw + x + i) as usize] = col;
            }
        }
    }
    pub fn art(&mut self, r: R, accent: u32, kind: usize) {
        let [x, y, w, h] = r.map(|n| self.px(n));
        let sw = self.w;
        let sh = self.h;
        unsafe {
            GdiFlush();
        }
        let buf = self.data();
        for j in 0..h {
            for i in 0..w {
                if x + i < 0 || x + i >= sw || y + j < 0 || y + j >= sh {
                    continue;
                }
                let u = i as f32 / w as f32 - 0.5;
                let v = j as f32 / h as f32 - 0.48;
                let grain = noise((j * w + i) as u32);
                let edge =
                    (u.abs() - 0.41).max(0.).powi(2) + ((v - 0.02).abs() - 0.41).max(0.).powi(2);
                if edge > 0.0081 {
                    continue;
                }
                let rr = (u * u + v * v).sqrt();
                let a = v.atan2(u);
                let t = rr - 0.29 - 0.057 * (3. * a + v).sin() - 0.028 * (a * 5.).cos();
                let mut col = mix(0x100b12, accent, 0.14 / (1. + rr * rr * 7.));
                if kind == 1 {
                    col = mix(col, accent, (0.18 + grain * 0.44) / (1. + t * t * 19.));
                    let k = (v + 0.05 + u * 0.36) * 3.9;
                    let p = ((u - 0.019 * (k * 14.).cos()) * 1.6).abs() + v * 0.28;
                    if p < 0.21 && v > -0.15 || u * u + (v + 0.19).powi(2) < 0.013 {
                        col = mix(0x140c19, 0xe4c7b9, ((u + 0.37) * 3.).max(0.) * grain * 0.8);
                    }
                } else {
                    col = mix(col, accent, 0.94 / (1. + t * t * 78.));
                    col = mix(col, 0xffeee1, (0.45 + grain * 0.59) / (1. + t * t * 1550.));
                    col = mix(col, 0xffd5c1, 0.78 / (1. + rr * rr * 270.));
                }
                buf[((j + y) * sw + i + x) as usize] = col;
            }
        }
    }
    pub fn stroke(&mut self, x: f32, y: f32, x2: f32, y2: f32, width: f32, c: u32) {
        let z = self.scale;
        let count = (((x - x2).abs().max((y - y2).abs())) * z).ceil().max(1.) as usize;
        for i in 0..=count {
            let f = i as f32 / count as f32;
            self.dot(
                (x + f * (x2 - x)) * z,
                (y + f * (y2 - y)) * z,
                width * z + 0.5,
                c,
            );
        }
    }
}
