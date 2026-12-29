pub fn mix(a: u32, b: u32, v: f32) -> u32 {
    let n = (v.clamp(0., 1.) * 256.) as u32;
    let ch = |mask| (((a & mask) * (256 - n) + (b & mask) * n) >> 8) & mask;
    ch(0xff00ff) | ch(0xff00)
}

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
