use super::Buffer;
impl Buffer {
    pub fn find(&mut self, q: &str) -> bool {
        if q.is_empty() {
            return false;
        }
        if let Some(i) = self.text[self.pos..]
            .find(q)
            .map(|i| i + self.pos)
            .or_else(|| self.text.find(q))
        {
            self.goto(i);
            self.start_selection(super::SelectionKind::Search);
            self.goto(i + q.len());
            true
        } else {
            false
        }
    }
    pub fn replace_all(&mut self, q: &str, to: &str) -> usize {
        if q.is_empty() {
            return 0;
        }
        let n = self.text.matches(q).count();
        if n > 0 {
            let new = self.text.replace(q, to);
            self.edit(0..self.text.len(), &new, 0)
        }
        n
    }
}
