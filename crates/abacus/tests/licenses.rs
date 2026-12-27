//! The licenses of the libraries, which the settings show.
//!
//! `UPDATE_LICENSES=1 cargo test -p abacus-app --test licenses` renews both files after a change of libraries.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};

const LIBRARIES: &str = "assets/libraries.txt";
const TEXTS: &str = "assets/library-licenses.txt";

/// For libraries that have no license file. This is the whole MIT license, except its first line.
const MIT: &str = "\
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated \
documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the \
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to \
permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the \
Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO \
THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, \
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
SOFTWARE.";

/// Every library in the program on any system: its name, its version, and its license in short.
fn libraries() -> Vec<String> {
    let format = [
        "-f", "{p} {l}", "--prefix", "none", "-e", "normal", "--color", "never",
    ];
    let tree = Command::new(env!("CARGO"))
        .args(["tree", "-p", "abacus-app", "--target", "all", "--locked"])
        .args(format)
        .output()
        .unwrap();
    let tree = String::from_utf8(tree.stdout).unwrap();
    let mut lines: Vec<String> = tree
        .lines()
        .map(|line| line.replace(" (*)", "").replace(" (proc-macro)", ""))
        // The emulator is ours too, under the same license.
        .filter(|line| !["abacus", "m68k"].iter().any(|ours| line.contains(ours)))
        .filter(|line| !line.is_empty())
        .collect();
    lines.sort();
    lines.dedup();
    lines
}

/// Whether a file has more than one license, so that all of it is needed.
fn is_mixed(license: &str, text: &str) -> bool {
    license.contains(" AND ")
        && ["ISC", "MIT", "BSD"]
            .iter()
            .any(|other| text.contains(other))
}

/// Whether the Apache license alone is enough. All these libraries then share one copy of it.
fn allows_apache(license: &str) -> bool {
    !license.contains(" AND ") && license.split([' ', '/']).any(|word| word == "Apache-2.0")
}

fn is_apache(text: &str) -> bool {
    text.contains("Apache License") && text.contains("Version 2.0, January 2004")
}

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n")
}

#[test]
fn the_licenses_are_complete() {
    let lines = libraries();
    if env::var_os("UPDATE_LICENSES").is_some() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        fs::write(folder.join(LIBRARIES), lines.join("\n") + "\n").unwrap();
        fs::write(folder.join(TEXTS), texts(&lines)).unwrap();
    }
    let hint = "run `UPDATE_LICENSES=1 cargo test -p abacus-app --test licenses`";
    assert!(read(LIBRARIES).lines().eq(&lines), "{hint}");

    let texts = read(TEXTS);
    // Only files with several licenses have a copy of their own.
    let line = "-".repeat(80);
    let copies = texts.split(line.as_str());
    let copies = copies.filter(|text| is_apache(text) && !text.contains("Used by: aws-lc"));
    assert_eq!(copies.count(), 1);
    let users: BTreeSet<_> = (texts.lines())
        .filter_map(|line| line.strip_prefix("Used by: "))
        .flat_map(|names| names.split(", "))
        .collect();
    for line in &lines {
        let mut words = line.splitn(3, ' ');
        let library = format!("{} {}", words.next().unwrap(), words.next().unwrap());
        assert!(users.contains(library.as_str()), "{library}: {hint}");
    }
}

