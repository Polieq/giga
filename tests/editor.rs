use giga::{
    app::App,
    cli::Args,
    config::Config,
    core::{Buffer, cursor::column},
    filesystem::Document,
    syntax::{Kind, Language},
    terminal::Key::{self, *},
    ui,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "giga-test-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
fn app(paths: Vec<PathBuf>) -> App {
    let mut a = App::new(Args { paths, line: 0 }).unwrap();
    a.config = Config::default();
    a.clipboard = Default::default();
    a
}
fn keys(a: &mut App, ks: &[Key]) {
    for k in ks {
        a.handle(k.clone())
    }
}
#[test]
fn unicode_and_line_endings() {
    let mut a = app(vec![]);
    let chars = ["ğ", "İ", "e\u{301}", "👩‍💻", "界", "\t"];
    for c in chars {
        a.handle(Paste(c.into()))
    }
    assert_eq!(column(&a.buf().text, 4), 8);
    for _ in chars {
        a.handle(Left)
    }
    assert_eq!(a.buf().pos, 0);
    for _ in chars {
        a.handle(Delete)
    }
    assert_eq!(a.buf().text, "");
    let mut b = Buffer::new("a\r\nb".into(), Language::Plain);
    b.goto(1);
    assert_eq!(b.next(), 3);
    b.goto(3);
    assert_eq!(b.prev(), 1);
    b.insert(b.eol);
    assert_eq!(b.text, "a\r\n\r\nb");
}
#[test]
fn undo_multiline_and_indexes() {
    let mut b = Buffer::new("ab\ncd\nab".into(), Language::Rust);
    b.goto(1);
    b.anchor = Some(6);
    b.insert("xx\ny");
    assert_eq!(b.text, "axx\nyab");
    assert_eq!(b.starts, [0, 4]);
    assert!(b.words.suggest("a").is_empty());
    b.undo(false);
    assert_eq!(b.text, "ab\ncd\nab");
    assert_eq!(b.words.suggest("a"), ["ab"]);
    b.undo(true);
    assert_eq!(b.text, "axx\nyab");
    b.undo(false);
    b.insert("Z");
    b.undo(true);
    assert_eq!(b.text, "aZb\ncd\nab");
}
#[test]
fn languages_and_completion() {
    for (ext, kw, comment) in [
        ("rs", "fn", "//"),
        ("py", "def", "#"),
        ("js", "const", "//"),
        ("tsx", "interface", "//"),
        ("sh", "then", "#"),
    ] {
        let lang = Language::detect(Path::new(&format!("a.{ext}")));
        let b = Buffer::new(
            format!("{kw} hello hello hello help help helpMe {comment} abc"),
            lang,
        );
        let t = b.syntax.tokens(0);
        assert_eq!(t[0].1, Kind::Keyword);
        assert_eq!(t.last().unwrap().1, Kind::Comment);
        assert_eq!(b.words.suggest("hel"), ["hello", "help"]);
        assert!(b.words.suggest("hello").is_empty());
    }
    let mut b = Buffer::new("/*\nfn x()\n*/\nfn y()".into(), Language::Rust);
    assert_eq!(b.syntax.tokens(1)[0].1, Kind::Comment);
    b.edit(0..2, "", 0);
    assert_eq!(b.syntax.tokens(1)[0].1, Kind::Keyword);
    b.undo(false);
    assert_eq!(b.syntax.tokens(1)[0].1, Kind::Comment);
}
#[test]
fn completion_accept_dismiss_and_indent() {
    let mut a = app(vec![]);
    keys(
        &mut a,
        &[
            Paste("value value\n".into()),
            Char('v'),
            Char('a'),
            Char('l'),
        ],
    );
    assert_eq!(a.suggestions, ["value"]);
    keys(
        &mut a,
        &[Esc, Ctrl(' '), Tab, Enter, Tab, Char('('), Char(')')],
    );
    assert_eq!(a.buf().text, "value value\nvalue\n    ()");
}
#[test]
fn search_replace_mark_copy() {
    let mut a = app(vec![]);
    keys(
        &mut a,
        &[
            Paste("one two one".into()),
            Ctrl('w'),
            Paste("one".into()),
            Enter,
        ],
    );
    assert_eq!(a.buf().selection(), 0..3);
    keys(&mut a, &[Alt('w'), Alt('6'), Ctrl('u')]);
    assert_eq!(a.buf().text, "one two oneone");
    keys(
        &mut a,
        &[Ctrl('\\'), Paste("one".into()), Enter, Char('X'), Enter],
    );
    assert_eq!(a.buf().text, "X two XX");
    keys(&mut a, &[Alt('a'), Right, Ctrl('k'), End, Ctrl('u')]);
    assert_eq!(a.buf().text, " two XXX");
}
#[test]
fn save_roundtrip_conflict_and_errors() {
    let tmp = Sandbox::new();
    let p = tmp.0.join("a.rs");
    for s in ["", "hello", "ş\n", "a\r\nb\r\n", "a\r\nb\nc"] {
        fs::write(&p, s).unwrap();
        let mut d = Document::new(Some(p.clone())).unwrap();
        assert!(d.save(p.clone(), false).unwrap());
        assert_eq!(fs::read(&p).unwrap(), s.as_bytes());
    }
    let mut d = Document::new(Some(p.clone())).unwrap();
    d.buf.insert("mine");
    fs::write(&p, "changed").unwrap();
    assert!(!d.save(p.clone(), false).unwrap());
    assert_eq!(fs::read_to_string(&p).unwrap(), "changed");
    assert!(d.save(p.clone(), true).unwrap());
    assert!(!d.dirty());
    fs::write(&p, [255]).unwrap();
    assert!(Document::new(Some(p.clone())).is_err());
    fs::write(&p, "locked").unwrap();
    let mut perm = fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&p, perm).unwrap();
    let mut d = Document::new(Some(p.clone())).unwrap();
    assert!(d.save(p, false).is_err())
}
#[test]
fn explorer_tabs_and_exit() {
    let tmp = Sandbox::new();
    let dir = tmp.0.join("src");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("a.rs"), "fn a()").unwrap();
    fs::write(tmp.0.join("b"), "b").unwrap();
    fs::write(tmp.0.join(".hidden"), "").unwrap();
    let mut a = app(vec![tmp.0.clone()]);
    a.tree.hidden = false;
    a.tree.refresh().unwrap();
    assert_eq!(a.tree.rows.len(), 2);
    assert!(a.tree.rows[0].dir);
    keys(
        &mut a,
        &[
            Right,
            Down,
            Enter,
            Char('x'),
            Ctrl('b'),
            Down,
            Enter,
            Char('y'),
            PrevTab,
        ],
    );
    assert_eq!(a.docs.len(), 2);
    assert_eq!(a.buf().pos, 1);
    keys(&mut a, &[Ctrl('b'), Up, Enter]);
    assert_eq!(a.docs.len(), 2);
    keys(&mut a, &[Ctrl('x'), Esc]);
    assert!(!a.quit);
    keys(&mut a, &[Ctrl('x'), Char('y'), Char('n')]);
    assert!(a.quit);
    assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), "xfn a()");
    assert_eq!(fs::read_to_string(tmp.0.join("b")).unwrap(), "b")
}
#[test]
fn config_and_safe_rendering() {
    Config::parse(include_str!("../config.example.toml")).unwrap();
    assert!(Config::parse("[editor]\ntab_size=0").is_err());
    assert!(Config::parse("[bad").is_err());
    let mut a = app(vec![]);
    a.config.appearance.indent_rainbow = true;
    a.config.appearance.colored_brackets = true;
    keys(
        &mut a,
        &[Paste("\t(\x1b]52;abc\x07)\nlonglonglong 你好".into())],
    );
    for size in [(1, 1), (16, 5), (40, 10), (80, 24), (140, 50)] {
        let frame = ui::render(&mut a, size);
        assert!(!frame.contains("\x1b]52"));
    }
    let frame = ui::render(&mut a, (80, 24));
    assert!(frame.contains("48;5;17m"));
    assert!(frame.contains("38;5;221;"));
}

