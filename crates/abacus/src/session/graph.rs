//! The graph: its lines, its view, and what is asked about it.

use super::{
    Edit, Line, Mistake,
    answer::explain,
    graph_work::{
        Curves, Draw, DrawLine, GraphJob, GraphOutcome, GraphResult, Pieces, Task, first_view,
        read_value, search,
    },
};
use abacus_cas::{Expr, Limits};
use abacus_plot::{
    Curve, Found, Kind, Look, Measure, Measured, Number, Plane, Slope, Special, TooMany,
};
use std::sync::Arc;

/// How many curves there can be, each with its own color.
pub const CURVES: usize = 10;

/// How near the pointer must be to a special point and to a curve, on the screen.
const NEAR: [f64; 2] = [8.0, 12.0];

/// A value of the parameter of a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The index of its line.
    pub curve: usize,
    /// The parameter: `x` for functions, or else `t`.
    pub t: f64,
}

/// A change to the graph.
#[derive(Clone, Debug, PartialEq)]
pub enum GraphAction {
    /// Adds an empty line.
    Add,
    /// Removes a line.
    Remove(usize),
    /// Chooses the line that keys go to.
    Choose(usize),
    /// Shows or hides a curve.
    Show(usize, bool),
    /// Sets the first and last parameter of a curve that is not a function.
    Range(usize, [String; 2]),
    /// Adds the derivative of a function below it.
    Derivative(usize),
    /// The room for the graph on the screen.
    Size([f64; 2]),
    /// Moves or zooms.
    View(Plane),
    /// Chooses a view with everything that matters.
    Everything,
    /// Asks for the point and slope at a place, unless one is pinned.
    Ask(Option<Place>),
    /// Keeps the point that was asked for, or lets go of it.
    Pin(bool),
    /// Moves that point along the chosen curve, to the left or right.
    Step(i32),
    /// Moves it to the next special point.
    Jump(i32),
    /// Moves it to another curve.
    Other(i32),
    /// Measures the area at the chosen curve, or stops that.
    Area(bool),
    /// Sets the first or second edge of the area.
    Edge(usize, String),
    /// Measures the area to another function, or to the x axis.
    Against(Option<usize>),
}

/// One line and its curve.
pub struct GraphLine {
    id: u64,
    line: Line,
    color: usize,
    is_shown: bool,
    range: [String; 2],
    limits: (f64, f64),
    /// What the text was read as, and which text that was.
    read: Option<(String, Result<Arc<Curve>, Mistake>)>,
    /// The latest curve, which stays while the line is unfinished.
    curve: Option<Arc<Curve>>,
    pieces: Pieces,
    /// The number of the job that they came from.
    drawn: u64,
    /// Whether Enter was pressed, so that mistakes are shown.
    is_entered: bool,
    /// Why something asked of this line is not possible.
    note: Option<Mistake>,
}

impl GraphLine {
    fn new(id: u64, text: &str, color: usize) -> Self {
        Self {
            id,
            line: Line::new(text),
            color,
            is_shown: true,
            range: ["0".into(), "2π".into()],
            limits: (0.0, std::f64::consts::TAU),
            read: None,
            curve: None,
            pieces: Vec::new(),
            drawn: 0,
            is_entered: false,
            note: None,
        }
    }

    /// The text.
    pub fn text(&self) -> &str {
        self.line.text()
    }

    /// The text with its cursor.
    pub fn line(&self) -> &Line {
        &self.line
    }

    /// The number of its color, below [`CURVES`].
    pub fn color(&self) -> usize {
        self.color
    }

    /// Whether its curve is shown.
    pub fn is_shown(&self) -> bool {
        self.is_shown
    }

    /// The first and last parameter, as typed.
    pub fn range(&self) -> &[String; 2] {
        &self.range
    }

    /// Whether the range matters, since this is not a function.
    pub fn has_range(&self) -> bool {
        (self.curve.as_ref()).is_some_and(|curve| curve.kind() != Kind::Function)
    }

    /// Whether its parameter is an angle.
    pub fn is_polar(&self) -> bool {
        (self.curve.as_ref()).is_some_and(|curve| curve.kind() == Kind::Polar)
    }

    /// Whether this is a function now, so that it has a derivative.
    pub fn is_function(&self) -> bool {
        (self.current()).is_some_and(|curve| curve.kind() == Kind::Function)
    }

    /// The points to draw, in unbroken pieces, with their parameters.
    pub fn pieces(&self) -> &[Vec<(f64, [f64; 2])>] {
        &self.pieces
    }

    /// Whether the curve is that of an earlier text, since this one is unfinished.
    pub fn is_old(&self) -> bool {
        self.curve.is_some() && matches!(self.read, Some((_, Err(_))))
    }

