// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures for the chat. Our own drawings, because fonts with coloured pictures are large, and a child has to
//! recognise them at a small size.
use resvg::tiny_skia::Pixmap;

use crate::pieces::draw;

/// The characters are what other programs and saved files see. Never change the order: players send the number.
pub const EMOJI: [&str; 8] = ["👍", "😀", "😮", "😢", "🎉", "❤", "🤔", "👋"];

const FACE: &str = r##"<circle cx="32" cy="32" r="27" fill="#FFC93C"/><path d="M5 32a27 27 0 0 0 54 0a30 24 0 0 1-54 0" fill="#F5A623"/>"##;
const EYES: &str = r##"<ellipse cx="22.500" cy="26" rx="4" ry="5.500" fill="#3A2A14"/><ellipse cx="41.500" cy="26" rx="4" ry="5.500" fill="#3A2A14"/>"##;

fn drawing(i: usize) -> String {
    let face = |rest: &str| format!("{FACE}{EYES}{rest}");
    match i {
        0 => r##"<g stroke="#D98A14" stroke-width="2.500" stroke-linejoin="round"><path d="M21 31l9-21c1-3 9-2 9 5v11h14c5 0 6 5 4 8c3 2 3 6 0 8c2 3 1 6-2 7c1 4-1 7-5 7H30c-4 0-6-1-9-3z" fill="#FFC93C"/><path d="M39 34h17M40 42h16M40 49h14" fill="none"/></g><rect x="6" y="28" width="15" height="28" rx="4" fill="#5B8DEF"/>"##.into(),
        1 => face(r##"<path d="M16 36h32c0 11-7 17-16 17s-16-6-16-17z" fill="#7A2B1D"/><path d="M19 36h26v3c0 2-1 3-3 3H22c-2 0-3-1-3-3z" fill="#fff"/><path d="M23 49c4-5 14-5 18 0c-5 5-13 5-18 0z" fill="#F0645A"/>"##),
        2 => face(r##"<ellipse cx="32" cy="45" rx="7" ry="9" fill="#7A2B1D"/><path d="M16 16q5-5 11-3M48 16q-5-5-11-3" fill="none" stroke="#3A2A14" stroke-width="2.500" stroke-linecap="round"/>"##),
        3 => face(r##"<path d="M22 48q10-9 20 0" fill="none" stroke="#3A2A14" stroke-width="3.500" stroke-linecap="round"/><path d="M15 18l10-3M49 18l-10-3" stroke="#3A2A14" stroke-width="2.500" stroke-linecap="round"/><path d="M46 33c4 6 7 9 7 13a6.500 6.500 0 0 1-13 0c0-4 3-7 6-13z" fill="#4FA8FF"/>"##),
        4 => r##"<path d="M7 58L23 23l19 19z" fill="#FFC93C"/><path d="M12.500 46l11 5M17 36l17 10" stroke="#F0645A" stroke-width="5"/><ellipse cx="32.500" cy="32.500" rx="13.500" ry="5.500" transform="rotate(45 32.500 32.500)" fill="#D98A14"/><g fill="none" stroke-width="4" stroke-linecap="round"><path d="M34 26c-4-8 6-9 2-18" stroke="#5B8DEF"/><path d="M39 30c5-2 4-10 12-12" stroke="#F0645A"/><path d="M41 35c5 4 8-3 15 2" stroke="#4CC38A"/></g><circle cx="23" cy="10" r="3.500" fill="#4CC38A"/><circle cx="46" cy="9" r="3.500" fill="#FFC93C"/><circle cx="57" cy="26" r="3.500" fill="#5B8DEF"/><circle cx="51" cy="50" r="3.500" fill="#C77DFF"/>"##.into(),
        5 => r##"<path d="M32 57C14 43 6 34 6 22C6 13 13 7 20 7c5 0 9 3 12 8c3-5 7-8 12-8c7 0 14 6 14 15c0 12-8 21-26 35z" fill="#F0475B"/><path d="M14 21c0-4 3-7 7-7" fill="none" stroke="#FFB3BB" stroke-width="4" stroke-linecap="round"/>"##.into(),
        6 => face(r##"<path d="M15 16q6-5 12 0M37 12q6-4 11 1" fill="none" stroke="#3A2A14" stroke-width="3" stroke-linecap="round"/><path d="M24 43q8-4 15 0" fill="none" stroke="#3A2A14" stroke-width="3.500" stroke-linecap="round"/><path d="M14 61c-3-5-3-10 0-14c2-3 5-2 5 1v2l13-3c4-1 5 4 1 5l-6 2c4 1 4 5 1 6c2 2 0 5-3 5h-6c-2 0-4-1-5-4z" fill="#FFDB7A" stroke="#D98A14" stroke-width="2"/>"##),
        _ => r##"<g transform="rotate(-22 32 36)"><g fill="#FFC93C" stroke="#D98A14" stroke-width="2.200"><rect x="16" y="13" width="9" height="30" rx="4.500"/><rect x="25" y="8" width="9" height="34" rx="4.500"/><rect x="34" y="10" width="9" height="32" rx="4.500"/><rect x="43" y="16" width="8.500" height="28" rx="4.250"/><rect x="2" y="33" width="24" height="9.500" rx="4.750" transform="rotate(38 14 38)"/></g><path d="M17.100 32h33.300v11c0 11-7 17-16.500 17S17.100 54 17.100 43z" fill="#FFC93C"/></g><g fill="none" stroke="#5B8DEF" stroke-width="3" stroke-linecap="round"><path d="M50 8q6 3 8 9"/><path d="M5 50q1 6 7 9"/></g>"##.into(),
    }
}

pub fn picture(i: usize, size: u32) -> Pixmap {
    draw(&format!(r#"<g transform="scale(1.5625)">{}</g>"#, drawing(i)), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_shows_something() {
        for (i, name) in EMOJI.into_iter().enumerate() {
            let map = picture(i, 64);
            let visible = map.pixels().iter().filter(|p| p.alpha() > 0).count();
            assert!(visible > 900, "{name} has only {visible} points");
            if let Ok(folder) = std::env::var("PAWNTALE_PICTURES") {
                picture(i, 256).save_png(format!("{folder}/emoji-{i}.png")).unwrap();
            }
        }
    }
}
