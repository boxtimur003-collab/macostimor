//! A stack of illuminated, satin-like folds. The result is baked into the image.
use super::prism::mix;
fn curve(v: f32) -> f32 {
    let q = v.clamp(0., 1.);
    q * q * (3. - 2. * q)
}
fn halo(v: f32) -> f32 {
    1. / (1. + v * v)
}
pub fn render(w: i32, h: i32) -> Vec<u32> {
    let mut out = Vec::with_capacity((w * h) as usize);
    for j in 0..h {
        let y = j as f32 / h as f32;
        let t = (y - 0.20) * 3.25;
        let arch = (t.cos() - 1.) * 0.18;
        let layers = [
            (0.25 + arch - 0.065 * y, 0xf5ebdf, 0x92745d, 0x583929),
            (0.57 + arch - 0.18 * y, 0xfff2d9, 0x907c6a, 0x3e302d),
            (
                0.91 - 0.51 * y + 0.082 * (6.1 * y + 0.82).cos(),
                0xfdf6ee,
                0x90807a,
                0x2f292c,
            ),
            (
                1.11 - 0.44 * y + 0.047 * (5.2 * y).cos(),
                0xfaf2df,
                0x98969c,
                0x393844,
            ),
            (
                1.37 - 0.61 * y - 0.054 * (6.6 * y).cos(),
                0xe2e8ee,
                0x738697,
                0x25364b,
            ),
        ];
        for i in 0..w {
            let x = i as f32 / w as f32;
            let mut c = mix(0x875a3a, 0xf3ddc8, curve(x * 3.2 + y * 0.21));
            for (k, (edge, hilight, mid, shadow)) in layers.iter().enumerate() {
                let d = x - edge;
                let facing = y - 0.4 * x + 0.21 * k as f32;
                let base = mix(*shadow, *mid, curve(facing * 0.8) * 0.82);
                let mut layer = mix(base, *hilight, halo(d * 9.) * (0.78 + 0.18 * y));
                layer = mix(layer, *hilight, halo(d * 145.) * 0.92);
                layer = mix(layer, *shadow, halo((d - 0.018) * 35.) * 0.14);
                c = mix(c, *shadow, halo(d * 11.) * 0.63);
                c = mix(c, *hilight, halo(d * 333.) * 0.8);
                c = mix(c, layer, curve(d * 550. + 0.5));
            }
            let seed = ((i + j * w) as u32).wrapping_mul(2654435761);
            out.push(mix(
                c,
                if seed & 128 == 0 { 0xffffff } else { 0 },
                ((seed >> 25) as f32) / 19000.,
            ));
        }
    }
    out
}
#[test]
fn film_is_wide() {
    let px = render(300, 120);
    assert_eq!(px.len(), 36000);
    assert_ne!(px[0], px[260]);
}