/// Collects the full texts. Those that are the same are written once.
fn texts(lines: &[String]) -> String {
    // Without this, the libraries of other systems are not there.
    let fetched = Command::new(env!("CARGO"))
        .args(["fetch", "--locked"])
        .status();
    assert!(fetched.unwrap().success());

    let mut apache = (String::new(), vec!["Rust standard library".to_owned()]);
    // From a text without its line breaks to the text and its users.
    let mut others: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for line in lines {
        let [name, version, license] = line.splitn(3, ' ').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let library = format!("{name} {version}");
        let folder = source(name, version.trim_start_matches('v'));
        let mut found = files(&folder);
        let is_plain = |text: &str| is_apache(text) && !is_mixed(license, text);
        if let Some(at) = found.iter().position(|(_, text)| is_plain(text)) {
            let text = found.remove(at).1;
            // Some copies leave out the part that says how to use it.
            if text.len() > apache.0.len() && text.contains("APPENDIX") && text.len() < 11_500 {
                apache.0 = text;
            }
            apache.1.push(library.clone());
            found.retain(|(_, text)| !is_plain(text));
        } else if allows_apache(license) {
            apache.1.push(library.clone());
        }
        if allows_apache(license) {
            found.retain(|(name, _)| name.contains("notice"));
        } else if found.is_empty() {
            let text = match license {
                "MIT" => format!("Copyright (c) {}\n\n{MIT}", authors(&folder, name)),
                "BSL-1.0" => license_of("error-code", lines),
                _ => panic!("{line} has no license file"),
            };
            found.push((String::new(), text));
        }
        for (_, text) in found {
            let key = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let entry = others.entry(key).or_insert((text, Vec::new()));
            if !entry.1.contains(&library) {
                entry.1.push(library.clone());
            }
        }
    }
    let mut parts: Vec<_> = others.into_values().collect();
    parts.sort_by(|a, b| a.1.cmp(&b.1));
    parts.insert(0, apache);
    let parts = parts.iter().map(|(text, users)| {
        let line = "-".repeat(80);
        format!(
            "{line}\nUsed by: {}\n\n{}\n",
            users.join(", "),
            text.trim_matches('\n')
        )
    });
    parts.collect::<Vec<_>>().join("\n")
}

/// Where the source of a library is.
fn source(name: &str, version: &str) -> PathBuf {
    let home = env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.unwrap_or_else(|| env::home_dir().unwrap().join(".cargo"));
    let mut registries = fs::read_dir(home.join("registry/src")).unwrap();
    let folder = registries.find_map(|registry| {
        let folder = registry.unwrap().path().join(format!("{name}-{version}"));
        folder.is_dir().then_some(folder)
    });
    folder.unwrap_or_else(|| panic!("the source of {name} {version} is missing"))
}

/// The license files of a library and of its fonts, with their names in small letters.
fn files(folder: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (folder, is_fonts) in [(folder.to_owned(), false), (folder.join("fonts"), true)] {
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for path in entries.map(|entry| entry.unwrap().path()) {
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            let starts = ["license", "licence", "copying", "unlicense", "copyright"];
            let is_license = starts.iter().any(|start| name.starts_with(start))
                || name.contains("notice")
                || (is_fonts && name.ends_with(".txt"));
            if is_license && path.is_file() {
                let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
                let text = text.replace("\r\n", "\n").replace('\u{feff}', "");
                let lines = text.lines().map(str::trim_end).collect::<Vec<_>>();
                found.push((name, lines.join("\n")));
            }
        }
    }
    found.sort();
    found
}

fn license_of(name: &str, lines: &[String]) -> String {
    let line = lines
        .iter()
        .find(|line| line.split(' ').next() == Some(name));
    let version = line.and_then(|line| line.split(' ').nth(1)).unwrap();
    files(&source(name, version.trim_start_matches('v')))
        .remove(0)
        .1
}

/// Who wrote a library, from its manifest.
fn authors(folder: &Path, name: &str) -> String {
    let manifest = fs::read_to_string(folder.join("Cargo.toml")).unwrap();
    let list = manifest
        .split_once("\nauthors = [")
        .and_then(|(_, rest)| rest.split_once(']'));
    let names: Vec<_> = (list.into_iter())
        .flat_map(|(list, _)| list.split('"').skip(1).step_by(2))
        .map(|author| author.split(" <").next().unwrap())
        .collect();
    if names.is_empty() {
        format!("the authors of {name}")
    } else {
        names.join(", ")
    }
}
