//! Small SVG surfaces. Re-render only when the displayed values change.
use std::f64::consts::TAU;
use std::fmt::Write;
pub struct Reading {
    pub year: u32,
    pub hour: u32,
    pub minute: u32,
    pub weekday: usize,
    pub month: usize,
    pub day: u32,
    pub ram: Option<(u64, u64)>,
    pub power: Option<u32>,
    pub cpu: Option<u32>,
    pub left: u32,
    pub minutes: u32,
    pub running: bool,
    pub track: String,
    pub artist: String,
    pub playing: bool,
    pub elapsed: u64,
    pub duration: u64,
}
impl Default for Reading {
    fn default() -> Self {
        Self {
            year: 2026,
            hour: 17,
            minute: 57,
            weekday: 4,
            month: 7,
            day: 16,
            ram: Some((8200000, 16300000)),
            power: Some(86),
            cpu: Some(21),
            left: 1500,
            minutes: 25,
            running: false,
            track: "Музыка".into(),
            artist: "Выберите запись".into(),
            playing: false,
            elapsed: 79,
            duration: 229,
        }
    }
}
fn timestamp(v: u64) -> String {
    if v >= 3600 {
        format!("{}:{:02}:{:02}", v / 3600, v % 3600 / 60, v % 60)
    } else {
        format!("{}:{:02}", v / 60, v % 60)
    }
}
pub(crate) fn escape(t: &str, n: usize) -> String {
    let mut it = t.chars().filter(|ch| !ch.is_control());
    let mut text = it.by_ref().take(n).collect::<String>();
    if it.next().is_some() {
        text.push('…')
    }
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn point(r: f64, t: f64) -> (f64, f64) {
    let a = t * TAU;
    (100. + a.sin() * r, 100. - a.cos() * r)
}
fn month_days(year: u32, month: usize) -> usize {
    match month {
        1 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        1 => 28,
        3 | 5 | 8 | 10 => 30,
        _ => 31,
    }
}
#[test]
fn months() {
    assert_eq!(month_days(2000, 1), 29);
    assert_eq!(month_days(2100, 1), 28);
    assert_eq!(month_days(2026, 11), 31);
}
pub fn card(i: usize, size: i32, dark: bool, glass: bool, m: &Reading) -> String {
    let opacity = if glass { ".66" } else { ".94" };
    let width = if i == 2 { size * 2 + 12 } else { size };
    let w = 200. * width as f64 / size as f64;
    let (bg, low, fg, accent, line) = if glass {
        ("#17253a", "#070f21", "#ffffff", "#66f1d0", "#ffffff")
    } else if dark {
        ("#253146", "#101620", "#ffffff", "#6de9cd", "#ffffff")
    } else {
        ("#ffffff", "#e9edf4", "#19202b", "#007366", "#152d50")
    };
    let mut b = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{size}" viewBox="0 0 {w} 200">
 <defs><linearGradient id="glass" x1="0" x2="0.35" y2="1"><stop stop-color="{bg}"/><stop offset="1" stop-color="{low}"/></linearGradient>
 <linearGradient id="music" x1="0" y1="0" x2=".8" y2="1"><stop stop-color="#ff9165"/><stop offset=".55" stop-color="#ef4867"/><stop offset="1" stop-color="#a82073"/></linearGradient></defs>
 <rect x="1" y="1" width="{}" height="198" rx="22" fill="url(#glass)" fill-opacity="{opacity}" stroke="white" stroke-opacity=".26" stroke-width="1.3"/>
 <g font-family="Inter, sans-serif" fill="{fg}" text-anchor="middle">"##,
        w - 2.
    );
    macro_rules! text {
        ($x:expr,$y:expr,$sz:expr,$wt:expr,$op:expr,$val:expr) => {{
            let _ = write!(
                b,
                r#"<text x="{}" y="{}" font-size="{}" font-weight="{}" opacity="{}">{}</text>"#,
                $x, $y, $sz, $wt, $op, $val
            );
        }};
    }
    match i {
        1 => {
            let frac = m.left as f64 / (60 * m.minutes.max(1)) as f64;
            for j in 0..60 {
                let (x, y) = point(67., j as f64 / 60.);
                let (u, v) = point(74., j as f64 / 60.);
                let o = if (j as f64) < frac * 60. { 1. } else { 0.16 };
                let _ = write!(
                    b,
                    r#"<path transform="translate(0,-14)" d="M{x:.1} {y:.1}L{u:.1} {v:.1}" stroke="{accent}" stroke-opacity="{o}" stroke-width="3" stroke-linecap="round"/>"#
                );
            }
            text!(100, 62, 11, 600, 0.70, "ФОКУС");
            text!(
                100,
                99,
                33,
                600,
                1,
                format!("{:02}:{:02}", m.left / 60, m.left % 60)
            );
            text!(
                100,
                123,
                13,
                600,
                1,
                if m.running {
                    "Пауза"
                } else if m.left > 0 && m.left < m.minutes * 60 {
                    "Продолжить"
                } else {
                    "Старт"
                }
            );
            for (j, p) in [5, 15, 25, 50].iter().enumerate() {
                let x = 34 + 44 * j;
                let (fill, op) = if *p == m.minutes {
                    (accent, 0.26)
                } else {
                    (line, 0.09)
                };
                let _ = write!(
                    b,
                    r#"<rect x="{}" y="164" width="37" height="26" rx="13" fill="{fill}" fill-opacity="{op}"/>"#,
                    x - 18
                );
                text!(x, 181, 13, 600, 1, p);
            }
        }
        2 => {
            if glass {
                b.push_str(r##"<rect x="20" y="20" width="106" height="106" rx="14" fill="#ffffff" fill-opacity=".06" stroke="white" stroke-opacity=".17"/>
                <circle cx="73" cy="73" r="44" fill="#101426" stroke="#50627e"/>
                <g fill="none" stroke="#91b9c9" stroke-opacity=".23"><circle cx="73" cy="73" r="38"/><circle cx="73" cy="73" r="34"/><circle cx="73" cy="73" r="30"/><circle cx="73" cy="73" r="26"/></g>
                <circle cx="73" cy="73" r="17" fill="#69e1ca"/><circle cx="73" cy="73" r="4" fill="#121929"/>"##);
            } else {
                b.push_str(
                    r##"<rect x="20" y="20" width="106" height="106" rx="18" fill="url(#music)"/>
   <path fill="white" d="M64 54l40-8v39a9 8 0 1 1-4-7V58l-32 6v29a9 8 0 1 1-4-7z"/>"##,
                );
            }
            let cx = (w + 125.) / 2.;
            text!(
                cx,
                52,
                17,
                600,
                1,
                escape(
                    if m.track.is_empty() {
                        "Открыть музыку"
                    } else {
                        &m.track
                    },
                    19
                )
            );
            text!(cx, 75, 13, 400, 0.70, escape(&m.artist, 25));
            let _ = write!(
                b,
                r#"<g transform="translate({cx},107)"><circle r="19" fill="{line}" opacity=".12"/><path d="M-50 -7l-11 7 11 7zM-39 -7l-11 7 11 7zM50 -7l11 7-11 7zM39 -7l11 7-11 7z"/><path d="{}"/></g>"#,
                if m.playing {
                    "M-7 -8h5v16h-5zM2 -8h5v16H2z"
                } else {
                    "M-5 -9l14 9-14 9z"
                }
            );
            let (start, end) = (24., w - 24.);
            let _ = write!(
                b,
                r#"<path d="M{start} 154H{end}" stroke="{line}" opacity=".16" stroke-linecap="round" stroke-width="5"/>"#
            );
            if m.duration > 0 {
                let x =
                    start + (end - start) * (m.elapsed.min(m.duration) as f64 / m.duration as f64);
                let _ = write!(
                    b,
                    r#"<path d="M{start} 154H{x}" stroke="{accent}" stroke-linecap="round" stroke-width="5"/><circle cx="{x}" cy="154" r="5" fill="{accent}"/>"#
                );
                text!(46, 181, 13, 500, 0.82, timestamp(m.elapsed));
                text!(
                    w - 48.,
                    181,
                    13,
                    500,
                    0.82,
                    format!("−{}", timestamp(m.duration.saturating_sub(m.elapsed)))
                );
            } else {
                text!(
                    w / 2.,
                    181,
                    12,
                    500,
                    0.72,
                    if m.track.is_empty() {
                        "Нет воспроизведения"
                    } else if m.playing {
                        "Воспроизводится"
                    } else {
                        "Пауза"
                    }
                );
            }
        }
        3 => {
            for j in 0..60 {
                let (x, y) = point(87., j as f64 / 60.);
                let (u, v) = point(if j % 5 == 0 { 78. } else { 83. }, j as f64 / 60.);
                if glass {
                    let _ = write!(
                        b,
                        r#"<path d="M{x:.1} {y:.1}L{u:.1} {v:.1}" stroke="{fg}" stroke-opacity=".72" stroke-width="{}" stroke-linecap="round"/>"#,
                        if j % 5 == 0 { 2.3 } else { 0.95 }
                    );
                    continue;
                }
                let _ = write!(
                    b,
                    r#"<circle cx="{x:.1}" cy="{y:.1}" r="{}" fill="{fg}" opacity=".55"/>"#,
                    if j % 5 == 0 { 1.8 } else { 0.8 }
                );
            }
            for (j, n) in [
                "XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI",
            ]
            .iter()
            .enumerate()
            {
                let (x, y) = point(70., j as f64 / 12.);
                text!(x, y + 5., 13, 600, 1, n)
            }
            for (p, r, t) in [
                (m.hour as f64 / 12. + m.minute as f64 / 720., 40., 6),
                (m.minute as f64 / 60., 61., 3),
            ] {
                let (x, y) = point(r, p);
                let _ = write!(
                    b,
                    r#"<path d="M100 100L{x:.2} {y:.2}" stroke="{fg}" stroke-width="{t}" stroke-linecap="round"/>"#
                );
            }
            let _ = write!(b, r#"<circle cx="100" cy="100" r="4" fill="{accent}"/>"#);
        }
        6 => {
            let month = [
                "Январь",
                "Февраль",
                "Март",
                "Апрель",
                "Май",
                "Июнь",
                "Июль",
                "Август",
                "Сентябрь",
                "Октябрь",
                "Ноябрь",
                "Декабрь",
            ][m.month % 12];
            text!(100, 25, 15, 600, 1, format!("{month}  {}", m.year));
            let x = |n: usize| 22 + 26 * (n % 7);
            for (j, name) in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"]
                .iter()
                .enumerate()
            {
                text!(x(j), 49, 11, 500, 0.65, name)
            }
            let first = (m.weekday + 7 - (m.day.saturating_sub(1) as usize % 7)) % 7;
            for d in 1..=month_days(m.year, m.month) {
                let idx = first + d - 1;
                let y = 70 + 23 * (idx / 7);
                if d == m.day as usize {
                    let _ = write!(
                        b,
                        r##"<circle cx="{}" cy="{}" r="10.6" fill="#f45357"/><text x="{}" y="{y}" font-size="12" font-weight="600" fill="white">{d}</text>"##,
                        x(idx),
                        y - 4,
                        x(idx)
                    );
                } else {
                    text!(x(idx), y, 12, 500, if idx % 7 > 4 { 0.6 } else { 1. }, d)
                }
            }
        }
        _ => {
            let (value, caption, info) = match i {
                0 => (
                    m.ram
                        .map(|(used, total)| (used * 100 / total.max(1)) as u32),
                    "Память",
                    m.ram
                        .map(|(u, t)| {
                            format!(
                                "{:.1} из {:.1} ГБ",
                                u as f64 / 1048576.,
                                t as f64 / 1048576.
                            )
                        })
                        .unwrap_or_default(),
                ),
                4 => (
                    m.power,
                    "Аккумулятор",
                    if m.power.is_some() {
                        "Уровень заряда"
                    } else {
                        "Нет данных"
                    }
                    .to_owned(),
                ),
                _ => (m.cpu, "Процессор", "Загрузка".to_owned()),
            };
            let part = value.unwrap_or(0).min(100) as f64 * 3.393;
            let _ = write!(
                b,
                r#"<g fill="none" stroke-width="10" transform="rotate(-90 100 79)"><circle cx="100" cy="79" r="54" stroke="{line}" opacity=".1"/><circle cx="100" cy="79" r="54" stroke="{accent}" stroke-dasharray="{part} 345" stroke-linecap="round"/></g>"#
            );
            text!(
                100,
                89,
                29,
                600,
                1,
                value.map(|p| format!("{p}%")).unwrap_or("—".into())
            );
            text!(100, 160, 15, 600, 1, caption);
            text!(100, 179, 12, 400, 0.69, info);
        }
    }
    b.push_str("</g></svg>");
    b
}
#[test]
fn widget_text_is_escaped() {
    let m = Reading {
        track: "A<B&".into(),
        ..Reading::default()
    };
    let svg = card(2, 180, true, false, &m);
    assert!(svg.contains("A&lt;B&amp;"));
    assert!(svg.contains("width=\"372\""))
}