    /// The curve of the text as it is now.
    fn current(&self) -> Option<&Arc<Curve>> {
        let (text, curve) = self.read.as_ref()?;
        let curve = curve.as_ref().ok()?;
        (text == self.text()).then_some(curve)
    }

    fn is_empty(&self) -> bool {
        self.text().trim().is_empty()
    }
}

/// A point that was asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// Where on which curve it is.
    pub place: Place,
    /// Its coordinates.
    pub point: [Number; 2],
    /// How steep the curve is there.
    pub slope: Slope,
    /// What is special about it, if anything.
    pub special: Option<Vec<Found>>,
}

/// The part of a curve that is measured.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The index of its line.
    pub curve: usize,
    /// The index of the function on the other side, if it is not the x axis.
    pub against: Option<usize>,
    edges: [(String, Expr, f64); 2],
}

impl Area {
    /// The edges as typed.
    pub fn edges(&self) -> [&str; 2] {
        self.edges.each_ref().map(|edge| edge.0.as_str())
    }

    /// The edges as numbers.
    pub fn ends(&self) -> [f64; 2] {
        self.edges.each_ref().map(|edge| edge.2)
    }
}

/// What a measurement was made of.
struct Measuring {
    id: u64,
    curves: (Arc<Curve>, Option<Arc<Curve>>),
    edges: [String; 2],
    result: Option<Measured>,
    /// This one, or one of other edges.
    last: Option<Measured>,
}

/// What a search was made of.
struct Searching {
    id: u64,
    curves: Curves,
    view: Plane,
    result: Option<Result<Vec<Special>, TooMany>>,
    /// Whether the result belongs to this view.
    is_done: bool,
}

/// The curve and parameter of a point that is being calculated.
struct Pointing {
    id: u64,
    line: u64,
    curve: Arc<Curve>,
    t: f64,
    /// Whether the view should follow it.
    is_followed: bool,
}

/// Everything about the graph.
pub struct Graph {
    lines: Vec<GraphLine>,
    chosen: usize,
    /// The line where Enter was pressed, until the cursor went to its mistake.
    entered: Option<u64>,
    view: Plane,
    /// The number of the newest job or line.
    newest: u64,
    needs_draw: bool,
    /// The newest drawing that was asked for and that is there.
    drawing: (u64, u64),
    searching: Option<Searching>,
    measuring: Option<Measuring>,
    needs_everything: bool,
    /// The number of the job for that, until it is done.
    everything: Option<u64>,
    pointing: Option<Pointing>,
    /// Whether the job for it was sent.
    is_pointing: bool,
    /// The answer, with the line and curve it belongs to.
    asked: Option<(Asked, u64, Arc<Curve>)>,
    /// Where the keys go on from.
    cursor: Option<(u64, f64)>,
    is_pinned: bool,
    area: Option<Area>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            lines: vec![GraphLine::new(0, "", 0)],
            chosen: 0,
            entered: None,
            view: first_view([320.0; 2]),
            newest: 0,
            needs_draw: true,
            drawing: (0, 0),
            searching: None,
            measuring: None,
            needs_everything: false,
            everything: None,
            pointing: None,
            is_pointing: false,
            asked: None,
            cursor: None,
            is_pinned: false,
            area: None,
        }
    }
}

impl Graph {
    /// The lines, at least one.
    pub fn lines(&self) -> &[GraphLine] {
        &self.lines
    }

    /// The index of the line that keys go to.
    pub fn chosen(&self) -> usize {
        self.chosen
    }

    /// The part of the plane that is seen.
    pub fn view(&self) -> &Plane {
        &self.view
    }

    /// Special points of the curves as they are now. `None` while they are not known. They can
    /// come from an earlier view.
    pub fn specials(&self) -> Option<Result<&[Special], TooMany>> {
        let searching = self.searching.as_ref()?;
        if !same_curves(&searching.curves, &self.curves()) {
            return None;
        }
        let result = searching.result.as_ref()?;
        Some(result.as_ref().map(Vec::as_slice).map_err(|error| *error))
    }

    /// The point that was asked for, once it is known.
    pub fn asked(&self) -> Option<&Asked> {
        let (asked, line, curve) = self.asked.as_ref()?;
        let now = self.lines.get(asked.place.curve)?;
        let is_same = now.id == *line && now.is_shown;
        let is_same = is_same && now.current().is_some_and(|now| Arc::ptr_eq(now, curve));
        let is_inside = self.within(asked.place.curve, asked.place.t) == asked.place.t;
        (is_same && is_inside).then_some(asked)
    }

    /// Whether that point stays when others are asked for.
    pub fn is_pinned(&self) -> bool {
        self.is_pinned && self.asked().is_some()
    }

    /// Whether the chosen line has a curve now, so that it can be measured.
    pub fn can_measure(&self) -> bool {
        let line = &self.lines[self.chosen];
        line.is_shown && line.current().is_some()
    }

