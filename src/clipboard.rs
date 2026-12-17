//! Text clipboard. Open the desktop connection only on explicit clipboard commands.
use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};

#[derive(Default)]
pub struct Clipboard {
    desktop: bool,
    // X11 requires the owner to stay alive to answer paste requests.
    x11: Option<arboard::Clipboard>,
    local: Option<String>,
}

impl Clipboard {
    pub fn system() -> Self {
        Self {
            desktop: true,
            ..Self::default()
        }
    }

    fn x11(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.x11.is_none() {
            env::var_os("DISPLAY")?;
            self.x11 = arboard::Clipboard::new().ok();
        }
        self.x11.as_mut()
    }

    /// Retain a private copy if no desktop can take ownership, especially on cut.
    pub fn copy(&mut self, text: &str) -> bool {
        let sent = self.desktop
            && (wayland_copy(text) || self.x11().is_some_and(|x| x.set_text(text).is_ok()));
        self.local = (!sent).then(|| text.to_owned());
        sent
    }

    pub fn paste(&mut self) -> Option<String> {
        if self.desktop {
            if let Some(text) = wayland_paste() {
                return Some(text);
            }
            if let Some(text) = self.x11().and_then(|x| x.get_text().ok()) {
                return Some(text);
            }
        }
        self.local.clone()
    }
}

fn wayland_copy(text: &str) -> bool {
    if env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    let Ok(mut child) = Command::new("wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    // Close the pipe before waiting: wl-copy reads until EOF.
    let written = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|status| status.success()) && written
}

fn wayland_paste() -> Option<String> {
    env::var_os("WAYLAND_DISPLAY")?;
    let output = Command::new("wl-paste")
        .args(["--no-newline", "--type", "text"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}
