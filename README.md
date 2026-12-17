<h1 align="center">Giga</h1>

<p align="center">
  <a href="https://github.com/Polieq/giga/actions/workflows/ci.yml"><img alt="CI on master" src="https://github.com/Polieq/giga/actions/workflows/ci.yml/badge.svg?branch=master"></a>
  <a href="Cargo.toml"><img alt="Rust 2024 edition" src="https://img.shields.io/badge/Rust-2024-c45528?logo=rust&amp;logoColor=white"></a>
  <a href="#get-started"><img alt="Platform: Linux" src="https://img.shields.io/badge/Platform-Linux-086b88?logo=linux&amp;logoColor=white"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-16836b"></a>
</p>

Giga is a lightweight text editor for the Linux terminal, inspired by Nano but with more modern features like tabs, file explorer, syntax coloring, word suggestions and more!

Use Giga for a quick change to a config file, a page of notes, or a coding
session across several files. Browse folders, switch tabs, and select text
with the keyboard or mouse. Syntax highlighting and word suggestions work
locally, without a language server.

![Giga editing Rust code in the Paper theme, with the file explorer, tabs, and shortcut bar visible](screenshots/editor.png)

## Get started

You'll need Linux, a UTF-8 terminal with 256-color support, and a recent
stable [Rust toolchain](https://rustup.rs/) with Cargo.

From the project folder, try Giga on its own README.

```sh
cargo run --release --locked -- README.md
```

Press **Ctrl+X** to exit. To use the `giga` command from any folder, install
it with Cargo.

```sh
cargo install --path . --locked
```

If your shell can't find `giga`, check that Cargo's bin directory
(usually `~/.cargo/bin`) is on your `PATH`.

```sh
giga                      # Start with a blank page
giga notes.txt            # Open a file or create it on save
giga .                    # Browse the current folder
giga main.rs README.md    # Open two tabs
giga +42 src/main.rs      # Jump to line 42
```

## Everyday shortcuts

In the shortcut bar, `^` means Ctrl. A dot next to a tab's name means it
has unsaved changes. Giga asks before discarding edits or overwriting a
file that changed on disk.

| Action | Shortcut |
| --- | --- |
| Save / Save as | `Ctrl+S` / `Ctrl+O` |
| Exit Giga / Close a tab | `Ctrl+X` / `Ctrl+Q` |
| Select text | `Shift` + arrow keys, or drag with the mouse |
| Copy / Cut / Paste | `Ctrl+C` / `Ctrl+K` / `Ctrl+V` |
| Undo / Redo | `Ctrl+Z` / `Alt+E` |
| Find / Find next | `Ctrl+W` / `Alt+W` |
| Replace all | `Ctrl+\` |
| Show or focus the file explorer | `Ctrl+B` |
| Switch tabs | `Alt+Left` / `Alt+Right`, or click a tab |
| Settings / Help | `Alt+S` / `Ctrl+G` |
| Cancel a prompt or return to editing | `Esc` |

<details>
<summary>More shortcuts and clipboard options</summary>

| Action | Shortcut |
| --- | --- |
| Choose from open tabs | `Ctrl+T` |
| Go to a line | `Ctrl+_` |
| Move to the start / end of a line | `Ctrl+A` / `Ctrl+E` |
| Move by word | `Ctrl+Left` / `Ctrl+Right` |
| Select by word | `Ctrl+Shift+Left` / `Ctrl+Shift+Right` |
| Select to the start / end of a line | `Shift+Home` / `Shift+End` |
| Delete the previous word | `Ctrl+Backspace` or `Alt+Backspace` |
| Toggle selection without holding Shift | `Alt+A` |
| Copy / Cut / Paste with Nano-style keys | `Alt+6` / `Ctrl+K` / `Ctrl+U` |
| Request word suggestions | `Ctrl+Space` |

Giga supports the system clipboard on X11 and XWayland. For native Wayland
support, install `wl-clipboard`. If the desktop clipboard is unavailable,
Giga keeps copied and cut text inside the editor. You can also use your
terminal's paste shortcut.

</details>

## Browse files

Run `giga .` or press **Ctrl+B**. Click a file to open it, click a folder
to expand or collapse it, or right-click an entry to select it. You can
also use the arrow keys and Enter. Press **Esc** to return to the editor
or **Ctrl+B** while browsing to hide the panel.

- Press `f` for a new file or `d` for a new folder inside the selected folder
  or beside the selected file. Use `F` or `D` to create it at the explorer root.
- Press `.` to show or hide hidden files.
- Press `x` or Delete to request removal. **Deletion is permanent.** For a
  nonempty folder, Giga asks you to type its name before deleting everything
  inside it, including hidden files.

## Make it yours

Press **Alt+S** to preview **Default**, **Ocean**, **Ember**, or **Paper**
(the light theme). Use the arrows to change settings and Space to toggle
options. **Ctrl+S** applies and saves your changes. **Esc** cancels them.

You can adjust tab width, line numbers, automatic indentation, bracket
pairing, and more. Try **Colored brackets** to follow nested code or
**Indent rainbow** to see where each indentation level begins.

For manual configuration, see [config.example.toml](config.example.toml).
Giga reads `$XDG_CONFIG_HOME/giga/config.toml`, usually
`~/.config/giga/config.toml`, at startup.

## Coding in Giga

Giga picks syntax colors from the file extension. It recognizes 22 languages
and formats, including Rust, Python, JavaScript, TypeScript, and Bash.

By default, after you type three characters, Giga suggests words that
appear at least twice in the current tab. Choose with Up or Down, press
**Tab** to accept, or **Esc** to keep typing.

<details>
<summary>All supported languages and formats</summary>

- Bash, Lua, PHP, Python, Ruby
- C, C++, C#, Go, Java, Kotlin, Rust
- CSS, HTML, JavaScript, Markdown, TypeScript, XML
- JSON, SQL, TOML, YAML

Other files open as plain text. Highlighting uses lightweight rules and
can miss some language-specific constructs.

</details>

## File handling

Giga edits UTF-8 text in memory. Save regularly, as there's no crash recovery
yet. Saving replaces the file through a temporary file in the same folder,
so the folder must be writable. Giga copies Unix permission bits, but
ownership, hard links, and extended attributes may change.

## Development

Giga is written in Rust. Run these checks from the repository root.
The final command uses Python 3's standard library to test the release
binary in a Linux pseudo-terminal.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 tests/terminal.py
```

## License

Giga is available under the [MIT License](LICENSE).
