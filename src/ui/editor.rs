use super::*;
use crate::{
    core::cursor::{column, width},
    syntax::Kind,
};
fn token(p: Palette, k: Kind, syntax: bool, brackets: bool) -> u8 {
    match k {
        Kind::Bracket(d) if brackets => p.brackets[d % 6],
        _ if !syntax => p.fg,
        Kind::Keyword => p.keyword,
        Kind::Comment => p.comment,
        Kind::String => p.string,
        Kind::Number => p.number,
        Kind::Operator => p.operator,
        _ => p.fg,
    }
}
pub(super) fn draw(f: &mut Frame, a: &mut App, side: usize) {
    let p = f.palette;
    let b = &mut a.docs[a.active].buf;
    let cfg = &a.config.editor;
    let theme = &a.config.appearance;
    let gutter = if cfg.line_numbers {
        (b.starts.len().to_string().len() + 2).min(10)
    } else {
        0
    };
    let room = f.w - side - gutter;
    let row = b.row();
    let col = column(b.prefix(), cfg.tab_size);
    f.hit(
        side,
        1,
        f.w - side,
        a.page,
        Target::Editor {
            text_x: side + gutter,
        },
    );
    b.top = b.top.min(b.starts.len().saturating_sub(a.page));
    if !a.scrolled {
        b.top = b.top.clamp((row + 1).saturating_sub(a.page), row)
    }
    b.left = if col < room {
        0
    } else {
        b.left.clamp(col + 1 - room, col)
    };
    let sel = b.selection();
    for y in 0..a.page {
        let i = b.top + y;
        let current = row == i;
        let bg = if current && cfg.highlight_current_line {
            p.panel
        } else {
            p.bg
        };
        f.label(side, y + 1, f.w, "", p.fg, bg);
        if i >= b.starts.len() {
            continue;
        }
        if gutter > 0 {
            f.label(
                side,
                y + 1,
                gutter,
                &format!("{:>w$} ", i + 1, w = gutter - 1),
                if current { p.accent } else { p.muted },
                bg,
            )
        }
        let tokens = b.syntax.tokens(i);
        let mut idx = 0;
        let mut x = 0;
        let mut leading = true;
        let mut last = None;
        f.at(side + gutter, y + 1);
        for (off, g) in b.line(i).grapheme_indices(true) {
            let n = width(g, x, cfg.tab_size);
            let at = x;
            x += n;
            leading &= g == " " || g == "\t";
            if x <= b.left {
                continue;
            }
            if at >= b.left + room {
                break;
            }
            while idx + 1 < tokens.len() && tokens[idx + 1].0 <= off {
                idx += 1
            }
            let mut fg = token(
                p,
                tokens[idx].1,
                theme.syntax_highlighting,
                theme.colored_brackets,
            );
            let shade = if sel.contains(&(b.starts[i] + off)) {
                p.selection
            } else if leading && theme.indent_rainbow {
                p.indents[at / cfg.tab_size % 4]
            } else {
                bg
            };
            if theme.show_whitespace && matches!(g, " " | "\t") {
                fg = p.muted
            }
            if last != Some((fg, shade)) {
                f.color(fg, shade);
                last = Some((fg, shade))
            }
            if at < b.left || x > b.left + room {
                f.out
                    .push_str(&" ".repeat(x.min(b.left + room) - at.max(b.left)))
            } else if g == "\t" {
                if theme.show_whitespace {
                    f.out.push('→');
                    f.out.push_str(&" ".repeat(n - 1))
                } else {
                    f.out.push_str(&" ".repeat(n))
                }
            } else if theme.show_whitespace && g == " " {
                f.out.push('·')
            } else {
                f.out.push_str(clean(g))
            }
        }
        // A selected line break needs a visible cell, including on blank lines.
        if (b.left..b.left + room).contains(&x) && sel.contains(&(b.starts[i] + b.line(i).len())) {
            f.color(p.fg, p.selection);
            f.out.push(' ');
        }
    }
    if matches!(a.mode, Mode::Edit) && (b.top..b.top + a.page).contains(&row) {
        f.cursor = Some((side + gutter + col - b.left, 1 + row - b.top))
    }
}
