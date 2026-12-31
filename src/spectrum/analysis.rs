//! Hann-windowed real audio. The renderer only receives 48 energy values.
use std::f32::consts::TAU;

pub const BANDS: usize = 48;
pub const N: usize = 1024;
pub const RATE: usize = 24_000;
pub type Levels = [f32; BANDS];

pub struct Analyzer {
    window: [f32; N],
    twiddle: [(f32, f32); N / 2],
    map: [(usize, usize); BANDS],
    previous: Levels,
}
impl Analyzer {
    pub fn new() -> Self {
        // At least one bin per band. More detail for bass, broader treble bands.
        let edge = |i: usize| i + 1 + (400. * (i as f32 / BANDS as f32).powf(3.0)).round() as usize;
        Self {
            window: std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()),
            twiddle: std::array::from_fn(|i| (-TAU * i as f32 / N as f32).sin_cos()),
            map: std::array::from_fn(|i| (edge(i), edge(i + 1))),
            previous: [0.; BANDS],
        }
    }
    pub fn frame(&mut self, pcm: &[u8; N * 2]) -> Levels {
        let mut a = [(0f32, 0f32); N];
        for (i, pair) in pcm.chunks_exact(2).enumerate() {
            let j = i.reverse_bits() >> (usize::BITS - N.ilog2());
            a[j].0 = i16::from_le_bytes([pair[0], pair[1]]) as f32 * self.window[i] / 32768.;
        }
        let mut step = 2;
        while step <= N {
            for group in a.chunks_exact_mut(step) {
                let (low, high) = group.split_at_mut(step / 2);
                for (j, (x, y)) in low.iter_mut().zip(high).enumerate() {
                    let (s, c) = self.twiddle[j * (N / step)];
                    let v = (y.0 * c - y.1 * s, y.0 * s + y.1 * c);
                    *y = (x.0 - v.0, x.1 - v.1);
                    x.0 += v.0;
                    x.1 += v.1;
                }
            }
            step *= 2;
        }
        for (i, &(left, right)) in self.map.iter().enumerate() {
            let power = a[left..right]
                .iter()
                .map(|(x, y)| x * x + y * y)
                .fold(0., f32::max);
            let scale = 4. / N as f32;
            let db = 10. * (power * scale * scale).max(1e-10).log10();
            let level = ((db + 70.) / 70.).clamp(0., 1.);
            let v = &mut self.previous[i];
            *v += (level - *v) * if level > *v { 0.83 } else { 0.25 };
            if *v < 0.003 {
                *v = 0.
            }
        }
        self.previous
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn energy_and_release() {
        let mut a = Analyzer::new();
        let zero = [0; N * 2];
        assert_eq!(a.frame(&zero), [0.; BANDS]);
        let mut pcm = [0; N * 2];
        for (i, p) in pcm.chunks_exact_mut(2).enumerate() {
            let x = (TAU * 8. * i as f32 / N as f32).sin() * 28000.;
            p.copy_from_slice(&(x as i16).to_le_bytes())
        }
        let spectrum = a.frame(&pcm);
        let peak = (0..BANDS)
            .max_by(|&x, &y| spectrum[x].total_cmp(&spectrum[y]))
            .unwrap();
        assert!((a.map[peak].0..a.map[peak].1).contains(&8));
        assert!(spectrum[peak] > 0.75 && spectrum[40] < 0.01);
        for _ in 0..28 {
            a.frame(&zero);
        }
        assert_eq!(a.previous, [0.; BANDS]);
    }
    #[test]
    fn ranges() {
        let a = Analyzer::new();
        assert!(a.map.iter().all(|&(i, j)| i < j && j < N / 2));
        for w in a.map.windows(2) {
            assert_eq!(w[0].1, w[1].0)
        }
    }
}
