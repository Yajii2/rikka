use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use proton_files::Parcel;

fn write(path: &Path) {
    fs::write(path, b"contents").unwrap();
}

#[test]
fn packs_files_and_folders_in_name_order() {
    let root = tempfile::tempdir().unwrap();
    let album = root.path().join("album");
    let inner = album.join("inner");
    fs::create_dir_all(&inner).unwrap();
    write(&root.path().join("notes.txt"));
    write(&album.join("b.jpg"));
    write(&album.join("a.jpg"));
    write(&inner.join("c.txt"));

    let packed = Parcel::pack([album.clone(), root.path().join("notes.txt")]);

    assert_eq!(
        packed,
        vec![
            Parcel::Folder {
                name: "album".to_owned(),
                contents: vec![
                    Parcel::File(album.join("a.jpg")),
                    Parcel::File(album.join("b.jpg")),
                    Parcel::Folder {
                        name: "inner".to_owned(),
                        contents: vec![Parcel::File(inner.join("c.txt"))],
                    },
                ],
            },
            Parcel::File(root.path().join("notes.txt")),
        ]
    );
}

#[test]
fn follows_linked_files_but_not_linked_folders() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("folder");
    fs::create_dir(&folder).unwrap();
    write(&root.path().join("real.txt"));
    symlink(root.path().join("real.txt"), folder.join("linked.txt")).unwrap();
    symlink(&folder, folder.join("loop")).unwrap();
    symlink(root.path().join("gone"), folder.join("dangling")).unwrap();

    let packed = Parcel::pack([folder.clone()]);

    assert_eq!(
        packed,
        vec![Parcel::Folder {
            name: "folder".to_owned(),
            contents: vec![Parcel::File(folder.join("linked.txt"))],
        }]
    );
}

#[test]
fn missing_paths_are_unreadable() {
    let root = tempfile::tempdir().unwrap();

    let packed = Parcel::pack([root.path().join("missing.txt")]);

    let [Parcel::Unreadable { name, .. }] = packed.as_slice() else {
        panic!("expected one unreadable parcel, got {packed:?}");
    };
    assert_eq!(name, "missing.txt");
}
