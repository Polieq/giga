use super::Buffer;
use std::ops::Range;
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionKind {
    #[default]
    Normal,
    Mark,
    Search,
}
impl Buffer {
    pub fn clear_selection(&mut self) {
        self.anchor = None;
        self.selection_kind = SelectionKind::Normal;
    }
    pub fn start_selection(&mut self, kind: SelectionKind) {
        self.anchor = Some(self.pos);
        self.selection_kind = kind;
    }

    pub fn selection(&self) -> Range<usize> {
        let a = self.anchor.unwrap_or(self.pos);
        a.min(self.pos)..a.max(self.pos)
    }
    pub fn selection_or_line(&self) -> Range<usize> {
        let r = self.selection();
        if !r.is_empty() {
            return r;
        }
        let y = self.row();
        self.starts[y]..self.starts.get(y + 1).copied().unwrap_or(self.text.len())
    }
}