#[test]
fn cancelling_exit_keeps_all_tabs() {
    let tmp = Sandbox::new();
    let mut a = app(vec![tmp.0.join("new1"), tmp.0.join("new2")]);
    keys(
        &mut a,
        &[Char('a'), NextTab, Char('b'), Ctrl('x'), Char('n'), Esc],
    );
    assert!(!a.quit);
    assert_eq!(a.docs.len(), 2);
    assert_eq!(a.docs[0].buf.text, "a");
    keys(&mut a, &[Ctrl('x'), Char('y'), Char('y')]);
    assert!(a.quit);
    assert_eq!(fs::read(tmp.0.join("new1")).unwrap(), b"a");
    assert_eq!(fs::read(tmp.0.join("new2")).unwrap(), b"b");
}
#[test]
fn save_as_and_external_changes() {
    let tmp = Sandbox::new();
    let p = tmp.0.join("new.py");
    let mut a = app(vec![]);
    keys(
        &mut a,
        &[
            Paste("def test".into()),
            Ctrl('o'),
            Paste(p.to_string_lossy().into_owned()),
            Enter,
        ],
    );
    assert_eq!(a.buf().syntax.lang, Language::Python);
    fs::write(&p, "external").unwrap();
    keys(&mut a, &[Char('!'), Ctrl('s'), Char('n')]);
    assert_eq!(fs::read(&p).unwrap(), b"external");
    assert!(a.docs[0].dirty());
    keys(&mut a, &[Ctrl('s'), Char('y')]);
    assert_eq!(fs::read(&p).unwrap(), b"def test!");
}
#[test]
fn navigation_dismisses_search_but_extends_manual_mark() {
    let mut a = app(vec![]);
    keys(
        &mut a,
        &[
            Paste("foo abc".into()),
            Ctrl('w'),
            Paste("foo".into()),
            Enter,
            Right,
            Char('x'),
        ],
    );
    assert_eq!(a.buf().text, "foo xabc");
    keys(&mut a, &[Alt('a'), Right, Right, Char('y')]);
    assert_eq!(a.buf().text, "foo xyc");
}

