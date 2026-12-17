mod mouse;
use crate::{
    cli::Args,
    clipboard::Clipboard,
    completion::word,
    config::{Config, OPTIONS},
    core::{Buffer, SelectionKind, cursor},
    explorer::{Removal, Tree},
    filesystem::{Document, resolve},
    terminal::Key,
};
pub(crate) use mouse::{Hit, Target};
use std::{io, path::PathBuf};
use unicode_segmentation::UnicodeSegmentation;
#[derive(Clone, Copy, PartialEq)]
pub enum Close {
    Tab,
    All,
}
pub enum Prompt {
    Path(Option<Close>),
    Find,
    Replace,
    With(String),
    Line,
    Create { parent: PathBuf, dir: bool },
    Remove(Removal),
}
pub struct SettingsPage {
    pub draft: Config,
    pub row: usize,
    files: bool,
}
impl Mode {
    pub fn in_explorer(&self) -> bool {
        matches!(
            self,
            Self::Files
                | Self::Input(Prompt::Create { .. } | Prompt::Remove(_), _)
                | Self::ConfirmDelete(_)
        )
    }
}
pub enum Mode {
    Settings(SettingsPage),
    ConfirmDelete(Removal),
    Edit,
    Files,
    Help(usize),
    Tabs(usize),
    Input(Prompt, String),
    Dirty(Close),
    Overwrite(PathBuf, Option<Close>),
}
pub struct App {
    pub config: Config,
    pub docs: Vec<Document>,
    pub active: usize,
    pub tree: Tree,
    pub mode: Mode,
    pub message: String,
    pub quit: bool,
    pub page: usize,
    pub suggestions: Vec<String>,
    pub choice: usize,
    pub(crate) hits: Vec<Hit>,
    pub(crate) scrolled: bool,
    drag: Option<usize>,
    pub clipboard: Clipboard,
    query: String,
}
impl App {
    pub fn new(args: Args) -> io::Result<Self> {
        let mut message = String::new();
        let config = Config::load().unwrap_or_else(|e| {
            message = format!("Config warning: {e} (using defaults)");
            Config::default()
        });
        let mut root = std::env::current_dir()?;
        let mut docs = vec![];
        let mut visible = false;
        for path in args.paths {
            let path = resolve(&path)?;
            if path.is_dir() {
                root = path;
                visible = true
            } else if !docs
                .iter()
                .any(|d: &Document| d.path.as_ref() == Some(&path))
            {
                if docs.is_empty() && !visible {
                    root = path.parent().unwrap().into()
                }
                docs.push(Document::new(Some(path))?)
            }
        }
        if docs.is_empty() {
            docs.push(Document::new(None)?)
        }
        let b = &mut docs[0].buf;
        b.goto(b.starts[args.line.saturating_sub(1).min(b.starts.len() - 1)]);
        let mut tree = Tree::new(root, config.explorer.show_hidden);
        tree.visible = visible;
        if visible && let Err(e) = tree.refresh() {
            message = e.to_string()
        }
        Ok(Self {
            config,
            message,
            tree,
            docs,
            active: 0,
            mode: if visible { Mode::Files } else { Mode::Edit },
            quit: false,
            page: 10,
            suggestions: vec![],
            choice: 0,
            hits: vec![],
            scrolled: false,
            drag: None,
            clipboard: Clipboard::system(),
            query: String::new(),
        })
    }
    pub fn buf(&self) -> &Buffer {
        &self.docs[self.active].buf
    }
    fn edit(&mut self) -> &mut Buffer {
        &mut self.docs[self.active].buf
    }
    fn open(&mut self, path: PathBuf) -> io::Result<()> {
        let path = resolve(&path)?;
        if let Some(i) = self
            .docs
            .iter()
            .position(|d| d.path.as_ref() == Some(&path))
        {
            self.active = i
        } else {
            let doc = Document::new(Some(path))?;
            if self.docs.len() == 1 && self.docs[0].path.is_none() && !self.docs[0].dirty() {
                self.docs.clear()
            }
            self.active = self.docs.len();
            self.docs.push(doc)
        }
        self.mode = Mode::Edit;
        Ok(())
    }
    fn close(&mut self, how: Close, discard: bool) {
        if how == Close::All {
            // Keep every tab until exit is confirmed. Cancelling a later
            // prompt must leave previously skipped buffers available.
            let first = if discard { self.active + 1 } else { 0 };
            if let Some(i) = (first..self.docs.len()).find(|&i| self.docs[i].dirty()) {
                self.active = i;
                self.mode = Mode::Dirty(how);
            } else {
                self.quit = true
            }
        } else if !discard && self.docs[self.active].dirty() {
            self.mode = Mode::Dirty(how)
        } else if self.docs.len() == 1 {
            self.quit = true
        } else {
            self.docs.remove(self.active);
            self.active = self.active.min(self.docs.len() - 1);
        }
    }
    fn save(&mut self, path: Option<PathBuf>, close: Option<Close>, force: bool) -> io::Result<()> {
        let Some(path) = path else {
            self.mode = Mode::Input(Prompt::Path(close), String::new());
            return Ok(());
        };
        let path = resolve(&path)?;
        if self
            .docs
            .iter()
            .enumerate()
            .any(|(i, d)| i != self.active && d.path.as_ref() == Some(&path))
        {
            return Err(io::Error::other("File already open in another tab"));
        }
        if self.docs[self.active].save(path.clone(), force)? {
            self.message = format!("Saved {}", path.display());
            if self.tree.visible {
                let _ = self.tree.refresh();
            }
            if let Some(how) = close {
                self.close(how, true)
            }
        } else {
            self.mode = Mode::Overwrite(path, close)
        }
        Ok(())
    }
    fn submit(&mut self, p: Prompt, s: String) -> io::Result<()> {
        match p {
            Prompt::Create { parent, dir } => {
                self.mode = Mode::Files;
                let requested = parent.join(&s);
                if self
                    .docs
                    .iter()
                    .any(|d| d.path.as_ref() == Some(&requested))
                {
                    return Err(io::Error::other(
                        "Already open. Save the existing tab instead.",
                    ));
                }
                let path = self.tree.create(&parent, &s, dir)?;
                self.message = format!("Created {}", path.display());
                if !dir {
                    self.open(path)?
                }
            }
            Prompt::Remove(target) => {
                self.mode = Mode::Files;
                if target.path.file_name().is_some_and(|n| n == s.as_str()) {
                    self.tree.remove(target)?;
                    self.message = "Directory deleted".into()
                } else {
                    self.message = "Name did not match. Delete canceled.".into()
                }
            }
            Prompt::Path(close) => {
                if !s.is_empty() {
                    self.save(Some(s.into()), close, false)?
                }
            }
            Prompt::Find => {
                if !s.is_empty() {
                    self.query = s
                }
                self.find()
            }
            Prompt::Replace => {
                if !s.is_empty() {
                    self.mode = Mode::Input(Prompt::With(s), String::new())
                }
            }
            Prompt::With(q) => {
                let n = self.edit().replace_all(&q, &s);
                self.message = format!("Replaced {n} matches")
            }
            Prompt::Line => {
                if let Ok(y) = s.parse::<usize>() {
                    let b = self.edit();
                    b.clear_selection();
                    b.goto(b.starts[y.saturating_sub(1).min(b.starts.len() - 1)])
                } else {
                    self.message = "Invalid line".into()
                }
            }
        }
        Ok(())
    }
    fn find(&mut self) {
        if self.query.is_empty() || !self.docs[self.active].buf.find(&self.query) {
            self.message = "No match".into()
        } else {
            self.message = "Found · Alt+W next".into()
        }
    }
    pub fn handle(&mut self, k: Key) {
        if k == Key::Unknown {
            return;
        }
        if let Key::Mouse(event) = k {
            if let Err(e) = self.mouse(event) {
                self.message = e.to_string()
            }
            return;
        }
        self.drag = None;
        self.scrolled = false;
        self.message.clear();
        if let Err(e) = self.dispatch(k) {
            self.message = e.to_string()
        }
    }
    fn settings_key(&mut self, mut page: SettingsPage, k: Key) -> io::Result<()> {
        use Key::*;
        let row = &OPTIONS[page.row];
        let back = if page.files { Mode::Files } else { Mode::Edit };
        match k {
            Esc | Ctrl('c') => {
                self.mode = back;
                return Ok(());
            }
            Up => page.row = page.row.saturating_sub(1),
            Down => page.row = (page.row + 1).min(OPTIONS.len() - 1),
            Home => page.row = 0,
            End => page.row = OPTIONS.len() - 1,
            Left => row.adjust(&mut page.draft, -1),
            Right | Enter | Char(' ') => row.adjust(&mut page.draft, 1),
            Ctrl('s') => {
                let result = Config::path()
                    .ok_or_else(|| io::Error::other("No settings directory"))
                    .and_then(|path| {
                        if let Ok(path) = resolve(&path)
                            && self.docs.iter().any(|d| d.path.as_ref() == Some(&path))
                        {
                            return Err(io::Error::other(
                                "Close the config tab before saving settings",
                            ));
                        }
                        page.draft.save_to(&path, &self.config)
                    });
                if let Err(e) = result {
                    self.mode = Mode::Settings(page);
                    return Err(e);
                }
                self.mode = back;
                let changed = page.draft.explorer.show_hidden != self.config.explorer.show_hidden;
                self.config = page.draft;
                if changed {
                    self.tree.hidden = self.config.explorer.show_hidden;
                    if self.tree.visible {
                        self.tree.refresh()?
                    }
                }
                self.message = "Settings saved".into();
                return Ok(());
            }
            _ => (),
        }
        self.mode = Mode::Settings(page);
        Ok(())
    }
    fn start_delete(&mut self) -> io::Result<()> {
        let target = self.tree.prepare_removal()?;
        if self
            .docs
            .iter()
            .any(|d| d.path.as_ref().is_some_and(|p| p.starts_with(&target.path)))
        {
            return Err(io::Error::other(
                "Close open tabs under this path before deleting",
            ));
        }
        self.mode = if target.recursive {
            Mode::Input(Prompt::Remove(target), String::new())
        } else {
            Mode::ConfirmDelete(target)
        };
        Ok(())
    }
    fn dispatch(&mut self, k: Key) -> io::Result<()> {
        use Key::*;
        use Mode::*;
        if k == Alt('s') && matches!(self.mode, Edit | Files) {
            self.suggestions.clear();
            self.mode = Settings(SettingsPage {
                draft: self.config.clone(),
                row: 0,
                files: matches!(self.mode, Files),
            });
            return Ok(());
        }
        match std::mem::replace(&mut self.mode, Edit) {
            Settings(page) => return self.settings_key(page, k),
            ConfirmDelete(target) => {
                self.mode = Files;
                match k {
                    Char('y' | 'Y') => {
                        self.tree.remove(target)?;
                        self.message = "Deleted".into()
                    }
                    Char('n' | 'N') | Esc | Ctrl('c') => (),
                    _ => self.mode = ConfirmDelete(target),
                }
            }
            Input(prompt, mut s) => {
                match k {
                    Enter => return self.submit(prompt, s),
                    Esc | Ctrl('c') => {
                        if matches!(prompt, Prompt::Create { .. } | Prompt::Remove(_)) {
                            self.mode = Files
                        }
                        return Ok(());
                    }
                    Char(c) => s.push(c),
                    Paste(t) => s.push_str(t.lines().next().unwrap_or("")),
                    Ctrl('u') => s.clear(),
                    Ctrl('v') => {
                        if let Some(text) = self.clipboard.paste() {
                            s.push_str(text.lines().next().unwrap_or(""))
                        }
                    }
                    DeleteWord => s.truncate(cursor::previous_word(&s)),
                    Backspace => {
                        s.truncate(s.grapheme_indices(true).next_back().map_or(0, |(i, _)| i))
                    }
                    _ => (),
                }
                self.mode = Input(prompt, s)
            }
            Dirty(how) => match k {
                Char('y' | 'Y') => {
                    self.save(self.docs[self.active].path.clone(), Some(how), false)?
                }
                Char('n' | 'N') => self.close(how, true),
                Esc | Ctrl('c') => (),
                _ => self.mode = Dirty(how),
            },
            Overwrite(p, close) => match k {
                Char('y' | 'Y') => self.save(Some(p), close, true)?,
                Char('n' | 'N') | Esc | Ctrl('c') => (),
                _ => self.mode = Overwrite(p, close),
            },
            Help(offset) => match k {
                Up => self.mode = Help(offset.saturating_sub(1)),
                Down => self.mode = Help(offset + 1),
                _ => (),
            },
            Tabs(i) => match k {
                Up | Left => self.mode = Tabs(i.saturating_sub(1)),
                Down | Right => self.mode = Tabs((i + 1).min(self.docs.len() - 1)),
                Enter => self.active = i,
                _ => (),
            },
            Files => {
                self.mode = Files;
                match k {
                    Esc => self.mode = Edit,
                    Ctrl('b') => {
                        self.tree.visible = false;
                        self.mode = Edit
                    }
                    Char(c @ ('f' | 'F' | 'd' | 'D')) => {
                        self.mode = Input(
                            Prompt::Create {
                                parent: self.tree.destination(c.is_uppercase()),
                                dir: matches!(c, 'd' | 'D'),
                            },
                            String::new(),
                        )
                    }
                    Char('x') | Delete => self.start_delete()?,
                    Up => self.tree.step(-1),
                    Down => self.tree.step(1),
                    Char('.') => {
                        self.tree.hidden = !self.tree.hidden;
                        self.tree.refresh()?
                    }
                    Enter | Left | Right => {
                        if let Some(p) = self.tree.navigate(if k == Left {
                            -1
                        } else if k == Right {
                            1
                        } else {
                            0
                        })? {
                            self.open(p)?
                        }
                    }
                    Ctrl('x') | Ctrl('q') | Ctrl('g') | Ctrl('t') | PrevTab | NextTab => {
                        self.mode = Edit;
                        return self.dispatch(k);
                    }
                    _ => (),
                }
            }
            Edit => {
                if !self.suggestions.is_empty() {
                    let n = self.suggestions.len();
                    match k {
                        Up => {
                            self.choice = (self.choice + n - 1) % n;
                            return Ok(());
                        }
                        Down => {
                            self.choice = (self.choice + 1) % n;
                            return Ok(());
                        }
                        Tab => {
                            let w = self.suggestions[self.choice].clone();
                            let p = self.word_prefix().len();
                            self.edit().insert(&w[p..]);
                            self.suggestions.clear();
                            return Ok(());
                        }
                        Esc => {
                            self.suggestions.clear();
                            return Ok(());
                        }
                        _ => self.suggestions.clear(),
                    }
                }
                match k {
                    Ctrl('x') => self.close(Close::All, false),
                    Ctrl('q') => self.close(Close::Tab, false),
                    Ctrl('s') => self.save(self.docs[self.active].path.clone(), None, false)?,
                    Ctrl('o') => {
                        self.mode = Input(
                            Prompt::Path(None),
                            self.docs[self.active]
                                .path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        )
                    }
                    Ctrl('b') => {
                        self.tree.visible = true;
                        self.mode = Files;
                        self.tree.refresh()?
                    }
                    Ctrl('t') => self.mode = Tabs(self.active),
                    Ctrl('g') => self.mode = Help(0),
                    Ctrl('w') => self.mode = Input(Prompt::Find, String::new()),
                    Alt('w') => self.find(),
                    Ctrl('\\') => self.mode = Input(Prompt::Replace, String::new()),
                    Ctrl('_') => self.mode = Input(Prompt::Line, String::new()),
                    NextTab => self.active = (self.active + 1) % self.docs.len(),
                    PrevTab => self.active = (self.active + self.docs.len() - 1) % self.docs.len(),
                    Ctrl(' ') => self.suggest(true),
                    _ => self.edit_key(k),
                }
            }
        }
        Ok(())
    }
    fn word_prefix(&self) -> &str {
        self.buf()
            .prefix()
            .rsplit(|c| !word(c))
            .next()
            .unwrap_or("")
    }
    fn suggest(&mut self, manual: bool) {
        let prefix = self.word_prefix();
        if self.buf().selection().is_empty()
            && self.config.completion.enabled
            && !prefix.is_empty()
            && (manual || prefix.chars().count() >= self.config.completion.minimum_prefix)
        {
            self.suggestions = self.buf().words.suggest(prefix);
            self.choice = 0;
        }
        if manual && self.suggestions.is_empty() {
            self.message = "No suggestions".into()
        }
    }
    fn edit_key(&mut self, k: Key) {
        use Key::*;
        let b = &mut self.docs[self.active].buf;
        let cfg = &self.config.editor;
        let tab = cfg.tab_size;
        let shifted = match k {
            ShiftLeft => Some(Left),
            ShiftRight => Some(Right),
            ShiftUp => Some(Up),
            ShiftDown => Some(Down),
            ShiftWordLeft => Some(WordLeft),
            ShiftWordRight => Some(WordRight),
            ShiftHome => Some(Home),
            ShiftEnd => Some(End),
            _ => None,
        };
        let extending = shifted.is_some();
        let k = if let Some(direction) = shifted {
            b.anchor.get_or_insert(b.pos);
            b.selection_kind = SelectionKind::Normal;
            direction
        } else {
            if b.selection_kind != SelectionKind::Mark
                && matches!(
                    k,
                    Left | Right
                        | Up
                        | Down
                        | WordLeft
                        | WordRight
                        | Home
                        | End
                        | PageUp
                        | PageDown
                        | Ctrl('a' | 'e')
                )
            {
                let selection = b.selection();
                let collapse = b.selection_kind == SelectionKind::Normal && !selection.is_empty();
                b.clear_selection();
                if collapse && matches!(k, Left | Right) {
                    b.goto(if k == Left {
                        selection.start
                    } else {
                        selection.end
                    });
                    return;
                }
            }
            k
        };
        match k {
            WordLeft => b.goto(cursor::previous_word(&b.text[..b.pos])),
            WordRight => b.goto(b.pos + cursor::next_word(&b.text[b.pos..])),
            Left => b.goto(b.prev()),
            Right => b.goto(b.next()),
            Home | Ctrl('a') => b.goto(b.starts[b.row()]),
            End | Ctrl('e') => b.goto(b.starts[b.row()] + b.line(b.row()).len()),
            Up => b.vertical(-1, tab),
            Down => b.vertical(1, tab),
            PageUp => b.vertical(-(self.page as isize), tab),
            PageDown => b.vertical(self.page as isize, tab),
            Alt('u') | Ctrl('z') => b.undo(false),
            Alt('e') => b.undo(true),
            Alt('a') => {
                if b.selection_kind == SelectionKind::Mark {
                    b.clear_selection()
                } else {
                    b.start_selection(SelectionKind::Mark)
                }
            }
            Esc => b.clear_selection(),
            Ctrl('k' | 'c') | Alt('6') => {
                let r = b.selection_or_line();
                if r.is_empty() {
                    self.message = "Nothing to copy".into();
                    return;
                }
                let sent = self.clipboard.copy(&b.text[r.clone()]);
                let cut = k == Ctrl('k');
                let verb = if cut { "Cut" } else { "Copied" };
                self.message = if sent {
                    format!("{verb} to system clipboard")
                } else {
                    format!("{verb} to Giga only · system clipboard unavailable")
                };
                b.clear_selection();
                if cut {
                    let p = r.start;
                    b.edit(r, "", p)
                }
            }
            Ctrl('u' | 'v') => {
                let text = self
                    .clipboard
                    .paste()
                    .map(|s| normalize(&s, b.eol))
                    .unwrap_or_default();
                if text.is_empty() {
                    self.message = "No clipboard text available".into()
                } else {
                    b.insert(&text)
                }
            }
            Paste(s) => {
                let text = normalize(&s, b.eol);
                if !text.is_empty() {
                    b.insert(&text)
                }
            }
            Backspace | Delete | DeleteWord => {
                let mut r = b.selection();
                if r.is_empty() {
                    if k == Delete {
                        r.end = b.next()
                    } else {
                        r.start = if k == DeleteWord {
                            cursor::previous_word(&b.text[..b.pos])
                        } else {
                            b.prev()
                        }
                    }
                }
                let p = r.start;
                b.edit(r, "", p);
            }
            Tab => {
                if cfg.insert_spaces {
                    b.insert(&" ".repeat(tab - crate::core::cursor::column(b.prefix(), tab) % tab))
                } else {
                    b.insert("\t")
                }
            }
            Enter => {
                let indent = if cfg.auto_indent {
                    b.prefix()
                        .chars()
                        .take_while(|c| matches!(c, ' ' | '\t'))
                        .collect::<String>()
                } else {
                    String::new()
                };
                b.insert(&format!("{}{indent}", b.eol))
            }
            Char(c) => {
                if cfg.auto_close_brackets && b.selection().is_empty() {
                    if ")]}".contains(c) && b.text[b.pos..].starts_with(c) {
                        b.goto(b.next());
                        return;
                    }
                    if let Some(i) = "([{".find(c) {
                        let s = format!("{}{}", c, ")]}".as_bytes()[i] as char);
                        b.edit(b.selection(), &s, b.pos + 1);
                        return;
                    }
                }
                b.insert(&c.to_string());
                if word(c) {
                    self.suggest(false)
                }
            }
            _ => (),
        }
        if extending && self.buf().selection().is_empty() {
            self.edit().clear_selection()
        }
    }
}
fn normalize(s: &str, eol: &str) -> String {
    s.replace('\0', "")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', eol)
}
