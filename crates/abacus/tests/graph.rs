//! The graph, without a window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::{
    Action, Edit, Entry, Found, Graph, GraphAction, GraphJob, GraphOutcome, Mode, Place, Session,
    Slope, Theme, Worker,
};
use abacus_cas::AngleUnit;
use proptest::prelude::*;
use std::f64::consts::PI;

/// A session whose graph is always worked out.
struct Keys(Session);

fn outcome(mut job: GraphJob) -> GraphOutcome {
    loop {
        if let Some(outcome) = job.work(1000) {
            return outcome;
        }
    }
}

impl Keys {
    fn new(lines: &[&str]) -> Self {
        let mut keys = Self(Session::default());
        keys.0.act(Action::Mode(Mode::Graphing));
        keys.act(GraphAction::Size([320.0, 320.0]));
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                keys.act(GraphAction::Add);
            }
            keys.type_text(line);
        }
        keys
    }

    fn settle(&mut self) {
        loop {
            let jobs = self.0.graph_jobs();
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                self.0.finish_graph(outcome(job));
            }
        }
    }

    fn act(&mut self, action: GraphAction) {
        assert!(self.0.act(Action::Graph(action)).is_none());
        self.settle();
    }

    fn edit(&mut self, edit: Edit) {
        assert!(self.0.act(Action::Edit(edit)).is_none());
        self.settle();
    }

    fn type_text(&mut self, text: &str) {
        self.edit(Edit::Insert(text.into()));
    }

    fn graph(&self) -> &Graph {
        self.0.graph()
    }

    fn lines(&self) -> Vec<&str> {
        self.graph()
            .lines()
            .iter()
            .map(|line| line.text())
            .collect()
    }

    fn ask(&mut self, curve: usize, t: f64) {
        self.act(GraphAction::Ask(Some(Place { curve, t })));
    }

    /// The point and slope that was asked for, as text.
    fn asked(&self) -> Option<[String; 3]> {
        let asked = self.graph().asked()?;
        let slope = match &asked.slope {
            Slope::Value(number) => number.text.clone(),
            other => format!("{other:?}"),
        };
        Some([
            asked.point[0].text.clone(),
            asked.point[1].text.clone(),
            slope,
        ])
    }

    fn integral(&self) -> String {
        let measured = self.graph().measured().unwrap();
        measured.integral.clone().unwrap().unwrap().text
    }

    /// How high a curve is drawn at `x`.
    fn drawn(&self, line: usize, x: f64) -> Option<f64> {
        let pieces = self.graph().lines()[line].pieces();
        let points = pieces.iter().flatten().map(|(_, point)| point);
        let near = points.min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))?;
        ((near[0] - x).abs() < 0.1).then_some(near[1])
    }
}

#[test]
fn the_graph_has_its_own_lines() {
    let mut keys = Keys(Session::default());
    keys.type_text_elsewhere("1+2");
    keys.0.act(Action::Mode(Mode::Graphing));
    keys.act(GraphAction::Size([320.0, 320.0]));
    assert_eq!(keys.0.line().text(), "");
    keys.type_text("x^2");
    assert_eq!(keys.0.line().text(), "x^2");
    assert_eq!(keys.drawn(0, 2.0).map(f64::round), Some(4.0));
    assert!(keys.0.copy().is_none());
    assert!(!keys.0.is_working() && !keys.0.is_waiting());
    assert!(keys.0.act(Action::Equals).is_none());
    assert!(keys.0.history().is_empty() && keys.0.memory().is_empty());
    keys.0.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.0.line().text(), "1+2");
    assert!(keys.0.graph_jobs().is_empty());
    keys.0.act(Action::Mode(Mode::Graphing));
    assert_eq!(keys.0.line().text(), "x^2");
}

impl Keys {
    fn type_text_elsewhere(&mut self, text: &str) {
        let job = self.0.act(Action::Edit(Edit::Insert(text.into()))).unwrap();
        let outcome = abacus::session::calculate(&job);
        self.0.finish(outcome);
    }
}

