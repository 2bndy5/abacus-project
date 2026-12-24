//! The work behind the graph, in steps that can run outside the drawing thread.

use super::{Mistake, answer::explain, worker::Work};
use abacus_cas::{Expr, Limits};
use abacus_plot::{
    Curve, Found, Kind, Measure, Measured, Number, Plane, Search, Slope, Special, TooMany, Trace,
};
use std::sync::Arc;

/// The parts of a curve with their parameters.
pub type Pieces = Vec<Vec<(f64, [f64; 2])>>;

/// The curves of all lines, for those that take part.
pub(super) type Curves = Vec<Option<(Arc<Curve>, (f64, f64))>>;

/// Something to work out for the graph. Those of different kinds do not wait for each other.
pub struct GraphJob {
    pub(super) id: u64,
    pub(super) task: Task,
}

pub(super) enum Task {
    Draw(Draw),
    Search(Search),
    Point {
        curve: Arc<Curve>,
        t: f64,
    },
    Everything {
        curves: Curves,
        size: [f64; 2],
        /// How far to look, and the search for it.
        search: Option<(f64, Search)>,
    },
    Measure(Box<Measure>),
}

/// Reading lines and choosing their points.
pub(super) struct Draw {
    pub view: Plane,
    pub lines: Vec<DrawLine>,
    /// The line that is worked on, and what it is up to.
    pub now: usize,
    pub trace: Option<Trace<2>>,
}

pub(super) struct DrawLine {
    /// Which line it is.
    pub id: u64,
    pub text: String,
    pub range: (f64, f64),
    /// What was read before, if the text is the same.
    pub curve: Option<Result<Arc<Curve>, Mistake>>,
    pub pieces: Pieces,
}

/// What came of a [`GraphJob`].
pub struct GraphOutcome {
    pub(super) id: u64,
    pub(super) result: GraphResult,
}

pub(super) enum GraphResult {
    Drawn(Vec<DrawLine>),
    Specials(Result<Vec<Special>, TooMany>),
    Point(Option<([Number; 2], Slope)>),
    /// What to show, if there is anything.
    Everything(Option<Plane>),
    Measured(Measured),
}

impl GraphJob {
    /// How many kinds there are.
    pub const KINDS: usize = 5;

    /// Which kind this is. A newer job replaces an older one of its kind.
    pub fn kind(&self) -> usize {
        match self.task {
            Task::Draw(_) => 0,
            Task::Point { .. } => 1,
            Task::Search(_) => 2,
            Task::Measure(_) => 3,
            Task::Everything { .. } => 4,
        }
    }

    /// Works for about as long as so many evaluations take. Returns the outcome at the end.
    pub fn work(&mut self, evaluations: usize) -> Option<GraphOutcome> {
        let result = match &mut self.task {
            Task::Draw(draw) => GraphResult::Drawn(draw.work(evaluations)?),
            Task::Search(search) => {
                if !search.work(evaluations) {
                    return None;
                }
                GraphResult::Specials(search.specials().map(<[_]>::to_vec))
            }
            Task::Point { curve, t } => {
                GraphResult::Point(curve.point(*t).map(|point| (point, curve.slope(*t))))
            }
            Task::Everything {
                curves,
                size,
                search,
            } => {
                let (reach, running) =
                    search.get_or_insert_with(|| (FAR, wide_search(curves, *size, FAR)));
                if !running.work(evaluations) {
                    return None;
                }
                match running.specials() {
                    Err(_) if *reach == FAR => {
                        *search = Some((NEAR, wide_search(curves, *size, NEAR)));
                        return None;
                    }
                    found => {
                        let found = found.unwrap_or_default();
                        GraphResult::Everything(everything(curves, *size, found))
                    }
                }
            }
            Task::Measure(measure) => {
                if !measure.work(evaluations) {
                    return None;
                }
                GraphResult::Measured(measure.result().clone())
            }
        };
        Some(GraphOutcome {
            id: self.id,
            result,
        })
    }
}

impl Work for GraphJob {
    type Outcome = GraphOutcome;

    fn work(&mut self) -> Option<GraphOutcome> {
        // A few milliseconds at most, so that a browser stays usable.
        Self::work(self, 5000)
    }

    fn is_optional(&self) -> bool {
        // While the view moves, there is always a newer one. Something must be drawn then too.
        !matches!(self.task, Task::Draw(_))
    }

    fn failed(&mut self) -> Option<GraphOutcome> {
        let result = match &mut self.task {
            Task::Draw(draw) => {
                for line in &mut draw.lines {
                    line.pieces.clear();
                    line.curve.get_or_insert_with(|| {
                        Err(Mistake {
                            message: super::worker::FAULT.into(),
                            span: None,
                        })
                    });
                }
                GraphResult::Drawn(std::mem::take(&mut draw.lines))
            }
            _ => return None,
        };
        Some(GraphOutcome {
            id: self.id,
            result,
        })
    }
}

