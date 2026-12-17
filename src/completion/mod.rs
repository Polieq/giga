use std::collections::BTreeMap;
pub fn word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}
#[derive(Default)]
pub struct Index(BTreeMap<String, usize>);
impl Index {
    pub fn update(&mut self, line: &str, add: bool) {
        for w in line
            .split(|c| !word(c))
            .filter(|s| s.starts_with(|c: char| c == '_' || c.is_alphabetic()))
        {
            if add {
                *self.0.entry(w.into()).or_default() += 1
            } else if let Some(n) = self.0.get_mut(w) {
                *n -= 1;
                if *n == 0 {
                    self.0.remove(w);
                }
            }
        }
    }
    pub fn suggest(&self, prefix: &str) -> Vec<String> {
        let mut found: Vec<_> = self
            .0
            .range(prefix.to_owned()..)
            .take_while(|(w, _)| w.starts_with(prefix))
            .filter(|(w, n)| **n >= 2 && w.as_str() != prefix)
            .collect();
        found.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        found.into_iter().take(6).map(|(w, _)| w.clone()).collect()
    }
}