#[test]
fn half_typed_lines_keep_their_last_curve() {
    for (whole, half) in [("x^2", "+"), ("(cos(t), sin(t))", "^"), ("r = 1", "+")] {
        let mut keys = Keys::new(&[whole]);
        let pieces = keys.graph().lines()[0].pieces().to_vec();
        assert!(!pieces.is_empty() && !keys.graph().lines()[0].is_old());
        keys.type_text(half);
        let line = &keys.graph().lines()[0];
        assert_eq!(line.pieces(), pieces, "{whole}{half}");
        assert!(line.is_old() && keys.graph().mistake(0).is_none());
        keys.0.act(Action::Equals);
        let mistake = keys.graph().mistake(0).unwrap();
        assert!(!mistake.message.is_empty() && mistake.span.is_some());
        // The cursor is at the mistake, which may be before the end.
        let end = keys.lines()[0].len();
        keys.edit(Edit::Select {
            anchor: end,
            cursor: end,
        });
        keys.edit(Edit::Backspace);
        assert!(!keys.graph().lines()[0].is_old());
        assert!(keys.graph().mistake(0).is_none());
    }
    let mut keys = Keys::new(&["x"]);
    keys.edit(Edit::Clear);
    keys.0.act(Action::Equals);
    let line = &keys.graph().lines()[0];
    assert!(line.pieces().is_empty() && keys.graph().mistake(0).is_none() && !line.is_old());
}

const START: Edit = Edit::Select {
    anchor: 0,
    cursor: 0,
};

#[test]
fn enter_moves_the_cursor_to_the_mistake() {
    let mut keys = Keys::new(&["x+f(2)+1"]);
    keys.edit(START);
    keys.0.act(Action::Equals);
    let end = keys.graph().mistake(0).unwrap().span.clone().unwrap().end;
    assert!(end > 0 && end < "x+f(2)+1".len());
    assert_eq!(keys.0.line().selection(), (end, end));
    // Once for each Enter.
    keys.edit(START);
    keys.act(GraphAction::Size([300.0, 300.0]));
    assert_eq!(keys.0.line().selection(), (0, 0));
}

#[test]
fn enter_waits_for_the_mistake() {
    let mut keys = Keys::new(&["x"]);
    // The curve is not read yet.
    keys.0.act(Action::Edit(Edit::Insert("+f(2)+1".into())));
    keys.0.act(Action::Edit(START));
    keys.0.act(Action::Equals);
    assert_eq!(keys.0.line().selection(), (0, 0));
    keys.settle();
    let end = keys.graph().mistake(0).unwrap().span.clone().unwrap().end;
    assert_eq!(keys.0.line().selection(), (end, end));
}

#[test]
fn a_late_mistake_leaves_other_curves_alone() {
    let mut keys = Keys::new(&["f(3)+x", "x"]);
    keys.0.act(Action::Edit(Edit::Insert("+f(2)+1".into())));
    keys.0.act(Action::Equals);
    keys.0.act(Action::Graph(GraphAction::Choose(0)));
    keys.0.act(Action::Edit(START));
    keys.settle();
    assert_eq!(keys.0.line().selection(), (0, 0));
}

#[test]
fn mistakes_show_once_another_line_is_chosen() {
    let mut keys = Keys::new(&["(cos(t),", "x"]);
    assert!(keys.graph().mistake(0).is_some());
    keys.act(GraphAction::Choose(0));
    assert!(keys.graph().mistake(0).is_none());
}

#[test]
fn lines_are_added_and_removed() {
    let mut keys = Keys::new(&["1", "2", "3"]);
    assert_eq!(
        (keys.lines(), keys.graph().chosen()),
        (vec!["1", "2", "3"], 2)
    );
    let color = |keys: &Keys, line: usize| keys.graph().lines()[line].color();
    assert_eq!([0, 1, 2].map(|line| color(&keys, line)), [0, 1, 2]);
    keys.act(GraphAction::Remove(1));
    assert_eq!((keys.lines(), keys.graph().chosen()), (vec!["1", "3"], 1));
    assert_eq!([0, 1].map(|line| color(&keys, line)), [0, 2]);
    // The free color comes back.
    keys.act(GraphAction::Add);
    assert_eq!(color(&keys, 2), 1);
    for _ in 0..20 {
        keys.act(GraphAction::Add);
    }
    assert_eq!(keys.lines().len(), 10);
    for _ in 0..20 {
        keys.act(GraphAction::Remove(0));
    }
    assert_eq!(keys.lines(), [""]);
}

