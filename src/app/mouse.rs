use super::{App, Key, Mode, cursor};
use crate::terminal::{MouseAction, MouseEvent};
use std::{io, ops::Range};

#[derive(Clone)]
pub(crate) enum Target {
    Editor { text_x: usize },
    Explorer { first: usize },
    Tab(usize),
    TabBar,
    Suggestion(usize),
    Setting(usize),
    Shortcut(Key),
}

// The renderer records visible cell ranges in paint order. The last hit wins.
pub(crate) struct Hit {
    pub x: Range<usize>,
    pub y: Range<usize>,
    pub target: Target,
}

impl App {
    pub(super) fn mouse(&mut self, event: MouseEvent) -> io::Result<()> {
        use MouseAction::*;
        use Target::*;
        let MouseEvent { x, y, action } = event;
        let target = self
            .hits
            .iter()
            .rev()
            .find(|h| h.x.contains(&x) && h.y.contains(&y))
            .map(|h| h.target.clone());
        if action == Release {
            self.drag = None;
            return Ok(());
        }
        if action == Drag {
            if let Some(start) = self.drag
                && let Some(Editor { text_x }) = target
                && matches!(self.mode, Mode::Edit)
            {
                self.point(x, y, text_x, Some(start));
            }

            return Ok(());
        }
        self.drag = None;
        if action == RightPress {
            match (&mut self.mode, target) {
                (Mode::Files | Mode::Edit, Some(Explorer { first }))
                    if first + y - 1 < self.tree.rows.len() =>
                {
                    self.suggestions.clear();
                    self.mode = Mode::Files;
                    self.tree.selected = first + y - 1;
                    self.message.clear();
                }
                (Mode::Settings(page), Some(Setting(row))) => {
                    page.row = row;
                    return self.dispatch(Key::Left);
                }
                _ => (),
            }
            return Ok(());
        }
        let wheel = match action {
            WheelUp => -1,
            WheelDown => 1,
            _ => 0,
        };
        let arrow = if wheel < 0 { Key::Up } else { Key::Down };
        match &mut self.mode {
            Mode::Input(..) | Mode::Dirty(_) | Mode::ConfirmDelete(_) | Mode::Overwrite(..) => {
                return Ok(());
            }
            Mode::Settings(page) => {
                if wheel != 0 {
                    return self.dispatch(arrow);
                }
                match target {
                    Some(Setting(row)) => {
                        page.row = row;
                        return self.dispatch(Key::Right);
                    }
                    Some(Shortcut(k)) => return self.dispatch(k),
                    _ => return Ok(()),
                }
            }
            Mode::Help(_) => return self.dispatch(if wheel == 0 { Key::Esc } else { arrow }),
            Mode::Tabs(_) => {
                if wheel != 0 {
                    return self.dispatch(arrow);
                }
                if let Some(Tab(i)) = target {
                    self.active = i
                }
                self.mode = Mode::Edit;
                return Ok(());
            }
            Mode::Edit | Mode::Files => (),
        }
        let Some(target) = target else { return Ok(()) };
        self.message.clear();
        if let Suggestion(i) = target {
            if wheel != 0 {
                return self.dispatch(arrow);
            }
            self.choice = i;
            return self.dispatch(Key::Tab);
        }
        if let Shortcut(key) = target {
            if wheel == 0 {
                self.scrolled = false;
                return self.dispatch(key);
            }
            return Ok(());
        }
        self.suggestions.clear();
        if wheel != 0 {
            let delta = wheel * 3;
            match target {
                Editor { .. } => {
                    let page = self.page;
                    let b = self.edit();
                    b.top = b
                        .top
                        .saturating_add_signed(delta)
                        .min(b.starts.len().saturating_sub(page));
                    self.scrolled = true;
                }
                Explorer { .. } => {
                    let t = &mut self.tree;
                    t.top = t
                        .top
                        .saturating_add_signed(delta)
                        .min(t.rows.len().saturating_sub(self.page));
                    t.selected = t.selected.clamp(t.top, t.top + self.page - 1);
                }
                TabBar | Tab(_) => {
                    self.scrolled = false;
                    return self.dispatch(if wheel < 0 {
                        Key::PrevTab
                    } else {
                        Key::NextTab
                    });
                }
                _ => (),
            }
            return Ok(());
        }
        self.scrolled = false;
        match target {
            Editor { text_x } => {
                self.mode = Mode::Edit;
                self.point(x, y, text_x, None);
                self.drag = Some(self.buf().pos);
            }
            Explorer { first } => {
                self.mode = Mode::Files;
                let row = first + y - 1;
                if row < self.tree.rows.len() {
                    self.tree.selected = row;
                    return self.dispatch(Key::Enter);
                }
            }
            Tab(i) => {
                self.active = i;
                self.mode = Mode::Edit
            }

            _ => (),
        }
        Ok(())
    }

    fn point(&mut self, x: usize, y: usize, text_x: usize, start: Option<usize>) {
        let tab = self.config.editor.tab_size;
        let b = self.edit();
        let row = b.top + y - 1;
        let pos = if row >= b.starts.len() {
            b.text.len()
        } else if x < text_x {
            b.starts[row]
        } else {
            b.starts[row] + cursor::offset(b.line(row), b.left + x - text_x, tab)
        };
        b.clear_selection();
        b.anchor = start.filter(|&i| i != pos);
        b.goto(pos);
    }
}
