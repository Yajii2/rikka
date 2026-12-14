use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum Parcel {
    File(PathBuf),
    Folder { name: String, contents: Vec<Parcel> },
    Unreadable { name: String, reason: String },
}

impl Parcel {
    pub fn pack(paths: impl IntoIterator<Item = PathBuf>) -> Vec<Parcel> {
        paths.into_iter().filter_map(Parcel::chosen).collect()
    }

    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Parcel::File(path) => name_of(path),
            Parcel::Folder { name, .. } | Parcel::Unreadable { name, .. } => name.clone(),
        }
    }

    fn chosen(path: PathBuf) -> Option<Parcel> {
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_dir() => Some(Parcel::folder(path)),
            Ok(metadata) if metadata.is_file() => Some(Parcel::File(path)),
            Ok(_) => None,
            Err(error) => Some(Parcel::unreadable(&path, &error)),
        }
    }

    fn folder(path: PathBuf) -> Parcel {
        let name = name_of(&path);
        let mut found = match fs::read_dir(&path).and_then(Iterator::collect::<io::Result<Vec<_>>>)
        {
            Ok(found) => found,
            Err(error) => {
                return Parcel::Unreadable {
                    name,
                    reason: error.to_string(),
                };
            }
        };
        found.sort_by_key(fs::DirEntry::file_name);

        let contents = found
            .into_iter()
            .filter_map(|entry| {
                let path = entry.path();
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => Some(Parcel::folder(path)),
                    Ok(kind) if kind.is_file() => Some(Parcel::File(path)),
                    Ok(kind) if kind.is_symlink() => fs::metadata(&path)
                        .is_ok_and(|target| target.is_file())
                        .then_some(Parcel::File(path)),
                    Ok(_) => None,
                    Err(error) => Some(Parcel::unreadable(&path, &error)),
                }
            })
            .collect();
        Parcel::Folder { name, contents }
    }

    fn unreadable(path: &Path, error: &io::Error) -> Parcel {
        Parcel::Unreadable {
            name: name_of(path),
            reason: error.to_string(),
        }
    }
}

fn name_of(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}
