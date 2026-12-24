//! Writes outlines as a TrueType font.

use crate::names::Icon;
use crate::outline::{DRAWING, UNITS};
use kurbo::{Affine, BezPath, Rect, Shape};
use write_fonts::FontBuilder;
use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::glyf::{Bbox, GlyfLocaBuilder, SimpleGlyph};
use write_fonts::tables::head::{Flags, Head};
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::{Hmtx, LongMetric};
use write_fonts::tables::loca::LocaFormat;
use write_fonts::tables::maxp::Maxp;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::{Os2, SelectionFlags};
use write_fonts::tables::post::Post;
use write_fonts::types::{Fixed, GlyphId, NameId, Tag};

const SIZE: u16 = UNITS as u16;

/// Tells readers to draw the outlines as they are. Without it, some move lines onto whole pixels,
/// which makes thin icons uneven. It turns dropout control on, and picks its smooth variant. The last
/// three bytes do nothing, but FreeType ignores a program of 7 bytes or fewer.
const KEEP_AS_DRAWN: [u8; 10] = [0xB8, 0x01, 0xFF, 0x85, 0xB0, 0x04, 0x8D, 0xB0, 0x00, 0x21];

const LICENSE: &str = "GPL-3.0-or-later WITH Font-exception-2.0. As a special exception, if you \
    create a document which uses this font, and embed this font or unaltered portions of this font \
    into the document, this font does not by itself cause the resulting document to be covered by \
    the GNU General Public License. This exception does not however invalidate any other reasons \
    why the document might be covered by the GNU General Public License. If you modify this font, \
    you may extend this exception to your version of the font, but you are not obligated to do so. \
    If you do not wish to do so, delete this exception statement from your version.";

/// What sets a font apart from the others.
pub struct Style {
    /// The family name.
    pub family: &'static str,
    /// How bold it is.
    pub weight: Weight,
    /// How far the baseline is above the bottom of the drawing, in font units.
    pub baseline: i16,
    /// How many drawing units must stay clear at each edge.
    pub margin: f64,
}

/// How bold a font is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// For ordinary text.
    Regular,
    /// For headings and answers.
    Semibold,
}

impl Weight {
    /// The weight's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Regular => "Regular",
            Self::Semibold => "Semibold",
        }
    }
}

/// Writes a font with one character per icon.
pub fn write(icons: &[(Icon, BezPath)], style: &Style) -> Result<Vec<u8>, String> {
    // Glyph 0 is shown for characters the font does not have.
    let down = Affine::translate((0.0, -f64::from(style.baseline)));
    let mut glyphs = vec![simple_glyph("missing", &(down * missing()))?];
    let mut widths = vec![SIZE];
    for (icon, outline) in icons {
        glyphs.push(simple_glyph(&icon.name, &(down * outline.clone()))?);
        widths.push((icon.width * UNITS / DRAWING).round() as u16);
    }
    let count = u16::try_from(glyphs.len()).map_err(|_| "too many icons")?;
    let ids = icons
        .iter()
        .zip(1..)
        .map(|((icon, _), id)| (icon.character, GlyphId::new(id)));
    let cmap = Cmap::from_mappings(ids).map_err(|e| e.to_string())?;
    let codes = || icons.iter().map(|(icon, _)| icon.character as u16);

    let mut builder = GlyfLocaBuilder::new();
    for glyph in &glyphs {
        builder.add_glyph(glyph).map_err(|e| e.to_string())?;
    }
    let (glyf, loca, format) = builder.build();

    let bounds = whole_font(&glyphs);
    let head = Head {
        font_revision: Fixed::from_f64(1.0),
        // The baseline is at 0, and each outline starts at its side bearing.
        flags: Flags::from_bits_truncate(0b11),
        units_per_em: SIZE,
        x_min: bounds.x_min,
        y_min: bounds.y_min,
        x_max: bounds.x_max,
        y_max: bounds.y_max,
        lowest_rec_ppem: 12,
        font_direction_hint: 2,
        index_to_loc_format: i16::from(format == LocaFormat::Long),
        // The dates stay 0, so that building again gives the same file.
        ..Default::default()
    };
    let (ascent, descent) = (SIZE as i16 - style.baseline, -style.baseline);
    let sides = glyphs.iter().zip(&widths);
    let right = sides.map(|(glyph, width)| *width as i16 - glyph.bbox.x_max);
    let hhea = Hhea {
        ascender: ascent.into(),
        descender: descent.into(),
        advance_width_max: SIZE.into(),
        min_left_side_bearing: bounds.x_min.into(),
        min_right_side_bearing: right.min().unwrap_or(0).into(),
        x_max_extent: bounds.x_max.into(),
        caret_slope_rise: 1,
        number_of_h_metrics: count,
        ..Default::default()
    };
    let metrics = glyphs.iter().zip(&widths);
    let metrics = metrics.map(|(glyph, width)| LongMetric::new(*width, glyph.bbox.x_min));
    let hmtx = Hmtx::new(metrics.collect(), Vec::new());
    let average = widths.iter().map(|w| u32::from(*w)).sum::<u32>() / u32::from(count);
    let is_icons = widths.iter().all(|width| *width == SIZE);
    let os2 = Os2 {
        x_avg_char_width: average as i16,
        us_weight_class: match style.weight {
            Weight::Regular => 400,
            Weight::Semibold => 600,
        },
        us_width_class: 5,
        // The range set aside for private use.
        ul_unicode_range_2: if is_icons { 1 << 28 } else { 0 },
        ach_vend_id: Tag::new(b"ABCS"),
        fs_selection: SelectionFlags::REGULAR,
        us_first_char_index: codes().min().unwrap_or(0),
        us_last_char_index: codes().max().unwrap_or(0),
        s_typo_ascender: ascent,
        s_typo_descender: descent,
        us_win_ascent: ascent as u16,
        us_win_descent: style.baseline as u16,
        ul_code_page_range_1: Some(1),
        ul_code_page_range_2: Some(0),
        sx_height: Some(0),
        s_cap_height: Some(0),
        us_default_char: Some(0),
        us_break_char: Some(0),
        us_max_context: Some(0),
        ..Default::default()
    };
    let names = icons.iter().map(|(icon, _)| icon.name.as_str());
    let post = Post {
        is_fixed_pitch: u32::from(is_icons),
        ..Post::new_v2(core::iter::once(".notdef").chain(names))
    };

    let mut font = FontBuilder::new();
    font.add_table(&cmap)
        .and_then(|font| font.add_table(&glyf))
        .and_then(|font| font.add_table(&head))
        .and_then(|font| font.add_table(&hhea))
        .and_then(|font| font.add_table(&hmtx))
        .and_then(|font| font.add_table(&loca))
        .and_then(|font| font.add_table(&limits(&glyphs, count)))
        .and_then(|font| font.add_table(&names_table(style)))
        .and_then(|font| font.add_table(&os2))
        .and_then(|font| font.add_table(&post))
        .map_err(|e| e.to_string())?;
    font.add_raw(Tag::new(b"prep"), &KEEP_AS_DRAWN[..]);
    Ok(font.build())
}

