use crate::{core::Buffer, syntax::Language};
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};
pub fn resolve(path: &Path) -> io::Result<PathBuf> {
    match path.canonicalize() {
        Ok(p) => Ok(p),
        Err(e) if e.kind() == ErrorKind::NotFound && !path.is_symlink() => {
            let p = std::path::absolute(path)?;
            Ok(p.parent().ok_or(e)?.canonicalize()?.join(
                p.file_name()
                    .ok_or_else(|| io::Error::other("Missing filename"))?,
            ))
        }
        Err(e) => Err(e),
    }
}
pub fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::metadata(path) {
        Ok(m) if !m.is_file() => Err(io::Error::other("Expected a regular file")),
        Ok(_) => {
            let s = fs::read_to_string(path)?;
            if s.contains('\0') {
                return Err(io::Error::other("Binary file"));
            }
            Ok(Some(s))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub struct Document {
    pub path: Option<PathBuf>,
    pub saved: Option<String>,
    pub buf: Buffer,
}
impl Document {
    pub fn new(path: Option<PathBuf>) -> io::Result<Self> {
        let saved = path.as_deref().map(read).transpose()?.flatten();
        let lang = path
            .as_deref()
            .map(Language::detect)
            .unwrap_or(Language::Plain);
        let buf = Buffer::new(saved.clone().unwrap_or_default(), lang);
        Ok(Self { path, saved, buf })
    }
    pub fn dirty(&self) -> bool {
        self.saved.as_deref().unwrap_or("") != self.buf.text
    }
    pub fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into())
    }
    pub fn save(&mut self, path: PathBuf, force: bool) -> io::Result<bool> {
        let current = read(&path)?;
        if !force
            && (if self.path.as_ref() == Some(&path) {
                current != self.saved
            } else {
                current.is_some()
            })
        {
            return Ok(false);
        }
        let permissions = if current.is_some() {
            let m = fs::metadata(&path)?;
            if m.permissions().readonly() {
                return Err(io::Error::new(
                    ErrorKind::PermissionDenied,
                    "Read-only file",
                ));
            }
            fs::OpenOptions::new().write(true).open(&path)?;
            Some(m.permissions())
        } else {
            None
        };
        let tmp = path.with_file_name(format!(
            ".giga-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut f = fs::File::create_new(&tmp)?;
        let result = (|| -> io::Result<()> {
            if let Some(p) = permissions {
                f.set_permissions(p)?
            }
            f.write_all(self.buf.text.as_bytes())?;
            f.sync_all()?;
            if current.is_none() {
                fs::hard_link(&tmp, &path)?;
                fs::remove_file(&tmp)
            } else {
                fs::rename(&tmp, &path)
            }
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
        let lang = Language::detect(&path);
        if self.buf.syntax.lang != lang {
            self.buf.syntax = crate::syntax::Cache::new(lang, &self.buf.text, &self.buf.starts)
        }
        self.path = Some(path);
        self.saved = Some(self.buf.text.clone());
        Ok(true)
    }
}
