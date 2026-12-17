use super::{SelectionKind, cursor, history::Edit};
use crate::{
    completion::Index,
    syntax::{Cache, Language},
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
pub struct Buffer {
    pub text: String,
    pub pos: usize,
    pub selection_kind: SelectionKind,
    pub anchor: Option<usize>,
    pub starts: Vec<usize>,
    pub words: Index,
    pub syntax: Cache,
    pub top: usize,
    pub left: usize,
    pub eol: &'static str,
    pub(super) undo: Vec<Edit>,
    pub(super) redo: Vec<Edit>,
    goal: Option<usize>,
}
impl Buffer {
    pub fn new(text: String, lang: Language) -> Self {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let starts = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect::<Vec<_>>();
        let mut words = Index::default();
        words.update(&text, true);
        let syntax = Cache::new(lang, &text, &starts);
        Self {
            text,
            starts,
            words,
            syntax,
            eol,
            pos: 0,
            selection_kind: SelectionKind::Normal,
            anchor: None,
            top: 0,
            left: 0,
            undo: vec![],
            redo: vec![],
            goal: None,
        }
    }
    pub fn row_at(&self, i: usize) -> usize {
        self.starts.partition_point(|x| *x <= i) - 1
    }
    pub fn row(&self) -> usize {
        self.row_at(self.pos)
    }
    pub fn line(&self, y: usize) -> &str {
        let start = self.starts[y];
        match self.starts.get(y + 1) {
            Some(end) => {
                let line = &self.text[start..end - 1];
                line.strip_suffix('\r').unwrap_or(line)
            }
            None => &self.text[start..],
        }
    }
    pub fn prefix(&self) -> &str {
        &self.text[self.starts[self.row()]..self.pos]
    }
    pub fn goto(&mut self, p: usize) {
        self.goal = None;
        let start = self.starts[self.row_at(p)];
        self.pos = self.text[start..]
            .grapheme_indices(true)
            .find(|(i, _)| start + i >= p)
            .map_or(self.text.len(), |(i, _)| start + i);
    }
    pub fn prev(&self) -> usize {
        self.text[..self.pos]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    pub fn next(&self) -> usize {
        self.pos
            + self.text[self.pos..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }
    pub fn vertical(&mut self, dy: isize, tab: usize) {
        let x = self
            .goal
            .unwrap_or_else(|| cursor::column(self.prefix(), tab));
        self.goal = Some(x);
        let y = self
            .row()
            .saturating_add_signed(dy)
            .min(self.starts.len() - 1);
        self.pos = self.starts[y] + cursor::offset(self.line(y), x, tab);
    }
    pub fn insert(&mut self, s: &str) {
        let r = self.selection();
        let p = r.start + s.len();
        self.edit(r, s, p)
    }
    pub fn edit(&mut self, r: Range<usize>, s: &str, p: usize) {
        if self.text[r.clone()] == *s {
            self.clear_selection();
            self.goto(p);
            return;
        }
        let e = Edit {
            start: r.start,
            old: self.text[r.clone()].into(),
            new: s.into(),
            before: self.pos,
            after: p,
        };
        self.apply(r, s, p);
        self.undo.push(e);
        self.redo.clear();
    }
    // Reindex whole touched lines so joins, splits and partial identifiers stay consistent.
    pub(super) fn apply(&mut self, r: Range<usize>, s: &str, p: usize) {
        let a = self.row_at(r.start);
        let b = self.row_at(r.end);
        let start = self.starts[a];
        let end = self.starts.get(b + 1).copied().unwrap_or(self.text.len());
        self.words.update(&self.text[start..end], false);
        let delta = s.len() as isize - r.len() as isize;
        if delta != 0 {
            for i in &mut self.starts[b + 1..] {
                *i = i.saturating_add_signed(delta)
            }
        }
        let lines = s.match_indices('\n').map(|(i, _)| r.start + i + 1);
        self.starts.splice(a + 1..b + 1, lines);
        self.text.replace_range(r, s);
        self.words
            .update(&self.text[start..end.saturating_add_signed(delta)], true);
        self.syntax.update(&self.text, &self.starts, a..b + 1);
        self.clear_selection();
        self.goto(p);
    }
}