/// An empty box.
fn missing() -> BezPath {
    let outer = Rect::new(480.0, 240.0, 1440.0, 1680.0);
    let mut path = outer.to_path(1.0);
    path.extend(outer.inset(-100.0).to_path(1.0).reverse_subpaths());
    path
}

fn simple_glyph(name: &str, outline: &BezPath) -> Result<SimpleGlyph, String> {
    let glyph = SimpleGlyph::from_bezpath(outline).map_err(|e| format!("{name}.svg: {e:?}"))?;
    Ok(SimpleGlyph {
        overlaps: true,
        ..glyph
    })
}

fn whole_font(glyphs: &[SimpleGlyph]) -> Bbox {
    let all = glyphs.iter().map(|glyph| glyph.bbox);
    all.reduce(|a, b| Bbox {
        x_min: a.x_min.min(b.x_min),
        y_min: a.y_min.min(b.y_min),
        x_max: a.x_max.max(b.x_max),
        y_max: a.y_max.max(b.y_max),
    })
    .unwrap_or_default()
}

fn limits(glyphs: &[SimpleGlyph], count: u16) -> Maxp {
    let points = |glyph: &SimpleGlyph| glyph.contours.iter().map(|c| c.len()).sum::<usize>();
    let most = |sizes: &mut dyn Iterator<Item = usize>| sizes.max().map(|size| size as u16);
    Maxp {
        num_glyphs: count,
        max_points: most(&mut glyphs.iter().map(points)),
        max_contours: most(&mut glyphs.iter().map(|glyph| glyph.contours.len())),
        max_composite_points: Some(0),
        max_composite_contours: Some(0),
        max_zones: Some(1),
        max_twilight_points: Some(0),
        max_storage: Some(0),
        max_function_defs: Some(0),
        max_instruction_defs: Some(0),
        max_stack_elements: Some(1),
        max_size_of_instructions: Some(0),
        max_component_elements: Some(0),
        max_component_depth: Some(0),
    }
}

