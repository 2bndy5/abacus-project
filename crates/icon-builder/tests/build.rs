//! Checks building from small folders.
#![allow(clippy::unwrap_used)]

use icon_builder::build;
use std::fs;
use std::path::{Path, PathBuf};

const ADD: &str = include_str!("../../abacus-icons/svg/add.svg");

fn folder(name: &str, characters: &str, drawings: &[(&str, &str)]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("svg")).unwrap();
    fs::write(folder.join("characters.txt"), characters).unwrap();
    for (name, svg) in drawings {
        fs::write(folder.join("svg").join(name), svg).unwrap();
    }
    folder
}

#[test]
fn builds_a_folder_whatever_its_line_ends() {
    let unix = folder("unix", "E000 add\n", &[("add.svg", ADD)]);
    let text = ADD.replace("\r\n", "\n").replace('\n', "\r\n");
    let windows = folder("windows", "E000 add\r\n", &[("add.svg", &text)]);
    let (unix, windows) = (build(&unix).unwrap(), build(&windows).unwrap());
    assert!(unix.rust.contains("pub const ADD"));
    assert!(unix.font == windows.font && unix.rust == windows.rust);
}

#[test]
fn drawings_and_names_must_match() {
    let empty = ADD.replace("<path", "<g").replace("d=", "id=");
    for (name, characters, drawings, message) in [
        (
            "extra",
            "E000 add",
            vec![("add.svg", ADD), ("pi.svg", ADD)],
            "pi.svg: not listed in characters.txt",
        ),
        (
            "absent",
            "E000 add\nE001 pi",
            vec![("add.svg", ADD)],
            "pi.svg: listed in characters.txt but not found",
        ),
        (
            "empty",
            "E000 add",
            vec![("add.svg", &empty)],
            "add.svg: the drawing is empty",
        ),
        (
            "list",
            "E000",
            vec![],
            "characters.txt: line 1: expected a character and a name",
        ),
    ] {
        let folder = folder(name, characters, &drawings);
        assert_eq!(build(&folder).err().as_deref(), Some(message));
    }
}
