use std::{collections::HashSet, fs, io, path::PathBuf};
pub struct Entry {
    pub path: PathBuf,
    pub depth: usize,
    pub dir: bool,
}
pub struct Tree {
    pub root: PathBuf,
    pub rows: Vec<Entry>,
    pub selected: usize,
    pub top: usize,
    pub expanded: HashSet<PathBuf>,
    pub hidden: bool,
    pub visible: bool,
}
impl Tree {
    pub fn new(root: PathBuf, hidden: bool) -> Self {
        Self {
            root,
            rows: vec![],
            selected: 0,
            top: 0,
            expanded: HashSet::new(),
            hidden,
            visible: false,
        }
    }
    pub fn refresh(&mut self) -> io::Result<()> {
        let mut rows = vec![];
        let mut stack = vec![Entry {
            path: self.root.clone(),
            depth: 0,
            dir: true,
        }];
        let mut error = None;
        while let Some(e) = stack.pop() {
            if e.depth == 0 || self.expanded.contains(&e.path) {
                let mut children = vec![];
                match fs::read_dir(&e.path) {
                    Ok(list) => {
                        for file in list {
                            match file {
                                Ok(f) => {
                                    if !self.hidden
                                        && f.file_name().as_encoded_bytes().starts_with(b".")
                                    {
                                        continue;
                                    }
                                    let dir = f.file_type().is_ok_and(|t| t.is_dir());
                                    children.push(Entry {
                                        path: f.path(),
                                        depth: e.depth + 1,
                                        dir,
                                    })
                                }
                                Err(e) => error = Some(e),
                            }
                        }
                    }
                    Err(e) => error = Some(e),
                }
                children.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.path.cmp(&b.path)));
                stack.extend(children.into_iter().rev());
            }
            if e.depth > 0 {
                rows.push(e)
            }
        }
        self.selected = self.selected.min(rows.len().saturating_sub(1));
        self.rows = rows;
        error.map_or(Ok(()), Err)
    }
    pub fn step(&mut self, n: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(n)
            .min(self.rows.len().saturating_sub(1))
    }
    pub fn navigate(&mut self, dir: isize) -> io::Result<Option<PathBuf>> {
        let Some(e) = self.rows.get(self.selected) else {
            return Ok(None);
        };
        if dir < 0 {
            if !self.expanded.remove(&e.path) {
                if e.depth > 1 {
                    self.selected = self.rows[..self.selected]
                        .iter()
                        .rposition(|p| p.depth < e.depth)
                        .unwrap_or(0)
                }
                return Ok(None);
            }
        } else if e.dir {
            if !self.expanded.insert(e.path.clone()) {
                if dir == 0 {
                    self.expanded.remove(&e.path);
                } else if self
                    .rows
                    .get(self.selected + 1)
                    .is_some_and(|p| p.depth > e.depth)
                {
                    self.step(1)
                }
            }
        } else {
            return Ok(Some(e.path.clone()));
        }
        self.refresh()?;
        Ok(None)
    }
}

// Bind a confirmation to the entry the user saw, including symlinks themselves.
pub struct Removal {
    pub path: PathBuf,
    pub recursive: bool,
    identity: (u64, u64),
}
fn identity(path: &std::path::Path) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::symlink_metadata(path)?;
    Ok((m.dev(), m.ino()))
}
impl Tree {
    pub fn destination(&self, root: bool) -> PathBuf {
        if !root && let Some(e) = self.rows.get(self.selected) {
            if e.dir {
                return e.path.clone();
            }
            if let Some(p) = e.path.parent() {
                return p.to_owned();
            }
        }
        self.root.clone()
    }
    fn check_dir(&self, dir: &std::path::Path) -> io::Result<()> {
        if !dir.starts_with(&self.root) || dir.canonicalize()? != dir {
            return Err(io::Error::other("Directory changed. Reopen the explorer."));
        }
        Ok(())
    }
    pub fn create(
        &mut self,
        parent: &std::path::Path,
        name: &str,
        dir: bool,
    ) -> io::Result<PathBuf> {
        if name.trim().is_empty()
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains(char::is_control)
        {
            return Err(io::Error::other(
                "Enter one file or folder name without slashes",
            ));
        }
        self.check_dir(parent)?;
        let path = parent.join(name);
        if dir {
            fs::create_dir(&path)?
        } else {
            fs::File::create_new(&path)?;
        }
        if parent != self.root {
            self.expanded.insert(parent.into());
        }
        if name.starts_with('.') {
            self.hidden = true
        }
        self.refresh()?;
        if let Some(i) = self.rows.iter().position(|e| e.path == path) {
            self.selected = i
        }
        Ok(path)
    }
    pub fn prepare_removal(&self) -> io::Result<Removal> {
        let e = self
            .rows
            .get(self.selected)
            .ok_or_else(|| io::Error::other("Nothing selected"))?;
        self.check_dir(
            e.path
                .parent()
                .ok_or_else(|| io::Error::other("Cannot delete root"))?,
        )?;
        let identity = identity(&e.path)?;
        let recursive = e.path.symlink_metadata()?.is_dir()
            && fs::read_dir(&e.path)?.next().transpose()?.is_some();
        Ok(Removal {
            path: e.path.clone(),
            recursive,
            identity,
        })
    }
    pub fn remove(&mut self, target: Removal) -> io::Result<()> {
        let now = self.prepare_removal()?;
        if now.path != target.path
            || now.identity != target.identity
            || now.recursive != target.recursive
        {
            return Err(io::Error::other("Selection changed. Delete canceled."));
        }
        let path = target.path;
        if path.symlink_metadata()?.is_dir() {
            if target.recursive {
                fs::remove_dir_all(&path)?
            } else {
                fs::remove_dir(&path)?
            }
        } else {
            fs::remove_file(&path)?
        }
        self.expanded.retain(|p| !p.starts_with(&path));
        self.refresh()
    }
}
