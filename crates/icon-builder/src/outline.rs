//! Turns an SVG drawing into the outline of one font character.

use kurbo::{
    Affine, BezPath, Cap, Join, ParamCurve, PathEl, Point, Shape, Stroke, StrokeOpts, stroke,
};
use usvg::{FillRule, Group, LineCap, LineJoin, Node, Paint, roxmltree, tiny_skia_path};

/// The size of the font's square. Each of the 24 drawing units is 80 font units.
pub const UNITS: f64 = 1920.0;

/// The size of the drawing's square, and how much stays clear at each edge.
pub(crate) const DRAWING: f64 = 24.0;
pub(crate) const MARGIN: f64 = 2.0;

/// How far curves may be from the exact shape, in font units.
const TOLERANCE: f64 = 0.25;

/// The elements that can end up in a font. Those of other programs, such as Inkscape, are ignored.
const ELEMENTS: [&str; 15] = [
    "svg", "g", "defs", "path", "line", "polyline", "polygon", "rect", "circle", "ellipse", "use",
    "title", "desc", "metadata", "style",
];

/// These are read as attributes, but skipped in a style.
const AS_ATTRIBUTES_ONLY: [&str; 15] = [
    "transform",
    "translate",
    "rotate",
    "scale",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "width",
    "height",
    "d",
    "points",
];

/// Reads an SVG and returns its outline in font units, with `y` pointing up.
///
/// The outline has only straight lines and quadratic curves, and is filled with the nonzero rule.
pub fn from_svg(svg: &str) -> Result<BezPath, String> {
    from_svg_within(svg, MARGIN)
}

/// Like [`from_svg`], with another number of units to keep clear at each edge.
pub(crate) fn from_svg_within(svg: &str, margin: f64) -> Result<BezPath, String> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let xml = roxmltree::Document::parse_with_options(svg, options).map_err(|e| e.to_string())?;
    check_elements(&xml)?;
    check_styles(&xml)?;
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|e| e.to_string())?;

    let size = tree.size();
    if (size.width() - size.height()).abs() > 0.001 * size.width() {
        return Err("the drawing must be 24 by 24 units".into());
    }
    // The size can be in other units, such as millimeters. The view box is always in ours.
    let scale = UNITS / f64::from(size.width());
    let to_font = Affine::new([scale, 0.0, 0.0, -scale, 0.0, UNITS]);
    let mut drawing = Drawing::default();
    drawing.add_group(tree.root(), to_font)?;
    drawing.finish(margin)
}

fn check_elements(xml: &roxmltree::Document<'_>) -> Result<(), String> {
    let namespace = xml.root_element().tag_name().namespace();
    for node in xml.descendants().filter(roxmltree::Node::is_element) {
        let name = node.tag_name();
        if name.namespace() == namespace && !ELEMENTS.contains(&name.name()) {
            let hint = match name.name() {
                "text" | "image" => "; draw it as lines",
                _ => "",
            };
            return Err(format!("{} is not supported{hint}", name.name()));
        }
    }
    let numbers = |text: &str| {
        let words = text.split([' ', ',']).filter(|word| !word.is_empty());
        words
            .map(|word| word.parse().ok())
            .collect::<Option<Vec<f64>>>()
    };
    let view = xml.root_element().attribute("viewBox").and_then(numbers);
    if view.is_none_or(|view| view != [0.0, 0.0, DRAWING, DRAWING]) {
        return Err("the drawing must be 24 by 24 units".into());
    }
    Ok(())
}

/// Refuses styles that the SVG library skips without a word.
fn check_styles(xml: &roxmltree::Document<'_>) -> Result<(), String> {
    for node in xml.descendants().filter(roxmltree::Node::is_element) {
        if node.tag_name().name() == "style" && node.text().is_some_and(|t| !t.trim().is_empty()) {
            let message = "style sheets are not supported; set the style on each shape";
            return Err(message.into());
        }
        for attribute in node.attributes().filter(|a| a.namespace().is_none()) {
            if attribute.name() != "style" {
                check_style(attribute.name(), attribute.value())?;
                continue;
            }
            let entries = attribute.value().split(';');
            for (name, value) in entries.filter_map(|entry| entry.split_once(':')) {
                let name = name.trim().to_lowercase();
                if AS_ATTRIBUTES_ONLY.contains(&name.as_str()) {
                    return Err(format!("{name} in a style is not supported"));
                }
                check_style(&name, value.trim())?;
            }
        }
    }
    Ok(())
}

