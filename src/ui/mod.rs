mod palette;
mod settings;
use palette::Palette;
mod editor;
mod explorer;
mod popup;
mod statusbar;
mod tabs;
use crate::{
    app::{App, Hit, Mode, Target},
    terminal::Key,
};
use std::fmt::Write;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
struct Frame {
    hits: Vec<Hit>,
    palette: Palette,
    out: String,
    w: usize,
    h: usize,
    cursor: Option<(usize, usize)>,
}
fn clean(g: &str) -> &str {
    if g.chars().any(char::is_control) || g.width() == 0 {
        "�"
    } else {
        g
    }
}
impl Frame {
    fn hit(&mut self, x: usize, y: usize, w: usize, h: usize, target: Target) {
        self.hits.push(Hit {
            x: x..(x + w).min(self.w),
            y: y..(y + h).min(self.h),
            target,
        });
    }
    fn shortcuts(&mut self, items: &[(&str, Key)], gap: usize) {
        let p = self.palette;
        self.label(0, self.h - 1, self.w, "", p.ink, p.accent);
        let mut left = 1;
        for (label, key) in items {
            let width = label.width();
            if left + width > self.w {
                break;
            }
            self.label(left, self.h - 1, width, label, p.ink, p.accent);
            self.hit(left, self.h - 1, width, 1, Target::Shortcut(key.clone()));
            left += width + gap;
        }
    }
    fn at(&mut self, x: usize, y: usize) {
        write!(self.out, "\x1b[{};{}H", y + 1, x + 1).unwrap()
    }
    fn color(&mut self, fg: u8, bg: u8) {
        write!(self.out, "\x1b[38;5;{fg};48;5;{bg}m").unwrap()
    }
    fn label(&mut self, x: usize, y: usize, w: usize, s: &str, fg: u8, bg: u8) {
        if x >= self.w || y >= self.h {
            return;
        }
        self.at(x, y);
        self.color(fg, bg);
        let mut left = w.min(self.w - x);
        for g in s.graphemes(true) {
            let g = clean(g);
            if g.width() > left {
                break;
            }
            left -= g.width();
            self.out.push_str(g)
        }
        self.out.push_str(&" ".repeat(left))
    }
}
pub fn render(a: &mut App, (w, h): (usize, usize)) -> String {
    a.hits.clear();
    let mut f = Frame {
        hits: std::mem::take(&mut a.hits),
        palette: match &a.mode {
            Mode::Settings(page) => page.draft.appearance.theme,
            _ => a.config.appearance.theme,
        }
        .into(),
        out: "\x1b[?25l\x1b[0m".into(),
        w,
        h,
        cursor: None,
    };
    let p = f.palette;
    if w < 16 || h < 5 {
        f.out.push_str("\x1b[2J");
        f.label(0, 0, w, "Resize terminal", p.fg, p.bg);
        a.hits = f.hits;
        return f.out;
    }
    if let Mode::Settings(page) = &a.mode {
        settings::draw(&mut f, page, &a.message);
        a.hits = f.hits;
        return f.out;
    }
    let files = a.mode.in_explorer();
    let side = if files && w < 60 {
        w
    } else if a.tree.visible && w >= 60 {
        a.config.explorer.width.min(w / 3)
    } else {
        0
    };
    a.page = h - 3;
    if side > 0 {
        explorer::draw(&mut f, a, side)
    }
    if w > side {
        tabs::draw(&mut f, a, side);
        editor::draw(&mut f, a, side);
    }
    statusbar::draw(&mut f, a);
    popup::draw(&mut f, a);
    if let Some((x, y)) = f.cursor {
        f.at(x.min(w - 1), y.min(h - 1));
        f.out.push_str("\x1b[?25h")
    }
    a.hits = f.hits;
    f.out
}
