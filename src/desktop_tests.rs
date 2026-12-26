use super::*;
#[test]
fn old_profile_and_all_pins() {
    let mut c = Config::default();
    c.pins = (0..12).map(|i| format!("Программа {i}.lnk")).collect();
    c.profiles[0].scene = 0;
    let mut data = serde_json::to_value(&c).unwrap();
    for p in data["profiles"].as_array_mut().unwrap() {
        p.as_object_mut().unwrap().remove("prism");
    }
    let converted = decode_config(&serde_json::to_vec(&data).unwrap()).unwrap();
    assert_eq!(converted.pins, c.pins);
    assert!(!converted.profiles[0].prism);
    assert_eq!(converted.profiles[0].scene, 0);
}
#[test]
fn search_and_paging() {
    let mut pad = icons::Launchpad::default();
    for i in 0..53 {
        pad.apps
            .push((format!("Программа {i}"), format!("app{i}"), None));
    }
    pad.query = "РАММА".into();
    assert_eq!(pad.pages(), 3);
    pad.turn(true);
    assert_eq!(pad.page, 1);
    pad.query = "программа 49".into();
    assert_eq!(pad.matches(), vec![49]);
    pad.query = "zzz".into();
    assert!(pad.matches().is_empty());
}
#[test]
fn file_navigation_and_filter() {
    let mut f = files::Browser::default();
    f.demo();
    for c in "CARGO.".chars() {
        f.input(c);
    }
    assert_eq!(f.selected, Some(0));
    f.select(1);
    assert_eq!(f.selected, Some(1));
    f.input('z');
    assert_eq!(f.selected, None);
    f.input('\u{8}');
    assert_eq!(f.selected, Some(0));
    f.end_search();
    assert_eq!(f.selected, None);
    assert!(f.query.is_empty());
}
#[test]
fn windows_fit_and_zoom() {
    for size in [(1024, 700), (1440, 860), (1810, 906), (1920, 1080)] {
        for large in [true, false] {
            let ([x, y, w, h], z) = chrome::geometry(size, Some((-50, 4500)), large, 1);
            assert!(x >= 0 && y >= 33 && x + w <= size.0 && y + h <= size.1 - 90);
            assert!(z > 0.);
        }
    }
}
#[test]
fn front_window_and_hit_testing() {
    unsafe {
        let mut d = Desk::new(1366, 768, Config::default());
        d.open = true;
        d.shell.files.open = true;
        d.shell.files.demo();
        d.shell.top = 1;
        d.paint(0.);
        let ([x, y, ..], _) = d.window_rect(1);
        assert!(d.hit(x + 21, y + 27) == Some(Act::CloseWin(1)));
        assert!(d.hit(x + 589, y + 26) == Some(Act::Navigate(5)));
        d.action(null_mut(), Act::MiniWin(1), false);
        assert_eq!(d.front(), Some(0));
        assert!(d.shell.minimized[1]);
        d.action(null_mut(), Act::ZoomWin(0), false);
        d.tab = 6;
        d.cached.clear();
        d.paint(0.);
        let ([x, y, ..], z) = d.window_rect(0);
        let pt = |v: f32| (v * z).round() as i32;
        assert!(d.hit(x + pt(62.), y + pt(27.)) == Some(Act::ZoomWin(0)));
        assert!(d.hit(x + pt(263.), y + pt(240.)) == Some(Act::EqSlide(0)));
        d.move_eq(0, y + pt(184.));
        assert_eq!(d.c.gains[0], 9);
        d.action(null_mut(), Act::Menu(6), false);
        d.cached.clear();
        d.paint(0.);
        let (w, h) = d.size();
        assert!(d.hit(w - 84, 66) == Some(Act::Month(-1)));
        assert!(d.hit(w / 2, h / 2) == Some(Act::Dismiss));
        d.action(null_mut(), Act::Dismiss, false);
        d.action(null_mut(), Act::CloseWin(0), false);
        assert_eq!(d.front(), None);
        d.action(null_mut(), Act::Files, false);
        assert_eq!(d.front(), Some(1));
    }
}