#[test]
fn undo_does_not_cross_lines() {
    let mut keys = Keys::new(&["1", "2"]);
    let before = keys.0.renames();
    keys.act(GraphAction::Choose(0));
    assert_ne!(keys.0.renames(), before);
}

#[test]
fn hidden_curves_are_not_asked() {
    let mut keys = Keys::new(&["x^2", "x+2"]);
    let crossings = |keys: &Keys| {
        let specials = keys.graph().specials().unwrap().unwrap();
        let is_crossing = |found: &Found| matches!(found, Found::Crossing { .. });
        specials
            .iter()
            .filter(|s| s.found.iter().any(is_crossing))
            .count()
    };
    assert_eq!(crossings(&keys), 4);
    keys.act(GraphAction::Show(1, false));
    assert_eq!(crossings(&keys), 0);
    assert!(!keys.graph().lines()[1].is_shown());
}

#[test]
fn a_derivative_is_a_new_line() {
    let mut keys = Keys::new(&["x^2-2", "5"]);
    keys.act(GraphAction::Derivative(0));
    assert_eq!(
        (keys.lines(), keys.graph().chosen()),
        (vec!["x^2-2", "2x", "5"], 1)
    );
    assert_eq!(keys.drawn(1, 3.0).map(f64::round), Some(6.0));
    let mut keys = Keys::new(&["floor(x)"]);
    keys.act(GraphAction::Derivative(0));
    assert_eq!(keys.lines(), ["floor(x)"]);
    assert!(keys.graph().mistake(0).is_some());
    let mut keys = Keys::new(&["sin(π*x)"]);
    keys.act(GraphAction::Derivative(0));
    assert_eq!(keys.lines()[1], "π×cos(π×x)");
}

#[test]
fn ranges_take_exact_values() {
    let mut keys = Keys::new(&["r = θ"]);
    assert!(keys.graph().lines()[0].has_range());
    let end = |keys: &Keys| {
        keys.graph().lines()[0]
            .pieces()
            .last()
            .unwrap()
            .last()
            .unwrap()
            .0
    };
    assert_eq!(keys.graph().lines()[0].range(), &["0", "2π"]);
    assert!((end(&keys) - 2.0 * PI).abs() < 1e-9);
    let set = |keys: &mut Keys, to: &str| {
        keys.act(GraphAction::Range(0, ["0".into(), to.into()]));
    };
    set(&mut keys, "4π");
    assert!((end(&keys) - 4.0 * PI).abs() < 1e-9);
    for bad in ["x", "", "1÷0", "9^9^9"] {
        set(&mut keys, bad);
        assert_eq!(keys.graph().lines()[0].range(), &["0", "4π"], "{bad}");
    }
    assert!(!Keys::new(&["x"]).graph().lines()[0].has_range());
}

#[test]
fn the_first_view_fits_any_window() {
    let mut keys = Keys::new(&["x"]);
    let across = |keys: &Keys| keys.graph().view().across();
    assert_eq!(across(&keys), (-10.0, 10.0));
    keys.act(GraphAction::Size([640.0, 200.0]));
    assert_eq!(across(&keys), (-10.0, 10.0));
    let scale = keys.graph().view().scale;
    assert_eq!(scale[0], scale[1]);
    // More height shows more, and does not zoom.
    keys.act(GraphAction::Size([640.0, 400.0]));
    assert_eq!(keys.graph().view().scale, scale);
    keys.act(GraphAction::Size([0.0, f64::NAN]));
    assert_eq!(keys.graph().view().scale, scale);
}