impl Draw {
    fn work(&mut self, evaluations: usize) -> Option<Vec<DrawLine>> {
        // The web version works between two frames.
        let limits = if cfg!(target_arch = "wasm32") {
            Limits::SMALL
        } else {
            Limits::DEFAULT
        };
        let Some(line) = self.lines.get_mut(self.now) else {
            return Some(std::mem::take(&mut self.lines));
        };
        let curve = line
            .curve
            .get_or_insert_with(|| read_curve(&line.text, &limits));
        if let Ok(curve) = curve {
            let trace = self.trace.get_or_insert_with(|| {
                let range = match curve.kind() {
                    Kind::Function => self.view.across(),
                    _ => line.range,
                };
                Trace::new(curve.path().clone(), range)
            });
            if !trace.work(&self.view, evaluations) {
                return None;
            }
            line.pieces = trace.lines().to_vec();
        }
        self.trace = None;
        self.now += 1;
        if self.now < self.lines.len() {
            return None;
        }
        Some(std::mem::take(&mut self.lines))
    }
}

/// Reads a line. Mistakes are worded as in the other modes.
fn read_curve(text: &str, limits: &Limits) -> Result<Arc<Curve>, Mistake> {
    let curve = Curve::read(text, limits).map_err(|mistake| Mistake {
        message: match &mistake.kind {
            Some(kind) => explain(kind),
            None => mistake.message.replace('`', ""),
        },
        span: mistake.span,
    });
    curve.map(Arc::new)
}

/// How far from the origin zeros and peaks are looked for, and how far if that gives too many.
const FAR: f64 = 100.0;
const NEAR: f64 = 10.0;
/// How high they can be.
const HIGH: f64 = 1e4;

pub(super) fn search(curves: &Curves, view: Plane) -> Search {
    let curves = curves.iter().map(|curve| {
        let (curve, range) = curve.as_ref()?;
        Some(((**curve).clone(), *range))
    });
    Search::new(curves.collect(), view)
}

fn wide_search(curves: &Curves, size: [f64; 2], reach: f64) -> Search {
    let view = Plane {
        center: [0.0; 2],
        scale: [2.0 * reach / size[0], 2.0 * HIGH / size[1]],
        size,
    };
    search(curves, view)
}

/// The view that a new graph has.
pub(super) fn first_view(size: [f64; 2]) -> Plane {
    Plane {
        center: [0.0; 2],
        scale: [2.0 * NEAR / size[0]; 2],
        size,
    }
}

/// A view of all points that matter, and the whole of curves that are not functions.
fn everything(curves: &Curves, size: [f64; 2], specials: &[Special]) -> Option<Plane> {
    let mut points: Vec<_> = specials
        .iter()
        .filter(|special| special.found.iter().any(|found| *found != Found::MeetsY))
        .map(|special| [special.point[0].value, special.point[1].value])
        .collect();
    for (curve, range) in curves.iter().flatten() {
        if curve.kind() != Kind::Function {
            let step = (range.1 - range.0) / 1000.0;
            let all = (0..=1000).map(|i| curve.path().at(range.0 + step * f64::from(i)));
            points.extend(all.filter(|point| point.iter().all(|part| part.abs() < 1000.0)));
        }
    }
    let mut low = *points.first()?;
    let mut high = low;
    for point in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    let center = [0, 1].map(|axis| f64::midpoint(low[axis], high[axis]));
    let mut scale = [0, 1].map(|axis| 1.5 * (high[axis] - low[axis]) / size[axis]);
    let most = scale[0].max(scale[1]);
    let least = scale[0].min(scale[1]);
    if most < 1e-9 {
        scale = first_view(size).scale;
    } else if least * 10.0 > most || least == 0.0 {
        // Circles stay round, unless too little could be seen.
        scale = [most; 2];
    }
    Some(Plane {
        center,
        scale,
        size,
    })
}

/// Reads a number such as `2π`, with limits that keep it quick.
pub(super) fn read_value(text: &str) -> Option<(Expr, f64)> {
    let limits = Limits::SMALL;
    let typed = abacus_cas::parse(text, &limits).ok()?;
    let settings = abacus_cas::Settings {
        limits: limits.clone(),
        ..abacus_cas::Settings::default()
    };
    let expr = typed.tidy(&settings).ok()?;
    let value = expr.approx(17, &[], &limits).ok()?.to_f64();
    value.is_finite().then_some((expr, value))
}
