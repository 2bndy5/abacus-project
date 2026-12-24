//! The command that builds the Abacus icon font.

use icon_builder::Weight;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => build(),
        ["preview", path] => preview(path.as_ref()),
        _ => Err("usage: cargo run -p icon-builder [-- preview FILE.png]".into()),
    };
    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn build() -> Result<String, String> {
    let folder = icon_builder::icons_folder();
    let built = icon_builder::build(&folder)?;
    write(&folder.join("abacus-icons.ttf"), &built.font)?;
    write(&folder.join("src/icons.rs"), built.rust.as_bytes())?;
    for weight in [Weight::Regular, Weight::Semibold] {
        let signs = icon_builder::build_signs(&folder.join("signs"), weight)?;
        let name = weight.name().to_lowercase();
        write(&folder.join(format!("abacus-signs-{name}.ttf")), &signs)?;
    }
    Ok(format!(
        "built abacus-icons.ttf, {} bytes, and the signs",
        built.font.len()
    ))
}

fn preview(path: &std::path::Path) -> Result<String, String> {
    let font_path = icon_builder::icons_folder().join("abacus-icons.ttf");
    let font = std::fs::read(&font_path).map_err(|e| format!("{}: {e}", font_path.display()))?;
    write(path, &icon_builder::preview::draw(&font)?)?;
    let list = icon_builder::icons_folder().join("characters.txt");
    let list = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?;
    let icons = icon_builder::names::parse(&list)?;
    let names: Vec<_> = icons.iter().map(|icon| icon.name.as_str()).collect();
    let columns = names
        .chunks(icon_builder::preview::ROWS)
        .map(|c| c.join(" "));
    let columns: Vec<_> = columns.collect();
    Ok(format!("Icons down each column:\n{}", columns.join("\n")))
}

fn write(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}