#[test]
fn more_languages_color_real_constructs() {
    for (ext, source, expected) in [
        ("c", "int main()", Language::C),
        ("hpp", "template <class T>", Language::Cpp),
        ("cs", "namespace Test", Language::CSharp),
        ("java", "public class App", Language::Java),
        ("kt", "fun main()", Language::Kotlin),
        ("go", "package main", Language::Go),
        ("rb", "def greet", Language::Ruby),
        ("lua", "local n", Language::Lua),
        ("php", "function hello", Language::Php),
        ("SQL", "SeLeCt name", Language::Sql),
        ("json", "{\"a\":true}", Language::Json),
        ("toml", "tab_size = 4", Language::Toml),
        ("yml", "some-key: value", Language::Yaml),
        ("css", "font-size: 1em", Language::Css),
        ("html", "<section>Hello</section>", Language::Html),
        ("xml", "<entry />", Language::Xml),
        ("md", "# Title", Language::Markdown),
    ] {
        let lang = Language::detect(Path::new(&format!("test.{ext}")));
        assert_eq!(lang, expected);
        let b = Buffer::new(source.into(), lang);
        assert!(
            b.syntax.tokens(0).iter().any(|(_, k)| *k == Kind::Keyword),
            "{ext}"
        );
    }
    for (ext, start, end, code) in [
        ("java", "/*", "*/", "class A"),
        ("html", "<!--", "-->", "<p>"),
        ("lua", "--[[", "]]", "return true"),
    ] {
        let mut b = Buffer::new(
            format!("{start}\n{code}\n{end}\n{code}"),
            Language::detect(Path::new(&format!("a.{ext}"))),
        );
        assert_eq!(b.syntax.tokens(1)[0].1, Kind::Comment);
        assert_ne!(b.syntax.tokens(3)[0].1, Kind::Comment);
        b.edit(0..start.len(), "", 0);
        assert_ne!(b.syntax.tokens(1)[0].1, Kind::Comment);
        b.undo(false);
        assert_eq!(b.syntax.tokens(1)[0].1, Kind::Comment);
    }
}