    /// What is measured.
    pub fn area(&self) -> Option<&Area> {
        self.area.as_ref()
    }

    /// Whether nothing can be measured, since a line of the area is unfinished.
    pub fn is_unmeasurable(&self) -> bool {
        let is_unfinished = |index: usize| {
            let line = self.lines.get(index);
            line.is_none_or(|line| line.is_empty() || matches!(line.read, Some((_, Err(_)))))
        };
        let area = self.area.as_ref();
        area.is_some_and(|area| {
            is_unfinished(area.curve) || area.against.is_some_and(is_unfinished)
        })
    }

    /// The areas and the length, once they are known.
    pub fn measured(&self) -> Option<&Measured> {
        let measuring = self.measuring.as_ref()?;
        if !self.is_measuring(measuring) {
            return None;
        }
        measuring.result.as_ref()
    }

    /// What was measured last at the same curve, while the edges move.
    pub fn last_measured(&self) -> Option<&Measured> {
        let measuring = self.measuring.as_ref()?;
        let area = self.area.as_ref()?;
        let curve = self.lines.get(area.curve)?.current()?;
        if !Arc::ptr_eq(curve, &measuring.curves.0) {
            return None;
        }
        measuring.last.as_ref()
    }

    /// The line and points of the edges of the area, if they are known.
    pub fn edge_points(&self) -> Option<[[f64; 2]; 2]> {
        let area = self.area.as_ref()?;
        let curve = self.lines.get(area.curve)?.current()?;
        Some(area.ends().map(|end| curve.path().at(end)))
    }

    /// Where an edge of the area gets when it is dragged to a place on the screen, as a number.
    pub fn edge_near(&self, place: [f64; 2]) -> Option<String> {
        let area = self.area.as_ref()?;
        let line = self.lines.get(area.curve)?;
        if !line.has_range() {
            let x = self.view.point(place)[0];
            return Some(number_text(round_to(x, self.view.scale[0])));
        }
        let (_, t, step) = self.nearest(line, place)?;
        Some(number_text(self.within(area.curve, round_to(t, step))))
    }