fn check_style(name: &str, value: &str) -> Result<(), String> {
    let effect = ["vector-effect", "clip-path", "mask", "filter"].contains(&name);
    let refused = (effect && value != "none")
        || (name == "stroke-linejoin" && ["miter-clip", "arcs"].contains(&value))
        || value.contains("var(")
        || value.contains("calc(");
    if refused {
        return Err(format!("{name}: {value} is not supported"));
    }
    Ok(())
}

#[derive(Default)]
struct Drawing<'a> {
    pieces: Vec<BezPath>,
    paint: Option<&'a Paint>,
}

impl<'a> Drawing<'a> {
    fn add_group(&mut self, group: &'a Group, to_font: Affine) -> Result<(), String> {
        if group.opacity().get() < 1.0 {
            return Err("transparency is not supported".into());
        }
        if group.clip_path().is_some() || group.mask().is_some() || !group.filters().is_empty() {
            return Err("clips, masks and filters are not supported".into());
        }
        for node in group.children() {
            match node {
                Node::Group(group) => self.add_group(group, to_font)?,
                Node::Path(path) if path.is_visible() => self.add_path(path, to_font)?,
                Node::Path(_) => {}
                Node::Image(_) | Node::Text(_) => {
                    return Err("text and images are not supported".into());
                }
            }
        }
        Ok(())
    }

    fn add_path(&mut self, path: &'a usvg::Path, to_font: Affine) -> Result<(), String> {
        let t = path.abs_transform();
        let t = [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from);
        let to_font = to_font * Affine::new(t);
        let shape = to_kurbo(path.data());
        if let Some(fill) = path.fill() {
            self.check_paint(fill.paint(), fill.opacity().get())?;
            if fill.rule() == FillRule::EvenOdd {
                return Err("the even-odd fill rule is not supported".into());
            }
            self.add_piece(to_font * closed(&shape));
        }
        if let Some(line) = path.stroke() {
            self.check_paint(line.paint(), line.opacity().get())?;
            if line.dasharray().is_some() {
                return Err("dashed lines are not supported".into());
            }
            let join = match line.linejoin() {
                LineJoin::Miter | LineJoin::MiterClip => Join::Miter,
                LineJoin::Round => Join::Round,
                LineJoin::Bevel => Join::Bevel,
            };
            let cap = match line.linecap() {
                LineCap::Butt => Cap::Butt,
                LineCap::Round => Cap::Round,
                LineCap::Square => Cap::Square,
            };
            let style = Stroke::new(f64::from(line.width().get()))
                .with_caps(cap)
                .with_join(join)
                .with_miter_limit(f64::from(line.miterlimit().get()));
            let tolerance = TOLERANCE / to_font.determinant().abs().sqrt();
            for part in subpaths(&shape) {
                let outline = stroke(part, &style, &StrokeOpts::default(), tolerance);
                self.add_piece(to_font * outline);
            }
        }
        Ok(())
    }

    fn check_paint(&mut self, paint: &'a Paint, opacity: f32) -> Result<(), String> {
        if opacity < 1.0 {
            return Err("transparency is not supported".into());
        }
        if !matches!(paint, Paint::Color(_)) {
            return Err("gradients and patterns are not supported".into());
        }
        if self.paint.is_some_and(|earlier| earlier != paint) {
            return Err("more than one color is not supported".into());
        }
        self.paint = Some(paint);
        Ok(())
    }

    /// Adds a piece, turned so that all pieces go the same way around. Where two overlap they then
    /// add up, instead of canceling and leaving a hole.
    fn add_piece(&mut self, piece: BezPath) {
        let piece = if piece.area() < 0.0 {
            piece.reverse_subpaths()
        } else {
            piece
        };
        self.pieces.push(piece);
    }

    /// Whether pieces cancel somewhere, which leaves a hole. A single shape whose parts go around in
    /// opposite directions can do that to its neighbors. Looks closely at both sides of every line.
    fn has_holes(&self) -> bool {
        const STEPS: u32 = 16;
        const DISTANCE: f64 = 2.0;
        let is_hole = |point: Point| {
            let windings = self.pieces.iter().map(|piece| piece.winding(point));
            let (mut inside, mut total) = (false, 0);
            for winding in windings {
                inside |= winding != 0;
                total += winding;
            }
            inside && total == 0
        };
        self.pieces.len() > 1
            && self
                .pieces
                .iter()
                .flat_map(BezPath::segments)
                .any(|segment| {
                    (0..STEPS).any(|step| {
                        let at = |t: f64| segment.eval(t);
                        let t = (f64::from(step) + 0.5) / f64::from(STEPS);
                        let along = at(t + 0.01) - at(t - 0.01);
                        let side = along.turn_90() * (DISTANCE / along.hypot().max(1e-9));
                        is_hole(at(t) + side) || is_hole(at(t) - side)
                    })
                })
    }