#[test]
fn settings_round_trip_preserves_comments_and_rejects_conflicts() {
    use giga::config::OPTIONS;
    let tmp = Sandbox::new();
    let p = tmp.0.join("giga/config.toml");
    let original = Config::default();
    let mut edited = original.clone();
    for option in OPTIONS {
        option.adjust(&mut edited, 1)
    }
    edited.save_to(&p, &original).unwrap();
    assert_eq!(
        Config::parse(&fs::read_to_string(&p).unwrap()).unwrap(),
        edited
    );
    assert!(original.save_to(&p, &original).is_err());
    fs::write(&p, "# hello\r\n[editor]\r\ntab_size = 4 # keep\r\n").unwrap();
    edited.save_to(&p, &original).unwrap();
    let content = fs::read_to_string(&p).unwrap();
    assert!(content.contains("# hello\r\n"));
    assert!(content.contains("tab_size = 5 # keep\r\n"));
    fs::write(&p, "???").unwrap();
    assert!(edited.save_to(&p, &original).is_err());
    assert_eq!(fs::read_to_string(&p).unwrap(), "???");
    assert!(Config::parse("[appearance]\ntheme='missing'").is_err());
}
#[test]
fn theme_preview_and_cancel() {
    let mut a = app(vec![]);
    keys(&mut a, &[Char('z'), Alt('s')]);
    for name in ["default", "ocean", "ember", "paper", "default"] {
        let frame = ui::render(&mut a, (80, 24));
        assert!(frame.contains(name));
        assert!(frame.contains("Settings"));
        a.handle(Right);
    }
    keys(&mut a, &[End, Char(' ')]);
    for size in [(16, 5), (40, 9), (80, 24)] {
        let frame = ui::render(&mut a, size);
        assert!(frame.contains("On"));
    }
    a.handle(Esc);
    assert_eq!(a.config, Config::default());
    assert_eq!(a.buf().text, "z")
}

#[test]
fn explorer_creates_and_deletes_safely() {
    use giga::app::Mode;
    let tmp = Sandbox::new();
    let mut a = app(vec![tmp.0.clone()]);
    let folder = tmp.0.join("work");
    let path = folder.join("test.go");
    keys(
        &mut a,
        &[
            Char('d'),
            Paste("work".into()),
            Enter,
            Char('f'),
            Paste("test.go".into()),
            Enter,
        ],
    );
    assert!(path.is_file());
    assert_eq!(a.buf().syntax.lang, Language::Go);
    keys(&mut a, &[Char('x'), Ctrl('b'), Delete]);
    assert!(matches!(a.mode, Mode::Files));
    assert!(a.message.contains("Close open"));
    assert!(path.exists());
    keys(&mut a, &[Left, Char('x')]);
    assert!(a.message.contains("Close open"));
    assert_eq!(a.buf().text, "x");
    keys(
        &mut a,
        &[Char('D'), Paste("empty".into()), Enter, Delete, Esc],
    );
    assert!(tmp.0.join("empty").is_dir());
    keys(&mut a, &[Delete, Char('y')]);
    assert!(!tmp.0.join("empty").exists());
    let mut a = app(vec![tmp.0.clone()]);
    keys(&mut a, &[Right, Down, Delete, Char('n')]);
    assert!(path.exists());
    keys(&mut a, &[Delete, Char('y')]);
    assert!(!path.exists());
    fs::write(&path, "keep").unwrap();
    keys(&mut a, &[Char('x'), Paste("wrong".into()), Enter]);
    assert!(path.exists());
    keys(&mut a, &[Char('x'), Paste("work".into()), Enter]);
    assert!(!folder.exists());
}
#[test]
fn explorer_rejects_escaping_paths_and_never_follows_links_on_delete() {
    use std::os::unix::fs::symlink;
    let tmp = Sandbox::new();
    let external = Sandbox::new();
    let file = tmp.0.join("file");
    fs::write(&file, "keep").unwrap();
    let mut a = app(vec![tmp.0.clone()]);
    for name in [
        "../escape",
        "one/two",
        "file",
        "..",
        "",
        ".",
        "/tmp/giga-invalid",
    ] {
        keys(&mut a, &[Char('f'), Paste(name.into()), Enter]);
        assert!(!a.message.is_empty());
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), "keep");
    let target = external.0.join("important");
    fs::write(&target, "keep").unwrap();
    let link = tmp.0.join("alias");
    symlink(&external.0, &link).unwrap();
    a.tree.refresh().unwrap();
    keys(&mut a, &[Delete, Char('y')]);
    assert!(!link.is_symlink());
    assert!(target.exists());
    a.handle(Delete);
    fs::rename(&file, tmp.0.join("moved")).unwrap();
    fs::write(&file, "new").unwrap();
    a.handle(Char('y'));
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
}

