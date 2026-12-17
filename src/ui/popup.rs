use super::*;
const HELP: &[&str] = &[
    " GIGA   /   Keyboard shortcuts",
    " ^ means Ctrl, M means Alt",
    " M+S Settings    ^S Save settings",
    " ^S Save    ^O Write out   ^X Exit",
    " ^Q Close tab    ^T Tabs    M+←/→ Switch",
    " ^B Files    Esc Return / clear mark",
    " ^W Find    M+W Next    ^\\ Replace all",
    " ^_ Go to line    ^A Home    ^E End",
    " Ctrl+←/→ Word    Ctrl+Backspace Delete word",
    " Alt+Backspace also deletes a word",
    " Shift+Arrows Select    M+A Toggle mark",
    " Ctrl+Shift+←/→ Select by word",
    " Shift+Home/End Select to line edge",
    " ^C / M+6 Copy    ^K / Shift+Delete Cut",
    " ^V / ^U Paste from system clipboard",
    " ^Z / M+U Undo    M+E Redo",
    " ^Space Complete    Tab Accept / indent",
    " ↑↓ Select suggestion    Esc Cancel",
    " Files: arrows browse, Enter open, . hidden",
    " f File   d Directory   x Delete",
    " F / D Create at explorer root",
    " Click text or tabs, drag to select text",
    " Files: click open, right-click select",
    " Wheel scrolls text, files or tabs",
    " Settings: left/right click change values",
];
pub(super) fn draw(f: &mut Frame, a: &mut App) {
    let p = f.palette;
    let (items, choice) = match a.mode {
        Mode::Help(offset) => {
            let offset = offset.min(HELP.len().saturating_sub(a.page));
            a.mode = Mode::Help(offset);
            (
                HELP[offset..]
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>(),
                0,
            )
        }
        Mode::Tabs(i) => ((0..a.docs.len()).map(|j| tabs::title(a, j)).collect(), i),
        Mode::Edit if !a.suggestions.is_empty() => {
            let (x, y) = f.cursor.unwrap();
            let below = f.h - 3 - y;
            let above = y - 1;
            let n = below.max(above).min(a.suggestions.len());
            if n == 0 {
                return;
            }
            let first = (a.choice + 1).saturating_sub(n);
            let w = (a.suggestions.iter().map(|s| s.width()).max().unwrap() + 2).min(f.w);
            let start = if below >= n { y + 1 } else { y - n };
            for i in 0..n {
                let j = first + i;
                f.hit(x.min(f.w - w), start + i, w, 1, Target::Suggestion(j));
                f.label(
                    x.min(f.w - w),
                    start + i,
                    w,
                    &format!(" {}", a.suggestions[j]),
                    p.fg,
                    if j == a.choice { p.selection } else { p.bar },
                )
            }
            return;
        }
        _ => return,
    };
    let n = a.page.min(items.len());
    let first = (choice + 1).saturating_sub(n);
    let w = f.w.min(50);
    for i in 0..n {
        if matches!(a.mode, Mode::Tabs(_)) {
            f.hit(
                (f.w - w) / 2,
                1 + (a.page - n) / 2 + i,
                w,
                1,
                Target::Tab(first + i),
            )
        }
        f.label(
            (f.w - w) / 2,
            1 + (a.page - n) / 2 + i,
            w,
            &items[first + i],
            p.fg,
            if first + i == choice {
                p.selection
            } else {
                p.bar
            },
        )
    }
}
