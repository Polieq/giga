use super::*;
pub(super) fn draw(f: &mut Frame, a: &mut App, w: usize) {
    let p = f.palette;
    let t = &mut a.tree;
    f.label(
        0,
        0,
        w,
        &format!(
            " GIGA  / {}",
            t.root.file_name().unwrap_or_default().to_string_lossy()
        ),
        p.ink,
        p.accent,
    );
    t.top = t
        .top
        .min(t.rows.len().saturating_sub(a.page))
        .clamp((t.selected + 1).saturating_sub(a.page), t.selected);
    let first = t.top;
    f.hit(0, 0, w, 1, Target::Shortcut(Key::Ctrl('b')));
    f.hit(0, 1, w, a.page, Target::Explorer { first });
    for y in 0..a.page {
        let i = first + y;
        let mut fg = p.fg;
        let mut bg = p.panel;
        let mut text = String::new();
        if let Some(e) = t.rows.get(i) {
            let icon = if e.dir {
                fg = p.brackets[1];
                if t.expanded.contains(&e.path) {
                    "▾ "
                } else {
                    "▸ "
                }
            } else {
                "  "
            };
            text = format!(
                "{}{icon}{}",
                " ".repeat((e.depth * 2 - 1).min(w / 3)),
                e.path.file_name().unwrap_or_default().to_string_lossy()
            );
            if i == t.selected {
                bg = if a.mode.in_explorer() {
                    p.selection
                } else {
                    p.bar
                }
            }
        } else if i == 0 {
            text = " (empty)".into()
        }
        f.label(0, y + 1, w - 1, &text, fg, bg);
        f.label(w - 1, y + 1, 1, "│", p.bar, p.panel)
    }
}
