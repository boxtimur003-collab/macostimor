//! Compact, non-focusable desktop media surface. Shares the widget sampler.
use super::*;
use crate::card::escape;
use std::fmt::Write as _;
const MINI: i32 = 180;
const OPEN: i32 = 332;

pub(super) struct Island {
    win: Widget,
    picture: Widget,
    expanded: bool,
    cache: String,
    until: u64,
}
impl Default for Island {
    fn default() -> Self {
        Self {
            win: null_mut(),
            picture: null_mut(),
            expanded: false,
            cache: String::new(),
            until: 0,
        }
    }
}
fn face(m: &Reading, expanded: bool) -> String {
    let (width, height) = if expanded { (OPEN, 112) } else { (MINI, 32) };
    let time = format!("{:02}:{:02}", m.hour, m.minute);
    let dot = if m.running {
        "#ff885f"
    } else if m.playing {
        "#65efd9"
    } else {
        "#a7acbc"
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">
    <defs><linearGradient id="t" x1="0" x2="1" y2="1"><stop stop-color="#6ce2c4"/><stop offset="1" stop-color="#336cff"/></linearGradient></defs>
    <rect x=".6" y=".6" rx="16" width="{}" height="{}" fill="#060815" fill-opacity=".92" stroke="white" stroke-opacity=".22"/>
    <g fill="#fdfdff" font-family="Inter,sans-serif">
    <circle cx="19" cy="16" r="10" fill="url(#t)"/><circle cx="19" cy="16" r="6.5" fill="#132538"/><circle cx="19" cy="16" r="2" fill="#81ead9"/>
    <text x="{}" y="21" font-size="14" font-weight="600" text-anchor="middle">{time}</text>
    <circle cx="{}" cy="16" r="2.2" fill="{dot}"/>"##,
        width - 1,
        height - 1,
        width / 2,
        width / 2 + 27
    );
    for (i, h) in [5, 10, 16, 8, 12, 5].iter().enumerate() {
        let _ = write!(
            svg,
            r#"<rect x="{}" y="{}" width="2.3" height="{h}" rx="1" fill="{dot}"/>"#,
            width - 37 + i as i32 * 4,
            16 - h / 2
        );
    }
    if expanded {
        let title = if m.track.is_empty() {
            "Открыть музыку"
        } else {
            &m.track
        };
        let subtitle = if m.running {
            format!("Фокус   {:02}:{:02}", m.left / 60, m.left % 60)
        } else if m.track.is_empty() {
            "Выберите запись в плеере".into()
        } else {
            m.artist.clone()
        };
        let play = if m.playing {
            "M-5 -7h3v14h-3zM2 -7h3v14h-3z"
        } else {
            "M-4 -7l11 7-11 7z"
        };
        let _ = write!(
            svg,
            r##"<text x="18" y="52" font-weight="600" font-size="14">{}</text>
        <text x="18" y="73" font-size="12" opacity=".7">{}</text>
        <g transform="translate(260 59)"><circle r="17" fill="#ffffff" opacity=".13"/>
        <path d="M-43 -6l-9 6 9 6zM-35 -6l-9 6 9 6zM43 -6l9 6-9 6zM35 -6l9 6-9 6z"/><path d="{play}"/></g>
        <rect x="18" y="91" width="296" height="3" rx="1.5" opacity=".2"/>"##,
            escape(title, 18),
            escape(&subtitle, 24)
        );
        if m.duration > 0 {
            let progress = 296. * m.elapsed.min(m.duration) as f64 / m.duration as f64;
            let _ = write!(
                svg,
                r##"<rect x="18" y="91" width="{progress:.1}" height="3" rx="1.5" fill="#65efd9"/>"##
            );
        }
    }
    svg.push_str("</g></svg>");
    svg
}
#[test]
fn compact_is_idle() {
    let mut m = Reading::default();
    let first = face(&m, false);
    m.elapsed += 1;
    m.track = "A&B <C>".into();
    assert_eq!(face(&m, false), first);
    assert!(face(&m, true).contains("A&amp;B &lt;C&gt;"));
}
pub(super) unsafe fn sync(a: &mut Runtime, force: bool) {
    let [l, t, w, _] = a.screen;
    let island = &mut a.island;
    if !a.layout.island || w < 720 {
        if !island.win.is_null() {
            gtk_widget_destroy(island.win);
            *island = Island::default();
        }
        return;
    }
    let fresh = island.win.is_null();
    if fresh {
        (island.win, island.picture) = window(NUM);
        gtk_widget_set_tooltip_text(
            island.win,
            s("Часы — плеер  ·  Полосы — визуализатор  ·  Правая кнопка — виджеты").as_ptr(),
        );
    }
    let expired = island.expanded && now() >= island.until;
    if expired {
        island.expanded = false
    }
    if force || fresh || expired {
        let svg = face(&a.reading, island.expanded);
        if island.cache != svg {
            image(island.picture, &svg);
            island.cache = svg
        }
        let width = if island.expanded { OPEN } else { MINI };
        gtk_window_move(island.win, l + (w - width) / 2, t - 18);
        if fresh {
            gtk_widget_show_all(island.win)
        }
    }
}
pub(super) unsafe extern "C" fn click(win: Widget, e: Widget, _: Widget) -> i32 {
    let mut b = 0;
    gdk_event_get_button(e, &mut b);
    if b == 3 {
        launch("timor-widgets", &[]);
        return 1;
    }
    if b != 1 {
        return 1;
    }
    let (px, py) = coords(e);
    let (mut u, mut v) = (0, 0);
    gtk_window_get_position(win, &mut u, &mut v);
    let (x, y) = (px - u, py - v);
    APP.with(|cell| {
        let mut a = cell.borrow_mut();
        let width = if a.island.expanded { OPEN } else { MINI };
        if y < 32 && x >= width - 43 {
            launch("timor-center", &["--spectrum"]);
            a.island.expanded = false;
        } else if !a.island.expanded || y < 32 {
            a.island.expanded = !a.island.expanded;
        } else if a.reading.track.is_empty() {
            launch("celluloid", &[]);
            a.island.expanded = false;
        } else if y >= 81 && a.reading.duration > 0 {
            let pos = (x - 18).clamp(0, 296) as f64 / 296. * a.reading.duration as f64;
            let target = pos.round() as u64;
            launch("playerctl", &["position", &target.to_string()]);
            a.reading.elapsed = target;
        } else if x >= 196 {
            launch(
                "playerctl",
                &[if x < 239 {
                    "previous"
                } else if x < 282 {
                    "play-pause"
                } else {
                    "next"
                }],
            );
        } else {
            launch("timor-control", &[]);
            a.island.expanded = false
        }
        a.media_due = 0;
        a.island.until = now() + 12;
        sync(&mut a, true)
    });
    1
}
