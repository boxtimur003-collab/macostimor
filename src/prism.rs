use super::*;
// Smooth, overlapping folds. Render once when the monitor or profile changes.
pub fn wallpaper(w: i32, h: i32) -> Vec<u32> {
    let mut out = vec![0; (w * h) as usize];
    let fade = |v: f32| {
        let a = v.clamp(0., 1.);
        a * a * (3. - 2. * a)
    };
    for j in 0..h {
        let y = j as f32 / h as f32;
        let edge = 0.68 - 0.50 * y + 0.14 * (5.2 * y + 0.26).sin();
        for i in 0..w {
            let x = i as f32 / w as f32;
            let mut p = mix(0x331880, 0x6763e5, fade(x * 1.4 + y * 0.68));
            p = mix(p, 0xfa79b0, fade(x * 1.42 - y * 0.54 + 0.1));
            p = mix(p, 0xffcb96, fade(x * 2.7 - y * 0.7 - 1.42));
            let d = x - edge;
            let light = |q: f32| 1. / (1. + q * q);
            p = mix(p, 0xffced7, light(d * 3.6) * 0.46);
            for (dx, slope, base, glow) in [
                (0.25, 0.12, 0xff7654, 0xffd791),
                (0.14, 0.08, 0xeb276d, 0xffbda9),
                (0.07, 0.02, 0xae1c8b, 0xff89bd),
                (-0.02, -0.05, 0x5426ac, 0xe68cfd),
                (-0.12, -0.11, 0x3027b0, 0x989cff),
                (-0.23, -0.19, 0x0d4ed4, 0x58ecff),
                (-0.36, -0.27, 0x132c9b, 0x6bbaff),
            ] {
                let u = dx - d + slope * (y - 0.3);
                let a = fade((u + 0.0015) * 360.);
                if a > 0. {
                    let t = light(u * (9. + y * 4.));
                    let mut c = mix(base, glow, 0.8 * t);
                    c = mix(c, 0xfffaff, light(u * 230.) * 0.46);
                    c = mix(c, 0x0d1248, fade(y * 1.34 - 0.29) * 0.55);
                    p = mix(p, c, a);
                }
            }
            let v = y - (0.96 - 0.53 * x + 0.087 * (6.4 * x - 0.16).sin());
            for (shift, base, glow) in [
                (0.0, 0x532ab6, 0xff83c4),
                (0.11, 0x2028ad, 0xb898ff),
                (0.21, 0x0a347e, 0x3ccafa),
            ] {
                let u = v - shift * (1.72 - x);
                if u > 0. {
                    let c = mix(base, glow, light(u * 9.) * 0.94);
                    let c = mix(c, 0x071447, fade(u * 2.7) * 0.83);
                    p = mix(p, c, fade(u * 300.));
                }
            }
            let seed = ((i + j * w) as u32).wrapping_mul(2654435761);
            out[(j * w + i) as usize] = mix(
                p,
                if seed & 128 == 0 { 0xffffff } else { 0 },
                ((seed >> 25) as f32) / 19000.,
            );
        }
    }
    out
}
impl Desk {
    // Tint from the static wallpaper. No live blur or GPU compositing needed.
    pub fn material(&mut self, r: R, radius: i32, tint: u32, amount: f32) {
        let amount = if self.c.solid || self.photo.is_empty() {
            0.
        } else {
            amount
        };
        let [x, y, w, h] = r.map(|n| self.s.px(n));
        let (sw, sh) = (self.s.w, self.s.h);
        let rad = self.s.px(radius).min(w / 2).min(h / 2) as f32;
        unsafe {
            GdiFlush();
        }
        let buf = self.s.data();
        for j in (-y).max(0)..h.min(sh - y) {
            let t = j as f32 / h as f32;
            let base = mix(tint, 0xffffff, 0.046 * (1. - t));
            let dy = (rad - j.min(h - j - 1) as f32 - 0.5).max(0.);
            let off = (rad - (rad * rad - dy * dy).max(0.).sqrt()).round() as i32;
            for i in off.max(-x)..(w - off).min(sw - x) {
                let k = ((y + j) * sw + x + i) as usize;
                let mut col = base;
                if amount > 0. {
                    let dist = (self.photo.len() - k - 1).min(k).min((sw * 12) as usize);
                    let soft = mix(
                        self.photo[k],
                        mix(self.photo[k - dist], self.photo[k + dist], 0.5),
                        0.64,
                    );
                    col = mix(base, soft, amount);
                }
                if radius > 0 && (i == off || i == w - off - 1 || j == 0 || j == h - 1) {
                    col = mix(col, 0xffffff, 0.32 - 0.21 * t);
                }
                buf[k] = col;
            }
        }
    }
    pub fn shadow(&mut self, r: R, rad: i32) {
        let [x, y, w, h] = r.map(|n| self.s.px(n));
        let (sw, sh) = (self.s.w, self.s.h);
        let radius = self.s.px(rad);
        let blur = self.s.px(18).max(1);
        let dy = self.s.px(5);
        unsafe {
            GdiFlush();
        }
        let buf = self.s.data();
        let band = radius + dy;
        for j in (-y).max(-blur)..(sh - y).min(h + blur + dy) {
            let mut i = (-x).max(-blur);
            let ry = (radius - (j - dy).min(h - 1 - j + dy)).max(0);
            while i < (sw - x).min(w + blur) {
                if j >= band && j < h - band && i >= band && i < w - band {
                    i = w - band;
                    continue;
                }
                let rx = (radius - i.min(w - 1 - i)).max(0);
                let dist = ((rx * rx + ry * ry) as f32).sqrt() - radius as f32;
                let weight = (1. - dist.max(0.) / blur as f32).max(0.);
                if weight > 0. {
                    let k = ((y + j) * sw + x + i) as usize;
                    let old = if buf[k] != EMPTY {
                        buf[k]
                    } else {
                        self.photo.get(k).copied().unwrap_or(0x08091a)
                    };
                    buf[k] = mix(old, 0x080714, 0.46 * weight * weight);
                }
                i += 1;
            }
        }
    }
}
