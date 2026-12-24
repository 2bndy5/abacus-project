//! Builds the Abacus icon font from its SVG files.

pub mod font;
pub mod names;
pub mod outline;
pub mod preview;

use font::Style;
pub use font::Weight;
use names::Icon;
use std::path::{Path, PathBuf};

pub(crate) const ICONS: Style = Style {
    family: "Abacus Icons",
    weight: Weight::Regular,
    baseline: 0,
    margin: outline::MARGIN,
};

/// The files made from a folder of icons.
pub struct Built {
    /// The font, `abacus-icons.ttf`.
    pub font: Vec<u8>,
    /// The Rust list of names, `src/icons.rs`.
    pub rust: String,
}

/// The folder of the real icons, in this repository.
pub fn icons_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../abacus-icons")
}

/// Builds the font from `characters.txt` and the `svg` folder in `folder`.
pub fn build(folder: &Path) -> Result<Built, String> {
    let list = read(&folder.join("characters.txt"))?;
    let icons = names::parse(&list).map_err(|e| format!("characters.txt: {e}"))?;
    Ok(Built {
        font: draw(&folder.join("svg"), &icons, "characters.txt", &ICONS)?,
        rust: names::rust_list(&icons),
    })
}

/// Builds the signs that Selawik lacks from `signs.txt` and the folder of one weight in `folder`.
pub fn build_signs(folder: &Path, weight: Weight) -> Result<Vec<u8>, String> {
    let list = read(&folder.join("signs.txt"))?;
    let signs = names::parse_signs(&list).map_err(|e| format!("signs.txt: {e}"))?;
    let style = Style {
        family: "Abacus Signs",
        weight,
        baseline: 400,
        margin: 0.0,
    };
    let folder = folder.join(weight.name().to_lowercase());
    draw(&folder, &signs, "signs.txt", &style)
}

/// Builds a font from a list and a folder of SVG files with the same names.
fn draw(folder: &Path, icons: &[Icon], list: &str, style: &Style) -> Result<Vec<u8>, String> {
    let drawings = drawings(folder)?;
    for name in &drawings {
        if !icons.iter().any(|icon| icon.name == *name) {
            return Err(format!("{name}.svg: not listed in {list}"));
        }
    }
    let mut outlines = Vec::new();
    for icon in icons {
        let name = &icon.name;
        if !drawings.contains(name) {
            return Err(format!("{name}.svg: listed in {list} but not found"));
        }
        let svg = read(&folder.join(format!("{name}.svg")))?;
        let outline =
            outline::from_svg_within(&svg, style.margin).map_err(|e| format!("{name}.svg: {e}"))?;
        outlines.push((icon.clone(), outline));
    }
    font::write(&outlines, style)
}

/// The names of the SVG files in a folder, without `.svg`.
fn drawings(folder: &Path) -> Result<Vec<String>, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(failed)? {
        let name = entry.map_err(failed)?.file_name();
        if let Some(name) = name.to_string_lossy().strip_suffix(".svg") {
            names.push(name.to_string());
        }
    }
    names.sort();
    Ok(names)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