    /// How far a curve is from a place on the screen, the parameter there, and how much that
    /// changes for each point on the screen.
    fn nearest(&self, line: &GraphLine, place: [f64; 2]) -> Option<(f64, f64, f64)> {
        let mut best: Option<(f64, f64, f64)> = None;
        for pair in line.pieces.iter().flat_map(|piece| piece.windows(2)) {
            let [a, b] = [pair[0], pair[1]].map(|(_, point)| self.view.place(point));
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx * dx + dy * dy;
            let along = ((place[0] - a[0]) * dx + (place[1] - a[1]) * dy) / length;
            let along = if along.is_finite() {
                along.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (x, y) = (a[0] + along * dx, a[1] + along * dy);
            let distance = (x - place[0]).hypot(y - place[1]);
            if best.is_none_or(|best| distance < best.0) {
                let size = pair[1].0 - pair[0].0;
                let step = size / length.sqrt().max(1.0);
                best = Some((distance, pair[0].0 + along * size, step));
            }
        }
        best
    }

    /// The place on a curve nearest to a place on the screen, or a special point close by.
    pub fn near(&self, place: [f64; 2]) -> Option<Place> {
        let far = |other: [f64; 2]| (other[0] - place[0]).hypot(other[1] - place[1]);
        let specials = self.specials().and_then(Result::ok).unwrap_or_default();
        let special = specials
            .iter()
            .map(|special| {
                let point = [special.point[0].value, special.point[1].value];
                (far(self.view.place(point)), special)
            })
            .filter(|(distance, _)| *distance <= NEAR[0])
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, special)) = special {
            return Some(Place {
                curve: special.curve,
                t: special.t,
            });
        }
        let lines = self.lines.iter().enumerate();
        let shown = lines.filter(|(_, line)| line.is_shown && line.current().is_some());
        let best = shown
            .filter_map(|(index, line)| {
                let (distance, t, step) = self.nearest(line, place)?;
                (distance <= NEAR[1]).then_some((distance, index, t, step))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        best.map(|(_, curve, t, step)| {
            let step = if self.lines[curve].has_range() {
                step
            } else {
                self.view.scale[0]
            };
            Place {
                curve,
                t: self.within(curve, round_to(t, step)),
            }
        })
    }

    /// Keeps a parameter inside the range of its curve.
    fn within(&self, curve: usize, t: f64) -> f64 {
        let line = &self.lines[curve];
        if line.has_range() {
            let (from, to) = line.limits;
            t.clamp(from.min(to), from.max(to))
        } else {
            t
        }
    }

    /// The curves that are shown and finished.
    fn curves(&self) -> Curves {
        let lines = self.lines.iter();
        lines
            .map(|line| {
                let curve = line.current().filter(|_| line.is_shown)?;
                Some((curve.clone(), line.limits))
            })
            .collect()
    }

    fn next(&mut self) -> u64 {
        self.newest += 1;
        self.newest
    }

    /// Whether anything is still being worked out.
    pub fn is_working(&self) -> bool {
        let is_searching = (self.searching.as_ref()).is_none_or(|searching| !searching.is_done);
        let is_measuring = (self.measuring.as_ref()).is_some_and(|known| known.result.is_none());
        self.needs_draw
            || self.drawing.0 != self.drawing.1
            || is_searching
            || is_measuring
            || self.needs_everything
            || self.everything.is_some()
            || self.pointing.is_some()
    }

    /// Which line is chosen, wherever it moves.
    pub(super) fn chosen_id(&self) -> u64 {
        self.lines[self.chosen].id
    }

    pub(super) fn line(&self) -> &Line {
        &self.lines[self.chosen].line
    }

    pub(super) fn edit(&mut self, edit: &Edit) {
        // The cursor stays where it is used.
        self.entered = None;
        let line = &mut self.lines[self.chosen];
        let before = line.text().to_string();
        line.line.edit(edit);
        if line.text() == before {
            return;
        }
        (line.is_entered, line.note) = (false, None);
        if line.is_empty() {
            (line.read, line.curve) = (None, None);
            line.pieces.clear();
        }
        self.needs_draw = true;
        self.forget_everything();
        self.tidy();
    }

    pub(super) fn enter(&mut self) {
        self.lines[self.chosen].is_entered = true;
        self.entered = Some(self.chosen_id());
        self.go_to_mistake();
    }

    /// Moves the cursor to the mistake after Enter, once it is known.
    fn go_to_mistake(&mut self) {
        if self.entered != Some(self.chosen_id()) {
            self.entered = None;
        } else if let Some(mistake) = self.mistake(self.chosen).cloned() {
            self.entered = None;
            self.lines[self.chosen].line.go_to(&mistake);
        }
    }

    /// Why a line has no curve. The chosen line says so only after Enter.
    pub fn mistake(&self, index: usize) -> Option<&Mistake> {
        let line = self.lines.get(index)?;
        let is_told = line.is_entered || index != self.chosen;
        let read = line.read.as_ref();
        let read = read.filter(|(text, _)| is_told && text == line.text());
        line.note
            .as_ref()
            .or(read.and_then(|(_, curve)| curve.as_ref().err()))
    }

    fn insert(&mut self, index: usize, text: &str) {
        if self.lines.len() >= CURVES {
            return;
        }
        let is_free = |color: &usize| self.lines.iter().all(|line| line.color != *color);
        let color = (0..CURVES).find(is_free).unwrap_or(0);
        let id = self.next();
        self.lines.insert(index, GraphLine::new(id, text, color));
        if let Some(area) = &mut self.area {
            for at in std::iter::once(&mut area.curve).chain(&mut area.against) {
                *at += usize::from(*at >= index);
            }
        }
        if let Some((asked, ..)) = &mut self.asked {
            asked.place.curve += usize::from(asked.place.curve >= index);
        }
        self.choose(index);
        self.needs_draw = true;
    }

    fn choose(&mut self, index: usize) {
        if index < self.lines.len() {
            self.chosen = index;
            self.lines[index].is_entered = false;
        }
    }

    fn remove(&mut self, index: usize) {
        if index >= self.lines.len() {
            return;
        }
        self.lines.remove(index);
        if self.lines.is_empty() {
            let id = self.next();
            self.lines.push(GraphLine::new(id, "", 0));
        }
        let chosen = if self.chosen > index {
            self.chosen - 1
        } else {
            self.chosen
        };
        self.chosen = chosen.min(self.lines.len() - 1);
        let moved = |at: usize| (at != index).then(|| at - usize::from(at > index));
        if let Some(area) = &mut self.area {
            area.against = area.against.and_then(moved);
            match moved(area.curve) {
                Some(curve) => area.curve = curve,
                None => self.area = None,
            }
        }
        if let Some((asked, ..)) = &mut self.asked {
            match moved(asked.place.curve) {
                Some(curve) => asked.place.curve = curve,
                None => self.asked = None,
            }
        }
        self.needs_draw = true;
        self.forget_everything();
    }

    fn add_derivative(&mut self, index: usize) {
        let Some(line) = self.lines.get_mut(index) else {
            return;
        };
        let Some(curve) = line.current().cloned() else {
            return;
        };
        match curve.derivative(&Limits::DEFAULT) {
            Ok(formula) => self.insert(index + 1, &as_typed(&formula)),
            Err(error) => {
                line.note = Some(Mistake {
                    message: explain(error.kind()),
                    span: None,
                });
            }
        }
    }

    pub(super) fn act(&mut self, action: GraphAction) {
        self.change(action);
        self.tidy();
    }

    /// Lets go of what is no longer there.
    fn tidy(&mut self) {
        if self.asked.is_some() && self.asked().is_none() {
            self.asked = None;
        }
        // Or else the next point would be pinned without a click.
        self.is_pinned &= self.asked.is_some() || self.pointing.is_some();

        let Some(area) = &self.area else { return };
        let line = self.lines.get(area.curve);
        let is_other = |line: &GraphLine| line.current().is_some() && !line.is_function();
        let other = area.against.and_then(|other| self.lines.get(other));
        let is_gone = other.is_none_or(|other| other.is_empty() || is_other(other));
        if (is_gone || line.is_some_and(is_other))
            && let Some(area) = &mut self.area
        {
            area.against = None;
        }
    }

    /// Showing everything must not undo what was done since.
    fn forget_everything(&mut self) {
        (self.needs_everything, self.everything) = (false, None);
    }

    fn change(&mut self, action: GraphAction) {
        match action {
            GraphAction::Add => self.insert(self.lines.len(), ""),
            GraphAction::Remove(index) => self.remove(index),
            GraphAction::Choose(index) => self.choose(index),
            GraphAction::Show(index, is_shown) => {
                if let Some(line) = self.lines.get_mut(index) {
                    line.is_shown = is_shown;
                }
                self.forget_everything();
            }
            GraphAction::Range(index, range) => {
                let ends = range.each_ref().map(|text| read_value(text));
                if let ([Some(from), Some(to)], Some(line)) = (ends, self.lines.get_mut(index)) {
                    line.limits = (from.1, to.1);
                    line.range = range;
                    self.needs_draw = true;
                    self.forget_everything();
                }
            }
            GraphAction::Derivative(index) => self.add_derivative(index),
            GraphAction::Size(size) => self.resize(size),
            GraphAction::View(view) => {
                let view = Plane {
                    size: self.view.size,
                    ..view
                };
                if is_usable(&view) && view != self.view {
                    self.view = view;
                    self.needs_draw = true;
                    self.forget_everything();
                }
            }
            GraphAction::Everything => self.needs_everything = true,
            GraphAction::Ask(_)
                if self.is_pinned() || self.is_pinned && self.pointing.is_some() => {}
            GraphAction::Ask(None) => (self.asked, self.pointing) = (None, None),
            GraphAction::Ask(Some(place)) => self.ask(place, false),
            GraphAction::Pin(is_pinned) => {
                self.is_pinned = is_pinned;
                if !is_pinned {
                    (self.asked, self.pointing) = (None, None);
                }
            }
            GraphAction::Step(by) => self.step(by),
            GraphAction::Jump(by) => self.jump(by),
            GraphAction::Other(by) => self.other(by),
            GraphAction::Area(true) => self.start_area(),
            GraphAction::Area(false) => self.area = None,
            GraphAction::Edge(index, text) => {
                if let Some(area) = &mut self.area
                    && let Some(edge) = area.edges.get_mut(index)
                    && let Some((expr, value)) = read_value(&text)
                {
                    *edge = (text, expr, value);
                }
            }
            GraphAction::Against(other) => {
                let is_function =
                    |index: usize| (self.lines.get(index)).is_some_and(GraphLine::is_function);
                if let Some(area) = &mut self.area
                    && other.is_none_or(|other| {
                        other != area.curve && is_function(other) && is_function(area.curve)
                    })
                {
                    area.against = other;
                }
            }
        }
    }

    fn resize(&mut self, size: [f64; 2]) {
        if size == self.view.size || !size.iter().all(|part| (1.0..1e5).contains(part)) {
            return;
        }
        // The same values of x stay in view.
        let factor = self.view.size[0] / size[0];
        let view = Plane {
            scale: self.view.scale.map(|scale| scale * factor),
            size,
            ..self.view
        };
        if is_usable(&view) {
            self.view = view;
            self.needs_draw = true;
            // It has to fit the new size.
            self.needs_everything |= self.everything.take().is_some();
        }
    }

    fn ask(&mut self, place: Place, is_followed: bool) {
        let Some(line) = self.lines.get(place.curve).filter(|line| line.is_shown) else {
            return;
        };
        let Some(curve) = line.current().cloned() else {
            return;
        };
        let id = line.id;
        self.cursor = Some((id, place.t));
        let specials = self.specials().and_then(Result::ok).unwrap_or_default();
        let special = specials.iter().find(|special| {
            let distance = (special.t - place.t).abs();
            special.curve == place.curve && distance <= 1e-12 * place.t.abs().max(1.0)
        });
        if let Some(special) = special {
            let asked = Asked {
                place,
                point: special.point.clone(),
                slope: special.slope.clone(),
                special: Some(special.found.clone()),
            };
            self.asked = Some((asked, id, curve));
            self.pointing = None;
            if is_followed {
                self.follow();
            }
            return;
        }
        let id = self.next();
        self.is_pointing = false;
        self.pointing = Some(Pointing {
            id,
            line: line_id(&self.lines, place.curve),
            curve,
            t: place.t,
            is_followed,
        });
    }

    /// Where the keys go on from on the chosen curve. Whether that is a new start is told too.
    fn start(&self) -> Option<(f64, bool)> {
        let line = &self.lines[self.chosen];
        line.current().filter(|_| line.is_shown)?;
        Some(match self.cursor {
            Some((id, t)) if id == line.id => (t, false),
            _ if line.has_range() => (line.limits.0, true),
            _ => (round_to(self.view.center[0], self.view.scale[0]), true),
        })
    }

    fn step(&mut self, by: i32) {
        let Some((t, is_new)) = self.start() else {
            return;
        };
        self.is_pinned = false;
        let line = &self.lines[self.chosen];
        let size = if line.has_range() {
            (line.limits.1 - line.limits.0).abs() / 200.0
        } else {
            2.0 * self.view.scale[0]
        };
        let size = 10f64.powf(size.log10().round());
        let by = if is_new { 0.0 } else { f64::from(by) };
        let t = self.within(self.chosen, round_to(t + by * size, size / 10.0));
        let curve = self.chosen;
        self.ask(Place { curve, t }, true);
    }

    fn jump(&mut self, by: i32) {
        let Some((t, _)) = self.start() else { return };
        let specials = self.specials().and_then(Result::ok).unwrap_or_default();
        let room = 1e-9 * t.abs().max(1.0);
        let next = specials
            .iter()
            .filter(|special| {
                let ahead = (special.t - t) * f64::from(by);
                special.curve == self.chosen && ahead > room
            })
            .map(|special| special.t)
            .min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()));
        if let Some(t) = next {
            self.is_pinned = false;
            let curve = self.chosen;
            self.ask(Place { curve, t }, true);
        }
    }

    fn other(&mut self, by: i32) {
        let count = self.lines.len();
        let x = self.asked().map(|asked| asked.point[0].value);
        for distance in 1..count {
            let away = distance as i32 * by;
            let index = (self.chosen as i32 + away).rem_euclid(count as i32) as usize;
            let line = &self.lines[index];
            if line.is_shown && line.current().is_some() {
                self.choose(index);
                // Functions go on at the same x.
                if let Some(x) = x.filter(|_| !self.lines[index].has_range()) {
                    self.cursor = Some((self.lines[index].id, round_to(x, self.view.scale[0])));
                }
                self.step(0);
                return;
            }
        }
    }

    /// Moves the view so that the point can be seen.
    fn follow(&mut self) {
        let Some((asked, ..)) = &self.asked else {
            return;
        };
        let place = (self.view).place([asked.point[0].value, asked.point[1].value]);
        let mut by = [0.0; 2];
        for axis in 0..2 {
            let size = self.view.size[axis];
            if !(0.0..=size).contains(&place[axis]) {
                by[axis] = place[axis].clamp(0.1 * size, 0.9 * size) - place[axis];
            }
        }
        if by != [0.0; 2] {
            let mut view = self.view;
            view.shift(by);
            self.forget_everything();
            if is_usable(&view) {
                self.view = view;
                self.needs_draw = true;
            }
        }
    }

    fn start_area(&mut self) {
        let line = &self.lines[self.chosen];
        if line.current().is_none() || self.area.is_some() {
            return;
        }
        let edges = if line.has_range() {
            line.range.clone()
        } else {
            let (left, right) = self.view.across();
            let step = (right - left) / 10.0;
            [0.3, 0.7].map(|part| number_text(round_to(left + part * (right - left), step)))
        };
        let [Some(from), Some(to)] = edges.each_ref().map(|text| read_value(text)) else {
            return;
        };
        let [first, second] = edges;
        self.area = Some(Area {
            curve: self.chosen,
            against: None,
            edges: [(first, from.0, from.1), (second, to.0, to.1)],
        });
    }

    /// The curves of the area, if they are there now.
    fn measured_curves(&self) -> Option<(Arc<Curve>, Option<Arc<Curve>>)> {
        let area = self.area.as_ref()?;
        let curve = self.lines.get(area.curve)?.current()?.clone();
        let against = match area.against {
            Some(index) => {
                let other = self.lines.get(index)?.current()?;
                if curve.kind() != Kind::Function || other.kind() != Kind::Function {
                    return None;
                }
                Some(other.clone())
            }
            None => None,
        };
        Some((curve, against))
    }

    fn is_measuring(&self, measuring: &Measuring) -> bool {
        let Some((curve, against)) = self.measured_curves() else {
            return false;
        };
        let same_other = match (&against, &measuring.curves.1) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let edges = self.area.as_ref().map(Area::edges);
        same_other
            && Arc::ptr_eq(&curve, &measuring.curves.0)
            && edges.is_some_and(|edges| {
                edges[0] == measuring.edges[0] && edges[1] == measuring.edges[1]
            })
    }

    /// What has to be worked out since the last time.
    pub(super) fn jobs(&mut self) -> Vec<GraphJob> {
        let mut jobs = Vec::new();
        if self.needs_draw {
            self.needs_draw = false;
            jobs.push(self.draw());
        }
        if self.drawing.0 == self.drawing.1 {
            // The curves are up to date.
            let curves = self.curves();
            let is_known = self.searching.as_ref().is_some_and(|searching| {
                searching.view == self.view && same_curves(&searching.curves, &curves)
            });
            if !is_known {
                let id = self.next();
                let task = Task::Search(search(&curves, self.view));
                // Those of another view are still right.
                let result = (self.searching.take())
                    .filter(|old| same_curves(&old.curves, &curves))
                    .and_then(|old| old.result);
                self.searching = Some(Searching {
                    id,
                    curves: curves.clone(),
                    view: self.view,
                    result,
                    is_done: false,
                });
                jobs.push(GraphJob { id, task });
            }
            if self.needs_everything {
                self.needs_everything = false;
                let id = self.next();
                self.everything = Some(id);
                let task = Task::Everything {
                    curves,
                    size: self.view.size,
                    search: None,
                };
                jobs.push(GraphJob { id, task });
            }
        }
        let is_measured = (self.measuring.as_ref()).is_some_and(|known| self.is_measuring(known));
        if !is_measured && let (Some(curves), Some(area)) = (self.measured_curves(), &self.area) {
            let edges = area.edges.each_ref().map(|edge| edge.1.clone());
            let names = area.edges.each_ref().map(|edge| edge.0.clone());
            let other = curves.1.as_ref().map(|other| (**other).clone());
            let measure = Measure::new((*curves.0).clone(), other, edges);
            let id = self.next();
            let task = Task::Measure(Box::new(measure));
            let last = self.last_measured().cloned();
            self.measuring = Some(Measuring {
                id,
                curves,
                edges: names,
                result: None,
                last,
            });
            jobs.push(GraphJob { id, task });
        }
        if let Some(pointing) = &self.pointing
            && !self.is_pointing
        {
            self.is_pointing = true;
            let (curve, t) = (pointing.curve.clone(), pointing.t);
            let id = pointing.id;
            jobs.push(GraphJob {
                id,
                task: Task::Point { curve, t },
            });
        }
        jobs
    }

    fn draw(&mut self) -> GraphJob {
        let id = self.next();
        self.drawing.0 = id;
        let lines = self.lines.iter().filter(|line| !line.is_empty());
        let lines = lines.map(|line| {
            let read = line.read.as_ref().filter(|(text, _)| text == line.text());
            DrawLine {
                id: line.id,
                text: line.text().into(),
                range: line.limits,
                curve: read.map(|(_, curve)| curve.clone()),
                pieces: Vec::new(),
            }
        });
        let task = Task::Draw(Draw {
            view: self.view,
            lines: lines.collect(),
            now: 0,
            trace: None,
        });
        GraphJob { id, task }
    }

    /// Takes what came of a job, as far as it still fits.
    pub(super) fn finish(&mut self, outcome: GraphOutcome) {
        self.take(outcome);
        self.go_to_mistake();
        self.tidy();
    }

    fn take(&mut self, outcome: GraphOutcome) {
        let id = outcome.id;
        match outcome.result {
            GraphResult::Drawn(lines) => {
                self.drawing.1 = self.drawing.1.max(id);
                for drawn in lines {
                    let line = self.lines.iter_mut().find(|line| {
                        let is_same = line.id == drawn.id && line.text() == drawn.text;
                        is_same && line.limits == drawn.range && line.drawn < id
                    });
                    if let (Some(line), Some(curve)) = (line, drawn.curve) {
                        line.take(id, curve, drawn.pieces);
                    }
                }
            }
            GraphResult::Specials(found) => {
                if let Some(searching) = &mut self.searching
                    && searching.id == id
                {
                    searching.result = Some(found);
                    searching.is_done = true;
                }
            }
            GraphResult::Point(found) => {
                let Some(pointing) = self.pointing.take_if(|pointing| pointing.id == id) else {
                    return;
                };
                let index = self.lines.iter().position(|line| line.id == pointing.line);
                self.asked = index.zip(found).map(|(curve, (point, slope))| {
                    let asked = Asked {
                        place: Place {
                            curve,
                            t: pointing.t,
                        },
                        point,
                        slope,
                        special: None,
                    };
                    (asked, pointing.line, pointing.curve)
                });
                if pointing.is_followed {
                    self.follow();
                }
            }
            GraphResult::Everything(view) if Some(id) == self.everything => {
                self.everything = None;
                let view = view.unwrap_or(first_view(self.view.size));
                self.act(GraphAction::View(view));
            }
            GraphResult::Everything(_) => {}
            GraphResult::Measured(found) => {
                if let Some(measuring) = &mut self.measuring
                    && measuring.id == id
                {
                    measuring.last = Some(found.clone());
                    measuring.result = Some(found);
                }
            }
        }
    }

    /// What is saved of each line: the text, the color, whether it is shown, and the range.
    pub(super) fn saved_lines(&self) -> impl Iterator<Item = (&str, usize, bool, &[String; 2])> {
        let lines = self.lines.iter();
        lines.map(|line| (line.text(), line.color, line.is_shown, &line.range))
    }

    /// Adds a line from a file.
    pub(super) fn restore(&mut self, text: &str, color: usize, is_shown: bool, range: [String; 2]) {
        if self.lines.len() == 1 && self.lines[0].is_empty() && self.newest == 0 {
            self.lines.clear();
        }
        if self.lines.len() >= CURVES {
            return;
        }
        let id = self.next();
        let mut line = GraphLine::new(id, text, color % CURVES);
        line.is_shown = is_shown;
        self.lines.push(line);
        self.act(GraphAction::Range(self.lines.len() - 1, range));
    }

    /// Finishes reading a file.
    pub(super) fn restore_rest(
        &mut self,
        chosen: usize,
        view: Option<Plane>,
        area: Option<(usize, Option<usize>, [String; 2])>,
    ) {
        self.choose(chosen);
        if let Some(view) = view.filter(is_usable) {
            self.view = view;
        }
        let Some((curve, against, edges)) = area else {
            return;
        };
        let values = edges.each_ref().map(|text| read_value(text));
        if let [Some(from), Some(to)] = values
            && curve < self.lines.len()
        {
            let [first, second] = edges;
            self.area = Some(Area {
                curve,
                against: against.filter(|other| *other < self.lines.len() && *other != curve),
                edges: [(first, from.0, from.1), (second, to.0, to.1)],
            });
        }
    }
}

