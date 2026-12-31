//! Offline landscape renderer. No frames are generated during a live session.
use super::prism::mix;
fn hash(i: i32) -> f32 {
    let mut v = (i as u32).wrapping_mul(0x9E3779B1);
    v ^= v >> 16;
    v = v.wrapping_mul(0x85ebca6b);
    v ^= v >> 13;
    (v >> 8) as f32 / 16777216.0
}
fn smooth(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn noise(x: f32) -> f32 {
    let i = x.floor() as i32;
    hash(i) + (hash(i + 1) - hash(i)) * smooth(x - i as f32)
}
fn haze(x: f32) -> f32 {
    1. / (1. + x * x)
}
fn ridge(x: f32, seed: f32) -> f32 {
    let mut f = 4.;
    let mut v = 0.;
    for _ in 0..10 {
        v += (noise(seed + x * f) - 0.5) / f;
        f *= 2.14;
    }
    v
}
pub fn render(w: i32, h: i32, night: bool) -> Vec<u32> {
    let mut data = vec![0; (w * h) as usize];
    let [zenith, middle, low, sun, water, deep, far, mid, close, near] = if night {
        [
            0x0b1635, 0x293d76, 0xb0839c, 0xffe6c1, 0x637da6, 0x142752, 0x5e5584, 0x373e75,
            0x181e49, 0x0c1026,
        ]
    } else {
        [
            0x3c7ac5, 0x9fcddd, 0xffc1a0, 0xfff0cc, 0x86bbca, 0x125781, 0xb98d9b, 0x5a7899,
            0x1d526e, 0x093149,
        ]
    };
    let aspect = w as f32 / h as f32;
    for i in 0..w {
        let x = i as f32 / w as f32;
        let dx = (x - 0.654) * aspect;
        // Precompute folds once per column. The wallpaper is rendered at build time.
        let curtain =
            0.235 + 0.078 * (x * 8.6 + 1.).cos() + 0.028 * (x * 23.).sin() + 0.025 * ridge(x, 92.);
        let stream = 0.48 + 0.28 * noise(x * 72.) + 0.17 * noise(x * 315.) + 0.07 * noise(x * 762.);
        let profiles = [
            0.508 - 0.16 * (1. - smooth(x / 0.61)) + ridge(x, 12.) * 0.23,
            0.582 - 0.191 * smooth((x - 0.59) / 0.38) + ridge(x, 76.) * 0.32,
            0.63 - 0.28 * (1. - smooth((x + 0.12) / 0.57)) + ridge(x, 29.) * 0.29,
            0.83 - 0.38 * smooth((x - 0.58) / 0.61) + ridge(x, 45.) * 0.39,
            1.13 - 0.50 * (1. - smooth((x + 0.14) / 0.68)) + ridge(x, 152.) * 0.40,
        ];
        for j in 0..h {
            let y = j as f32 / h as f32;
            let seed = i + j * w;
            let dist = (dx * dx + (y - 0.335).powi(2)).sqrt();
            let mut col = mix(zenith, middle, smooth(y * 2.08));
            col = mix(col, low, smooth((y - 0.196) / 0.32));
            col = mix(col, sun, 0.40 * haze(dist * 5.) + 0.28 * haze(dist * 18.));
            if night {
                let d = curtain - y;
                let wave = smooth((d + 0.033) * 29.) * haze(d * 7.) * stream;
                let glow = mix(0x24d4bc, 0x68a6ff, smooth((x - 0.44) * 2.1));
                col = mix(col, glow, wave * (0.39 + 0.37 * haze(d * 31.)));
                col = mix(
                    col,
                    0x8377ef,
                    smooth(d * 9.) * stream * haze(d * 4.5) * 0.43,
                );
            }
            if night && hash(seed) > 0.99972 {
                col = mix(col, 0xe6e5ff, 0.52 * smooth((0.42 - y) * 5.));
            }
            col = mix(col, sun, smooth((0.041 - dist) * h as f32));
            let v = y - 0.51;
            if v >= 0. {
                let r = noise(y * 1202. + x * 14.) * 0.5 + noise(y * 405. + x * 5.) * 0.5;
                col = mix(water, deep, smooth(v * 2.) * 0.89 + 0.08 * r);
                col = mix(col, low, haze(v * 14.) * (0.6 - 0.28 * r));
                if night {
                    col = mix(
                        col,
                        0x31c8b9,
                        0.22 * haze((v + curtain - 0.51) * 6.) * stream * r,
                    );
                }
                let refx = dx + (noise(1208. * y) - 0.5) * (0.043 + 0.31 * v);
                col = mix(
                    col,
                    sun,
                    haze(refx / (0.019 + v * 0.29))
                        * (0.8 - v)
                        * (0.36 + 1.4 * smooth((r - 0.52) * 4.)),
                );
            }
            for (k, (base, end)) in [
                (far, 0.51),
                (mid, 0.542),
                (close, 0.621),
                (mix(close, near, 0.45), 0.797),
                (near, 1.1),
            ]
            .iter()
            .enumerate()
            {
                let coast = *end + (k as f32 * 0.0007) * (noise(x * 72.) - 0.5);
                let start = profiles[k];
                if y < start || start > coast {
                    continue;
                }
                if y <= coast {
                    let depth = (y - start) / (coast - start + 0.001);
                    let fog = if k == 4 { 0. } else { 0.15 * smooth(depth) };
                    col = mix(*base, water, fog);
                    col = mix(col, sun, 0.105 * haze(dx * 2.5) * (1. - depth));
                } else if y - coast < 0.08 {
                    let band = (y - coast) / (coast - start + 0.006);
                    col = mix(col, *base, 0.28 * haze(band * 3.) * haze((y - coast) * 48.));
                }
            }
            let grain = hash(seed) - 0.5;
            data[seed as usize] = mix(
                col,
                if grain > 0. { 0xffffff } else { 0 },
                grain.abs() * 0.022,
            );
        }
    }
    data
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coast_has_two_palettes() {
        let d = render(192, 108, false);
        let n = render(192, 108, true);
        assert_eq!(d.len(), 192 * 108);
        assert!(d.iter().zip(n.iter()).filter(|(a, b)| a != b).count() > 19500);
        assert!(d.iter().all(|v| *v <= 0xffffff));
    }
}