#[test]
fn new_file_does_not_collide_with_unsaved_tab() {
    let tmp = Sandbox::new();
    let path = tmp.0.join("draft");
    let mut a = app(vec![path.clone()]);
    keys(
        &mut a,
        &[
            Char('z'),
            Ctrl('b'),
            Char('f'),
            Paste("draft".into()),
            Enter,
        ],
    );
    assert!(!path.exists());
    assert!(a.docs[0].dirty());
    assert_eq!(a.buf().text, "z");
    assert!(a.message.contains("Already open"));
}

#[test]
fn word_commands_follow_identifiers_and_undo() {
    let mut a = app(vec![]);
    let text = "e\u{301}lan_1.İki  例子\nlast";
    keys(&mut a, &[Paste(text.into()), WordLeft]);
    assert_eq!(a.buf().pos, text.find("last").unwrap());
    a.handle(WordLeft);
    assert_eq!(a.buf().pos, text.find("例子").unwrap());
    keys(&mut a, &[WordLeft, WordLeft, WordLeft]);
    assert_eq!(a.buf().pos, 0);
    a.handle(WordRight);
    assert_eq!(a.buf().pos, text.find("İki").unwrap());
    a.handle(DeleteWord);
    assert_eq!(a.buf().text, "İki  例子\nlast");
    a.handle(Ctrl('z'));
    assert_eq!(a.buf().text, text);
    keys(&mut a, &[Alt('a'), WordRight, DeleteWord]);
    assert_eq!(a.buf().text, "e\u{301}lan_1.例子\nlast");
    keys(&mut a, &[Ctrl('z'), End, WordRight, WordRight, WordRight]);
    assert_eq!(a.buf().pos, text.len());
    a.handle(DeleteWord);
    assert_eq!(a.buf().text, "e\u{301}lan_1.İki  例子\n");
    keys(&mut a, &[Ctrl('w'), Paste("İki".into()), Enter, WordRight]);
    assert_eq!(a.buf().anchor, None);
    assert_eq!(giga::core::cursor::previous_word("hi\r\nworld"), 4);
}

