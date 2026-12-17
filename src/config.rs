use crate::filesystem::{Document, resolve};
use serde::Deserialize;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Default,
    Ocean,
    Ember,
    Paper,
}
impl Theme {
    const ALL: [Self; 4] = [Self::Default, Self::Ocean, Self::Ember, Self::Paper];
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Ocean => "ocean",
            Self::Ember => "ember",
            Self::Paper => "paper",
        }
    }
}

macro_rules! settings {
    ($name:ident { $($field:ident : $ty:ty = $default:expr),* }) => {
        #[derive(Deserialize, Debug, Clone, PartialEq)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name {
            $(pub $field: $ty),*
        }
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default),* }
            }
        }
    };
}

settings!(Config {
    editor: Editor = Editor::default(),
    appearance: Appearance = Appearance::default(),
    explorer: Explorer = Explorer::default(),
    completion: Completion = Completion::default()
});
settings!(Editor {
    line_numbers: bool = true,
    tab_size: usize = 4,
    insert_spaces: bool = true,
    auto_indent: bool = true,
    auto_close_brackets: bool = true,
    highlight_current_line: bool = true
});
settings!(Appearance {
    theme: Theme = Theme::default(),
    syntax_highlighting: bool = true,
    colored_brackets: bool = false,
    indent_rainbow: bool = false,
    show_whitespace: bool = false
});
settings!(Explorer {
    width: usize = 24,
    show_hidden: bool = false
});
settings!(Completion {
    enabled: bool = true,
    minimum_prefix: usize = 3
});
impl Config {
    pub fn parse(s: &str) -> Result<Self, String> {
        let c: Self = toml::from_str(s).map_err(|e| e.message().to_owned())?;
        if !(1..=16).contains(&c.editor.tab_size)
            || c.explorer.width < 8
            || c.completion.minimum_prefix == 0
        {
            return Err("expected tab_size 1–16, width >= 8, minimum_prefix >= 1".into());
        }
        Ok(c)
    }
    pub fn path() -> Option<PathBuf> {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|dir| dir.join("giga/config.toml"))
    }
    pub fn load() -> Result<Self, String> {
        let Some(path) = Self::path() else {
            return Ok(Self::default());
        };
        match fs::read_to_string(path) {
            Ok(s) => Self::parse(&s),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save_to(&self, path: &Path, previous: &Config) -> io::Result<()> {
        fs::create_dir_all(
            path.parent()
                .ok_or_else(|| io::Error::other("Missing config directory"))?,
        )?;
        let path = resolve(path)?;
        let mut file = Document::new(Some(path.clone()))?;
        let source = &file.buf.text;
        let disk = Self::parse(source).map_err(io::Error::other)?;
        if disk != *previous {
            return Err(io::Error::other(
                "Settings changed on disk. Restart before saving.",
            ));
        }
        let mut doc = source
            .parse::<toml_edit::DocumentMut>()
            .map_err(io::Error::other)?;
        for setting in OPTIONS {
            let new = setting.get(self);
            if new == setting.get(&disk) {
                continue;
            }
            let section = doc
                .entry(setting.section)
                .or_insert(toml_edit::Item::Table(toml_edit::Table::new()))
                .as_table_like_mut()
                .ok_or_else(|| io::Error::other("Invalid settings section"))?;
            let mut value = match new {
                Value::Switch(b) => toml_edit::Value::from(b),
                Value::Count(n) => {
                    toml_edit::Value::from(i64::try_from(n).map_err(io::Error::other)?)
                }
                Value::Palette(t) => toml_edit::Value::from(t.name()),
            };
            if let Some(old) = section.get(setting.key).and_then(|v| v.as_value()) {
                *value.decor_mut() = old.decor().clone();
            }
            section.insert(setting.key, toml_edit::Item::Value(value));
        }
        let text = doc.to_string().replace('\n', file.buf.eol);
        if Self::parse(&text).map_err(io::Error::other)? != *self {
            return Err(io::Error::other("Could not serialize settings"));
        }
        if text != *source {
            file.buf.edit(0..source.len(), &text, 0);
            if !file.save(path, false)? {
                return Err(io::Error::other("Settings changed while saving"));
            }
        }
        Ok(())
    }
}

#[derive(PartialEq)]
enum Value {
    Switch(bool),
    Count(usize),
    Palette(Theme),
}
pub struct OptionRow {
    pub label: &'static str,
    section: &'static str,
    key: &'static str,
    read: fn(&Config) -> Value,
    change: fn(&mut Config, isize),
}
impl OptionRow {
    fn get(&self, c: &Config) -> Value {
        (self.read)(c)
    }
    pub fn display(&self, c: &Config) -> String {
        match self.get(c) {
            Value::Switch(true) => "On".into(),
            Value::Switch(false) => "Off".into(),
            Value::Count(n) => n.to_string(),
            Value::Palette(t) => t.name().into(),
        }
    }
    pub fn adjust(&self, c: &mut Config, dir: isize) {
        (self.change)(c, dir)
    }
}
macro_rules! option {
    ($label:literal, $group:ident.$field:ident,$kind:ident,$adjust:expr) => {
        OptionRow {
            label: $label,
            section: stringify!($group),
            key: stringify!($field),
            read: |c| Value::$kind(c.$group.$field),
            change: |c, dir| c.$group.$field = ($adjust)(c.$group.$field, dir),
        }
    };
    ($label:literal, $group:ident.$field:ident) => {
        option!($label, $group.$field, Switch, |v: bool, _| !v)
    };
    ($label:literal, $group:ident.$field:ident,$min:literal,$max:expr) => {
        option!($label, $group.$field, Count, |v: usize, dir| v
            .saturating_add_signed(dir)
            .clamp($min, $max))
    };
}
pub const OPTIONS: &[OptionRow] = &[
    option!("Theme", appearance.theme, Palette, |t, dir: isize| {
        let i = Theme::ALL.iter().position(|v| *v == t).unwrap() as isize;
        Theme::ALL[(i + dir).rem_euclid(Theme::ALL.len() as isize) as usize]
    }),
    option!("Syntax coloring", appearance.syntax_highlighting),
    option!("Colored brackets", appearance.colored_brackets),
    option!("Indent rainbow", appearance.indent_rainbow),
    option!("Show whitespace", appearance.show_whitespace),
    option!("Line numbers", editor.line_numbers),
    option!("Highlight current line", editor.highlight_current_line),
    option!("Tab size", editor.tab_size, 1, 16),
    option!("Insert spaces", editor.insert_spaces),
    option!("Auto indent", editor.auto_indent),
    option!("Pair brackets", editor.auto_close_brackets),
    option!("Word suggestions", completion.enabled),
    option!(
        "Minimum prefix",
        completion.minimum_prefix,
        1,
        i64::MAX as usize
    ),
    option!("Explorer width", explorer.width, 8, i64::MAX as usize),
    option!("Show hidden files", explorer.show_hidden),
];
