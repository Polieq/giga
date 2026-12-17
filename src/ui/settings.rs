use super::*;
use crate::{app::SettingsPage, config::OPTIONS};

pub(super) fn draw(f: &mut Frame, page: &SettingsPage, message: &str) {
    let p = f.palette;
    let w = f.w.min(62);
    let x = (f.w - w) / 2;
    let count = (f.h - 3).min(OPTIONS.len());
    let first = page
        .row
        .saturating_sub(count / 2)
        .min(OPTIONS.len() - count);
    f.label(0, 0, f.w, " GIGA  /  Settings", p.ink, p.accent);
    for y in 1..f.h - 2 {
        f.label(0, y, f.w, "", p.fg, p.bg);
        if y > count {
            continue;
        }
        let i = first + y - 1;
        let row = &OPTIONS[i];
        f.hit(x, y, w, 1, Target::Setting(i));
        let value = row.display(&page.draft);
        let active = page.row == i;
        let bg = if active { p.selection } else { p.panel };
        let label = format!(" {} {}", if active { "›" } else { " " }, row.label);
        let right = (value.width() + 3).min(w / 2);
        f.label(x, y, w - right, &label, p.fg, bg);
        f.label(
            x + w - right,
            y,
            right,
            &value,
            if active { p.fg } else { p.accent },
            bg,
        );
    }
    if message.is_empty() {
        let info = format!(
            " {}/{}   {}   ",
            page.row + 1,
            OPTIONS.len(),
            OPTIONS[page.row].label
        );
        f.label(0, f.h - 2, f.w, &info, p.fg, p.bar);
        let mut col = info.width();
        for (s, color) in [
            ("let ", p.keyword),
            ("text ", p.fg),
            ("= ", p.operator),
            ("\"Giga\" ", p.string),
            ("// preview", p.comment),
        ] {
            f.label(col, f.h - 2, s.width(), s, color, p.bg);
            col += s.width()
        }
    } else {
        f.label(0, f.h - 2, f.w, message, p.ink, p.warning)
    }
    f.shortcuts(
        &[
            ("^S Save", Key::Ctrl('s')),
            ("Esc Cancel", Key::Esc),
            ("↑↓ Choose", Key::Down),
            ("←→ Change", Key::Right),
            ("Space Toggle", Key::Char(' ')),
        ],
        2,
    );
}
