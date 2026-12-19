use std::{cmp::Ordering, fs, io, path::PathBuf};

#[derive(PartialEq, Copy, Clone)]
pub enum ItemType {
    File,
    Watched,
    Directory,
    Special,
}

pub struct Item {
    pub name: String,
    pub typ: ItemType,
}

#[derive(Clone)]
pub struct Frame {
    pub index: u32,
    pub scroll: u32,
}

pub struct State {
    pub path: PathBuf,
    pub path_str: String,
    pub frames: Vec<Frame>,
    pub frame: Frame,
    pub items: Vec<Item>,
    pub error: Option<String>,
}

fn check_is_watched(mut path: PathBuf) -> bool {
    // Check for the existence of vids.watched
    if let Ok(attr) = xattr::get(&path, "vids.watched") {
        return attr.is_some();
    }

    // As a fallback, check for '.{name}.watched'
    let Some(name) = path.file_name() else {
        return false;
    };
    let name = name.to_string_lossy().to_string();
    path.pop();
    path.push(format!(".{name}.watched"));
    path.exists()
}

impl State {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        let mut s = Self {
            path: path,
            path_str: String::new(),
            frames: Vec::new(),
            frame: Frame {
                index: 0,
                scroll: 0,
            },
            items: Vec::new(),
            error: None,
        };
        s.load()?;
        s.seek_index();
        Ok(s)
    }

    pub fn seek_index(&mut self) {
        let mut has_watched_items = false;
        for (index, item) in self.items.iter().enumerate() {
            if item.typ == ItemType::Watched {
                has_watched_items = true;
                self.frame.index = index as u32;
            } else if has_watched_items {
                self.frame.index = index as u32;
                break;
            }
        }
    }

    pub fn load(&mut self) -> io::Result<()> {
        self.path_str = self.path.to_string_lossy().to_string();
        if !self.path_str.ends_with("/") {
            self.path_str += "/";
        }

        self.items.clear();

        if !self.frames.is_empty() {
            self.items.push(Item {
                name: "..".to_owned(),
                typ: ItemType::Directory,
            });
        }

        for item in fs::read_dir(&self.path)? {
            let item = item?;

            let mut name = item
                .file_name()
                .to_string_lossy()
                .to_string();
            if name.starts_with(".") {
                continue;
            }

            let file_type = item.file_type()?;
            let typ;
            if file_type.is_file() {
                if check_is_watched(item.path()) {
                    typ = ItemType::Watched;
                } else {
                    typ = ItemType::File;
                }
            } else if file_type.is_dir() {
                typ = ItemType::Directory;
            } else {
                typ = ItemType::Special;
            }

            if typ == ItemType::Directory {
                name += "/";
            }

            self.items.push(Item {
                name,
                typ,
            });
        }

        self.items.sort_by(|a, b| {
            let a_dir = a.typ == ItemType::Directory;
            let b_dir = b.typ == ItemType::Directory;
            if a_dir && !b_dir {
                return Ordering::Less;
            } else if !a_dir && b_dir {
                return Ordering::Greater;
            }

            if a.name < b.name {
                Ordering::Less
            } else if a.name > b.name {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });

        Ok(())
    }

    pub fn item(&self) -> &Item {
        return &self.items[self.frame.index as usize];
    }

    pub fn item_mut(&mut self) -> &mut Item {
        return &mut self.items[self.frame.index as usize];
    }

    pub fn push(&mut self, name: String) {
        if name == ".." {
            self.pop();
            return;
        }

        self.frames.push(self.frame.clone());
        self.frame = Frame {
            index: 0,
            scroll: 0,
        };
        self.path.push(name);
        if let Err(err) = self.load() {
            self.error = Some(err.to_string());
            self.pop();
        } else {
            self.error = None;
            self.seek_index();
        }
    }

    pub fn pop(&mut self) {
        if self.frames.is_empty() {
            return;
        }

        self.frame = match self.frames.pop() {
            Some(frame) => frame,
            None => Frame {
                index: 0,
                scroll: 0,
            },
        };
        self.path.pop();
        if let Err(err) = self.load() {
            self.error = Some(err.to_string());
        } else {
            self.error = None;
        }
    }

    pub fn up(&mut self) {
        if self.frame.index > 0 {
            self.frame.index -= 1;
        }
    }

    pub fn down(&mut self) {
        if (self.frame.index as usize) < self.items.len() - 1 {
            self.frame.index += 1;
        }
    }

    pub fn set_watched(&mut self) {
        if self.item().typ != ItemType::File {
            return;
        }

        let mut path = self.path.clone();

        // Set extended attribute if possible
        path.push(&self.item().name);
        if xattr::set(&path, "vids.watched", b"1").is_ok() {
            self.item_mut().typ = ItemType::Watched;
            return;
        }
        path.pop();

        // As a fallback, create a hidden file
        path.push(format!(".{}.watched", self.item().name));
        if fs::File::create(path).is_ok() {
            self.item_mut().typ = ItemType::Watched;
        }
    }

    pub fn set_not_watched(&mut self) {
        if self.item().typ != ItemType::Watched {
            return;
        }

        let mut path = self.path.clone();

        // Remove extended attribute
        path.push(&self.item().name);
        let _ = xattr::remove(&path, "vids.watched");
        path.pop();

        // Remove fallback file
        path.push(format!(".{}.watched", self.item().name));
        let _ = fs::remove_file(path);

        if let Err(err) = self.load() {
            self.error = Some(err.to_string());
        }
    }

    pub fn toggle_watched(&mut self) {
        if self.item().typ == ItemType::File {
            self.set_watched();
        } else {
            self.set_not_watched();
        }
    }

    pub fn path(&mut self) -> PathBuf {
        let mut buf = self.path.clone();
        buf.push(&self.item().name);
        buf
    }
}
