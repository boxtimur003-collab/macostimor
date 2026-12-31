//! Cairo draws directly into GTK's backing surface. No per-frame SVGs or textures.
use super::{
    analysis::{Levels, BANDS},
    Widget,
};
use std::f64::consts::TAU;
#[cfg_attr(target_os = "linux", link(name = "cairo"))]
extern "C" {
    fn cairo_set_source_rgba(c: Widget, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_source(c: Widget, p: Widget);
    fn cairo_paint(c: Widget);
    fn cairo_arc(c: Widget, x: f64, y: f64, r: f64, start: f64, end: f64);
    fn cairo_fill(c: Widget);
    fn cairo_stroke(c: Widget);
    fn cairo_set_line_width(c: Widget, t: f64);
    fn cairo_set_line_cap(c: Widget, cap: i32);
    fn cairo_line_to(c: Widget, x: f64, y: f64);
    fn cairo_move_to(c: Widget, x: f64, y: f64);
    fn cairo_pattern_create_radial(x: f64, y: f64, r: f64, x2: f64, y2: f64, r2: f64) -> Widget;
    fn cairo_pattern_add_color_stop_rgba(p: Widget, offset: f64, r: f64, g: f64, b: f64, a: f64);
    fn cairo_pattern_destroy(p: Widget);
}
type Color = [f64; 3];
const PALETTES: [[Color; 2]; 3] = [
    [[0.17, 0.98, 0.78], [0.44, 0.53, 1.]],
    [[1., 0.74, 0.35], [1., 0.26, 0.43]],
    [[0.98, 0.99, 1.], [0.58, 0.76, 0.94]],
];
fn mix(a: Color, b: Color, f: f64) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
}
unsafe fn color(c: Widget, rgb: Color, a: f64) {
    cairo_set_source_rgba(c, rgb[0], rgb[1], rgb[2], a)
}
unsafe fn bloom(c: Widget, x: f64, y: f64, r: f64, t: Color, alpha: f64) {
    let p = cairo_pattern_create_radial(x, y, 0., x, y, r);
    for (f, v) in [(0., 1.), (0.5, 0.39), (1., 0.)] {
        cairo_pattern_add_color_stop_rgba(p, f, t[0], t[1], t[2], alpha * v);
    }
    cairo_set_source(c, p);
    cairo_paint(c);
    cairo_pattern_destroy(p);
}
fn band(levels: &Levels, t: f64) -> f64 {
    let p = t.clamp(0., 1.) * (BANDS - 1) as f64;
    let i = p as usize;
    let f = p.fract();
    levels[i] as f64 * (1. - f) + levels[(i + 1).min(BANDS - 1)] as f64 * f
}
pub(super) unsafe fn draw(
    c: Widget,
    w: f64,
    h: f64,
    levels: &Levels,
    scene: usize,
    palette: usize,
) {
    let [a, b] = PALETTES[palette];
    let (x, y) = (w * 0.5, h * 0.5);
    let s = w.min(h);
    let bass = levels[..8].iter().sum::<f32>() as f64 / 8.;
    let energy = levels.iter().sum::<f32>() as f64 / BANDS as f64;
    color(c, [0.024, 0.029, 0.062], 1.);
    cairo_paint(c);
    bloom(c, w * 0.37, y, w * 0.54, a, 0.045 + energy * 0.11);
    bloom(c, w * 0.67, y, w * 0.47, b, 0.08 + energy * 0.12);
    cairo_set_line_cap(c, 1);
    match scene {
        0 => {
            // A band-driven torus. Identical audio yields the same frame.
            let r = s * (0.265 + bass * 0.045);
            bloom(c, x, y, s * 0.47, mix(a, b, 0.5), 0.11 + 0.12 * bass);
            for j in 0..180 {
                let t = j as f64 / 180.;
                let theta = t * TAU;
                let (sn, cs) = theta.sin_cos();
                let freq = (2. * t - 1.).abs();
                let v = band(levels, freq);
                let tint = mix(a, b, 0.5 - 0.5 * cs);
                let k = (theta * 3. + bass * 3.).sin();
                let bend = (theta * 5. - 3. * energy).cos();
                for i in -5..=5 {
                    let rad = i as f64 / 5.;
                    let amplitude = 0.035 + 0.062 * v + 0.016 * bend;
                    let arm = r + s * (amplitude * rad + 0.028 * k + v * 0.046 * bend);
                    let dx = x + arm * sn;
                    let dy = y + arm * cs;
                    let falloff = 1. - 0.65 * rad.abs();
                    color(c, tint, falloff * (0.49 + 0.48 * v));
                    cairo_arc(
                        c,
                        dx,
                        dy,
                        (s / 250.).clamp(1., 4.) * (0.68 + 0.47 * v) * falloff,
                        0.,
                        TAU,
                    );
                    cairo_fill(c);
                }
            }
        }
        1 => {
            let spacing = (w * 0.82 / BANDS as f64).min(s * 0.058);
            let width = spacing * 0.52;
            cairo_set_line_width(c, width);
            for (i, &e) in levels.iter().enumerate() {
                let u = x + (i as f64 - (BANDS - 1) as f64 * 0.5) * spacing;
                let height = e as f64 * h * 0.63 + 0.5;
                let base = h * 0.69;
                let tint = mix(a, b, i as f64 / (BANDS - 1) as f64);
                color(c, tint, 0.52 + 0.48 * e as f64);
                cairo_move_to(c, u, base);
                cairo_line_to(c, u, base - height);
                cairo_stroke(c);
                color(c, tint, 0.12);
                cairo_move_to(c, u, base + width * 2.);
                cairo_line_to(c, u, base + width * 2. + height * 0.27);
                cairo_stroke(c);
            }
        }
        _ => {
            // Multiple contours through the same spectrum, anchored at the edges.
            for j in 0..25 {
                let v = j as f64 / 24.;
                let bright = 1. - (2. * v - 1.).abs();
                color(c, mix(a, b, v), 0.18 + 0.65 * bright);
                cairo_set_line_width(c, if j == 12 { 2.1 } else { 1. });
                for k in 0..=320 {
                    let t = k as f64 / 320.;
                    let envelope = (t * TAU * 0.5).sin();
                    let p = t + 0.05 * (v - 0.5);
                    let level = 0.25 * band(levels, p - 0.022)
                        + 0.5 * band(levels, p)
                        + 0.25 * band(levels, p + 0.022);
                    let wave = (t * TAU * 1.6 + v * 3.4 + bass * 2.).sin() * (0.05 + level * 0.22)
                        + (t * TAU * 3.3 - v * 4.).sin() * (energy * 0.085)
                        + 0.12 * (v - 0.5);
                    let u = w * (0.06 + 0.88 * t);
                    let z = y + envelope * wave * h;
                    if k == 0 {
                        cairo_move_to(c, u, z)
                    } else {
                        cairo_line_to(c, u, z)
                    }
                }
                cairo_stroke(c);
            }
        }
    }
}
