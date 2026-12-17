mod languages;
use crate::completion::word;
pub use languages::Language;
use std::ops::Range;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Normal,
    Keyword,
    Comment,
    String,
    Number,
    Operator,
    Bracket(usize),
}
#[derive(Clone, Copy, Default, PartialEq)]
struct State {
    delimiter: &'static str,
    depth: usize,
    in_tag: bool,
}
#[derive(Default)]
struct Line {
    end: State,
    tokens: Vec<(usize, Kind)>,
}
pub struct Cache {
    pub lang: Language,
    lines: Vec<Line>,
}
impl Cache {
    pub fn new(lang: Language, text: &str, starts: &[usize]) -> Self {
        let mut c = Self {
            lang,
            lines: vec![],
        };
        c.update(text, starts, 0..0);
        c
    }
    pub fn tokens(&self, y: usize) -> &[(usize, Kind)] {
        &self.lines[y].tokens
    }
    pub fn update(&mut self, text: &str, starts: &[usize], old: Range<usize>) {
        let first = old.start;
        let count = starts.len() - (self.lines.len() - old.len());
        self.lines
            .splice(old, std::iter::repeat_with(Line::default).take(count));
        let mut state = if first == 0 {
            State::default()
        } else {
            self.lines[first - 1].end
        };
        for y in first..starts.len() {
            let s = &text[starts[y]..starts.get(y + 1).copied().unwrap_or(text.len())];
            let line = lex(self.lang, s, state);
            let stable = y >= first + count && line.end == self.lines[y].end;
            state = line.end;
            self.lines[y] = line;
            if stable {
                break;
            }
        }
    }
}
fn lex(lang: Language, s: &str, mut state: State) -> Line {
    use Language::*;
    let hash = matches!(lang, Python | Bash | Ruby | Php | Toml | Yaml);
    let slash = matches!(
        lang,
        Rust | JavaScript | TypeScript | C | Cpp | CSharp | Java | Kotlin | Go | Php
    );
    let markup = matches!(lang, Html | Xml);
    let markdown = lang == Markdown;
    let dash = matches!(lang, Lua | Sql);
    let mut tokens = vec![];
    let mut i = 0;
    while i < s.len() {
        let t = &s[i..];
        let c = t.chars().next().unwrap();
        let mut n = c.len_utf8();
        let mut kind = Kind::Normal;
        if !state.delimiter.is_empty() {
            let d = state.delimiter;
            kind = if matches!(d, "*/" | "-->" | "]]") {
                Kind::Comment
            } else {
                Kind::String
            };
            if t.starts_with(d) {
                n = d.len();
                state.delimiter = ""
            } else if c == '\\' && kind != Kind::Comment {
                n += t[1..].chars().next().map_or(0, char::len_utf8)
            }
        } else if (markup || markdown) && t.starts_with("<!--") {
            state.delimiter = "-->";
            kind = Kind::Comment;
            n = 4
        } else if lang == Lua && t.starts_with("--[[") {
            state.delimiter = "]]";
            kind = Kind::Comment;
            n = 4
        } else if (hash && c == '#')
            || (slash && t.starts_with("//"))
            || (dash && t.starts_with("--"))
        {
            kind = Kind::Comment;
            n = t.len()
        } else if (slash || matches!(lang, Css | Sql)) && t.starts_with("/*") {
            state.delimiter = "*/";
            kind = Kind::Comment;
            n = 2
        } else if markup && c == '<' {
            state.in_tag = true;
            kind = Kind::Operator
        } else if markup && c == '>' {
            state.in_tag = false;
            kind = Kind::Operator
        } else if markup && !state.in_tag {
            n = t.find('<').unwrap_or(t.len())
        } else if markdown && c == '#' && s[..i].trim().is_empty() {
            kind = Kind::Keyword;
            n = t.len()
        } else if markdown && c == '`' {
            state.delimiter = if t.starts_with("```") { "```" } else { "`" };
            kind = Kind::String;
            n = state.delimiter.len()
        } else if markdown {
            if "*_[]()!>".contains(c) {
                kind = Kind::Operator
            }
        } else if lang != Plain
            && (c == '"'
                || (c == '\'' && lang != Json)
                || (c == '`'
                    && matches!(lang, JavaScript | TypeScript | Bash | Go | Ruby | Php | Sql)))
            && !(lang == Rust
                && c == '\''
                && t[1..].starts_with(word)
                && t.chars().nth(2) != Some('\''))
        {
            state.delimiter = if matches!(lang, Python | Toml) && t.starts_with("\"\"\"") {
                "\"\"\""
            } else if matches!(lang, Python | Toml) && t.starts_with("'''") {
                "'''"
            } else if c == '"' {
                "\""
            } else if c == '\'' {
                "'"
            } else {
                "`"
            };
            n = state.delimiter.len();
            kind = Kind::String;
        } else if word(c) {
            let dashed = matches!(lang, Yaml | Toml | Css | Html | Xml);
            n = t
                .find(|v| !(word(v) || dashed && v == '-'))
                .unwrap_or(t.len());
            let key = match lang {
                Css | Yaml => t[n..].trim_start().starts_with(':'),
                Toml => state.depth > 0 || t[n..].trim_start().starts_with('='),
                Html | Xml => true,
                _ => false,
            };
            if lang != Plain && c.is_ascii_digit() {
                kind = Kind::Number
            } else if key || lang.keyword(&t[..n]) {
                kind = Kind::Keyword
            }
        } else if "({[".contains(c) {
            kind = Kind::Bracket(state.depth);
            state.depth += 1
        } else if ")}]".contains(c) {
            state.depth = state.depth.saturating_sub(1);
            kind = Kind::Bracket(state.depth)
        } else if lang != Plain && "+-*/%=<>!&|^~?:".contains(c) {
            kind = Kind::Operator
        }
        if tokens.last().map(|(_, k)| *k) != Some(kind) {
            tokens.push((i, kind))
        }
        i += n;
    }
    if (matches!(state.delimiter, "'" | "\"")
        && !matches!(lang, Bash | Sql | Ruby | Php | Html | Xml))
        || (markdown && state.delimiter == "`")
    {
        state.delimiter = ""
    }
    Line { tokens, end: state }
}
