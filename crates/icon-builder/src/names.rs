//! The list of icon names, and the Rust code made from it.

use crate::outline::DRAWING;

/// One icon: its name and the character that shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    /// The name, which is also the name of the SVG file.
    pub name: String,
    /// The character, from the range Unicode sets aside for private use.
    pub character: char,
    /// How far the next character is from this one, in drawing units.
    pub width: f64,
}

/// Reads `characters.txt`, which has a line such as `E000 add` for each icon.
pub fn parse(text: &str) -> Result<Vec<Icon>, String> {
    let mut icons: Vec<Icon> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let icon = parse_line(line, &icons).map_err(|e| format!("line {}: {e}", index + 1))?;
        icons.push(icon);
    }
    Ok(icons)
}

fn parse_line(line: &str, earlier: &[Icon]) -> Result<Icon, String> {
    let mut words = line.split_whitespace();
    let (Some(code), Some(name), None) = (words.next(), words.next(), words.next()) else {
        return Err("expected a character and a name".into());
    };
    let character = u32::from_str_radix(code, 16)
        .ok()
        .filter(|code| (0xE000..=0xF8FF).contains(code))
        .and_then(char::from_u32)
        .ok_or_else(|| format!("{code} is outside E000 to F8FF"))?;
    let is_word = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase());
    if !name.split('-').all(is_word) {
        return Err(format!("{name} must be lowercase letters and dashes"));
    }
    if earlier.iter().any(|icon| icon.character == character) {
        return Err(format!("{code} is used twice"));
    }
    if earlier.iter().any(|icon| icon.name == name) {
        return Err(format!("{name} is listed twice"));
    }
    Ok(Icon {
        name: name.into(),
        character,
        width: DRAWING,
    })
}

/// Reads `signs.txt`, which has a line such as `2212 minus 16.4` for each sign: its character, name
/// and width in drawing units.
pub fn parse_signs(text: &str) -> Result<Vec<Icon>, String> {
    let sign = |line: &str| {
        let words: Vec<_> = line.split_whitespace().collect();
        let [code, name, width] = words[..] else {
            return None;
        };
        let character = u32::from_str_radix(code, 16)
            .ok()
            .and_then(char::from_u32)?;
        let width = width.parse().ok().filter(|w| (1.0..=DRAWING).contains(w))?;
        Some(Icon {
            name: name.into(),
            character,
            width,
        })
    };
    let lines = text.lines().enumerate();
    lines
        .map(|(i, line)| {
            sign(line).ok_or(format!(
                "line {}: expected a character, a name and a width",
                i + 1
            ))
        })
        .collect()
}

/// The Rust file that names every icon.
pub fn rust_list(icons: &[Icon]) -> String {
    let mut constants = String::new();
    let mut all = String::new();
    for icon in icons {
        let name = &icon.name;
        let constant = name.to_uppercase().replace('-', "_");
        let character = icon.character.escape_unicode();
        constants +=
            &format!("/// The `{name}` icon.\npub const {constant}: &str = \"{character}\";\n\n");
        all += &format!("    (\"{name}\", {constant}),\n");
    }
    format!(
        "//! One constant per icon, to show with the Abacus icon font.\n\
         //!\n\
         //! Built by `cargo run -p icon-builder`. Do not edit.\n\n\
         {constants}\
         /// Every icon: its name, and the text that shows it.\n\
         #[rustfmt::skip]\n\
         pub const ALL: &[(&str, &str)] = &[\n{all}];\n"
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_one_icon_per_line() {
        let icons = parse("E000 add\nE001 square-root\n").unwrap();
        let expected = Icon {
            name: "square-root".into(),
            character: '\u{E001}',
            width: 24.0,
        };
        assert_eq!(icons.get(1), Some(&expected));
    }

    #[test]
    fn refuses_unclear_lists() {
        for (text, message) in [
            ("E000 add\nE000 pi", "line 2: E000 is used twice"),
            ("E000 add\nE001 add", "line 2: add is listed twice"),
            ("0041 add", "line 1: 0041 is outside E000 to F8FF"),
            (
                "E000 Add",
                "line 1: Add must be lowercase letters and dashes",
            ),
            ("E000", "line 1: expected a character and a name"),
            ("E000 add pi", "line 1: expected a character and a name"),
        ] {
            assert_eq!(parse(text), Err(message.to_string()), "{text}");
        }
    }

    #[test]
    fn rust_list_has_a_constant_per_icon() {
        let list = rust_list(&parse("E001 square-root").unwrap());
        assert!(
            list.contains(
                "/// The `square-root` icon.\npub const SQUARE_ROOT: &str = \"\\u{e001}\";"
            )
        );
        assert!(list.contains("(\"square-root\", SQUARE_ROOT)"));
    }
}