    fn finish(self, margin: f64) -> Result<BezPath, String> {
        let outline: BezPath = self.pieces.iter().flatten().collect();
        if outline.elements().is_empty() {
            return Err("the drawing is empty".into());
        }
        let bounds = outline.bounding_box();
        let unit = UNITS / DRAWING;
        let (low, high) = ((margin - 0.01) * unit, (DRAWING - margin + 0.01) * unit);
        if bounds.min_x() < low
            || bounds.min_y() < low
            || bounds.max_x() > high
            || bounds.max_y() > high
        {
            return Err(format!("the drawing leaves the {margin}-unit margin"));
        }
        if self.has_holes() {
            let message = "a filled shape cancels out where another part overlaps it; \
                           draw its parts as separate shapes";
            return Err(message.into());
        }
        Ok(to_font_curves(&outline))
    }
}

/// Closes every part of a filled shape, as filling does. Its area is wrong otherwise.
fn closed(shape: &BezPath) -> BezPath {
    let parts = subpaths(shape).into_iter().flat_map(|mut part| {
        if part.last() != Some(&PathEl::ClosePath) {
            part.push(PathEl::ClosePath);
        }
        part
    });
    parts.collect()
}

fn to_kurbo(path: &tiny_skia_path::Path) -> BezPath {
    let point = |p: tiny_skia_path::Point| Point::new(f64::from(p.x), f64::from(p.y));
    path.segments()
        .map(|part| match part {
            tiny_skia_path::PathSegment::MoveTo(a) => PathEl::MoveTo(point(a)),
            tiny_skia_path::PathSegment::LineTo(a) => PathEl::LineTo(point(a)),
            tiny_skia_path::PathSegment::QuadTo(a, b) => PathEl::QuadTo(point(a), point(b)),
            tiny_skia_path::PathSegment::CubicTo(a, b, c) => {
                PathEl::CurveTo(point(a), point(b), point(c))
            }
            tiny_skia_path::PathSegment::Close => PathEl::ClosePath,
        })
        .collect()
}

fn subpaths(path: &BezPath) -> Vec<Vec<PathEl>> {
    let mut parts: Vec<Vec<PathEl>> = Vec::new();
    for element in path {
        match parts.last_mut() {
            Some(part) if !matches!(element, PathEl::MoveTo(_)) => part.push(element),
            _ => parts.push(vec![element]),
        }
    }
    parts
}