use giga::terminal::{
    MouseAction::{self, *},
    MouseEvent,
};
fn mouse(a: &mut App, size: (usize, usize), action: MouseAction, x: usize, y: usize) {
    ui::render(a, size);
    a.handle(Mouse(MouseEvent { x, y, action }));
}
#[test]
fn pointer_uses_display_cells_drag_and_scroll() {
    let mut a = app(vec![]);
    let size = (60, 7);
    let text = "\t界e\u{301}!\nsecond\nthree\nfour\nfive\nsix\nseven\neight";
    keys(&mut a, &[Paste(text.into()), Ctrl('_'), Char('1'), Enter]);
    mouse(&mut a, size, Press, 5, 1);
    assert_eq!(a.buf().pos, 0);
    mouse(&mut a, size, Press, 8, 1);
    assert_eq!(a.buf().pos, 1);
    mouse(&mut a, size, Press, 9, 1);
    assert_eq!(a.buf().pos, 4);
    mouse(&mut a, size, Drag, 6, 2);
    mouse(&mut a, size, Release, 6, 2);
    assert_eq!(&text[a.buf().selection()], "e\u{301}!\nsec");
    mouse(&mut a, size, Drag, 3, 1);
    assert_eq!(&text[a.buf().selection()], "e\u{301}!\nsec");
    mouse(&mut a, size, Press, 40, 1);
    assert_eq!(a.buf().pos, text.find('\n').unwrap());
    assert_eq!(a.buf().anchor, None);
    let old = a.buf().pos;
    mouse(&mut a, size, WheelDown, 8, 1);
    assert_eq!(a.buf().pos, old);
    let frame = ui::render(&mut a, size);
    assert!(!frame.contains("\x1b[?25h"));
    assert_eq!(a.buf().top, 3);
    mouse(&mut a, size, Press, 1, 2);
    assert_eq!(a.buf().pos, text.find("five").unwrap());
    mouse(&mut a, size, WheelUp, 8, 2);
    a.handle(Left);
    ui::render(&mut a, size);
    assert_eq!(a.buf().top, 0);
    a.config.editor.line_numbers = false;
    mouse(&mut a, size, Press, 2, 2);
    assert_eq!(a.buf().pos, text.find("second").unwrap() + 2);
}
#[test]
fn mouse_uses_horizontal_scroll_and_clamps_empty_space() {
    let mut a = app(vec![]);
    a.handle(Paste("abcdefghijklmnopqrstuvwxyz".into()));
    let size = (16, 6);
    mouse(&mut a, size, Press, 4, 1);
    assert_eq!(a.buf().pos, 15);
    mouse(&mut a, size, Press, 7, 2);
    assert_eq!(a.buf().pos, 26);
}
#[test]
fn explorer_tabs_and_mouse_confirmations() {
    use giga::app::Mode;
    let tmp = Sandbox::new();
    let dir = tmp.0.join("src");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("a"), "abc").unwrap();
    fs::write(tmp.0.join("b"), "second").unwrap();
    let mut a = app(vec![tmp.0.clone()]);
    let size = (80, 12);
    mouse(&mut a, size, Press, 3, 1);
    assert!(a.tree.expanded.contains(&dir));
    mouse(&mut a, size, RightPress, 6, 2);
    assert!(matches!(a.mode, Mode::Files));
    assert_eq!(a.tree.selected, 1);
    a.handle(Delete);
    mouse(&mut a, size, Press, 3, 3);
    mouse(&mut a, size, Press, 3, 11);
    assert!(matches!(a.mode, Mode::ConfirmDelete(_)));
    assert!(dir.join("a").exists());
    a.handle(Esc);
    mouse(&mut a, size, Press, 6, 2);
    assert_eq!(a.buf().text, "abc");
    mouse(&mut a, size, Press, 3, 3);
    assert_eq!(a.buf().text, "second");
    mouse(&mut a, size, Press, 25, 0);
    assert_eq!(a.active, 0);
    mouse(&mut a, size, Press, 29, 1);
    assert_eq!(a.buf().pos, 2);
    mouse(&mut a, size, WheelDown, 25, 0);
    assert_eq!(a.active, 1);
    mouse(&mut a, size, Press, 3, 1);
    assert!(a.tree.expanded.is_empty());
    mouse(&mut a, size, Press, 3, 2);
    assert_eq!(a.docs.len(), 2);
    mouse(&mut a, (40, 12), Press, 8, 0);
    assert_eq!(a.active, 0);
    mouse(&mut a, (40, 12), Press, 2, 0);
    assert!(matches!(a.mode, Mode::Files));
    mouse(&mut a, (40, 12), Press, 4, 2);
    assert_eq!(a.active, 1);
}
#[test]
fn explorer_wheel_and_popup_targets() {
    let tmp = Sandbox::new();
    for i in 0..9 {
        fs::write(tmp.0.join(i.to_string()), i.to_string()).unwrap()
    }
    let mut a = app(vec![tmp.0.clone()]);
    let size = (80, 7);
    mouse(&mut a, size, WheelDown, 1, 1);
    mouse(&mut a, size, Press, 2, 1);
    assert_eq!(a.buf().text, "3");
    keys(
        &mut a,
        &[
            End,
            Paste(" value value\n".into()),
            Char('v'),
            Char('a'),
            Char('l'),
        ],
    );
    mouse(&mut a, size, Press, 31, 3);
    assert!(a.buf().text.ends_with("\nvalue"));
    mouse(&mut a, size, Press, 44, 6);
    assert!(matches!(a.mode, giga::app::Mode::Settings(_)));
    mouse(&mut a, size, Press, 15, 1);
    assert!(ui::render(&mut a, size).contains("ocean"));
    mouse(&mut a, size, RightPress, 15, 1);
    assert!(ui::render(&mut a, size).contains("default"));
    mouse(&mut a, size, Press, 10, 6);
    assert!(matches!(a.mode, giga::app::Mode::Edit));
}

