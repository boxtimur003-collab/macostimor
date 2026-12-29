// Use precisely the same vector renderer in the gallery, on the desktop and in the design demo.
#[path = "../src/card.rs"]
mod card;
use std::{fs, path::PathBuf};
fn main() {
    let out = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    fs::create_dir_all(&out).unwrap();
    for i in 0..7 {
        for (style, is_dark) in [("dark", true), ("light", false)] {
            let sample = card::card(i, 208, is_dark, &card::Reading::default());
            fs::write(out.join(format!("card{i}-{style}.svg")), sample).unwrap()
        }
    }
}
