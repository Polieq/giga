use super::*;
pub fn title(a: &App, i: usize) -> String {
    let d = &a.docs[i];
    format!(" {}{} ", d.name(), if d.dirty() { " ●" } else { "" })
}
pub(super) fn draw(f: &mut Frame, a: &App, side: usize) {
    let p = f.palette;
    f.hit(side, 0, f.w - side, 1, Target::TabBar);
    f.label(side, 0, f.w, "", p.fg, p.bar);
    let mut x = side;
    if side == 0 {
        f.hit(0, 0, 7, 1, Target::Shortcut(Key::Ctrl('b')));
        f.label(0, 0, 7, " GIGA ", p.ink, p.accent);
        x = 7
    }
    let mut first = a.active;
    let mut used = title(a, first).width();
    while first > 0 {
        used += title(a, first - 1).width();
        if used > f.w - x {
            break;
        }
        first -= 1
    }
    for i in first..a.docs.len() {
        let s = title(a, i);
        let (fg, bg) = if i == a.active {
            (p.accent, p.bg)
        } else {
            (p.fg, p.bar)
        };
        f.hit(x, 0, s.width(), 1, Target::Tab(i));
        f.label(x, 0, s.width(), &s, fg, bg);
        x += s.width();
        if x >= f.w {
            break;
        }
    }
}