#[test]
fn shift_arrows_extend_reverse_and_collapse_by_grapheme() {
    let mut a = app(vec![]);
    let text = "a👩‍💻e\u{301}z";
    keys(
        &mut a,
        &[Paste(text.into()), Home, Right, ShiftRight, ShiftRight],
    );
    assert_eq!(&text[a.buf().selection()], "👩‍💻e\u{301}");
    keys(&mut a, &[ShiftLeft, ShiftLeft]);
    assert!(a.buf().anchor.is_none());
    a.handle(ShiftLeft);
    assert_eq!(&text[a.buf().selection()], "a");
    a.handle(Right);
    assert_eq!(a.buf().pos, 1);
    assert!(a.buf().anchor.is_none());
    keys(&mut a, &[ShiftRight, Left]);
    assert_eq!(a.buf().pos, 1);
    keys(&mut a, &[ShiftEnd, Char('!')]);
    assert_eq!(a.buf().text, "a!");
    a.handle(Ctrl('z'));
    assert_eq!(a.buf().text, text);
    keys(&mut a, &[ShiftHome, Esc]);
    assert_eq!(a.buf().anchor, None);
}
#[test]
fn shift_vertical_preserves_goal_and_crlf() {
    let tmp = Sandbox::new();
    let path = tmp.0.join("doc");
    let text = "ab界z\r\nx\r\n\tlast";
    fs::write(&path, text).unwrap();
    let mut a = app(vec![path]);
    keys(&mut a, &[Right, Right, Right, ShiftDown]);
    assert_eq!(&text[a.buf().selection()], "z\r\nx");
    a.handle(ShiftDown);
    assert_eq!(&text[a.buf().selection()], "z\r\nx\r\n\t");
    keys(&mut a, &[ShiftUp, ShiftUp]);
    assert!(a.buf().anchor.is_none());
    keys(&mut a, &[ShiftDown, Ctrl('k')]);
    assert_eq!(a.buf().text, "ab界\r\n\tlast");
    a.handle(Ctrl('u'));
    assert_eq!(a.buf().text, text);
}
#[test]
fn shift_word_and_local_clipboard_fallback() {
    let mut a = app(vec![]);
    keys(
        &mut a,
        &[Paste("first second".into()), ShiftWordLeft, Ctrl('c')],
    );
    assert!(a.message.contains("Giga only"));
    keys(&mut a, &[Home, ShiftWordRight, Ctrl('v')]);
    assert_eq!(a.buf().text, "secondsecond");
    a.handle(Ctrl('z'));
    assert_eq!(a.buf().text, "first second");
    keys(
        &mut a,
        &[Home, Alt('a'), Right, Right, Ctrl('k'), End, Ctrl('v')],
    );
    assert_eq!(a.buf().text, "rst secondfi");
    let mut empty = app(vec![]);
    keys(&mut empty, &[Paste("keep".into()), ShiftHome, Ctrl('v')]);
    assert_eq!(empty.buf().text, "keep");
    assert_eq!(empty.buf().selection(), 0..4);
}