/// Replaces cubic curves, which a TrueType font cannot hold, and rounds to whole units.
fn to_font_curves(path: &BezPath) -> BezPath {
    let mut result = BezPath::new();
    let mut last = Point::ZERO;
    for segment in path {
        let end = segment.end_point();
        match segment {
            PathEl::MoveTo(a) => result.move_to(a.round()),
            PathEl::LineTo(a) if a.round() == last.round() => {}
            PathEl::LineTo(a) => result.line_to(a.round()),
            PathEl::QuadTo(a, b) => result.quad_to(a.round(), b.round()),
            PathEl::CurveTo(a, b, c) => {
                for (_, _, part) in kurbo::CubicBez::new(last, a, b, c).to_quads(TOLERANCE) {
                    result.quad_to(part.p1.round(), part.p2.round());
                }
            }
            PathEl::ClosePath => result.close_path(),
        }
        last = end.unwrap_or(last);
    }
    result
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use kurbo::PathEl;
    use resvg::tiny_skia::{self, Paint, PathBuilder, Pixmap, Transform};

    fn svg(body: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
        )
    }

    /// The share of pixels where the drawing and its outline differ.
    fn differs(svg: &str) -> f64 {
        const SIZE: u32 = 192;
        let tree =
            usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())
                .unwrap();
        let mut drawing = Pixmap::new(SIZE, SIZE).unwrap();
        let scale = SIZE as f32 / tree.size().width();
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut drawing.as_mut(),
        );

        let mut path = PathBuilder::new();
        for part in from_svg(svg).unwrap() {
            match part {
                PathEl::MoveTo(a) => path.move_to(a.x as f32, a.y as f32),
                PathEl::LineTo(a) => path.line_to(a.x as f32, a.y as f32),
                PathEl::QuadTo(a, b) => {
                    path.quad_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32)
                }
                PathEl::CurveTo(..) => panic!("a font has no cubic curves"),
                PathEl::ClosePath => path.close(),
            }
        }
        let mut outline = Pixmap::new(SIZE, SIZE).unwrap();
        let scale = SIZE as f32 / UNITS as f32;
        let flip = Transform::from_row(scale, 0.0, 0.0, -scale, 0.0, SIZE as f32);
        let (black, rule) = (Paint::default(), tiny_skia::FillRule::Winding);
        if let Some(path) = path.finish() {
            outline.fill_path(&path, &black, rule, flip, None);
        }

        let alpha = |map: &Pixmap| map.pixels().iter().map(|p| p.alpha()).collect::<Vec<_>>();
        let (a, b) = (alpha(&drawing), alpha(&outline));
        assert!(a.iter().any(|&a| a > 0), "nothing was drawn");
        let count = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 64);
        count.count() as f64 / a.len() as f64
    }

    #[test]
    fn outlines_look_like_their_drawings() {
        for body in [
            r#"<path d="M4 12H20"/>"#,
            r#"<path d="M5 5 19 19M19 5 5 19"/>"#,
            r#"<circle cx="12" cy="12" r="8"/><path d="M4 12H20"/>"#,
            r#"<path d="M20 12A8 8 0 1 1 4 12A8 8 0 1 1 20 12Z"/><path d="M20 12H4"/>"#,
            r#"<path d="M20 12A8 8 0 1 0 4 12A8 8 0 1 0 20 12Z"/><path d="M20 12H4"/>"#,
            r#"<path d="M4 18C8 2 16 22 20 6"/>"#,
            r#"<path d="M4 6 20 18V6L4 18Z"/>"#,
            r#"<path fill="black" stroke="none" d="M6 6H18V18H6Z"/><path d="M4 12H20"/>"#,
            r#"<path fill="black" stroke="none" d="M6 6V18H18V6Z"/><path d="M4 12H20"/>"#,
            r#"<path fill="black" stroke="none" d="M5 5H19V19H5Z M8 8V16H16V8Z"/>"#,
            r#"<g transform="translate(4 4) scale(.5)"><path d="M4 12H20"/></g>"#,
        ] {
            let share = differs(&svg(body));
            assert!(share < 0.002, "{share} of {body}");
        }
    }

    #[test]
    fn open_filled_shapes_have_no_holes() {
        for body in [
            r#"<path fill="black" d="M20 8L16 12L20 16"/>"#,
            r#"<path fill="black" d="M16 8L20 12L16 16"/>"#,
            r#"<path fill="black" stroke="none" d="M21 4L15 7L21 10"/><path d="M4 7H20"/>"#,
        ] {
            assert!(differs(&svg(body)) < 0.002, "{body}");
        }
    }

    #[test]
    fn shapes_that_cancel_each_other_are_refused() {
        let message = "a filled shape cancels out where another part overlaps it; \
                       draw its parts as separate shapes";
        for body in [
            r#"<path fill="black" d="M5 5L19 19V5L5 19Z"/>"#,
            r#"<path fill="black" d="M4 4H10V10H4Z M14 14V20H20V14Z"/>"#,
        ] {
            assert_eq!(from_svg(&svg(body)), Err(message.to_string()), "{body}");
        }
        // Without the overlap there is nothing to cancel.
        let alone = r#"<path fill="black" stroke="none" d="M4 4H10V10H4Z M14 14V20H20V14Z"/>"#;
        assert!(differs(&svg(alone)) < 0.002);
    }

    #[test]
    fn refuses_styles_that_would_be_ignored() {
        let line = |attributes: &str| svg(&format!(r#"<path d="M4 12H20" {attributes}/>"#));
        for (drawing, message) in [
            (
                line(r#"vector-effect="non-scaling-stroke""#),
                "vector-effect: non-scaling-stroke is not supported",
            ),
            (
                line(r#"style="fill:none; vector-effect:non-scaling-stroke""#),
                "vector-effect: non-scaling-stroke is not supported",
            ),
            (
                line(r#"style="transform:translate(0px,4px)""#),
                "transform in a style is not supported",
            ),
            (
                line(r#"style="stroke-width:calc(1px + 2px)""#),
                "stroke-width: calc(1px + 2px) is not supported",
            ),
            (
                line(r#"stroke-width="var(--w)""#),
                "stroke-width: var(--w) is not supported",
            ),
            (
                line(r#"style="filter:blur(2px)""#),
                "filter: blur(2px) is not supported",
            ),
            (
                line(r#"stroke-linejoin="miter-clip""#),
                "stroke-linejoin: miter-clip is not supported",
            ),
            (
                svg(r#"<circle style="cx:12px;cy:12px;r:6px"/>"#),
                "cx in a style is not supported",
            ),
            (
                svg(r#"<style>path:nth-child(3){fill:red}</style><path d="M4 12H20"/>"#),
                "style sheets are not supported; set the style on each shape",
            ),
        ] {
            assert_eq!(from_svg(&drawing), Err(message.to_string()), "{drawing}");
        }
        assert!(from_svg(&line(r#"style="vector-effect:none;filter:none""#)).is_ok());
        for size in [r#"width="48" height="24""#, r#"width="24" height="26""#] {
            let wide = PLAIN_PLUS.replace("viewBox", &format!("{size} viewBox"));
            let message = "the drawing must be 24 by 24 units";
            assert_eq!(from_svg(&wide), Err(message.to_string()), "{size}");
        }
    }

    const PLAIN_PLUS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12H19M12 5V19"/></svg>"#;

    const INKSCAPE_PLUS: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<svg width="24mm" height="24mm" viewBox="0 0 24 24" version="1.1" id="svg1"
   xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd"
   xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
   xmlns="http://www.w3.org/2000/svg" xmlns:svg="http://www.w3.org/2000/svg">
  <sodipodi:namedview id="namedview1" pagecolor="#ffffff" inkscape:zoom="8" />
  <metadata id="metadata1"><rdf:RDF /></metadata>
  <defs id="defs1" />
  <g inkscape:label="Layer 1" inkscape:groupmode="layer" id="layer1" transform="translate(-2,3)">
    <path style="fill:none;stroke:#000000;stroke-width:1.25;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:none;stroke-opacity:1"
       d="M 7,9 H 21 M 14,2 V 16" id="path1" sodipodi:nodetypes="cccc" />
  </g>
</svg>"##;

    #[test]
    fn inkscape_files_give_the_same_outline() {
        assert!(differs(PLAIN_PLUS) < 0.002);
        assert_eq!(from_svg(INKSCAPE_PLUS), from_svg(PLAIN_PLUS));
    }

    #[test]
    fn refuses_what_a_font_cannot_show() {
        let gradient = r##"<linearGradient id="a"><stop offset="0"/><stop offset="1" stop-color="red"/></linearGradient><path stroke="url(#a)" d="M4 12 20 13"/>"##;
        for (body, message) in [
            (
                r#"<text x="4" y="12">x</text>"#,
                "text is not supported; draw it as lines",
            ),
            (
                r#"<image width="9" height="9"/>"#,
                "image is not supported; draw it as lines",
            ),
            (gradient, "linearGradient is not supported"),
            (
                r#"<path opacity=".5" d="M4 12H20"/>"#,
                "transparency is not supported",
            ),
            (
                r#"<path stroke-opacity=".5" d="M4 12H20"/>"#,
                "transparency is not supported",
            ),
            (
                r#"<path stroke-dasharray="2" d="M4 12H20"/>"#,
                "dashed lines are not supported",
            ),
            (
                r#"<path d="M4 12H20"/><path stroke="white" d="M4 9H20"/>"#,
                "more than one color is not supported",
            ),
            (
                r#"<path fill="black" fill-rule="evenodd" d="M4 4H20V20Z"/>"#,
                "the even-odd fill rule is not supported",
            ),
            (
                r#"<path d="M1 12H20"/>"#,
                "the drawing leaves the 2-unit margin",
            ),
            ("", "the drawing is empty"),
        ] {
            assert_eq!(from_svg(&svg(body)), Err(message.to_string()), "{body}");
        }
        let small = PLAIN_PLUS.replace("0 0 24 24", "0 0 16 16");
        let message = "the drawing must be 24 by 24 units";
        assert_eq!(from_svg(&small), Err(message.to_string()));
        assert!(from_svg("<svg").is_err());
    }
}