impl GraphLine {
    fn take(&mut self, id: u64, curve: Result<Arc<Curve>, Mistake>, pieces: Pieces) {
        self.drawn = id;
        let curve = match (curve, self.current()) {
            // Two jobs can have read the same text. The first one counts.
            (Ok(_), Some(known)) => Ok(known.clone()),
            (Ok(curve), None) => Ok(curve),
            (Err(mistake), _) => Err(mistake),
        };
        if let Ok(curve) = &curve {
            self.curve = Some(curve.clone());
            self.pieces = pieces;
        }
        self.read = Some((self.text().into(), curve));
    }
}

fn line_id(lines: &[GraphLine], index: usize) -> u64 {
    lines.get(index).map_or(u64::MAX, |line| line.id)
}

fn same_curves(a: &Curves, b: &Curves) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|pair| match pair {
            (Some((a, x)), Some((b, y))) => {
                Arc::ptr_eq(a, b) && (x == y || a.kind() == Kind::Function)
            }
            (None, None) => true,
            _ => false,
        })
}

/// Whether numbers and sizes make sense.
fn is_usable(view: &Plane) -> bool {
    let all = |parts: [f64; 2], least: f64, most: f64| {
        parts.iter().all(|part| *part >= least && *part <= most)
    };
    all(view.center, -1e13, 1e13) && all(view.scale, 1e-18, 1e13) && all(view.size, 1.0, 1e5)
}

