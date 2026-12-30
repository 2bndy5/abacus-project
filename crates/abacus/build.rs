//! Gives `abacus.exe` its icon.
//!
//! Microsoft's linker takes a file of resources, so no other program is needed.

use std::{env, error::Error, fs, path::Path};

#[path = "src/logo.rs"]
mod logo;

#[derive(serde::Deserialize)]
struct Funding {
    github: Option<String>,
    custom: Option<Vec<String>>,
}

/// The sizes that Windows shows, from lists to large tiles.
const SIZES: [i32; 7] = [16, 20, 24, 32, 48, 64, 256];

const ICON: u16 = 3;
const GROUP_OF_ICONS: u16 = 14;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/logo.rs");
    let funding = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("../../.github/FUNDING.yml");
    println!("cargo::rerun-if-changed={}", funding.display());
    let funding = fs::read_to_string(funding)?;
    let funding: Funding = serde_saphyr::from_str(&funding)?;
    let github = funding
        .github
        .filter(|name| !name.is_empty())
        .map(|name| format!("https://github.com/sponsors/{name}"))
        .unwrap_or_default();
    let paypal = funding
        .custom
        .unwrap_or_default()
        .into_iter()
        .find(|url| url.contains("paypal"))
        .unwrap_or_default();
    println!("cargo::rustc-env=ABACUS_FUNDING_GITHUB={github}");
    println!("cargo::rustc-env=ABACUS_FUNDING_PAYPAL={paypal}");
    let target = |name: &str| env::var(format!("CARGO_CFG_TARGET_{name}")).unwrap_or_default();
    if target("OS") == "windows" && target("ENV") == "msvc" {
        let file = Path::new(&env::var("OUT_DIR")?).join("abacus.res");
        fs::write(&file, resources()?)?;
        println!("cargo::rustc-link-arg-bins={}", file.display());
    }
    Ok(())
}

/// Writes a `.res` file: every icon, and a list of them.
fn resources() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut file = Vec::new();
    // An empty entry marks the format.
    add(&mut file, 0, 0, &[])?;
    // Reserved, the type "icon", and how many there are.
    let mut list = [0, 1, u16::try_from(SIZES.len())?]
        .map(u16::to_le_bytes)
        .concat();
    for (id, size) in (1..).zip(SIZES) {
        let image = logo::bitmap(size);
        add(&mut file, ICON, id, &image)?;
        // A side of 256 is written as 0.
        let side = u8::try_from(size).unwrap_or(0);
        list.extend([side, side, 0, 0]);
        // One plane with 32 bits for each pixel.
        list.extend([1_u16, 32].map(u16::to_le_bytes).concat());
        list.extend(u32::try_from(image.len())?.to_le_bytes());
        list.extend(id.to_le_bytes());
    }
    add(&mut file, GROUP_OF_ICONS, 1, &list)?;
    Ok(file)
}

fn add(file: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) -> Result<(), Box<dyn Error>> {
    const HEADER: u32 = 32;
    // The language is English (United States), since every version of Windows takes that.
    const LANGUAGE: u16 = 0x409;
    file.extend(u32::try_from(data.len())?.to_le_bytes());
    file.extend(HEADER.to_le_bytes());
    // 0xffff says that a number follows, and not a name.
    file.extend([0xffff, kind, 0xffff, id].map(u16::to_le_bytes).concat());
    let language = if kind == 0 { 0 } else { LANGUAGE };
    // The version of the data, flags, the language, the version and more flags.
    file.extend(
        [0, 0, 0, language, 0, 0, 0, 0]
            .map(u16::to_le_bytes)
            .concat(),
    );
    file.extend(data);
    file.resize(file.len().next_multiple_of(4), 0);
    Ok(())
}