#[test]
fn moving_the_view_draws_more() {
    let mut keys = Keys::new(&["x"]);
    assert!(keys.drawn(0, 25.0).is_none());
    let mut view = *keys.graph().view();
    view.shift([-320.0, 320.0]);
    keys.act(GraphAction::View(view));
    assert_eq!(keys.graph().view().across(), (10.0, 30.0));
    assert!(keys.drawn(0, 25.0).is_some());
}

#[test]
fn everything_is_brought_into_view() {
    let sees = |keys: &Keys, points: &[[f64; 2]]| {
        let view = keys.graph().view();
        let ((left, right), (low, high)) = (view.across(), view.up());
        points
            .iter()
            .all(|[x, y]| left < *x && *x < right && low < *y && *y < high)
    };
    let mut keys = Keys::new(&["(x-20)^2-2"]);
    keys.act(GraphAction::Everything);
    assert!(sees(&keys, &[[20.0, -2.0], [18.5, 0.0], [21.5, 0.0]]));
    assert!(!sees(&keys, &[[0.0, 0.0]]));
    let mut keys = Keys::new(&["sin(x)"]);
    keys.act(GraphAction::Everything);
    let (left, right) = keys.graph().view().across();
    assert!(left >= -150.0 && right <= 150.0 && sees(&keys, &[[0.0, 1.0]]));
    let mut keys = Keys::new(&["(30cos(t), 30sin(t))"]);
    keys.act(GraphAction::Everything);
    assert!(sees(&keys, &[[29.9, 0.0], [0.0, -29.9]]));
    // Nothing to see gives the first view.
    for text in ["", "e^x", "1/x"] {
        let mut keys = Keys::new(&[text]);
        let first = *keys.graph().view();
        let mut view = first;
        view.shift([1000.0, 50.0]);
        view.zoom([0.0, 0.0], [3.0, 1.0]);
        keys.act(GraphAction::View(view));
        keys.act(GraphAction::Everything);
        assert_eq!(*keys.graph().view(), first, "{text}");
    }
}

#[test]
fn a_place_has_a_point_and_a_slope() {
    let mut keys = Keys::new(&["x^2-2"]);
    keys.ask(0, 3.0);
    assert_eq!(keys.asked().unwrap(), ["3", "7", "6"]);
    assert!(keys.graph().asked().unwrap().special.is_none());
    // After the line changes, the answer is gone.
    keys.type_text("+1");
    assert!(keys.asked().is_none());
    keys.ask(0, 3.0);
    keys.act(GraphAction::Ask(None));
    assert!(keys.asked().is_none());
    keys.ask(7, 3.0);
    assert!(keys.asked().is_none());
}

#[test]
fn pointing_finds_curves_and_special_points() {
    let keys = Keys::new(&["x^2-2", "8"]);
    let graph = keys.graph();
    let place = |x: f64, y: f64| {
        let view = graph.view();
        [160.0 + x / view.scale[0], 160.0 - y / view.scale[1]]
    };
    let near = graph.near(place(1.5, 0.1)).unwrap();
    assert_eq!(near.curve, 0);
    assert!((near.t - 2.0f64.sqrt()).abs() < 1e-14);
    let on = graph.near(place(2.5, 4.5)).unwrap();
    assert!(on.curve == 0 && (on.t - 2.5).abs() < 0.2);
    // It is a short number.
    assert!(format!("{}", on.t).len() <= 5, "{}", on.t);
    assert_eq!(graph.near(place(6.0, 7.8)).unwrap().curve, 1);
    assert!(graph.near(place(-5.0, -5.0)).is_none());
}

#[test]
fn asking_near_a_special_point_gives_that() {
    let mut keys = Keys::new(&["x^2-2"]);
    keys.ask(0, 2.0f64.sqrt());
    assert_eq!(keys.asked().unwrap(), ["1.414213562…", "0", "2.828427125…"]);
    let special = keys.graph().asked().unwrap().special.clone();
    assert_eq!(special.unwrap(), [Found::Zero]);
}

