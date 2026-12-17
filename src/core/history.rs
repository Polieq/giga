use super::Buffer;
pub(super) struct Edit {
    pub start: usize,
    pub old: String,
    pub new: String,
    pub before: usize,
    pub after: usize,
}
impl Buffer {
    pub fn undo(&mut self, redo: bool) {
        if let Some(e) = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        } {
            if redo {
                self.apply(e.start..e.start + e.old.len(), &e.new, e.after);
                self.undo.push(e)
            } else {
                self.apply(e.start..e.start + e.new.len(), &e.old, e.before);
                self.redo.push(e)
            }
        }
    }
}