fn names_table(style: &Style) -> Name {
    let (family, weight) = (style.family, style.weight.name());
    let full = match style.weight {
        Weight::Regular => family.to_string(),
        Weight::Semibold => format!("{family} {weight}"),
    };
    let names = [
        (
            NameId::COPYRIGHT_NOTICE,
            "Copyright 2026 the Abacus authors".into(),
        ),
        // Each weight is its own family here, since only four styles may share one.
        (NameId::FAMILY_NAME, full.clone()),
        (NameId::SUBFAMILY_NAME, "Regular".into()),
        (NameId::UNIQUE_ID, format!("{full} 1.000")),
        (NameId::FULL_NAME, full),
        (NameId::VERSION_STRING, "Version 1.000".into()),
        (
            NameId::POSTSCRIPT_NAME,
            format!("{}-{weight}", family.replace(' ', "")),
        ),
        (NameId::LICENSE_DESCRIPTION, LICENSE.into()),
        (
            NameId::LICENSE_URL,
            "https://www.gnu.org/licenses/gpl-3.0.html".into(),
        ),
    ];
    // Windows, Unicode, US English: the entry that every system reads.
    let record = |(id, text): (NameId, String)| NameRecord::new(3, 1, 0x409, id, text.into());
    Name::new(names.map(record).to_vec())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use skrifa::MetadataProvider;
    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::{
        DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, Target,
    };
    use ttf_parser::{Face, name_id};

    fn sample() -> Vec<u8> {
        let icon = |name: &str, character, path| {
            let (name, width) = (name.into(), DRAWING);
            (
                Icon {
                    name,
                    character,
                    width,
                },
                BezPath::from_svg(path).unwrap(),
            )
        };
        write(
            &[
                icon(
                    "add",
                    '\u{E000}',
                    "M400 910H1520V1010H400Z M910 400H1010V1520H910Z",
                ),
                icon(
                    "pi",
                    '\u{E001}',
                    "M320 1300Q900 1700 1600 1303V1400Q900 1800 320 1400Z",
                ),
            ],
            &crate::ICONS,
        )
        .unwrap()
    }

    #[test]
    fn another_reader_finds_every_icon() {
        let font = sample();
        let face = Face::parse(&font, 0).unwrap();
        assert_eq!(face.units_per_em(), 1920);
        assert_eq!(
            (face.ascender(), face.descender(), face.line_gap()),
            (1920, 0, 0)
        );
        assert_eq!(face.number_of_glyphs(), 3);
        for (character, name, left) in [('\u{E000}', "add", 400), ('\u{E001}', "pi", 320)] {
            let glyph = face.glyph_index(character).unwrap();
            assert_eq!(face.glyph_name(glyph), Some(name));
            assert_eq!(face.glyph_hor_advance(glyph), Some(1920));
            assert_eq!(face.glyph_hor_side_bearing(glyph), Some(left));
            assert_eq!(face.glyph_bounding_box(glyph).unwrap().x_min, left);
        }
        assert_eq!(face.glyph_index('a'), None);
    }

    #[test]
    fn the_font_states_its_name_and_license() {
        let font = sample();
        let face = Face::parse(&font, 0).unwrap();
        let name = |id| {
            let found = face.names().into_iter().find(|name| name.name_id == id);
            found.and_then(|name| name.to_string()).unwrap()
        };
        assert_eq!(name(name_id::FAMILY), "Abacus Icons");
        assert!(name(name_id::LICENSE).starts_with("GPL-3.0-or-later WITH Font-exception-2.0"));
        let url = "https://www.gnu.org/licenses/gpl-3.0.html";
        assert_eq!(name(name_id::LICENSE_URL), url);
    }

    #[test]
    fn building_twice_gives_the_same_bytes() {
        assert_eq!(sample(), sample());
    }

    #[derive(Default, PartialEq, Debug)]
    struct Points(Vec<(f32, f32)>);

    impl OutlinePen for Points {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
            self.0.extend([(a, b), (x, y)]);
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
            self.0.push((x, y));
        }
        fn close(&mut self) {}
    }

    /// egui lets the reader adjust fonts to the pixels, which moved thin lines by half a pixel.
    #[test]
    fn readers_do_not_adjust_the_lines() {
        let data = sample();
        let font = skrifa::FontRef::new(&data).unwrap();
        // FreeType ignores this program, and adjusts lines, unless it is longer than 7 bytes.
        let program = font.table_data(skrifa::Tag::new(b"prep")).unwrap();
        assert!(program.len() > 7);
        let outlines = font.outline_glyphs();
        for size in [12.0, 16.0, 24.0, 37.5].map(Size::new) {
            let options = HintingOptions {
                engine: Engine::AutoFallback,
                target: Target::default(),
            };
            let location = LocationRef::default();
            let hinting = HintingInstance::new(&outlines, size, location, options).unwrap();
            for character in ['\u{E000}', '\u{E001}'] {
                let glyph = outlines
                    .get(font.charmap().map(character).unwrap())
                    .unwrap();
                let (mut plain, mut adjusted) = (Points::default(), Points::default());
                let off = DrawSettings::unhinted(size, location);
                glyph.draw(off, &mut plain).unwrap();
                let on = DrawSettings::hinted(&hinting, false);
                glyph.draw(on, &mut adjusted).unwrap();
                assert!(plain.0.len() > 5);
                assert_eq!(plain, adjusted);
            }
        }
    }
}