#[test]
fn keys_move_along_the_curve() {
    let mut keys = Keys::new(&["x^2-2", "x"]);
    keys.act(GraphAction::Choose(0));
    let x = |keys: &Keys| keys.graph().asked().unwrap().point[0].value;
    keys.act(GraphAction::Step(1));
    let first = x(&keys);
    keys.act(GraphAction::Step(1));
    assert!(x(&keys) > first);
    keys.act(GraphAction::Step(-1));
    assert_eq!(x(&keys), first);
    keys.act(GraphAction::Jump(1));
    assert!((x(&keys) - 2.0f64.sqrt()).abs() < 1e-9);
    keys.act(GraphAction::Jump(1));
    assert_eq!(x(&keys), 2.0);
    keys.act(GraphAction::Jump(-1));
    keys.act(GraphAction::Jump(-1));
    assert_eq!(x(&keys), 0.0);
    keys.act(GraphAction::Other(1));
    assert_eq!(keys.graph().asked().unwrap().place.curve, 1);
    // The view follows.
    for _ in 0..200 {
        keys.act(GraphAction::Step(1));
    }
    let (_, right) = keys.graph().view().across();
    assert!(x(&keys) > 10.0 && right > x(&keys));
}

#[test]
fn a_pinned_point_stays() {
    let mut keys = Keys::new(&["x"]);
    keys.ask(0, 1.0);
    keys.act(GraphAction::Pin(true));
    assert!(keys.graph().is_pinned());
    keys.ask(0, 2.0);
    assert_eq!(keys.asked().unwrap()[0], "1");
    keys.act(GraphAction::Pin(false));
    keys.ask(0, 2.0);
    assert_eq!(keys.asked().unwrap()[0], "2");
}

#[test]
fn areas_have_edges() {
    let mut keys = Keys::new(&["sin(x)", "x"]);
    keys.act(GraphAction::Choose(0));
    keys.act(GraphAction::Area(true));
    let area = keys.graph().area().unwrap();
    assert!(area.curve == 0 && area.ends()[0] < area.ends()[1]);
    keys.act(GraphAction::Edge(0, "0".into()));
    keys.act(GraphAction::Edge(1, "π".into()));
    assert_eq!(keys.integral(), "2.000000000…");
    keys.act(GraphAction::Edge(1, "π+".into()));
    assert_eq!(keys.graph().area().unwrap().edges(), ["0", "π"]);
    keys.act(GraphAction::Against(Some(1)));
    let measured = keys.graph().measured().unwrap();
    assert!(measured.integral.is_none() && measured.area.is_some());
    // The other one is gone, so it goes back to the axis.
    keys.act(GraphAction::Remove(1));
    assert_eq!(keys.graph().area().unwrap().against, None);
    assert_eq!(keys.integral(), "2.000000000…");
    keys.edit(Edit::Clear);
    assert!(keys.graph().measured().is_none());
    keys.act(GraphAction::Area(false));
    assert!(keys.graph().area().is_none());
    // Other curves start with their whole range.
    let mut keys = Keys::new(&["r = 2"]);
    keys.act(GraphAction::Area(true));
    assert_eq!(keys.graph().area().unwrap().edges(), ["0", "2π"]);
}

#[test]
fn too_many_special_points_are_reported() {
    let keys = Keys::new(&["sin(1000x)"]);
    assert!(keys.graph().specials().unwrap().is_err());
}

