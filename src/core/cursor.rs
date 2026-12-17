use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub fn width(g: &str, x: usize, tab: usize) -> usize {
    if g == "\t" {
        tab - x % tab
    } else if g.chars().any(char::is_control) {
        1
    } else {
        g.width().max(1)
    }
}
pub fn column(s: &str, tab: usize) -> usize {
    s.graphemes(true).fold(0, |x, g| x + width(g, x, tab))
}
pub fn offset(s: &str, col: usize, tab: usize) -> usize {
    let mut x = 0;
    for (i, g) in s.grapheme_indices(true) {
        x += width(g, x, tab);
        if x > col {
            return i;
        }
    }
    s.len()
}

// Classify whole graphemes by their base character. Keep combining marks attached.
fn in_word(g: &str) -> bool {
    g.starts_with(crate::completion::word)
}

pub fn previous_word(before: &str) -> usize {
    let mut parts = before.grapheme_indices(true).rev().peekable();
    while parts.next_if(|(_, g)| !in_word(g)).is_some() {}
    let mut start = 0;
    while let Some((i, _)) = parts.next_if(|(_, g)| in_word(g)) {
        start = i
    }
    start
}

pub fn next_word(after: &str) -> usize {
    after
        .grapheme_indices(true)
        .skip_while(|(_, g)| in_word(g))
        .find(|(_, g)| in_word(g))
        .map_or(after.len(), |(i, _)| i)
}
