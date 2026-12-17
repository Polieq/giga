use nix::{
    libc,
    poll::{PollFd, PollFlags, poll},
    sys::termios::{self, SetArg, Termios},
};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    os::fd::AsFd,
};
#[derive(Debug, PartialEq, Clone)]
pub enum Key {
    Char(char),
    Ctrl(char),
    Alt(char),
    Esc,
    Enter,
    Tab,
    Backspace,
    ShiftLeft,
    ShiftRight,
    ShiftUp,
    ShiftDown,
    ShiftWordLeft,
    ShiftWordRight,
    ShiftHome,
    ShiftEnd,
    WordLeft,
    WordRight,
    DeleteWord,
    Mouse(MouseEvent),
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    PrevTab,
    NextTab,
    Paste(String),
    Unknown,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum MouseAction {
    Press,
    RightPress,
    Drag,
    Release,
    WheelUp,
    WheelDown,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct MouseEvent {
    pub x: usize,
    pub y: usize,
    pub action: MouseAction,
}
impl MouseEvent {
    // SGR reports one-based cell coordinates. Ignore unsupported buttons.
    fn parse(seq: &str) -> Option<Self> {
        let report = seq.strip_prefix('<')?;
        let fields = report.strip_suffix(['M', 'm'])?;
        let mut parts = fields.split(';');
        let button = parts.next()?.parse::<u8>().ok()? & !28;
        let x = parts.next()?.parse::<u16>().ok()?.checked_sub(1)?;
        let y = parts.next()?.parse::<u16>().ok()?.checked_sub(1)?;
        if parts.next().is_some() {
            return None;
        }
        use MouseAction::*;
        let action = match (button, report.ends_with('m')) {
            (0 | 32, true) => Release,
            (0, false) => Press,
            (2, false) => RightPress,
            (2, true) => Release,
            (32, false) => Drag,
            (64, false) => WheelUp,
            (65, false) => WheelDown,
            _ => return None,
        };
        Some(Self {
            x: x.into(),
            y: y.into(),
            action,
        })
    }
}

pub struct Terminal {
    original: Termios,
    input: VecDeque<u8>,
}
fn restore(t: &Termios) {
    let _ = termios::tcsetattr(io::stdin(), SetArg::TCSANOW, t);
    let _ = io::stdout().write_all(b"\x1b[0m\x1b[?25h\x1b[?1002l\x1b[?1006l\x1b[?2004l\x1b[?1049l");
    let _ = io::stdout().flush();
}
impl Drop for Terminal {
    fn drop(&mut self) {
        restore(&self.original)
    }
}
impl Terminal {
    pub fn enter() -> io::Result<Self> {
        let original = termios::tcgetattr(io::stdin())?;
        let prev = std::panic::take_hook();
        let backup = std::sync::Mutex::new(original.clone());
        std::panic::set_hook(Box::new(move |info| {
            restore(&backup.lock().unwrap());
            prev(info)
        }));
        let mut raw = original.clone();
        termios::cfmakeraw(&mut raw);
        termios::tcsetattr(io::stdin(), SetArg::TCSANOW, &raw)?;
        let t = Self {
            original,
            input: VecDeque::new(),
        };
        io::stdout().write_all(b"\x1b[?1049h\x1b[?2004h\x1b[?1006h\x1b[?1002h")?;
        Ok(t)
    }
    pub fn size(&self) -> (usize, usize) {
        let mut size = libc::winsize {
            ws_row: 0,
            ws_col: 0,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: stdout is borrowed for the call and size is a writable winsize.
        unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) };
        if size.ws_col == 0 || size.ws_row == 0 {
            (80, 24)
        } else {
            (size.ws_col.into(), size.ws_row.into())
        }
    }
    fn byte(&mut self, timeout: u16) -> io::Result<Option<u8>> {
        if self.input.is_empty() {
            let mut stdin = io::stdin();
            let mut fd = [PollFd::new(stdin.as_fd(), PollFlags::POLLIN)];
            match poll(&mut fd, timeout) {
                Ok(0) | Err(nix::errno::Errno::EINTR) => return Ok(None),
                r => {
                    r?;
                }
            }
            let mut buf = [0; 8192];
            let n = stdin.read(&mut buf)?;
            if n == 0 {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
            }
            self.input.extend(&buf[..n]);
        }
        Ok(self.input.pop_front())
    }
    pub fn key(&mut self, timeout: u16) -> io::Result<Option<Key>> {
        use Key::*;
        let Some(b) = self.byte(timeout)? else {
            return Ok(None);
        };
        Ok(Some(match b {
            0 => Ctrl(' '),
            9 => Tab,
            10 | 13 => Enter,
            8 | 127 if b == self.original.control_chars[libc::VERASE] => Backspace,
            8 | 127 => DeleteWord,
            27 => {
                let Some(next) = self.byte(35)? else {
                    return Ok(Some(Esc));
                };
                if matches!(next, 8 | 127) {
                    return Ok(Some(DeleteWord));
                }
                if next != b'[' && next != b'O' {
                    return Ok(Some(Alt((next as char).to_ascii_lowercase())));
                }
                let mut seq = String::new();
                while let Some(c) = self.byte(35)? {
                    seq.push(c as char);
                    if (64..=126).contains(&c) || seq.len() > 24 {
                        break;
                    }
                }
                match seq.as_str() {
                    "A" => Up,
                    "B" => Down,
                    "C" => Right,
                    "D" => Left,
                    "H" | "1~" | "7~" => Home,
                    "F" | "4~" | "8~" => End,
                    "3~" => Delete,
                    "5~" => PageUp,
                    "6~" => PageDown,
                    "1;2A" | "2A" => ShiftUp,
                    "1;2B" | "2B" => ShiftDown,
                    "1;2C" | "2C" => ShiftRight,
                    "1;2D" | "2D" => ShiftLeft,
                    "1;6D" | "6D" => ShiftWordLeft,
                    "1;6C" | "6C" => ShiftWordRight,
                    "1;2H" | "1;2~" | "7;2~" => ShiftHome,
                    "1;2F" | "4;2~" | "8;2~" => ShiftEnd,
                    "2;5~" => Ctrl('c'),
                    "2;2~" => Ctrl('v'),
                    "3;2~" => Ctrl('k'),
                    "1;5D" | "5D" => WordLeft,
                    "1;5C" | "5C" => WordRight,
                    "127;5u" | "8;5u" | "27;5;127~" | "27;5;8~" => DeleteWord,
                    "127u" | "8u" => Backspace,
                    s if s.starts_with('<') => MouseEvent::parse(s).map_or(Unknown, Mouse),
                    "1;3D" => PrevTab,
                    "1;3C" => NextTab,
                    "200~" => {
                        let mut data = vec![];
                        loop {
                            let Some(c) = self.byte(5000)? else {
                                // Preserve the open documents if a paste is interrupted.
                                return Ok(Some(Paste(
                                    String::from_utf8_lossy(&data).into_owned(),
                                )));
                            };
                            data.push(c);
                            if data.ends_with(b"\x1b[201~") {
                                break;
                            }
                        }
                        data.truncate(data.len() - 6);
                        Paste(String::from_utf8_lossy(&data).into_owned())
                    }
                    _ => Unknown,
                }
            }
            1..=26 => Ctrl((b + 96) as char),
            28 => Ctrl('\\'),
            31 => Ctrl('_'),
            32..=126 => Char(b as char),
            194..=244 => {
                let mut bytes = vec![b];
                let n = if b < 224 {
                    2
                } else if b < 240 {
                    3
                } else {
                    4
                };
                for _ in 1..n {
                    if let Some(c) = self.byte(100)? {
                        bytes.push(c)
                    }
                }
                std::str::from_utf8(&bytes)
                    .ok()
                    .and_then(|s| s.chars().next())
                    .map_or(Unknown, Char)
            }
            _ => Unknown,
        }))
    }
}