#[test]
fn the_graph_is_saved() {
    let mut keys = Keys::new(&["x^2", "r = 1+cos(θ)", "(t,"]);
    keys.act(GraphAction::Range(1, ["0".into(), "π".into()]));
    keys.act(GraphAction::Show(0, false));
    keys.act(GraphAction::Remove(0));
    keys.act(GraphAction::Add);
    keys.type_text("x");
    keys.act(GraphAction::Area(true));
    keys.act(GraphAction::Edge(1, "√(7)".into()));
    let mut view = *keys.graph().view();
    view.zoom([20.0, 30.0], [0.5, 0.25]);
    keys.act(GraphAction::View(view));
    let mut back = Keys(Session::from_text(&keys.0.to_text()));
    back.settle();
    assert_eq!(back.0.mode(), Mode::Graphing);
    let (old, new) = (keys.graph(), back.graph());
    assert_eq!(back.lines(), keys.lines());
    assert_eq!((new.view(), new.chosen()), (old.view(), old.chosen()));
    for (a, b) in old.lines().iter().zip(new.lines()) {
        assert_eq!(
            (a.color(), a.is_shown(), a.range()),
            (b.color(), b.is_shown(), b.range())
        );
        assert_eq!(a.pieces(), b.pieces());
    }
    assert_eq!(new.area().unwrap().edges(), old.area().unwrap().edges());
    assert_eq!(new.measured(), old.measured());
}

#[test]
fn damaged_graphs_do_little_harm() {
    let mut keys = Keys::new(&["x^2", "x"]);
    keys.type_text_in_standard_mode();
    let text = keys.0.to_text();
    assert!(text.contains("\"plane\""), "{text}");
    let back = Session::from_text(&text.replace("\"plane\"", "\"space\""));
    assert_eq!(back.graph().lines().len(), 2);
    assert_eq!(back.graph().view().across(), (-10.0, 10.0));
    for (from, to) in [
        ("scale:[", "scale:[0.0,"),
        ("center:[", "center:["),
        ("size:[320.0", "size:[-1.0"),
    ] {
        let back = Session::from_text(&text.replace(from, to));
        assert_eq!(back.history().len(), 1, "{from}");
        let view = back.graph().view();
        assert!(view.scale.iter().all(|scale| *scale > 0.0));
        assert!(view.size.iter().all(|size| *size > 0.0));
    }
}

impl Keys {
    fn type_text_in_standard_mode(&mut self) {
        self.0.act(Action::Mode(Mode::Standard));
        self.type_text_elsewhere("1+2");
        let job = self.0.act(Action::Equals).unwrap();
        self.0.finish(abacus::session::calculate(&job));
    }
}

#[test]
fn files_of_the_third_version_still_load() {
    let session = Session::from_text(include_str!("saved-3.ron"));
    assert_eq!(session.history().len(), 7);
    let Some(Entry::Exact(entry)) = session.history().last() else {
        panic!("another entry");
    };
    let converted = entry.converted.as_ref().unwrap();
    assert_eq!((entry.line.as_str(), converted.0.to.symbol()), ("5+1", "m"));
    assert_eq!(
        (session.memory().len(), session.words().memory().len()),
        (2, 1)
    );
    assert_eq!(
        (session.mode(), session.angle()),
        (Mode::Converter, AngleUnit::Degrees)
    );
    assert_eq!(
        (session.settings().digits, session.settings().theme),
        (20, Theme::Dark)
    );
    assert_eq!(session.graph().lines().len(), 1);
    assert_eq!(session.graph().view().across(), (-10.0, 10.0));
}