/// Rounds to as many places as steps of this size need.
fn round_to(value: f64, step: f64) -> f64 {
    if !(step > 0.0 && step.is_finite() && value.is_finite()) {
        return value;
    }
    let places = -step.log10().floor();
    if places > 0.0 {
        let text = format!("{value:.*}", places.min(300.0) as usize);
        // No negative zero.
        text.parse::<f64>().unwrap_or(value) + 0.0
    } else {
        let unit = 10f64.powf(-places);
        (value / unit).round() * unit + 0.0
    }
}

/// Reads a number such as `2π`, for a field of the graph.
pub fn read_number(text: &str) -> Option<f64> {
    read_value(text).map(|(_, value)| value)
}

/// A number as it can be typed.
pub(super) fn number_text(value: f64) -> String {
    format!("{value}")
}

/// Writes a formula of the library with the signs that keys type.
fn as_typed(formula: &str) -> String {
    let formula = formula.replace("sqrt(", "√(").replace('*', "×");
    let mut typed = String::new();
    let mut rest = formula.as_str();
    while let Some(at) = rest.find("pi") {
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let joins = rest[..at].ends_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || rest[at + 2..].starts_with(is_part);
        typed += &rest[..at];
        typed += if joins { "pi" } else { "π" };
        rest = &rest[at + 2..];
    }
    typed + rest
}
