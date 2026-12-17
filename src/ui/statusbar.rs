use super::*;
use crate::app::Prompt;
use crate::core::cursor::column;
pub(super) fn draw(f: &mut Frame, a: &App) {
    let p = f.palette;
    let b = a.buf();
    let info = format!(
        " {}  UTF-8  {}  Ln {}, Col {} ",
        b.syntax.lang,
        if b.eol == "\n" { "LF" } else { "CRLF" },
        b.row() + 1,
        column(b.prefix(), a.config.editor.tab_size) + 1
    );
    let name = if !a.message.is_empty() {
        format!(" {}", a.message)
    } else if matches!(a.mode, Mode::Files) {
        let selected = a
            .tree
            .rows
            .get(a.tree.selected)
            .map_or(&a.tree.root, |e| &e.path);
        format!(" {}", selected.display())
    } else {
        format!(
            " {}{}",
            a.docs[a.active].name(),
            if b.anchor.is_some() { "  [mark]" } else { "" }
        )
    };
    f.label(0, f.h - 2, f.w, &name, p.fg, p.bar);
    if matches!(a.mode, Mode::Edit) && a.message.is_empty() && info.width() < f.w {
        f.label(
            f.w - info.width(),
            f.h - 2,
            info.width(),
            &info,
            p.accent,
            p.bar,
        )
    }
    use Key::*;
    let hints = match &a.mode {
        Mode::Input(prompt, s) => {
            let label = match prompt {
                Prompt::Create { parent, dir } => {
                    let kind = if *dir { "directory" } else { "file" };
                    let folder = parent.file_name().unwrap_or_default().to_string_lossy();
                    &format!("New {kind} in {folder}")
                }
                Prompt::Remove(target) => &format!(
                    "Delete tree · type {}",
                    target
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ),
                Prompt::Find => "Find",
                Prompt::Line => "Line",
                Prompt::Path(_) => "Write out",
                Prompt::Replace => "Replace all",
                Prompt::With(_) => "With",
            };
            let mut text = format!(" {label}: {s}");
            if text.width() >= f.w {
                let mut n = 0;
                let mut start = text.len();
                for (i, g) in text.grapheme_indices(true).rev() {
                    n += clean(g).width();
                    if n >= f.w {
                        break;
                    }
                    start = i
                }
                text.drain(..start);
            }
            f.label(0, f.h - 2, f.w, &text, p.ink, p.accent);
            f.cursor = Some((text.width(), f.h - 2));
            if matches!(prompt, Prompt::Remove(_)) {
                " DELETE ALL CONTENTS   Enter Confirm   Esc Cancel"
            } else {
                " Enter Accept   ^U Clear   Esc Cancel"
            }
        }
        Mode::Dirty(_) => " Save changes?  Y Yes   N Discard   Esc Cancel",
        Mode::Overwrite(path, _) => {
            f.label(
                0,
                f.h - 2,
                f.w,
                &format!(" File exists or changed: {}", path.display()),
                p.ink,
                p.warning,
            );
            " Overwrite?  Y Yes   N Cancel"
        }
        Mode::ConfirmDelete(target) => {
            let name = target
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            f.label(
                0,
                f.h - 2,
                f.w,
                &format!(" Delete {name}?"),
                p.ink,
                p.warning,
            );
            " Y Delete permanently   N / Esc Cancel"
        }
        Mode::Settings(_) => unreachable!("settings owns its footer"),
        Mode::Files => {
            return f.shortcuts(
                &[
                    ("↑↓ Browse", Down),
                    ("f File", Char('f')),
                    ("d Dir", Char('d')),
                    ("x Delete", Char('x')),
                    ("Enter Open", Enter),
                    (". Hidden", Char('.')),
                    ("Esc Edit", Esc),
                    ("^G Help", Ctrl('g')),
                ],
                2,
            );
        }
        Mode::Help(_) => " ↑↓ Scroll   Esc Return",
        Mode::Tabs(_) => " ↑↓ Choose   Enter Switch   Esc Cancel",
        Mode::Edit if !a.suggestions.is_empty() => {
            return f.shortcuts(
                &[
                    ("↑↓ Suggestion", Down),
                    ("Tab Accept", Tab),
                    ("Esc Dismiss", Esc),
                ],
                3,
            );
        }
        Mode::Edit => {
            return f.shortcuts(
                &[
                    ("^G Help", Ctrl('g')),
                    ("^S Save", Ctrl('s')),
                    ("^X Exit", Ctrl('x')),
                    ("^B Files", Ctrl('b')),
                    ("Alt+S Settings", Alt('s')),
                    ("^W Find", Ctrl('w')),
                    ("^T Tabs", Ctrl('t')),
                    ("^O Write Out", Ctrl('o')),
                    ("^C Copy", Ctrl('c')),
                    ("^K Cut", Ctrl('k')),
                    ("^U Paste", Ctrl('u')),
                ],
                if f.w < 60 { 2 } else { 3 },
            );
        }
    };
    f.label(0, f.h - 1, f.w, hints, p.ink, p.accent)
}