#[test]
fn the_worker_draws_the_newest_view() {
    let worker = Worker::new(|| ());
    let mut session = Session::default();
    session.act(Action::Mode(Mode::Graphing));
    session.act(Action::Edit(Edit::Insert("sin(1÷x)".into())));
    // Far more views than there is time for, as when dragging.
    for step in 0..300 {
        let mut view = *session.graph().view();
        view.shift([-f64::from(step % 7), 0.0]);
        session.act(Action::Graph(GraphAction::View(view)));
        let jobs = session.graph_jobs();
        for job in jobs.into_iter().filter(|job| job.kind() == 0) {
            worker.send(job);
        }
    }
    let (left, _) = session.graph().view().across();
    let start = std::time::Instant::now();
    loop {
        if let Some(outcome) = worker.receive() {
            session.finish_graph(outcome);
        }
        let first = session.graph().lines()[0].pieces().first();
        if first.is_some_and(|piece| (piece[0].0 - left).abs() < 1e-9) {
            return;
        }
        assert!(start.elapsed().as_secs() < 20, "nothing came");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn tiny_numbers_are_not_exact() {
    let mut keys = Keys::new(&["e^(-x^2)"]);
    keys.ask(0, 40.0);
    let [_, y, slope] = keys.asked().unwrap();
    assert!(y.contains('…') && y.starts_with("1.345330397"), "{y}");
    assert!(slope.contains('…'), "{slope}");
}

#[test]
fn a_pin_ends_with_its_point() {
    let pinned = || {
        let mut keys = Keys::new(&["x^2-2", "x"]);
        keys.ask(0, 2.0);
        keys.act(GraphAction::Pin(true));
        assert!(keys.graph().is_pinned());
        keys
    };
    let mut removed = pinned();
    removed.act(GraphAction::Remove(0));
    let mut hidden = pinned();
    hidden.act(GraphAction::Show(0, false));
    let mut edited = pinned();
    edited.act(GraphAction::Choose(0));
    edited.type_text("+1");
    let mut undefined = Keys::new(&["1/x", "x"]);
    undefined.ask(0, 0.0);
    undefined.act(GraphAction::Pin(true));
    for (name, mut keys) in [
        ("removed", removed),
        ("hidden", hidden),
        ("edited", edited),
        ("undefined", undefined),
    ] {
        let curve = keys.graph().lines().len() - 1;
        keys.ask(curve, 1.0);
        assert!(keys.graph().asked().is_some(), "{name}");
        assert!(!keys.graph().is_pinned(), "{name}");
    }
}

#[test]
fn a_point_stays_in_its_range() {
    let mut keys = Keys::new(&["(cos(t),sin(t))"]);
    keys.ask(0, 5.0);
    keys.act(GraphAction::Pin(true));
    keys.act(GraphAction::Range(0, ["0".into(), "1".into()]));
    assert!(keys.graph().asked().is_none() && !keys.graph().is_pinned());
}

#[test]
fn showing_everything_does_not_undo_what_follows() {
    let started = || {
        let mut keys = Keys::new(&["x^2-2"]);
        let _ = keys.0.act(Action::Graph(GraphAction::Everything));
        let jobs = keys.0.graph_jobs();
        assert_eq!(jobs.len(), 1);
        (keys, jobs)
    };
    let (mut keys, jobs) = started();
    let mut view = *keys.graph().view();
    view.center = [50.0, 3.0];
    keys.act(GraphAction::View(view));
    for job in jobs {
        keys.0.finish_graph(outcome(job));
    }
    assert_eq!(*keys.graph().view(), view);
    let (mut keys, jobs) = started();
    let view = *keys.graph().view();
    keys.type_text("+x");
    for job in jobs {
        keys.0.finish_graph(outcome(job));
    }
    assert_eq!(*keys.graph().view(), view);
    // Another size of the window does not lose it.
    let (mut keys, jobs) = started();
    keys.act(GraphAction::Size([400.0, 300.0]));
    for job in jobs {
        keys.0.finish_graph(outcome(job));
    }
    keys.settle();
    assert_ne!(keys.graph().view().center, view.center);
}

#[test]
fn an_area_goes_back_to_the_axis_without_its_other_side() {
    let between = || {
        let mut keys = Keys::new(&["x^2", "x"]);
        keys.act(GraphAction::Choose(0));
        keys.act(GraphAction::Area(true));
        keys.act(GraphAction::Against(Some(1)));
        assert_eq!(keys.graph().area().unwrap().against, Some(1));
        keys.act(GraphAction::Choose(1));
        keys.edit(Edit::Clear);
        keys
    };
    let keys = between();
    assert_eq!(keys.graph().area().unwrap().against, None);
    assert!(keys.graph().measured().is_some());
    let mut keys = Keys::new(&["x^2", "x"]);
    keys.act(GraphAction::Choose(0));
    keys.act(GraphAction::Area(true));
    keys.act(GraphAction::Against(Some(1)));
    keys.edit(Edit::Clear);
    assert!(keys.graph().is_unmeasurable());
    keys.type_text("(cos(t),");
    assert!(keys.graph().is_unmeasurable());
    keys.type_text("sin(t))");
    assert!(!keys.graph().is_unmeasurable());
    assert_eq!(keys.graph().area().unwrap().against, None);
    assert!(keys.graph().measured().is_some());
}

fn action() -> impl Strategy<Value = Action> {
    let texts = vec![
        "x", "+1", "^2", "sin(x)", "r = ", "t", "(t, ", ")", "1/", "-",
    ];
    let edges = vec!["0", "1", "π", "3x", "-2", ""];
    let graph = prop_oneof![
        Just(GraphAction::Add),
        (0..4usize).prop_map(GraphAction::Remove),
        (0..4usize).prop_map(GraphAction::Choose),
        (0..4usize, any::<bool>()).prop_map(|(line, on)| GraphAction::Show(line, on)),
        (0..4usize).prop_map(GraphAction::Derivative),
        (0..4usize, -9..9i32).prop_map(|(curve, t)| {
            GraphAction::Ask(Some(Place {
                curve,
                t: f64::from(t) / 2.0,
            }))
        }),
        (0..3usize, proptest::sample::select(edges.clone()))
            .prop_map(|(line, to)| GraphAction::Range(line, ["0".into(), to.into()])),
        any::<bool>().prop_map(GraphAction::Area),
        (0..2usize, proptest::sample::select(edges))
            .prop_map(|(edge, text)| GraphAction::Edge(edge, text.into())),
        proptest::option::of(0..4usize).prop_map(GraphAction::Against),
        any::<bool>().prop_map(GraphAction::Pin),
        (-1..=1i32).prop_map(GraphAction::Step),
        (-1..=1i32).prop_map(GraphAction::Jump),
        Just(GraphAction::Everything),
        (50..400u32).prop_map(|size| GraphAction::Size([f64::from(size), 200.0])),
    ];
    prop_oneof![
        4 => proptest::sample::select(texts).prop_map(|t| Action::Edit(Edit::Insert(t.into()))),
        2 => Just(Action::Edit(Edit::Backspace)),
        1 => Just(Action::Edit(Edit::Clear)),
        1 => Just(Action::Equals),
        8 => graph.prop_map(Action::Graph),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever is shown belongs to what is there now, however late the outcomes come.
    #[test]
    fn late_outcomes_do_no_harm(
        steps in proptest::collection::vec((action(), 0..4usize), 1..25),
    ) {
        let mut session = Session::default();
        session.act(Action::Mode(Mode::Graphing));
        let mut jobs: Vec<GraphJob> = Vec::new();
        for (action, finished) in steps {
            session.act(action);
            jobs.extend(session.graph_jobs());
            for _ in 0..finished.min(jobs.len()) {
                // Not in order.
                let job = jobs.swap_remove(jobs.len() / 2);
                session.finish_graph(outcome(job));
            }
            jobs.extend(session.graph_jobs());
        }
        while let Some(job) = jobs.pop() {
            session.finish_graph(outcome(job));
            jobs.extend(session.graph_jobs());
        }
        let mut fresh = Keys(Session::from_text(&session.to_text()));
        fresh.settle();
        let (found, expected) = (session.graph(), fresh.graph());
        for (a, b) in found.lines().iter().zip(expected.lines()) {
            prop_assert_eq!(a.text(), b.text());
            if !a.is_old() {
                prop_assert_eq!(a.pieces(), b.pieces(), "{}", a.text());
            }
        }
        prop_assert_eq!(found.specials(), expected.specials());
        prop_assert_eq!(found.measured(), expected.measured());
        if let Some(asked) = found.asked() {
            let line = &found.lines()[asked.place.curve];
            prop_assert!(line.is_shown() && !line.is_old());
            let curve = abacus_plot::Curve::read(line.text(), &abacus_cas::Limits::DEFAULT).unwrap();
            let point = curve.path().at(asked.place.t);
            prop_assert!((point[1] - asked.point[1].value).abs() < 1e-6);
        }
    }
}
