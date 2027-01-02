//! The window, driven by clicks and keys.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::fetch::{Answer, Fetch};
use abacus::session::{
    Action, Base, Date, DateField, DatesAction, Edit, Fetching, Form, GraphAction, Kind, Look,
    Mode, Moment, Quantity, Session, Settings, Shown, Size, Source, Theme, WordShown,
};
use abacus::ui::{App, keypad};
use abacus_cas::AngleUnit;
use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::epaint::ColorMode;
use eframe::egui::text::CCursor;
use eframe::egui::{
    Color32, Event, FontFamily, ImeEvent, Key, Modifiers, MouseWheelSource, MouseWheelUnit,
    PointerButton, Pos2, Rangef, Rect, Shape, TouchDeviceId, TouchId, TouchPhase, Vec2, ViewportId,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

type Window = Harness<'static, App>;

/// How many frames may pass until nothing moves. An answer from another thread wakes the window, and
/// can come late on a busy computer.
const MOST_STEPS: u64 = 100;

fn window_with(size: (f32, f32), theme: Theme) -> Window {
    let mut window = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_os(eframe::egui::os::OperatingSystem::Windows)
        // As long as real frames, more or less.
        .with_step_dt(0.01)
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| {
            let mut session = Session::default();
            let settings = Settings {
                theme,
                ..Settings::default()
            };
            session.act(Action::Change(settings));
            App::with_session(&cc.egui_ctx, session)
        });
    settle(&mut window);
    window
}

fn window() -> Window {
    window_with((340.0, 580.0), Theme::Dark)
}

/// Runs until every answer is there and nothing moves.
fn settle(window: &mut Window) {
    let start = Instant::now();
    loop {
        window.run();
        let session = window.state().session();
        let is_drawing = session.mode() == Mode::Graphing && session.graph().is_working();
        if !session.is_waiting() && !session.is_adding() && !is_drawing {
            window.run();
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no answer");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn click(window: &mut Window, names: &[&str]) {
    for name in names {
        window.get_by_label(name).click();
        settle(window);
    }
}

fn type_in(window: &mut Window, text: &str) {
    for character in text.chars() {
        window.event(Event::Text(character.into()));
    }
    settle(window);
}

fn press(window: &mut Window, key: Key) {
    window.key_press(key);
    settle(window);
}

fn line(window: &Window) -> String {
    window.state().session().line().text().into()
}

fn answer(window: &Window) -> String {
    window.state().session().copy().unwrap_or_default()
}

fn is_final(window: &Window) -> bool {
    matches!(window.state().session().shown(), Shown::Final(_))
}

/// What was copied in the last step.
fn copied(window: &mut Window) -> Option<String> {
    window.event(Event::Copy);
    window.step();
    let commands = &window.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        eframe::egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn clicks_and_keys_do_the_same() {
    let mut window = window();
    click(&mut window, &["7", "Multiply", "8"]);
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("7×8", "56")
    );
    assert!(!is_final(&window));
    click(&mut window, &["Equals"]);
    assert!(is_final(&window));
    window.get_by_label("Answer: 56");

    let mut window = window_with((340.0, 580.0), Theme::Dark);
    type_in(&mut window, "7*8");
    assert_eq!(line(&window), "7×8");
    press(&mut window, Key::Enter);
    assert!(is_final(&window) && answer(&window) == "56");
    // After a click on a key, typing still goes to the line.
    click(&mut window, &["Clear", "1"]);
    type_in(&mut window, "2/3=");
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("12÷3", "4")
    );
    press(&mut window, Key::Backspace);
    assert_eq!(line(&window), "12÷");
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "");
}

/// What is typed before a key is tried. A closing bracket needs an open one.
fn typed_before(key: &str, number: &str) -> String {
    let open = if key == "Close bracket" { "(" } else { "" };
    format!("{open}{number}")
}

/// The number on the key that opens a bracket.
fn count_on_the_key(window: &Window) -> Option<String> {
    let key = window.get_by_label("Open bracket").rect();
    let on_key = painted(window).into_iter();
    let mut on_key = on_key.filter(|(text, place, _)| key.contains_rect(*place) && text != "(");
    on_key.next().map(|(text, ..)| text)
}

#[test]
fn the_count_is_in_the_upper_corner_of_the_key() {
    for size in [(300.0, 460.0), (340.0, 580.0), (800.0, 900.0)] {
        for mode in [
            Mode::Scientific,
            Mode::Programmer,
            Mode::Converter,
            Mode::Graphing,
        ] {
            let mut window = window_with(size, Theme::Dark);
            act(&mut window, Action::Mode(mode));
            settle(&mut window);
            if mode == Mode::Graphing {
                click(&mut window, &["Keypad"]);
            }
            type_in(&mut window, &"(".repeat(12));
            let key = window.get_by_label("Open bracket").rect();
            let on_key = painted(&window).into_iter();
            let on_key = on_key.filter(|(_, place, _)| key.contains_rect(*place));
            let (brackets, counts): (Vec<_>, Vec<_>) = on_key.partition(|(text, ..)| text == "(");
            let (bracket, count) = (brackets[0].1, counts[0].1);
            assert_eq!(counts[0].0, "12");
            assert!(!bracket.intersects(count), "{mode:?} {size:?}");
            assert!(count.center().x > key.center().x, "{mode:?} {size:?}");
            assert!(count.center().y < key.center().y - 2.0, "{mode:?} {size:?}");
        }
    }
}

/// Only a key can be wrong by itself. What is pasted is not changed unseen.
#[test]
fn a_pasted_closing_bracket_stays() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
        Mode::Graphing,
    ] {
        let mut window = window();
        act(&mut window, Action::Mode(mode));
        settle(&mut window);
        let paste = |window: &mut Window| {
            window.event(Event::Paste(")".into()));
            settle(window);
        };
        paste(&mut window);
        assert_eq!(line(&window), ")", "{mode:?}");
        press(&mut window, Key::Backspace);
        type_in(&mut window, "2");
        paste(&mut window);
        assert_eq!(line(&window), "2)", "{mode:?}");
        if mode != Mode::Graphing {
            press(&mut window, Key::Backspace);
            press(&mut window, Key::Enter);
            paste(&mut window);
            assert_eq!(line(&window), ")", "{mode:?}: after an answer");
        }
    }
}

#[test]
fn the_key_counts_the_open_brackets() {
    for mode in [
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
        Mode::Graphing,
    ] {
        let mut window = window();
        act(&mut window, Action::Mode(mode));
        settle(&mut window);
        if mode == Mode::Graphing {
            click(&mut window, &["Keypad"]);
        }
        assert_eq!(count_on_the_key(&window), None, "{mode:?}");
        click(&mut window, &["Close bracket"]);
        type_in(&mut window, ")");
        assert_eq!(line(&window), "", "{mode:?}");
        type_in(&mut window, "((1");
        assert_eq!(count_on_the_key(&window).as_deref(), Some("2"), "{mode:?}");
        click(&mut window, &["Close bracket"]);
        assert_eq!(count_on_the_key(&window).as_deref(), Some("1"), "{mode:?}");
        type_in(&mut window, "))");
        assert_eq!(line(&window), "((1))", "{mode:?}");
        assert_eq!(count_on_the_key(&window), None, "{mode:?}");
        // Inside of the brackets, both are closed too.
        press(&mut window, Key::ArrowLeft);
        press(&mut window, Key::ArrowLeft);
        assert_eq!(count_on_the_key(&window), None, "{mode:?}");
        assert!(is_disabled(&window, "Close bracket"), "{mode:?}");
        type_in(&mut window, ")");
        assert_eq!(line(&window), "((1))", "{mode:?}");
    }
}

#[test]
fn the_cursor_can_move() {
    let mut window = window();
    type_in(&mut window, "125");
    press(&mut window, Key::ArrowLeft);
    type_in(&mut window, "+");
    click(&mut window, &["3"]);
    assert_eq!(line(&window), "12+35");
    press(&mut window, Key::Home);
    press(&mut window, Key::Delete);
    assert_eq!(line(&window), "2+35");
    // A click at the far left of the line goes to its start.
    let field = window.get_by_label("Calculation").rect();
    window.drag_at(field.right_center() - vec2(1.0, 0.0));
    window.drop_at(field.right_center() - vec2(1.0, 0.0));
    settle(&mut window);
    type_in(&mut window, "9");
    assert_eq!(line(&window), "2+359");
    window.event(Event::Paste("√(4)\n".into()));
    settle(&mut window);
    assert_eq!(line(&window), "2+359√(4) ");
}

#[test]
fn the_answer_or_the_selection_is_copied() {
    let mut window = window();
    type_in(&mut window, "√(8)/6=");
    assert_eq!(copied(&mut window).as_deref(), Some("sqrt(2)/3"));
    type_in(&mut window, "1234567*2=");
    assert_eq!(copied(&mut window).as_deref(), Some("2469134"));
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(&mut window);
    assert_eq!(copied(&mut window).as_deref(), Some("1234567×2"));
    press(&mut window, Key::Escape);
    assert_eq!(copied(&mut window), None);
}

#[test]
fn large_answers_stay_in_their_place() {
    let mut window = window();
    let place = |window: &Window| -> Vec<Rect> {
        let names = ["Percent", "Equals", "Memory store", "Calculation"];
        names.map(|name| window.get_by_label(name).rect()).to_vec()
    };
    let before = place(&window);
    let nested = "√(1+".repeat(20) + "x";
    let terms: String = (1..40).map(|n| format!("x^{n}+")).collect::<String>() + "1";
    for text in [
        "50!",
        "1/3^50",
        "200!",
        "2^0.5",
        &nested,
        &terms,
        "(1/(1+1/(1+1/x)))^x",
    ] {
        press(&mut window, Key::Escape);
        window.event(Event::Paste(text.into()));
        settle(&mut window);
        assert_eq!(place(&window), before, "{text}");
        press(&mut window, Key::Enter);
        assert_ne!(answer(&window), "", "{text}");
        assert_eq!(place(&window), before, "{text}");
        let area = window.state().answer_area();
        assert!(area.top() >= before[3].bottom() && area.bottom() <= before[2].top());
    }
}

#[test]
fn a_long_line_scrolls_to_the_cursor() {
    let mut window = window();
    window.event(Event::Paste("1+".repeat(80) + "1"));
    settle(&mut window);
    // The end is in view, so a click near the right side goes near the end.
    let field = window.get_by_label("Calculation").rect();
    let place = field.right_center() - vec2(30.0, 0.0);
    window.drag_at(place);
    window.drop_at(place);
    settle(&mut window);
    let (_, cursor) = window.state().session().line().selection();
    assert!((150..161).contains(&cursor), "{cursor}");
}

#[test]
fn mistakes_are_explained() {
    let mut window = window();
    type_in(&mut window, "2+");
    assert!(window.query_by_label_contains("missing").is_none());
    press(&mut window, Key::Enter);
    window.get_by_label("Something is missing at the end");
    type_in(&mut window, "3");
    assert!(window.query_by_label_contains("missing").is_none());
}

#[test]
fn nothing_is_drawn_while_nothing_happens() {
    let mut window = window();
    type_in(&mut window, "√(8)/6=");
    // The thread wakes the window a moment after the answer may already have been picked up.
    std::thread::sleep(Duration::from_millis(100));
    window.run_steps(5);
    for _ in 0..60 {
        window.step();
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert_eq!(delay, Duration::MAX, "it asked for another frame");
    }
}

#[test]
fn the_state_is_kept() {
    let mut window = window();
    type_in(&mut window, "1/3=");
    click(&mut window, &["Memory store"]);
    let mut storage = Files::default();
    eframe::App::save(window.state_mut(), &mut storage);
    assert!(storage.0.values().any(|text| text.contains("1/3")));
}

#[derive(Default)]
struct Files(std::collections::HashMap<String, String>);

impl eframe::Storage for Files {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

/// Pictures approved by the owner. `UPDATE_SNAPSHOTS=1 cargo test` makes new ones.
#[test]
fn pictures_of_the_standard_mode() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = window_with((340.0, 580.0), theme);
        window.snapshot(format!("standard-empty-{name}"));
        type_in(&mut window, "√(8)/6=");
        window.snapshot(format!("standard-answer-{name}"));
        press(&mut window, Key::Escape);
        type_in(&mut window, "2×(3+)=");
        window.snapshot(format!("standard-mistake-{name}"));
        all.extend_harness(&mut window);
    }
}

/// The next line may be typed before the answer is there.
#[test]
fn quick_typing_does_not_join_two_lines() {
    let mut window = window();
    let slow = format!("({}1)^4", "sin(x)+√(x)+".repeat(6));
    let events = [&slow, "=", "1/3", "="].map(|text| Event::Text(text.into()));
    window.input_mut().events.extend(events);
    settle(&mut window);
    let history = window.state().session().history();
    let lines: Vec<_> = history.iter().map(|entry| entry.line()).collect();
    assert_eq!(lines, [slow.as_str(), "1÷3"]);
}

#[test]
fn a_slow_calculation_says_so_by_itself() {
    let mut window = window();
    let roots: Vec<_> = (0..100)
        .map(|i| format!("√(10^200+{})", 2 * i + 1))
        .collect();
    let events = [&roots.join("+"), "="].map(|text| Event::Text(text.into()));
    window.input_mut().events.extend(events);
    window.step();
    let start = Instant::now();
    while window.query_by_label("Working").is_none() {
        assert!(window.state().session().is_working(), "it was not slow");
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert!(delay <= Duration::from_millis(200), "nothing would draw it");
        assert!(start.elapsed() < Duration::from_secs(20));
        window.step();
    }
    // The line can be changed meanwhile.
    type_in(&mut window, "+1");
    assert!(line(&window).ends_with(")+1") && !is_final(&window));
}

/// A line that takes a second or more.
fn slow_line() -> String {
    let roots: Vec<_> = (0..100)
        .map(|i| format!("√(10^200+{})", 2 * i + 1))
        .collect();
    roots.join("+")
}

fn control(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }
}

#[test]
fn what_was_held_stays_for_the_next_line() {
    let mut window = window();
    let slow = slow_line();
    let events = [&slow, "=", "+7"].map(|text| Event::Text(text.into()));
    window.input_mut().events.extend(events);
    while window.query_by_label("Working").is_none() {
        window.step();
    }
    window.event(Event::Text("0".into()));
    window.step();
    window.step();
    assert_eq!(line(&window), slow);
    settle(&mut window);
    assert_eq!(line(&window), "ans+70");

    // Clearing gives up on all of it.
    press(&mut window, Key::Escape);
    let events = [&slow, "=", "+7"].map(|text| Event::Text(text.into()));
    window.input_mut().events.extend(events);
    window.step();
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "");
}

#[test]
fn copy_and_memory_wait_for_the_answer() {
    let mut window = window();
    let typed = [
        Event::Text("1+1".into()),
        control(Key::M),
        Event::Text("0".into()),
        Event::Copy,
    ];
    window.input_mut().events.extend(typed);
    let mut copied = None;
    for _ in 0..200 {
        window.step();
        for command in &window.output().platform_output.commands {
            if let eframe::egui::OutputCommand::CopyText(text) = command {
                copied = Some(text.clone());
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(copied.as_deref(), Some("11"));
    let memory = window.state().session().memory();
    assert_eq!(memory[0].exact.as_deref(), Some("2"));
}

#[test]
fn an_older_preview_disappears_when_the_new_one_is_slow() {
    let mut window = window();
    let terms: Vec<_> = (0..60).map(|i| format!("tan(10^900+{i})")).collect();
    window.event(Event::Paste("1+1".into()));
    settle(&mut window);
    window.get_by_label("Answer: 2");
    window.event(Event::Paste(format!("+{}", terms.join("+"))));
    for _ in 0..25 {
        window.step();
    }
    assert!(window.state().session().is_waiting(), "it was not slow");
    assert!(window.query_by_label("Answer: 2").is_none());
}

#[test]
fn undo_never_changes_what_a_name_stands_for() {
    let mut window = window();
    // Undo goes back to where the line rested for a second.
    for text in ["5=", "+1=", "*2="] {
        type_in(&mut window, text);
        window.run_steps(120);
    }
    assert_eq!(line(&window), "ans×2");
    assert_eq!(answer(&window), "12");
    for _ in 0..4 {
        window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        settle(&mut window);
        assert_ne!(line(&window), "ans+1");
    }
    // Within a line it works.
    press(&mut window, Key::Escape);
    type_in(&mut window, "12");
    window.run_steps(120);
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "");
    window.run_steps(120);
    window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut window);
    assert_eq!(line(&window), "12");
}

/// Every key of both keypads does something, and each has its own name.
#[test]
fn every_key_works() {
    fn check<const N: usize>(rows: &[[keypad::Key; N]], mode: Mode) {
        let mut names = std::collections::HashSet::new();
        for key in rows.iter().flatten() {
            assert!(names.insert(key.name), "two keys are called {}", key.name);
            let second = keypad::second(key).filter(|_| mode == Mode::Scientific);
            for key in [Some(key), second].into_iter().flatten() {
                let mut window = window();
                act(&mut window, Action::Mode(mode));
                type_in(&mut window, &typed_before(key.name, "2"));
                if keypad::second(key).is_none()
                    && !rows.iter().flatten().any(|k| k.name == key.name)
                {
                    click(&mut window, &["Second functions"]);
                }
                let state = |window: &Window| {
                    let session = window.state().session();
                    (session.line().clone(), session.shown().clone())
                };
                let before = state(&window);
                click(&mut window, &[key.name]);
                if key.name != "Second functions" {
                    assert_ne!(state(&window), before, "{}", key.name);
                }
            }
        }
    }
    check(&keypad::STANDARD, Mode::Standard);
    check(&keypad::SCIENTIFIC, Mode::Scientific);
}

fn act(window: &mut Window, action: Action) {
    let ctx = window.ctx.clone();
    window.state_mut().act(&ctx, action);
    settle(window);
}

fn scientific() -> Window {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Scientific));
    window
}

#[test]
fn second_functions_replace_six_keys() {
    let mut window = scientific();
    type_in(&mut window, "8");
    click(&mut window, &["Second functions", "Cube"]);
    assert_eq!(line(&window), "8^3");
    for gone in [
        "Square",
        "Square root",
        "Power",
        "Ten to a power",
        "Logarithm",
    ] {
        assert!(window.query_by_label(gone).is_none(), "{gone}");
    }
    click(
        &mut window,
        &["Clear", "8", "Any root", "3", "Close bracket"],
    );
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("root(8,3)", "2")
    );
    click(
        &mut window,
        &["Second functions", "Clear", "5", "Ten to a power", "2"],
    );
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("5×10^(2", "500")
    );
}

#[test]
fn typing_goes_on_at_the_mistake() {
    let mut window = scientific();
    for key in ["2", "+", "f", "(", "3", ")", "=", "*"] {
        window.event(Event::Text(key.into()));
    }
    settle(&mut window);
    assert_eq!(line(&window), "2+f×(3)");
    assert!(!is_final(&window));
}

#[test]
fn the_menus_type_functions() {
    let mut window = scientific();
    for (switches, names) in [
        (&[][..], &["sin", "cos", "tan", "sec", "csc", "cot"][..]),
        (&["Inverse"], &["asin", "acos", "atan"]),
        (&["Hyperbolic"], &["sinh", "cosh", "tanh"]),
        (&["Inverse", "Hyperbolic"], &["asinh", "acosh", "atanh"]),
    ] {
        for name in names {
            click(&mut window, &["Clear", "Trigonometry"]);
            click(&mut window, switches);
            click(&mut window, &[name]);
            assert_eq!(line(&window), format!("{name}("));
            // The menu closes, and opens with the switches as they were left.
            assert!(window.query_by_label("Inverse").is_none(), "still open");
            click(&mut window, &["Trigonometry"]);
            click(&mut window, switches);
            press(&mut window, Key::Escape);
        }
    }
    // The library has no such functions.
    click(&mut window, &["Trigonometry", "Inverse"]);
    assert!(window.get_by_label("asec").accesskit_node().is_disabled());
    press(&mut window, Key::Escape);
    for name in ["abs", "floor", "ceil", "sign", "gcd", "lcm"] {
        click(&mut window, &["Clear", "Functions", name]);
        assert_eq!(line(&window), format!("{name}("));
    }
    click(
        &mut window,
        &[
            "Clear",
            "Functions",
            "gcd",
            "6",
            "Functions",
            "Next value",
            "4",
        ],
    );
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("gcd(6,4", "2")
    );
}

/// Presses Tab until the button is reached.
fn tab_to(window: &mut Window, name: &str) {
    for _ in 0..80 {
        press(window, Key::Tab);
        let node = window.query_by_label(name);
        if node.is_some_and(|node| node.accesskit_node().is_focused()) {
            return;
        }
    }
    panic!("{name} cannot be reached");
}

#[test]
fn everything_works_without_a_mouse() {
    let mut window = scientific();
    for (key, name) in [(Key::Enter, "tan"), (Key::Space, "cot")] {
        press(&mut window, Key::Escape);
        tab_to(&mut window, "Trigonometry");
        press(&mut window, key);
        tab_to(&mut window, name);
        if key == Key::Space {
            // The system sends both.
            window.event(Event::Text(" ".into()));
        }
        press(&mut window, key);
        type_in(&mut window, "45");
        assert_eq!(line(&window), format!("{name}(45"));
        press(&mut window, Key::Escape);
        press(&mut window, Key::Escape);
    }
    type_in(&mut window, "1/4=");
    window.key_press_modifiers(Modifiers::COMMAND, Key::H);
    settle(&mut window);
    tab_to(&mut window, "Delete 1÷4");
    press(&mut window, Key::Enter);
    assert!(window.state().session().history().is_empty());
    press(&mut window, Key::Escape);
    tab_to(&mut window, "Menu");
    press(&mut window, Key::Enter);
    tab_to(&mut window, "Settings");
    press(&mut window, Key::Enter);
    tab_to(&mut window, "Light");
    press(&mut window, Key::Space);
    assert_eq!(window.state().session().settings().theme, Theme::Light);
    press(&mut window, Key::Escape);
    window.get_by_label("Equals");
}

#[test]
fn the_angle_key_changes_the_unit() {
    let mut window = scientific();
    click(&mut window, &["Angle unit: degrees", "Angle unit: radians"]);
    window.get_by_label("Angle unit: gradians");
    type_in(&mut window, "sin(100=");
    assert_eq!(answer(&window), "1");
    click(&mut window, &["Angle unit: gradians"]);
    window.get_by_label("Angle unit: degrees");
    for (key, name) in [
        (Key::F4, "radians"),
        (Key::F5, "gradians"),
        (Key::F3, "degrees"),
    ] {
        press(&mut window, key);
        window.get_by_label(&format!("Angle unit: {name}"));
    }
}

#[test]
fn the_menu_changes_the_mode() {
    let mut window = window();
    type_in(&mut window, "2+3");
    click(&mut window, &["Menu", "Scientific"]);
    window.get_by_label("Trigonometry");
    assert_eq!(line(&window), "2+3");
    window.key_press_modifiers(Modifiers::ALT, Key::Num1);
    settle(&mut window);
    assert!(window.query_by_label("Trigonometry").is_none());
    window.key_press_modifiers(Modifiers::ALT, Key::Num2);
    settle(&mut window);
    window.get_by_label("Trigonometry");
}

#[test]
fn history_opens_over_the_keys_or_beside_them() {
    let mut window = window();
    type_in(&mut window, "7*8=1/3=");
    click(&mut window, &["History"]);
    assert!(
        window.query_by_label("Equals").is_none(),
        "the keys are covered"
    );
    let rows = ["1÷3 = 1/3", "7×8 = 56"].map(|name| window.get_by_label(name).rect());
    assert!(rows[0].top() < rows[1].top(), "the newest is first");
    // Choosing one closes it.
    click(&mut window, &["7×8 = 56"]);
    window.get_by_label("Equals");
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("7×8", "56")
    );
    click(&mut window, &["History", "Delete 1÷3"]);
    assert_eq!(window.state().session().history().len(), 1);
    press(&mut window, Key::Escape);
    window.get_by_label("Equals");
    assert_eq!(line(&window), "7×8", "escape only closed the history");

    window.set_size(vec2(700.0, 580.0));
    settle(&mut window);
    let (row, key) = (
        window.get_by_label("7×8 = 56"),
        window.get_by_label("Equals"),
    );
    assert!(row.rect().left() > key.rect().right());
    assert!(
        window
            .query_by_label("History")
            .is_none_or(|tab| tab.rect().left() > 300.0)
    );
    click(&mut window, &["Clear history"]);
    window.get_by_label("There is no history yet");
}

#[test]
fn pictures_of_the_memory() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = window_with((340.0, 580.0), theme);
        for line in ["10", "1/3", "√(8)/6"] {
            type_in(&mut window, line);
            click(&mut window, &["Memory store", "Clear"]);
        }
        click(&mut window, &["Memory list", "Recall 10 as m1"]);
        type_in(&mut window, "+");
        click(&mut window, &["Memory list"]);
        window.snapshot(format!("memory-{name}"));
        all.extend_harness(&mut window);
    }
}

#[test]
fn memory_keys_and_list() {
    let mut window = window();
    assert!(
        window
            .get_by_label("Memory recall")
            .accesskit_node()
            .is_disabled()
    );
    type_in(&mut window, "1/3=");
    click(
        &mut window,
        &["Memory store", "Clear", "5", "Memory store", "Memory list"],
    );
    let rows = ["Recall 5 as m2", "Recall 1/3 as m1"].map(|name| window.get_by_label(name).rect());
    assert!(rows[0].top() < rows[1].top());
    for (row, name) in rows.into_iter().zip(["m2", "m1"]) {
        let texts = painted(&window);
        let mut texts = texts
            .iter()
            .filter(|(text, place, _)| text == name && row.contains_rect(*place));
        assert!(texts.next().is_some(), "{name}");
    }
    click(&mut window, &["Add to m1", "Subtract from m2"]);
    window.get_by_label("Recall 16/3 as m1");
    click(&mut window, &["Remove m2", "Recall 16/3 as m1"]);
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("5×m1", "80/3")
    );
    window.key_press_modifiers(Modifiers::COMMAND, Key::L);
    settle(&mut window);
    assert!(window.state().session().memory().is_empty());
    window.key_press_modifiers(Modifiers::COMMAND, Key::M);
    settle(&mut window);
    assert_eq!(window.state().session().memory().len(), 1);
}

#[test]
fn settings_change_what_they_name() {
    let mut window = window();
    let settings = |window: &Window| window.state().session().settings().clone();
    type_in(&mut window, "1/3=");
    click(&mut window, &["Menu", "Settings", "Light"]);
    assert_eq!(settings(&window).theme, Theme::Light);
    assert_eq!(window.ctx.theme(), eframe::egui::Theme::Light);
    click(
        &mut window,
        &["Use classic LCD colors for emulator screens"],
    );
    assert!(settings(&window).lcd);
    click(
        &mut window,
        &[
            "Accent: green",
            "Start in scientific mode",
            "Keep 50 entries",
        ],
    );
    let changed = settings(&window);
    assert_eq!(changed.accent, [16, 124, 16]);
    assert_eq!(
        (changed.start_mode, changed.history_limit),
        (Some(Mode::Scientific), 50)
    );
    let digits = window.get_by_label("Digits");
    digits.focus();
    settle(&mut window);
    press(&mut window, Key::ArrowRight);
    assert_eq!(settings(&window).digits, 17);
    press(&mut window, Key::Escape);
    click(&mut window, &["Menu", "About"]);
    window
        .get_by_label("Full texts of their licenses")
        .scroll_to_me();
    settle(&mut window);
    click(&mut window, &["Full texts of their licenses"]);
    window.get_by_label_contains("Version 2.0, January 2004");
    // Typing goes on in the background only after closing.
    press(&mut window, Key::Escape);
    window.get_by_label("Equals");
    assert_eq!(line(&window), "1÷3");

    let text = window.state().session().to_text();
    let window = Harness::builder()
        .build_eframe(|cc| App::with_session(&cc.egui_ctx, Session::from_text(&text)));
    assert_eq!(
        window.state().session().settings(),
        &changed_digits(&changed)
    );
    window.get_by_label("Trigonometry");
}

fn changed_digits(settings: &Settings) -> Settings {
    Settings {
        digits: 17,
        ..settings.clone()
    }
}

#[test]
fn pictures_of_the_scientific_mode() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = window_with((340.0, 580.0), theme);
        act(&mut window, Action::Mode(Mode::Scientific));
        type_in(&mut window, "sin(60)+√(8)/6=");
        window.snapshot(format!("scientific-{name}"));
        click(&mut window, &["Second functions", "Trigonometry"]);
        window.snapshot(format!("scientific-second-{name}"));
        press(&mut window, Key::Escape);
        type_in(&mut window, "7*8=0.1+0.2=");
        click(&mut window, &["Memory store", "History"]);
        window.snapshot(format!("history-{name}"));
        press(&mut window, Key::Escape);
        click(&mut window, &["Menu", "Settings"]);
        window.snapshot(format!("settings-{name}"));
        press(&mut window, Key::Escape);
        window.set_size(vec2(720.0, 580.0));
        settle(&mut window);
        window.snapshot(format!("wide-{name}"));
        all.extend_harness(&mut window);
    }
}

fn programmer_with(size: (f32, f32), theme: Theme) -> Window {
    let mut window = window_with(size, theme);
    act(&mut window, Action::Mode(Mode::Programmer));
    window
}

fn programmer() -> Window {
    programmer_with((340.0, 580.0), Theme::Dark)
}

fn set_kind(window: &mut Window, size: Size, signed: bool) {
    act(window, Action::Size(size));
    act(window, Action::Signed(signed));
}

fn base_and_kind(window: &Window) -> (Base, Kind) {
    let words = window.state().session().words();
    (words.base(), words.kind())
}

fn is_disabled(window: &Window, name: &str) -> bool {
    window.get_by_label(name).accesskit_node().is_disabled()
}

#[test]
fn every_programmer_key_works() {
    let mut names = std::collections::HashSet::new();
    for key in keypad::PROGRAMMER.iter().flatten() {
        assert!(names.insert(key.name), "two keys are called {}", key.name);
        if key.name == "Decimal point" {
            continue;
        }
        let mut window = programmer();
        act(&mut window, Action::Base(Base::Hex));
        type_in(&mut window, &typed_before(key.name, "1"));
        let state = |window: &Window| {
            let session = window.state().session();
            (session.line().clone(), session.words().shown().clone())
        };
        let before = state(&window);
        click(&mut window, &[key.name]);
        assert_ne!(state(&window), before, "{}", key.name);
    }
}

#[test]
fn only_digits_of_the_base_are_on() {
    let mut window = programmer();
    let digits = ["0", "1", "7", "8", "9", "Digit A", "Digit F"];
    for (base, count) in [
        (Base::Hex, 7),
        (Base::Decimal, 5),
        (Base::Octal, 3),
        (Base::Binary, 2),
    ] {
        act(&mut window, Action::Base(base));
        for (index, digit) in digits.iter().enumerate() {
            assert_eq!(
                is_disabled(&window, digit),
                index >= count,
                "{digit} {base:?}"
            );
        }
        assert!(is_disabled(&window, "Decimal point"));
    }
}

#[test]
fn bracket_and_decimal_keys_are_on_when_an_operand_needs_them() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
        Mode::Graphing,
    ] {
        let mut window = window();
        act(&mut window, Action::Mode(mode));
        settle(&mut window);
        if mode == Mode::Graphing {
            click(&mut window, &["Keypad"]);
        }
        if mode != Mode::Standard {
            assert!(is_disabled(&window, "Close bracket"), "{mode:?}");
            type_in(&mut window, "(1");
            assert!(!is_disabled(&window, "Close bracket"), "{mode:?}");
            click(&mut window, &["Close bracket"]);
            assert!(is_disabled(&window, "Close bracket"), "{mode:?}");
            press(&mut window, Key::Escape);
        }

        type_in(&mut window, "1.2");
        assert!(is_disabled(&window, "Decimal point"), "{mode:?}");
        type_in(&mut window, "+3");
        assert_eq!(
            is_disabled(&window, "Decimal point"),
            mode == Mode::Programmer,
            "{mode:?}"
        );
        press(&mut window, Key::Home);
        press(&mut window, Key::ArrowRight);
        assert!(
            is_disabled(&window, "Decimal point"),
            "{mode:?}: old operand"
        );
        press(&mut window, Key::End);
        press(&mut window, Key::Escape);
        type_in(&mut window, "1.2");
        window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        settle(&mut window);
        assert_eq!(
            is_disabled(&window, "Decimal point"),
            mode == Mode::Programmer,
            "{mode:?}: selection replaced"
        );
    }
}

#[test]
fn every_base_is_shown_and_can_be_chosen() {
    let mut window = programmer();
    set_kind(&mut window, Size::Bits8, true);
    click(&mut window, &["1", "6"]);
    for name in [
        "HEX: 10",
        "DEC: 16",
        "OCT: 20",
        "BIN: 0001 0000",
        "Answer: 16",
    ] {
        window.get_by_label(name);
    }
    click(&mut window, &["HEX: 10"]);
    assert_eq!(
        (line(&window).as_str(), base_and_kind(&window).0),
        ("10", Base::Hex)
    );
    click(&mut window, &["Digit F", "Equals"]);
    // Three hex digits do not fit in 8 bits.
    window.get_by_label("10F does not fit in 8 bits");
    click(&mut window, &["Clear", "Digit F", "Digit F"]);
    window.get_by_label("Answer: FF");
    click(&mut window, &["DEC: −1", "Clear"]);
    window.get_by_label("HEX: 0");
}

#[test]
fn size_and_sign_have_keys() {
    let mut window = programmer();
    let mut sizes = Vec::new();
    for size in ["64", "32", "16", "8"] {
        click(&mut window, &[&format!("Word size: {size} bits")]);
        sizes.push(base_and_kind(&window).1.size.bits());
    }
    assert_eq!(sizes, [32, 16, 8, 64]);
    click(&mut window, &["Signed words"]);
    assert!(!base_and_kind(&window).1.signed);
    click(&mut window, &["Unsigned words"]);
    assert!(base_and_kind(&window).1.signed);
}

#[test]
fn the_bit_menus_type_operators() {
    for (menu, name, before, after) in [
        ("Bitwise", "AND", "5", "5 and "),
        ("Bitwise", "OR", "5", "5 or "),
        ("Bitwise", "XOR", "5", "5 xor "),
        ("Bitwise", "NOT", "", "not "),
        ("Bitwise", "NAND", "5", "5 nand "),
        ("Bitwise", "NOR", "5", "5 nor "),
        ("Shift", "Rotate left", "5", "5 rol "),
        ("Shift", "Rotate right", "5", "5 ror "),
        ("Shift", "Shift right, fill with zeros", "5", "5>>>"),
    ] {
        let mut window = programmer();
        type_in(&mut window, before);
        click(&mut window, &[menu, name]);
        assert_eq!(line(&window), after);
        assert!(window.query_by_label(name).is_none(), "still open");
    }
}

#[test]
fn what_was_cut_or_left_over_is_said() {
    let mut window = programmer();
    set_kind(&mut window, Size::Bits8, false);
    type_in(&mut window, "(200+100)>>1=");
    window.get_by_label("Answer: 22");
    window.get_by_label("200+100 = 300, cut to 44");
    type_in(&mut window, "7/2");
    window.get_by_label("7÷2 leaves 1");
    press(&mut window, Key::Escape);
    type_in(&mut window, "200+100+(200+100)-(2-3)");
    // The last bracket had its own value until then.
    press(&mut window, Key::Home);
    window.get_by_label("200+100 = 300, cut to 44, and 3 more");
    act(&mut window, Action::Base(Base::Hex));
    window.get_by_label("C8+64 = 12C, cut to 2C, and 3 more");
    act(&mut window, Action::Base(Base::Binary));
    window.get_by_label("11001000+1100100 = 0x12C, cut to 0x2C, and 3 more");
    press(&mut window, Key::Escape);
    act(&mut window, Action::Base(Base::Hex));
    type_in(&mut window, "0b10=");
    window.get_by_label_contains("0b10 can be hex or binary");
}

#[test]
fn programmer_shortcuts_are_those_of_windows() {
    let mut window = window();
    window.key_press_modifiers(Modifiers::ALT, Key::Num4);
    settle(&mut window);
    assert_eq!(window.state().session().mode(), Mode::Programmer);
    for (key, base) in [
        (Key::F5, Base::Hex),
        (Key::F6, Base::Decimal),
        (Key::F7, Base::Octal),
        (Key::F8, Base::Binary),
    ] {
        press(&mut window, key);
        assert_eq!(base_and_kind(&window).0, base);
    }
    for (key, size) in [
        (Key::F2, Size::Bits32),
        (Key::F3, Size::Bits16),
        (Key::F4, Size::Bits8),
        (Key::F12, Size::Bits64),
    ] {
        press(&mut window, key);
        assert_eq!(base_and_kind(&window).1.size, size);
    }
    let angle = window.state().session().angle();
    window.key_press_modifiers(Modifiers::ALT, Key::Num2);
    settle(&mut window);
    press(&mut window, Key::F4);
    assert_ne!(window.state().session().angle(), angle);
    assert_eq!(base_and_kind(&window).1.size, Size::Bits64);
}

#[test]
fn typed_signs_and_copies_work_in_programmer_mode() {
    let mut window = programmer();
    type_in(&mut window, "12&10|1=");
    assert_eq!(line(&window), "12 and 10 or 1");
    assert_eq!(copied(&mut window).as_deref(), Some("9"));
    press(&mut window, Key::F5);
    assert_eq!(copied(&mut window).as_deref(), Some("0x9"));
    window.key_press_modifiers(Modifiers::COMMAND, Key::M);
    settle(&mut window);
    click(&mut window, &["Memory list", "Recall 9 as m1"]);
    assert_eq!(line(&window), "m1");
    click(&mut window, &["Memory list", "Add to m1"]);
    assert_eq!(
        window.state().session().words().memory()[0].to_string(),
        "18"
    );
}

#[test]
fn keys_after_a_mode_change_go_to_the_new_mode() {
    let mut window = window();
    // The answer is still to come when the mode changes.
    for character in "7*8=+1".chars() {
        window.event(Event::Text(character.into()));
    }
    window.key_press_modifiers(Modifiers::ALT, Key::Num4);
    window.event(Event::Text("5".into()));
    settle(&mut window);
    assert_eq!(
        (window.state().session().mode(), line(&window).as_str()),
        (Mode::Programmer, "5")
    );
    act(&mut window, Action::Mode(Mode::Standard));
    assert_eq!(line(&window), "ans+1");
}

#[test]
fn undo_does_not_mix_up_bases_or_modes() {
    let mut window = programmer();
    type_in(&mut window, "10");
    window.run_steps(120);
    press(&mut window, Key::F5);
    assert_eq!(line(&window), "A");
    window.run_steps(120);
    window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut window);
    assert_eq!(line(&window), "A");
    act(&mut window, Action::Mode(Mode::Standard));
    window.run_steps(120);
    window.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut window);
    assert_eq!(line(&window), "");
}

#[test]
fn everything_fits_the_smallest_window() {
    let (width, height) = (300.0, 460.0);
    let mut window = programmer_with((width, height), Theme::Dark);
    let names = [
        "Digit A",
        "Equals",
        "Bitwise",
        "Memory store",
        "Calculation",
    ];
    let place = |window: &Window| names.map(|name| window.get_by_label(name).rect());
    let before = place(&window);
    let whole = Rect::from_min_size(Default::default(), vec2(width, height));
    for (base, text) in [
        (Base::Binary, "1".repeat(64)),
        (
            Base::Decimal,
            "9223372036854775807×9223372036854775807+7÷2+".repeat(3) + "1",
        ),
        (Base::Hex, "FFFFFFFFFFFFFFFF".into()),
        (Base::Octal, "1".repeat(64)),
        (Base::Binary, format!("{0}+{0}", "1".repeat(63))),
    ] {
        press(&mut window, Key::Escape);
        act(&mut window, Action::Base(base));
        window.event(Event::Paste(text.clone()));
        settle(&mut window);
        press(&mut window, Key::Enter);
        assert_eq!(place(&window), before, "{text}");
        for (painted, place, visible) in painted(&window) {
            // The line scrolls.
            if painted != line(&window).replace('-', "−") {
                let visible = visible.intersect(whole).expand(1.0);
                assert!(visible.contains_rect(place), "{painted} {place}");
            }
        }
    }
}

#[test]
fn the_history_mixes_both_kinds() {
    let mut window = programmer();
    set_kind(&mut window, Size::Bits8, false);
    act(&mut window, Action::Base(Base::Hex));
    type_in(&mut window, "F0+20=");
    act(&mut window, Action::Mode(Mode::Standard));
    type_in(&mut window, "1/8=");
    click(&mut window, &["History"]);
    window.get_by_label("1÷8 = 1/8");
    click(&mut window, &["F0+20 = 10, HEX, 8 bits, unsigned, cut"]);
    window.get_by_label("HEX: 10");
    assert_eq!(line(&window), "F0+20");
    assert!(matches!(
        window.state().session().words().shown(),
        WordShown::Final(_)
    ));
}

/// The painted texts, with the places where they can be seen.
fn painted(window: &Window) -> Vec<(String, Rect, Rect)> {
    let shapes = window.output().shapes.iter();
    let texts = shapes.filter_map(|clipped| match &clipped.shape {
        eframe::egui::Shape::Text(text) => {
            let place = text.galley.rect.translate(text.pos.to_vec2());
            Some((text.galley.text().to_string(), place, clipped.clip_rect))
        }
        _ => None,
    });
    texts.collect()
}

#[test]
fn long_words_are_whole_in_the_lists() {
    let mut window = programmer_with((300.0, 460.0), Theme::Dark);
    act(&mut window, Action::Base(Base::Binary));
    type_in(&mut window, "~0=");
    click(&mut window, &["Memory store"]);
    for list in ["History", "Memory list"] {
        click(&mut window, &["Clear", list]);
        let ones: Vec<_> = painted(&window)
            .into_iter()
            .filter(|(text, ..)| text.starts_with("1111"))
            .collect();
        let count: usize = ones
            .iter()
            .map(|(text, ..)| text.matches('1').count())
            .sum();
        assert_eq!(count, 64, "{list}");
        for (text, place, visible) in ones {
            assert!(
                visible.expand(1.0).contains_rect(place),
                "{list}: {text} {place} {visible}"
            );
        }
        press(&mut window, Key::Escape);
    }
}

#[test]
fn programmer_mode_is_idle_too() {
    let mut window = programmer();
    type_in(&mut window, "12&10=");
    window.run_steps(60);
    let output = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
    assert_eq!(output, Duration::MAX, "it asked for another frame");
}

#[test]
fn pictures_of_the_programmer_mode() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = programmer_with((340.0, 580.0), theme);
        act(&mut window, Action::Base(Base::Hex));
        type_in(&mut window, "DEADBEEF&FFFF0000=");
        window.snapshot(format!("programmer-hex-{name}"));
        act(&mut window, Action::Base(Base::Binary));
        type_in(&mut window, "~0x123456789ABCDEF=");
        window.snapshot(format!("programmer-binary-{name}"));
        act(&mut window, Action::Base(Base::Decimal));
        set_kind(&mut window, Size::Bits8, false);
        type_in(&mut window, "(200+100)>>1=");
        window.snapshot(format!("programmer-notes-{name}"));
        click(&mut window, &["Bitwise"]);
        window.snapshot(format!("programmer-menu-{name}"));
        press(&mut window, Key::Escape);
        click(&mut window, &["History"]);
        window.snapshot(format!("programmer-history-{name}"));
        all.extend_harness(&mut window);
    }
    let mut window = programmer_with((300.0, 460.0), Theme::Dark);
    act(&mut window, Action::Base(Base::Binary));
    type_in(
        &mut window,
        "0x7FFFFFFFFFFFFFFF*0x7FFFFFFFFFFFFFFF+0b111/0b10",
    );
    window.snapshot("programmer-smallest");
    all.extend_harness(&mut window);
}

#[test]
fn bits_can_be_seen_and_flipped() {
    let mut window = programmer();
    set_kind(&mut window, Size::Bits8, false);
    type_in(&mut window, "6=");
    click(&mut window, &["Bits"]);
    assert!(window.query_by_label("Equals").is_none());
    for name in ["Bit 0: 0", "Bit 1: 1", "Bit 2: 1", "Bit 3: 0"] {
        window.get_by_label(name);
    }
    for bit in 0..64 {
        let name = format!("Bit {bit}: {}", (6_u64 >> bit) & 1);
        assert_eq!(is_disabled(&window, &name), bit >= 8, "{name}");
    }
    click(&mut window, &["Bit 3: 0"]);
    window.get_by_label("Bit 3: 1");
    assert_eq!(
        (line(&window).as_str(), answer(&window).as_str()),
        ("14", "14")
    );
    // Typing goes on.
    type_in(&mut window, "+1");
    assert_eq!(line(&window), "14+1");
    window.get_by_label("Bit 0: 1");
    // An unfinished line has no bits to flip.
    type_in(&mut window, "+");
    assert!(is_disabled(&window, "Bit 0: 0"));
    click(&mut window, &["Keypad", "1"]);
    assert_eq!(line(&window), "14+1+1");
}

#[test]
fn every_bit_works_with_the_keyboard() {
    let mut window = programmer_with((300.0, 460.0), Theme::Dark);
    act(&mut window, Action::Base(Base::Hex));
    click(&mut window, &["Bits"]);
    for bit in (0..64).rev() {
        tab_to(&mut window, &format!("Bit {bit}: 0"));
        press(&mut window, Key::Space);
        // The focus stays, so that a second press takes it back.
        assert!(
            window
                .get_by_label(&format!("Bit {bit}: 1"))
                .accesskit_node()
                .is_focused()
        );
    }
    assert_eq!(answer(&window), "0xFFFFFFFFFFFFFFFF");
    let bits: Vec<_> = (0..64)
        .map(|bit| window.get_by_label(&format!("Bit {bit}: 1")).rect())
        .collect();
    let whole = Rect::from_min_size(Default::default(), vec2(300.0, 460.0));
    for (index, rect) in bits.iter().enumerate() {
        assert!(whole.contains_rect(*rect) && rect.width() > 14.0 && rect.height() > 20.0);
        assert!(
            bits[..index]
                .iter()
                .all(|other| !other.shrink(0.5).intersects(*rect))
        );
    }
}

#[test]
fn choosing_keys_or_bits_closes_a_list() {
    let mut window = programmer();
    click(&mut window, &["History", "Bits"]);
    window.get_by_label("Bit 0: 0");
    click(&mut window, &["History", "Keypad"]);
    window.get_by_label("Equals");
}

#[test]
fn pictures_of_the_bits() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = programmer_with((340.0, 580.0), theme);
        act(&mut window, Action::Base(Base::Hex));
        act(&mut window, Action::Size(Size::Bits32));
        type_in(&mut window, "DEADBEEF=");
        click(&mut window, &["Bits"]);
        window.snapshot(format!("programmer-bits-{name}"));
        all.extend_harness(&mut window);
    }
}

#[test]
fn signed_notes_tell_the_values_apart() {
    let mut window = programmer();
    set_kind(&mut window, Size::Bits8, true);
    act(&mut window, Action::Base(Base::Hex));
    type_in(&mut window, "7F+1=");
    window.get_by_label("7F+1 = 80, cut to −80");
    window.get_by_label("DEC: −128");
    act(&mut window, Action::Base(Base::Octal));
    window.get_by_label("177+1 = 200, cut to −200");
    act(&mut window, Action::Base(Base::Binary));
    window.get_by_label("1111111+1 = 0x80, cut to −0x80");
    act(&mut window, Action::Base(Base::Decimal));
    window.get_by_label("127+1 = 128, cut to −128");
}

#[test]
fn a_number_that_was_refused_is_named_after_a_base_change() {
    let mut window = programmer();
    set_kind(&mut window, Size::Bits8, true);
    type_in(&mut window, "200");
    act(&mut window, Action::Base(Base::Hex));
    window.get_by_label("Answer: C8");
    window.get_by_label("200 was not valid before the base changed");
    type_in(&mut window, "+80");
    window.get_by_label("200 was not valid before the base changed, and 1 more");
}

fn converter_with(size: (f32, f32), theme: Theme) -> Window {
    let mut window = window_with(size, theme);
    act(&mut window, Action::Mode(Mode::Converter));
    window
}

fn converter() -> Window {
    converter_with((340.0, 580.0), Theme::Dark)
}

/// The symbols of the chosen units.
fn pair(window: &Window) -> (&'static str, &'static str) {
    let pair = window.state().session().pair();
    (pair.from.symbol(), pair.to.symbol())
}

fn choose(window: &mut Window, quantity: Quantity, from: &str, to: &str) {
    act(window, Action::From(quantity.unit(from).unwrap()));
    act(window, Action::To(quantity.unit(to).unwrap()));
}

#[test]
fn units_are_chosen_from_menus() {
    let mut window = window();
    click(&mut window, &["Menu", "Converter"]);
    window.get_by_label("Quantity: Length");
    window.key_press_modifiers(Modifiers::ALT, Key::Num1);
    settle(&mut window);
    assert!(window.query_by_label("Quantity: Length").is_none());
    window.key_press_modifiers(Modifiers::ALT, Key::Num6);
    settle(&mut window);
    click(&mut window, &["Quantity: Length"]);
    for quantity in Quantity::ALL {
        window.get_by_label(quantity.name());
    }
    click(&mut window, &["Data", "From: Gigabytes"]);
    // The chosen one can be seen at once, and the others by scrolling.
    let list = window.get_by_label("Gigabytes").rect();
    assert!(window.get_by_label("Quantity: Data").rect().top() < list.top());
    assert!(list.bottom() < 580.0);
    click(&mut window, &["Terabytes", "To: Gibibytes", "Mebibytes"]);
    assert_eq!(pair(&window), ("TB", "MiB"));
    type_in(&mut window, "1");
    window.get_by_label("Answer: 953,674.31640625");
    window.get_by_label("Gigabytes: 1,000");
}

#[test]
fn every_key_of_the_converter_works() {
    for key in keypad::CONVERTER.iter().flatten() {
        let mut window = converter();
        type_in(&mut window, &typed_before(key.name, "2"));
        click(&mut window, &[key.name]);
        let expected = match key.name {
            "Backspace" | "Clear" => "",
            "Equals" => "2",
            "Multiply" => "2×",
            "Divide" => "2÷",
            "Add" => "2+",
            "Subtract" => "2-",
            "Close bracket" => "(2)",
            _ => match key.label {
                keypad::Label::Text(text) => &format!("2{text}"),
                label => panic!("{label:?}"),
            },
        };
        assert_eq!(line(&window), expected, "{}", key.name);
        assert_eq!(is_final(&window), key.name == "Equals");
    }
}

#[test]
fn a_value_of_the_list_becomes_the_answer() {
    let mut window = converter();
    choose(&mut window, Quantity::Length, "ft", "cm");
    type_in(&mut window, "5+1/3");
    window.get_by_label("Answer: 162.56");
    // An exact decimal says it all.
    assert!(window.query_by_label("Also: 4064/25").is_none());
    click(&mut window, &["Inches: 64"]);
    window.get_by_label("Answer: 64");
    window.get_by_label("Centimeters: 162.56");
    assert!(window.query_by_label("Inches: 64").is_none());
    click(&mut window, &["Swap units"]);
    assert_eq!(line(&window), "5+1÷3");
    assert_eq!(pair(&window), ("in", "ft"));
    choose(&mut window, Quantity::Length, "in", "cm");
    press(&mut window, Key::Escape);
    type_in(&mut window, "1/3");
    window.get_by_label("Answer: 0.8466666666666667…");
    window.get_by_label("Also: 127/150");
    for key in [Key::F3, Key::F4, Key::F5] {
        let before = window.state().session().angle();
        press(&mut window, key);
        assert_eq!(window.state().session().angle(), before);
    }
}

#[test]
fn units_wait_for_what_was_typed_before() {
    let mut window = converter();
    for text in ["5", "=", "+", "1"] {
        window.event(Event::Text(text.into()));
    }
    window.step();
    window.get_by_label("Swap units").click();
    settle(&mut window);
    assert_eq!(
        (line(&window).as_str(), pair(&window)),
        ("ans+1", ("cm", "in"))
    );
    click(&mut window, &["History"]);
    window.get_by_label("5 = 12.7, in → cm");
}

#[test]
fn a_converted_entry_opens_the_converter() {
    for mode in [Mode::Standard, Mode::Programmer, Mode::Converter] {
        let mut window = converter();
        type_in(&mut window, "5=");
        act(&mut window, Action::Quantity(Quantity::Time));
        act(&mut window, Action::Mode(mode));
        click(&mut window, &["History", "5 = 12.7, in → cm"]);
        window.get_by_label("Quantity: Length");
        window.get_by_label("Answer: 12.7");
        window.get_by_label("Meters: 0.127");
        assert!(is_final(&window));
    }
}

#[test]
fn the_converter_can_be_the_mode_at_the_start() {
    let mut window = window();
    click(
        &mut window,
        &["Menu", "Settings", "Start in converter mode"],
    );
    let text = window.state().session().to_text();
    assert_eq!(Session::from_text(&text).mode(), Mode::Converter);
}

#[test]
fn the_converter_works_without_a_mouse() {
    let mut window = converter();
    tab_to(&mut window, "From: Inches");
    press(&mut window, Key::Enter);
    press(&mut window, Key::ArrowDown);
    press(&mut window, Key::Enter);
    assert_eq!(pair(&window), ("ft", "cm"));
    tab_to(&mut window, "To: Centimeters");
    press(&mut window, Key::Space);
    press(&mut window, Key::ArrowUp);
    press(&mut window, Key::ArrowUp);
    press(&mut window, Key::Enter);
    assert_eq!(pair(&window), ("ft", "µm"));
    type_in(&mut window, "3");
    assert_eq!(line(&window), "3");
    tab_to(&mut window, "Swap units");
    press(&mut window, Key::Enter);
    // The last value of the list is scrolled to.
    tab_to(&mut window, "Nautical miles: 1.619870410367171…e−9");
    press(&mut window, Key::Enter);
    assert_eq!(pair(&window), ("µm", "nmi"));
    tab_to(&mut window, "Quantity: Length");
    press(&mut window, Key::Enter);
    press(&mut window, Key::ArrowUp);
    press(&mut window, Key::ArrowDown);
    press(&mut window, Key::ArrowDown);
    press(&mut window, Key::Enter);
    window.get_by_label("Quantity: Volume");
    assert_eq!(line(&window), "3");
    type_in(&mut window, "×(");
    for key in keypad::CONVERTER.iter().flatten() {
        tab_to(&mut window, key.name);
    }
}

#[test]
fn every_unit_fits_the_smallest_window() {
    let (width, height) = (300.0, 460.0);
    let mut window = with_rates((width, height), Theme::Dark);
    let settings = Settings {
        digits: 50,
        ..window.state().session().settings().clone()
    };
    act(&mut window, Action::Change(settings));
    let place = |window: &Window| -> Vec<Rect> {
        let keys = keypad::CONVERTER.iter().flatten();
        keys.map(|key| window.get_by_label(key.name).rect())
            .collect()
    };
    let before = place(&window);
    assert!(before.iter().all(|key| key.height() >= 28.0), "{before:?}");
    let whole = Rect::from_min_size(Default::default(), vec2(width, height));
    for text in ["√(2)×10^30", "1/3^50", "1"] {
        press(&mut window, Key::Escape);
        window.event(Event::Paste(text.into()));
        settle(&mut window);
        for quantity in Quantity::ALL {
            let mut by_length: Vec<_> = quantity.units().iter().collect();
            by_length.sort_by_key(|unit| unit.name().len());
            let [.., to, from] = by_length[..] else {
                panic!()
            };
            choose(&mut window, quantity, from.symbol(), to.symbol());
            assert_eq!(place(&window), before, "{quantity:?}");
            let main = window.state().answer_area();
            let mut symbols = 0;
            for (painted, place, visible) in painted(&window) {
                // The line and the answer scroll, and so does the list from top to bottom.
                if painted == line(&window) || main.y_range().contains(place.center().y) {
                    continue;
                }
                let sides = visible.intersect(whole).expand(1.0).x_range();
                assert!(
                    sides.contains(place.left()) && sides.contains(place.right()),
                    "{quantity:?}: {painted} {place}"
                );
                let is_symbol = quantity.unit(&painted).is_some();
                symbols += usize::from(is_symbol && visible.contains_rect(place));
            }
            // The day of the rates takes a row.
            let most = if quantity == Quantity::Currency { 4 } else { 6 };
            assert!(
                symbols >= most.min(quantity.units().len() - 2),
                "{quantity:?}: {symbols}"
            );
        }
    }
}

#[test]
fn every_unit_can_be_written() {
    let window = converter();
    let units = Quantity::ALL.iter().flat_map(|quantity| quantity.units());
    let texts = units.flat_map(|unit| [unit.name(), unit.symbol()]);
    let all: String = texts.chain(["→…"]).collect();
    let font = eframe::egui::FontId::proportional(14.0);
    window.ctx.fonts_mut(|fonts| {
        for character in all.chars() {
            assert!(fonts.has_glyph(&font, character), "{character}");
        }
    });
}

#[test]
fn the_converter_is_idle_too() {
    let mut window = converter();
    type_in(&mut window, "5+1/3=");
    click(&mut window, &["Swap units"]);
    std::thread::sleep(Duration::from_millis(100));
    window.run_steps(60);
    let output = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
    assert_eq!(output, Duration::MAX, "it asked for another frame");
}

#[test]
fn pictures_of_the_converter() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = converter_with((340.0, 580.0), theme);
        choose(&mut window, Quantity::Length, "ft", "cm");
        type_in(&mut window, "5+1/3=");
        window.snapshot(format!("converter-length-{name}"));
        click(&mut window, &["History"]);
        window.snapshot(format!("converter-history-{name}"));
        press(&mut window, Key::Escape);
        press(&mut window, Key::Escape);
        act(&mut window, Action::Quantity(Quantity::Volume));
        type_in(&mut window, "2.5");
        let list = window
            .get_by_label("Milliliters: 9,463.52946")
            .rect()
            .center();
        window.event(Event::PointerMoved(list));
        window.event(Event::MouseWheel {
            source: eframe::egui::MouseWheelSource::Wheel,
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            phase: eframe::egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        });
        window.run_steps(60);
        window.event(Event::PointerGone);
        settle(&mut window);
        window.snapshot(format!("converter-volume-{name}"));
        press(&mut window, Key::Escape);
        act(&mut window, Action::Quantity(Quantity::Temperature));
        type_in(&mut window, "-300=");
        window.snapshot(format!("converter-mistake-{name}"));
        press(&mut window, Key::Escape);
        type_in(&mut window, "21.5");
        window.snapshot(format!("converter-temperature-{name}"));
        click(&mut window, &["Quantity: Temperature"]);
        window.snapshot(format!("converter-quantities-{name}"));
        all.extend_harness(&mut window);
    }
    let mut window = converter_with((300.0, 460.0), Theme::Dark);
    choose(&mut window, Quantity::Volume, "imp fl oz", "US fl oz");
    type_in(&mut window, "√(2)");
    window.snapshot("converter-smallest");
    all.extend_harness(&mut window);
}

fn right_click(window: &mut Window, name: &str) {
    window.get_by_label(name).click_secondary();
    settle(window);
}

/// Clicks a line of a menu. Returns what was copied then.
fn copied_by(window: &mut Window, name: &str) -> Option<String> {
    window.get_by_label(name).click();
    let mut copied = None;
    for _ in 0..4 {
        window.step();
        for command in &window.output().platform_output.commands {
            if let eframe::egui::OutputCommand::CopyText(text) = command {
                copied = Some(text.clone());
            }
        }
    }
    settle(window);
    copied
}

#[test]
fn a_right_click_copies_the_answer() {
    for (mode, text, name, expected) in [
        (Mode::Standard, "1/3", "Answer: 1/3", "1/3"),
        (Mode::Scientific, "1234*1000", "Answer: 1234000", "1234000"),
        (Mode::Programmer, "2*600", "Answer: 1,200", "1200"),
        (
            Mode::Converter,
            "1/3",
            "Answer: 0.8466666666666667…",
            "0.8466666666666667",
        ),
    ] {
        for is_small in [false, true] {
            if is_small && mode != Mode::Standard {
                continue;
            }
            let mut window = window();
            act(&mut window, Action::Mode(mode));
            if is_small {
                click(&mut window, &["Keep on top"]);
            }
            right_click(&mut window, "Calculation");
            assert!(
                window.query_by_label("Copy").is_none(),
                "{mode:?}: on the line"
            );
            type_in(&mut window, text);
            let before = line(&window);
            window.get_by_label(name).click();
            settle(&mut window);
            assert!(window.query_by_label("Copy").is_none());
            // What is selected in the line makes no difference.
            window.key_press_modifiers(Modifiers::COMMAND, Key::A);
            settle(&mut window);
            right_click(&mut window, name);
            assert_eq!(
                copied_by(&mut window, "Copy").as_deref(),
                Some(expected),
                "{mode:?}"
            );
            assert!(
                window.query_by_label("Copy").is_none(),
                "the menu is closed"
            );
            right_click(&mut window, name);
            window.get_by_label("Copy");
            press(&mut window, Key::Escape);
            assert!(window.query_by_label("Copy").is_none());
            assert_eq!(line(&window), before);
        }
    }
}

#[test]
fn a_right_click_copies_a_value_of_the_list() {
    let mut window = converter();
    type_in(&mut window, "1/3=");
    let before = pair(&window);
    right_click(&mut window, "Yards: 0.009259259259259259…");
    assert_eq!(
        copied_by(&mut window, "Copy").as_deref(),
        Some("0.009259259259259259")
    );
    assert_eq!(pair(&window), before);
}

#[test]
fn nothing_is_copied_where_nothing_is() {
    let mut window = window();
    right_click(&mut window, "Answer: 0");
    assert!(window.query_by_label("Copy").is_none());
    act(&mut window, Action::Mode(Mode::Converter));
    act(&mut window, Action::Quantity(Quantity::Temperature));
    type_in(&mut window, "-300=");
    right_click(&mut window, "Nothing is colder than −273.15 °C");
    right_click(&mut window, "Kelvins: no value");
    assert!(window.query_by_label("Copy").is_none());
}

#[test]
fn a_large_answer_still_scrolls() {
    let mut window = window();
    let terms: String = (1..40).map(|n| format!("x^{n}+")).collect();
    window.event(Event::Paste(terms + "1"));
    settle(&mut window);
    let left = |window: &Window| {
        let area = window.state().answer_area().y_range();
        let texts = painted(window).into_iter();
        let texts = texts.filter(|(_, place, _)| area.contains(place.center().y));
        let sides = texts.map(|(_, place, _)| place.left());
        sides.fold(f32::MAX, f32::min)
    };
    let before = left(&window);
    let place = window.state().answer_area().center() - vec2(0.0, 20.0);
    window.event(Event::PointerMoved(place));
    window.event(Event::MouseWheel {
        source: eframe::egui::MouseWheelSource::Wheel,
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(-200.0, 0.0),
        phase: eframe::egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    window.run_steps(60);
    assert!(left(&window) < before - 100.0, "{before} {}", left(&window));
}

fn set_digits(window: &mut Window, digits: usize) {
    let settings = Settings {
        digits,
        ..window.state().session().settings().clone()
    };
    act(window, Action::Change(settings));
}

/// A long answer scrolls, but only in its own place.
#[test]
fn a_long_answer_does_not_cover_the_units() {
    for size in [
        (300.0, 460.0),
        (340.0, 460.0),
        (300.0, 520.0),
        (340.0, 580.0),
    ] {
        for digits in [16, 24, 50] {
            let mut window = converter_with(size, Theme::Dark);
            set_digits(&mut window, digits);
            type_in(&mut window, "1/7=");
            for (name, down) in [
                ("From: Inches", 0.9),
                ("To: Centimeters", 0.1),
                ("To: Centimeters", 0.5),
            ] {
                let button = window.get_by_label(name).rect();
                let place = button.center_top() + vec2(0.0, down * button.height());
                window.drag_at(place);
                window.drop_at(place);
                settle(&mut window);
                assert!(
                    window.query_by_label("Kilometers").is_some(),
                    "{name} at {down} in {size:?} with {digits} digits"
                );
                press(&mut window, Key::Escape);
            }
        }
    }
}

/// A number that is cut between two groups of digits would look like a smaller one.
#[test]
fn long_numbers_are_not_cut_in_the_lists() {
    for mode in [Mode::Converter, Mode::Standard] {
        let mut window = window();
        act(&mut window, Action::Mode(mode));
        set_digits(&mut window, 50);
        choose(&mut window, Quantity::Length, "km", "nm");
        type_in(&mut window, "10^49+7=");
        window.key_press_modifiers(Modifiers::COMMAND, Key::M);
        settle(&mut window);
        for panel in [abacus::ui::Panel::History, abacus::ui::Panel::Memory] {
            let list = if panel == abacus::ui::Panel::History {
                "History"
            } else {
                "Recall"
            };
            if panel == abacus::ui::Panel::History {
                click(&mut window, &["History"]);
            } else {
                window.set_size(vec2(700.0, 580.0));
                settle(&mut window);
                click(&mut window, &["Memory"]);
            }
            let answer = window.state().answer_area();
            // The memory is beside the converter, which has a list of its own.
            let left = if list == "History" { 0.0 } else { 400.0 };
            let texts = painted(&window).into_iter();
            let numbers: Vec<_> = texts
                .filter(|(text, place, _)| {
                    (text.starts_with("1.0") || text.starts_with("1,0"))
                        && !answer.intersects(*place)
                        && place.left() > left
                })
                .collect();
            assert!(!numbers.is_empty(), "{mode:?} {list}");
            for (text, place, visible) in numbers {
                assert!(
                    visible.expand(1.0).contains_rect(place),
                    "{mode:?} {list}: {text}"
                );
                let power = if mode == Mode::Converter {
                    "…e61"
                } else {
                    "…e49"
                };
                assert!(text.ends_with(power), "{mode:?} {list}: {text}");
            }
        }
    }
}

fn graphing_with(size: (f32, f32), theme: Theme) -> Window {
    let mut window = window_with(size, theme);
    act(&mut window, Action::Mode(Mode::Graphing));
    window
}

fn graphing(lines: &[&str]) -> Window {
    let mut window = graphing_with((340.0, 580.0), Theme::Dark);
    type_lines(&mut window, lines);
    window
}

fn type_lines(window: &mut Window, lines: &[&str]) {
    for (index, text) in lines.iter().enumerate() {
        if index > 0 {
            click(window, &["Add a curve"]);
        }
        type_in(window, text);
    }
}

fn graph_place(window: &Window) -> Rect {
    window.get_by_label("Graph").rect()
}

/// Where a point of the plane is in the window.
fn at(window: &Window, x: f64, y: f64) -> Pos2 {
    let [x, y] = window.state().session().graph().view().place([x, y]);
    graph_place(window).min + vec2(x as f32, y as f32)
}

/// The point of the plane at a place in the window.
fn under(window: &Window, place: Pos2) -> [f64; 2] {
    let place = place - graph_place(window).min;
    let view = window.state().session().graph().view();
    view.point([place.x.into(), place.y.into()])
}

/// The curves that were drawn, piece by piece, with their colors.
fn drawn_curves(window: &Window) -> Vec<(Vec<Pos2>, Color32)> {
    let shapes = window.output().shapes.iter();
    let curves = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Path(path) if path.stroke.width == 2.0 && !path.closed => {
            let ColorMode::Solid(color) = path.stroke.color else {
                return None;
            };
            Some((path.points.clone(), color))
        }
        _ => None,
    });
    curves.collect()
}

/// How near the drawn curves come to a place.
fn distance(window: &Window, place: Pos2) -> f32 {
    let curves = drawn_curves(window);
    let parts = curves.iter().flat_map(|(points, _)| points.windows(2));
    let distances = parts.map(|part| {
        let along = part[1] - part[0];
        let t = (place - part[0]).dot(along) / along.length_sq().max(1e-9);
        (part[0] + t.clamp(0.0, 1.0) * along).distance(place)
    });
    distances.fold(f32::INFINITY, f32::min)
}

fn drag(window: &mut Window, from: Pos2, by: Vec2) {
    window.drag_at(from);
    window.run();
    for part in [0.3, 0.7, 1.0] {
        window.hover_at(from + part * by);
        window.run();
    }
    window.drop_at(from + by);
    settle(window);
}

fn turn_wheel(window: &mut Window, place: Pos2, lines: f32) {
    window.hover_at(place);
    window.run();
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, lines),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    window.event(wheel);
    settle(window);
}

#[test]
fn graphs_are_a_mode() {
    let mut window = window();
    click(&mut window, &["Menu", "Graphing"]);
    assert_eq!(window.state().session().mode(), Mode::Graphing);
    window.get_by_label("Graph");
    window.key_press_modifiers(Modifiers::ALT, Key::Num1);
    settle(&mut window);
    window.key_press_modifiers(Modifiers::ALT, Key::Num3);
    settle(&mut window);
    window.get_by_label("Graph");
    click(&mut window, &["Menu", "Settings", "Start in graphing mode"]);
    let settings = window.state().session().settings();
    assert_eq!(settings.start_mode, Some(Mode::Graphing));
}

#[test]
fn curves_are_drawn_while_they_are_typed() {
    let mut window = graphing(&["x^2"]);
    let place = at(&window, 2.0, 4.0);
    assert!(distance(&window, place) < 1.0);
    // `=` belongs to the line here.
    press(&mut window, Key::Escape);
    type_in(&mut window, "y=x/2");
    assert_eq!(line(&window), "y=x÷2");
    assert!(distance(&window, at(&window, 6.0, 3.0)) < 1.0);
    press(&mut window, Key::Escape);
    assert!(drawn_curves(&window).is_empty());
    type_in(&mut window, "1/x");
    let gap = at(&window, 0.0, 0.0).x;
    let is_across = |part: &[Pos2]| (part[0].x - gap) * (part[1].x - gap) <= 0.0;
    let curves = drawn_curves(&window);
    assert!(curves.len() >= 2);
    assert!(
        curves
            .iter()
            .all(|(points, _)| !points.windows(2).any(is_across))
    );
}

#[test]
fn the_graph_is_moved_by_dragging() {
    let mut window = graphing(&["x"]);
    let from = at(&window, 3.0, 5.0);
    let point = under(&window, from);
    drag(&mut window, from, vec2(-60.0, 45.0));
    let now = under(&window, from + vec2(-60.0, 45.0));
    let step = window.state().session().graph().view().scale[0];
    for axis in 0..2 {
        assert!((now[axis] - point[axis]).abs() < step, "{point:?} {now:?}");
    }
    assert!(distance(&window, at(&window, 7.0, 7.0)) < 1.0);
    // The pointer has left the graph before the button is let go.
    let middle = graph_place(&window).center();
    drag(&mut window, middle + vec2(30.0, 30.0), vec2(0.0, 900.0));
    let before = *window.state().session().graph().view();
    window.hover_at(middle);
    settle(&mut window);
    assert_eq!(*window.state().session().graph().view(), before);
}

#[test]
fn the_wheel_and_a_pinch_zoom_at_the_pointer() {
    let mut window = graphing(&["x"]);
    let place = at(&window, 4.0, 3.0);
    for (is_pinch, amount) in [(false, 3.0), (false, -5.0), (true, 1.5), (true, 0.5)] {
        let before = window.state().session().graph().view().scale;
        let point = under(&window, place);
        if is_pinch {
            window.hover_at(place);
            window.run();
            window.event(Event::Zoom(amount));
            settle(&mut window);
        } else {
            turn_wheel(&mut window, place, amount);
        }
        let after = window.state().session().graph().view().scale;
        let is_closer = after[0] < before[0];
        assert_eq!(is_closer, amount > 1.0, "{amount}");
        assert!((after[0] / after[1] - 1.0).abs() < 1e-9);
        let now = under(&window, place);
        assert!((now[0] - point[0]).abs() < after[0], "{point:?} {now:?}");
        assert!((now[1] - point[1]).abs() < after[1]);
    }
}

#[test]
fn an_axis_is_stretched_alone() {
    let mut window = graphing(&["x"]);
    let first = window.state().session().graph().view().scale;
    let place = at(&window, 6.0, 0.0) + vec2(0.0, 6.0);
    drag(&mut window, place, vec2(40.0, 0.0));
    let scale = window.state().session().graph().view().scale;
    assert!(
        scale[0] < 0.9 * first[0] && scale[1] == first[1],
        "{scale:?}"
    );
    let place = at(&window, 0.0, 6.0) - vec2(6.0, 0.0);
    drag(&mut window, place, vec2(0.0, 40.0));
    let both = window.state().session().graph().view().scale;
    assert!(both[1] > 1.1 * scale[1] && both[0] == scale[0], "{both:?}");
}

#[test]
fn everything_can_be_shown() {
    let mut window = graphing(&["(x-30)^2-5"]);
    assert!(drawn_curves(&window).is_empty());
    click(&mut window, &["Show everything"]);
    let place = at(&window, 30.0, -5.0);
    assert!(graph_place(&window).contains(place) && distance(&window, place) < 1.0);
}

#[test]
fn unfinished_lines_keep_a_dim_curve() {
    let mut window = graphing(&["x^2"]);
    let color = drawn_curves(&window)[0].1;
    type_in(&mut window, "+");
    let curves = drawn_curves(&window);
    assert!(!curves.is_empty() && curves.iter().all(|(_, now)| *now != color));
    assert!(window.query_by_label_contains("missing").is_none());
    press(&mut window, Key::Enter);
    window.get_by_label("Something is missing at the end");
    type_in(&mut window, "1");
    assert!(window.query_by_label_contains("missing").is_none());
    assert_eq!(drawn_curves(&window)[0].1, color);
}

#[test]
fn angles_are_in_radians_and_that_is_said() {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Graphing));
    assert_eq!(window.state().session().angle(), AngleUnit::Degrees);
    window.get_by_label("Angles are in radians");
    type_in(&mut window, "5sin(x)");
    let place = at(&window, std::f64::consts::FRAC_PI_2, 5.0);
    assert!(distance(&window, place) < 1.0);
}

#[test]
fn a_dot_hides_its_curve() {
    let mut window = graphing(&["x", "5"]);
    let all = drawn_curves(&window).len();
    click(&mut window, &["Hide curve 1"]);
    assert!(drawn_curves(&window).len() < all);
    assert!(distance(&window, at(&window, -5.0, -5.0)) > 20.0);
    click(&mut window, &["Show curve 1"]);
    assert_eq!(drawn_curves(&window).len(), all);
}

fn lines(window: &Window) -> Vec<String> {
    let lines = window.state().session().graph().lines().iter();
    lines.map(|line| line.text().to_string()).collect()
}

#[test]
fn a_menu_changes_the_lines() {
    let mut window = graphing(&["x^2-2", "5"]);
    click(&mut window, &["Menu of curve 1", "Show the derivative"]);
    assert_eq!(lines(&window), ["x^2-2", "2x", "5"]);
    type_in(&mut window, "+1");
    assert_eq!(lines(&window), ["x^2-2", "2x+1", "5"]);
    click(&mut window, &["Menu of curve 1", "Remove"]);
    assert_eq!(lines(&window), ["2x+1", "5"]);
    click(&mut window, &["Curve 2: 5"]);
    type_in(&mut window, "x");
    assert_eq!(lines(&window), ["2x+1", "5x"]);
    window.get_by_label("Menu of curve 2").click();
    settle(&mut window);
    window.get_by_label("Copy the line").click();
    window.step();
    let commands = &window.output().platform_output.commands;
    let is_copied = |command: &eframe::egui::OutputCommand| matches!(command, eframe::egui::OutputCommand::CopyText(text) if text == "5x");
    assert!(commands.iter().any(is_copied));
}

#[test]
fn ranges_can_be_typed_or_clicked() {
    let mut window = graphing(&["r=θ"]);
    assert_eq!(line(&window), "r=θ");
    let range = |window: &Window| window.state().session().graph().lines()[0].range().clone();
    click(&mut window, &["To: 2π"]);
    press(&mut window, Key::Home);
    press(&mut window, Key::Delete);
    type_in(&mut window, "4");
    assert_eq!(range(&window), ["0", "4π"]);
    // Halfway, the last range stays.
    press(&mut window, Key::End);
    type_in(&mut window, "+");
    assert_eq!(range(&window), ["0", "4π"]);
    press(&mut window, Key::Enter);
    window.get_by_label("To: 4π");
    assert_eq!(line(&window), "r=θ");
    // With the mouse alone.
    click(&mut window, &["Keypad", "From: 0", "Backspace", "Pi"]);
    assert_eq!(range(&window), ["π", "4π"]);
    press(&mut window, Key::Escape);
    type_in(&mut window, "+1");
    assert_eq!(
        (line(&window).as_str(), range(&window)[0].as_str()),
        ("r=θ+1", "π")
    );
}

#[test]
fn every_key_of_the_graph_works() {
    let mut window = graphing(&["x"]);
    let height = graph_place(&window).height();
    click(&mut window, &["Keypad"]);
    let smaller = graph_place(&window).height();
    assert!(smaller < height && smaller > 100.0);
    for key in keypad::GRAPHING.iter().flatten() {
        press(&mut window, Key::Escape);
        type_in(&mut window, &typed_before(key.name, ""));
        click(&mut window, &[key.name]);
        let typed = line(&window);
        let shown = match key.label {
            keypad::Label::Text(")") => "()",
            keypad::Label::Text(text) => text,
            _ => match key.name {
                "Add" => "+",
                "Subtract" => "-",
                "Multiply" => "×",
                "Divide" => "÷",
                "Power" => "^",
                "Square root" => "√(",
                "Pi" => "π",
                "Theta" => "θ",
                other => panic!("{other}"),
            },
        };
        assert_eq!(typed, shown);
    }
    press(&mut window, Key::Escape);
    click(&mut window, &["y or r equals", "Trigonometry", "sin", "x"]);
    assert_eq!(line(&window), "=sin(x");
    click(&mut window, &["Backspace", "Functions", "abs"]);
    assert_eq!(line(&window), "=sin(abs(");
    click(&mut window, &["Keypad"]);
    assert_eq!(graph_place(&window).height(), height);
}

#[test]
fn every_sign_of_the_graph_can_be_written() {
    let window = graphing(&[]);
    // The fonts of egui, which come last, look different.
    let ours = |family: FontFamily| {
        window.ctx.fonts_mut(|fonts| {
            let all = &fonts.definitions().families[&family];
            all.iter().take(2).cloned().collect::<Vec<_>>()
        })
    };
    let ctx = eframe::egui::Context::default();
    let mut fonts = window.ctx.fonts_mut(|fonts| fonts.definitions().clone());
    fonts
        .families
        .insert(FontFamily::Proportional, ours(FontFamily::Proportional));
    ctx.set_fonts(fonts);
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear();
    let font = eframe::egui::FontId::proportional(14.0);
    ctx.fonts_mut(|fonts| {
        for character in "0123456789.,()+−×÷^√πθxyrte=…→|′".chars() {
            assert!(fonts.has_glyph(&font, character), "{character}");
        }
    });
}

#[test]
fn graphs_fit_the_smallest_window() {
    let (width, height) = (300.0, 460.0);
    let mut window = graphing_with((width, height), Theme::Dark);
    type_lines(&mut window, &["x^2-2", "sin(x)", "r=1+cos(θ)"]);
    let whole = Rect::from_min_size(Default::default(), vec2(width, height));
    let check = |window: &Window| {
        for (text, place, visible) in painted(window) {
            let visible = visible.intersect(whole).expand(1.0);
            assert!(
                visible.contains_rect(place) || !visible.intersects(place),
                "{text} {place}"
            );
        }
        assert!(whole.contains_rect(window.get_by_label("Angles are in radians").rect()));
        assert!(whole.contains_rect(graph_place(window)));
    };
    check(&window);
    assert!(graph_place(&window).height() >= 150.0);
    for name in ["Curve 1: x^2-2", "Curve 2: sin(x)"] {
        assert!(whole.contains_rect(window.get_by_label(name).rect()));
    }
    click(&mut window, &["Keypad"]);
    check(&window);
    assert!(graph_place(&window).height() >= 90.0);
    assert!(whole.contains_rect(window.get_by_label("0").rect()));

    let mut window = graphing_with((720.0, 520.0), Theme::Dark);
    type_lines(&mut window, &["x"]);
    let graph = graph_place(&window);
    assert!(window.get_by_label("Add a curve").rect().right() <= graph.left());
    assert!(graph.width() > 400.0 && graph.height() > 350.0);
    click(&mut window, &["Keypad"]);
    assert_eq!(graph_place(&window), graph);
}

#[test]
fn the_small_window_goes_back_to_the_graph() {
    let mut window = graphing(&["x^2"]);
    click(&mut window, &["Keep on top"]);
    type_in(&mut window, "7*8");
    assert_eq!(answer(&window), "56");
    click(&mut window, &["Back to full view"]);
    window.get_by_label("Graph");
    assert_eq!(lines(&window), ["x^2"]);
}

#[test]
fn graphs_are_idle_too() {
    let mut window = graphing(&["tan(x)", "sin(1/x)"]);
    let place = at(&window, 3.0, 3.0);
    drag(&mut window, place, vec2(20.0, 20.0));
    std::thread::sleep(Duration::from_millis(100));
    window.run_steps(5);
    for _ in 0..60 {
        window.step();
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert_eq!(delay, Duration::MAX, "it asked for another frame");
    }
}

#[test]
fn graphs_work_with_the_keyboard() {
    let mut window = graphing(&["r=θ"]);
    for name in [
        "Hide curve 1",
        "Menu of curve 1",
        "Add a curve",
        "Show everything",
        "Graph",
    ] {
        tab_to(&mut window, name);
    }
    tab_to(&mut window, "From: 0");
    press(&mut window, Key::Enter);
    type_in(&mut window, "+1");
    let graph = window.state().session().graph();
    assert_eq!(graph.lines()[0].range()[0], "0+1");
    tab_to(&mut window, "Add a curve");
    press(&mut window, Key::Space);
    type_in(&mut window, "x");
    assert_eq!(lines(&window), ["r=θ", "x"]);
}

#[test]
fn pictures_of_the_graph() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = graphing_with((340.0, 580.0), theme);
        type_lines(&mut window, &["x^2-2", "3sin(x)"]);
        window.snapshot(format!("graph-functions-{name}"));
        click(
            &mut window,
            &["Menu of curve 2", "Remove", "Menu of curve 1", "Remove"],
        );
        type_in(&mut window, "r=8cos(5θ)");
        window.snapshot(format!("graph-rose-{name}"));
        type_in(&mut window, "+");
        press(&mut window, Key::Enter);
        window.snapshot(format!("graph-mistake-{name}"));
        all.extend_harness(&mut window);
        let mut window = graphing_with((900.0, 620.0), theme);
        let lines = [
            "1/x",
            "tan(x)",
            "(8cos(t),5sin(2t))",
            "√(x)",
            "x^3/50",
            "-6",
        ];
        type_lines(&mut window, &lines);
        window.snapshot(format!("graph-wide-{name}"));
        all.extend_harness(&mut window);
        let mut window = graphing_with((300.0, 460.0), theme);
        type_lines(&mut window, &["x^2-2", "x"]);
        click(&mut window, &["Keypad"]);
        window.snapshot(format!("graph-smallest-{name}"));
        all.extend_harness(&mut window);
    }
}

/// What is said about the point, below the graph.
fn asked(window: &Window) -> Option<String> {
    let node = window.query_by_label_contains("slope")?;
    node.accesskit_node().value()
}

fn point_at(window: &mut Window, x: f64, y: f64, off: Vec2) {
    window.hover_at(at(window, x, y) + off);
    settle(window);
}

fn click_at(window: &mut Window, place: Pos2) {
    window.hover_at(place);
    window.run();
    window.drag_at(place);
    window.run();
    window.drop_at(place);
    settle(window);
}

#[test]
fn pointing_at_a_curve_tells_the_point_and_the_slope() {
    let mut window = graphing(&["x^2-2"]);
    let root = 2f64.sqrt();
    point_at(&mut window, root, 0.0, vec2(4.0, 3.0));
    let zero = "Zero: x = 1.414213562…, y = 0, slope 2.828427125…";
    assert_eq!(asked(&window).as_deref(), Some(zero));
    // On the curve, but not at a special point.
    point_at(&mut window, 2.5, 4.25, vec2(3.0, 0.0));
    let on_curve = asked(&window).unwrap();
    assert!(on_curve.starts_with("x^2−2: x = 2."), "{on_curve}");
    point_at(&mut window, 2.5, 4.25, vec2(-60.0, 0.0));
    assert_eq!(asked(&window), None);
    point_at(&mut window, 0.0, -2.0, vec2(0.0, 4.0));
    let valley = "Valley, on the y axis: x = 0, y = −2, slope 0";
    assert_eq!(asked(&window).as_deref(), Some(valley));
    window.remove_cursor();
    settle(&mut window);
    assert_eq!(asked(&window), None);
}

#[test]
fn a_click_pins_the_point() {
    let mut window = graphing(&["x^2-2"]);
    let place = at(&window, 0.0, -2.0);
    click_at(&mut window, place);
    let pinned = asked(&window);
    assert!(pinned.is_some() && window.state().session().graph().is_pinned());
    point_at(&mut window, 2f64.sqrt(), 0.0, vec2(0.0, 0.0));
    assert_eq!(asked(&window), pinned);
    // A click elsewhere on the curve pins that.
    let place = at(&window, 2f64.sqrt(), 0.0);
    click_at(&mut window, place);
    assert!(asked(&window).unwrap().starts_with("Zero"));
    press(&mut window, Key::Escape);
    assert!(!window.state().session().graph().is_pinned());
    assert_eq!(line(&window), "x^2-2");
    let place = at(&window, 0.0, -2.0);
    click_at(&mut window, place);
    let place = at(&window, 0.0, 8.0);
    click_at(&mut window, place);
    assert_eq!(asked(&window), None);
    // Dragging does not pin.
    let place = at(&window, 2f64.sqrt(), 0.0);
    drag(&mut window, place, vec2(30.0, 30.0));
    assert!(!window.state().session().graph().is_pinned());
}

#[test]
fn a_tap_pins_too() {
    let mut window = graphing(&["x^2-2"]);
    let place = at(&window, 2f64.sqrt(), 0.0) + vec2(3.0, 2.0);
    for (phase, pressed) in [(TouchPhase::Start, true), (TouchPhase::End, false)] {
        window.event(Event::Touch {
            device_id: eframe::egui::TouchDeviceId(0),
            id: eframe::egui::TouchId(0),
            phase,
            pos: place,
            force: None,
        });
        if pressed {
            window.event(Event::PointerMoved(place));
        }
        window.event(Event::PointerButton {
            pos: place,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        if !pressed {
            window.event(Event::PointerGone);
        }
        window.run();
    }
    settle(&mut window);
    assert!(window.state().session().graph().is_pinned());
    assert!(asked(&window).unwrap().starts_with("Zero"));
}

/// Thin lines that were drawn, other than the grid.
fn thin_lines(window: &Window) -> Vec<[Pos2; 2]> {
    let shapes = window.output().shapes.iter();
    let lines = shapes.filter_map(|clipped| match &clipped.shape {
        // The text cursor is as thin, but short.
        Shape::LineSegment { points, stroke } if stroke.width == 1.5 => {
            (points[0].distance(points[1]) > 100.0).then_some(*points)
        }
        _ => None,
    });
    lines.collect()
}

#[test]
fn the_tangent_is_drawn() {
    let mut window = graphing(&["x^2-2"]);
    assert!(thin_lines(&window).is_empty());
    point_at(&mut window, 0.0, -2.0, vec2(0.0, 0.0));
    let lines = thin_lines(&window);
    let height = at(&window, 0.0, -2.0).y;
    assert!(lines.len() == 1 && lines[0].iter().all(|end| (end.y - height).abs() < 0.5));
    let mut window = graphing(&["abs(x)"]);
    point_at(&mut window, 0.0, 0.0, vec2(0.0, 0.0));
    let corner = asked(&window).unwrap();
    assert!(corner.ends_with("x = 0, y = 0, no slope here"), "{corner}");
    assert!(thin_lines(&window).is_empty());
    let mut window = graphing(&["(2cos(t),2sin(t))"]);
    point_at(&mut window, 2.0, 0.0, vec2(0.0, 0.0));
    assert!(asked(&window).unwrap().ends_with("slope upright"));
    let lines = thin_lines(&window);
    assert!(lines.len() == 1 && (lines[0][0].x - lines[0][1].x).abs() < 0.5);
}

#[test]
fn areas_are_shaded_and_measured() {
    let mut window = graphing(&["sin(x)"]);
    let shaded = |window: &Window| {
        let shapes = window.output().shapes.iter();
        shapes
            .filter(|shape| matches!(shape.shape, Shape::Mesh(_)))
            .count()
    };
    assert_eq!(shaded(&window), 0);
    click(&mut window, &["Area"]);
    assert!(shaded(&window) > 0);
    let edges = |window: &Window| {
        let area = window.state().session().graph().area().unwrap();
        area.edges().map(String::from)
    };
    let before = edges(&window);
    // Dragging an edge changes the value.
    let end: f64 = before[1].parse().unwrap();
    let place = at(&window, end, 5.0);
    drag(&mut window, place, vec2(20.0, 0.0));
    let after = edges(&window);
    assert!(after[0] == before[0] && after[1].parse::<f64>().unwrap() > end + 0.5);
    for (name, text) in [("First edge", "0"), ("Second edge", "π")] {
        window.get_by_label_contains(name).click();
        settle(&mut window);
        window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        type_in(&mut window, text);
        press(&mut window, Key::Enter);
    }
    assert_eq!(edges(&window), ["0", "π"]);
    window.get_by_label("Integral: 2.000000000…");
    assert!(window.query_by_label_contains("Length: 3.8").is_some());
    click(&mut window, &["Area"]);
    assert!(window.state().session().graph().area().is_none());
}

#[test]
fn areas_can_lie_between_two_curves() {
    let mut window = graphing(&["x", "x^2"]);
    click(&mut window, &["Area", "To: the x axis", "x"]);
    let area = window.state().session().graph().area().unwrap().against;
    assert_eq!(area, Some(0));
    for (name, text) in [("First edge", "0"), ("Second edge", "1")] {
        window.get_by_label_contains(name).click();
        settle(&mut window);
        window.key_press_modifiers(Modifiers::COMMAND, Key::A);
        type_in(&mut window, text);
    }
    window.get_by_label("Area: 0.1666666667…");
    let mut window = graphing(&["1/x"]);
    act(&mut window, Action::Graph(GraphAction::Area(true)));
    act(
        &mut window,
        Action::Graph(GraphAction::Edge(0, "-1".into())),
    );
    act(&mut window, Action::Graph(GraphAction::Edge(1, "1".into())));
    window.get_by_label("Integral: the curve has a gap or no bound here");
}

#[test]
fn a_right_click_copies_a_value_of_the_graph() {
    let mut window = graphing(&["x^2-2"]);
    let place = at(&window, 2f64.sqrt(), 0.0);
    click_at(&mut window, place);
    let row = window.get_by_label_contains("Zero: ").rect();
    for (part, text) in [(vec2(0.1, 0.2), "1.414213562"), (vec2(0.6, 0.2), "0")] {
        let place = row.min + part * row.size();
        window.event(Event::PointerMoved(place));
        for pressed in [true, false] {
            window.event(Event::PointerButton {
                pos: place,
                button: eframe::egui::PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        settle(&mut window);
        assert_eq!(copied_by(&mut window, "Copy").as_deref(), Some(text));
    }
}

#[test]
fn the_graph_can_be_asked_with_the_keyboard() {
    let mut window = graphing(&["x^2-2", "x"]);
    click(&mut window, &["Curve 1: x^2-2"]);
    tab_to(&mut window, "Graph");
    press(&mut window, Key::ArrowRight);
    let first = asked(&window).unwrap();
    press(&mut window, Key::ArrowRight);
    assert_ne!(asked(&window).unwrap(), first);
    press(&mut window, Key::ArrowLeft);
    assert_eq!(asked(&window).unwrap(), first);
    window.key_press_modifiers(Modifiers::COMMAND, Key::ArrowRight);
    settle(&mut window);
    assert!(asked(&window).unwrap().starts_with("Zero"));
    assert_eq!(copied(&mut window).as_deref(), Some("(1.414213562, 0)"));
    press(&mut window, Key::ArrowDown);
    assert_eq!(window.state().session().graph().chosen(), 1);
    assert!(asked(&window).unwrap().contains("slope 1"));
    let view = *window.state().session().graph().view();
    type_in(&mut window, "+");
    let closer = *window.state().session().graph().view();
    assert!(closer.scale[0] < view.scale[0]);
    type_in(&mut window, "-");
    let back = window.state().session().graph().view().scale[0];
    assert!((back / view.scale[0] - 1.0).abs() < 1e-9);
    window.key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    settle(&mut window);
    assert!(window.state().session().graph().view().center[1] > view.center[1]);
    assert_eq!(lines(&window), ["x^2-2", "x"]);
    // Anything else that is typed goes to the line, and so does what follows.
    type_in(&mut window, "^3+2");
    assert_eq!(lines(&window), ["x^2-2", "x^3+2"]);
}

#[test]
fn too_many_special_points_are_said() {
    let mut window = graphing(&["sin(1000x)"]);
    window.get_by_label("Too many special points to snap to");
    press(&mut window, Key::Escape);
    assert!(window.query_by_label_contains("Too many").is_none());
}

#[test]
fn asking_fits_the_smallest_window_and_is_idle() {
    let (width, height) = (300.0, 460.0);
    let mut window = graphing_with((width, height), Theme::Dark);
    type_lines(&mut window, &["x^2-2", "sin(x)", "r=1+cos(θ)"]);
    click(&mut window, &["Curve 1: x^2-2", "Area"]);
    let place = at(&window, 2f64.sqrt(), 0.0);
    click_at(&mut window, place);
    let whole = Rect::from_min_size(Default::default(), vec2(width, height));
    for _ in 0..2 {
        for (text, place, visible) in painted(&window) {
            let visible = visible.intersect(whole).expand(1.0);
            assert!(
                visible.contains_rect(place) || !visible.intersects(place),
                "{text} {place}"
            );
        }
        assert!(graph_place(&window).height() >= 60.0);
        click(&mut window, &["Keypad"]);
    }
    std::thread::sleep(Duration::from_millis(100));
    window.run_steps(5);
    for _ in 0..30 {
        window.step();
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert_eq!(delay, Duration::MAX, "it asked for another frame");
    }
}

#[test]
fn pictures_of_asking_the_graph() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = graphing_with((340.0, 580.0), theme);
        type_lines(&mut window, &["x^2-2", "3sin(x)"]);
        let place = at(&window, 2f64.sqrt(), 0.0);
        click_at(&mut window, place);
        window.remove_cursor();
        settle(&mut window);
        window.snapshot(format!("graph-tangent-{name}"));
        press(&mut window, Key::Escape);
        act(&mut window, Action::Graph(GraphAction::Area(true)));
        act(&mut window, Action::Graph(GraphAction::Edge(0, "0".into())));
        act(
            &mut window,
            Action::Graph(GraphAction::Edge(1, "3π/2".into())),
        );
        window.snapshot(format!("graph-area-{name}"));
        all.extend_harness(&mut window);
        let mut window = graphing_with((900.0, 620.0), theme);
        type_lines(&mut window, &["6-x^2/4", "x^2/3-4"]);
        act(&mut window, Action::Graph(GraphAction::Area(true)));
        act(&mut window, Action::Graph(GraphAction::Against(Some(0))));
        act(
            &mut window,
            Action::Graph(GraphAction::Edge(0, "-2".into())),
        );
        act(&mut window, Action::Graph(GraphAction::Edge(1, "5".into())));
        let place = at(&window, 0.0, 6.0);
        click_at(&mut window, place);
        window.remove_cursor();
        settle(&mut window);
        window.snapshot(format!("graph-between-{name}"));
        all.extend_harness(&mut window);
    }
}

#[test]
fn the_small_window_ends_typing_in_a_field() {
    let mut window = graphing(&["r=θ"]);
    window.get_by_label_contains("To: 2π").click();
    settle(&mut window);
    click(&mut window, &["Keep on top"]);
    type_in(&mut window, "7*8");
    assert_eq!(line(&window), "7×8");
    let range = window.state().session().graph().lines()[0].range().clone();
    assert_eq!(range, ["0", "2π"]);
}

#[test]
fn escape_on_the_graph_keeps_the_line() {
    let mut window = graphing(&["x^2-2"]);
    tab_to(&mut window, "Graph");
    press(&mut window, Key::ArrowRight);
    assert!(asked(&window).is_some());
    press(&mut window, Key::Escape);
    assert_eq!(
        (asked(&window), lines(&window)),
        (None, vec!["x^2-2".into()])
    );
    // Then back to the line, and only there it clears.
    press(&mut window, Key::Escape);
    assert_eq!(lines(&window), ["x^2-2"]);
    press(&mut window, Key::Escape);
    assert_eq!(lines(&window), [""]);
}

#[test]
fn an_unfinished_line_says_that_it_is_not_measured() {
    let mut window = graphing(&["x^2"]);
    click(&mut window, &["Area"]);
    type_in(&mut window, "+");
    window.get_by_label("Finish the line to measure it");
    assert!(window.query_by_label_contains("Working").is_none());
    type_in(&mut window, "1");
    assert!(window.query_by_label_contains("Integral: ").is_some());
}

#[test]
fn clicks_act_on_the_selection() {
    let mut window = window();
    type_in(&mut window, "2+3");
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(&mut window);
    click(&mut window, &["Square root"]);
    assert_eq!(line(&window), "√(2+3)");
    // Pressing takes a few steps with a real mouse.
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(&mut window);
    let key = window.get_by_label("7").rect().center();
    window.hover_at(key);
    window.run();
    window.drag_at(key);
    window.run_steps(3);
    window.drop_at(key);
    settle(&mut window);
    assert_eq!(line(&window), "7");
}

#[test]
fn long_mistakes_stay_in_their_place() {
    let long = "a".repeat(400);
    let sum = format!("2+{long}(3)=");
    for (size, text) in [((340.0, 580.0), &sum), ((300.0, 460.0), &sum)] {
        let mut window = window_with(size, Theme::Dark);
        type_in(&mut window, text);
        let shown = painted(&window);
        let mistake = shown.iter().find(|(text, ..)| text.contains("no function"));
        let (text, place, _) = mistake.unwrap();
        let area = window.state().answer_area().expand(2.0);
        assert!(area.contains_rect(*place), "{place} {area}");
        assert!(text.contains("aaa…") && text.ends_with("×(…)"), "{text}");
    }
}

#[test]
fn a_closed_bracket_shows_its_value_in_the_window() {
    let mut window = window();
    type_in(&mut window, "2*(3+4)");
    window.get_by_label("Value of (3+4): 7");
    assert!(window.query_by_label_contains("Answer").is_none());
    type_in(&mut window, "=");
    window.get_by_label("Answer: 14");
}

/// An app that starts with what is stored, and what it stores then.
fn restarted(storage: &Files) -> (Window, Files) {
    let mut window = Harness::builder()
        .with_size(vec2(340.0, 580.0))
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| App::with_storage(&cc.egui_ctx, Some(storage)));
    settle(&mut window);
    let mut after = Files(storage.0.clone());
    eframe::App::save(window.state_mut(), &mut after);
    (window, after)
}

#[test]
fn what_cannot_be_read_is_kept() {
    let mut window = window();
    type_in(&mut window, "1/3=");
    let mut whole = Files::default();
    eframe::App::save(window.state_mut(), &mut whole);
    let (_, after) = restarted(&whole);
    assert_eq!(after.0.len(), whole.0.len());

    let text = whole.0["abacus"].clone();
    let mut storage = Files(whole.0.clone());
    for (number, bad) in [text.replacen("Dark", "Pink", 1), "(((".into()]
        .iter()
        .enumerate()
    {
        storage.0.insert("abacus".into(), bad.clone());
        let (window, after) = restarted(&storage);
        assert_eq!(window.state().session().history().len(), 1 - number);
        assert_eq!(after.0[&format!("abacus-unread-{}", number + 1)], *bad);
        // The next start has nothing more to keep.
        let (_, again) = restarted(&after);
        assert_eq!(again.0.len(), after.0.len());
        storage = after;
    }
    // The same text again needs no other copy.
    storage.0.insert("abacus".into(), "(((".into());
    let (_, after) = restarted(&storage);
    assert_eq!(after.0.len(), storage.0.len());
}

#[test]
fn a_damaged_file_is_copied_before_it_is_replaced() {
    let folder = std::env::temp_dir().join(format!("abacus-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("app.ron");
    let copies = || std::fs::read_dir(&folder).unwrap().count() - usize::from(file.exists());
    abacus::files::keep_damaged(&file).unwrap();
    assert_eq!(copies(), 0);
    std::fs::write(&file, "{\"abacus\": \"(version:4)\"}").unwrap();
    abacus::files::keep_damaged(&file).unwrap();
    assert_eq!(copies(), 0);
    for (count, damaged) in [&b"{\"abacus\": \"(ver"[..], b"\xFF\0", b"\xFF\0"]
        .iter()
        .enumerate()
    {
        std::fs::write(&file, damaged).unwrap();
        abacus::files::keep_damaged(&file).unwrap();
        // The same damage is kept only once.
        assert_eq!(copies(), (count + 1).min(2));
    }
    assert_eq!(
        std::fs::read(folder.join("app-unread-1.ron")).unwrap(),
        b"{\"abacus\": \"(ver"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn adding_to_the_memory_does_not_hold_up_the_window() {
    let mut window = window();
    window.event(Event::Paste(slow_sum()));
    press(&mut window, Key::Enter);
    click(&mut window, &["Memory store"]);
    let start = Instant::now();
    window.key_press_modifiers(Modifiers::COMMAND, Key::P);
    window.step();
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "{:?}",
        start.elapsed()
    );
    assert!(window.state().session().is_adding());
    // What needs the sum waits for it.
    window.key_press_modifiers(Modifiers::COMMAND, Key::R);
    settle(&mut window);
    type_in(&mut window, "/ans=");
    assert_eq!(answer(&window), "2");
}

/// Its root is quick, but adding it to itself takes a moment.
fn slow_sum() -> String {
    let roots: Vec<_> = (0..40)
        .map(|i| format!("√(10^200+{})", 2 * i + 1))
        .collect();
    roots.join("+")
}

/// Nothing may wait for the mouse to move.
#[test]
fn a_waiting_sum_asks_for_its_frame() {
    let mut window = window();
    let events = [&slow_line(), "="].map(|text| Event::Text(text.into()));
    window.input_mut().events.extend(events);
    window.key_press_modifiers(Modifiers::COMMAND, Key::P);
    window.step();
    assert!(window.state().session().is_working(), "it was not slow");
    let start = Instant::now();
    while window.state().session().memory().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10), "it stopped");
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        if window.ctx.has_requested_repaint() || delay < Duration::from_secs(1) {
            window.step();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn pictures_of_the_polish() {
    let mut all = egui_kittest::SnapshotResults::new();
    let mut window = touched("sin(60)+√(8)÷6");
    let place = window.get_by_label("Calculation").rect();
    drag_handle(&mut window, place.right_center() - vec2(60.0, 0.0));
    window.snapshot("handle-phone-dark");
    all.extend_harness(&mut window);
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = window_with((340.0, 580.0), theme);
        type_in(&mut window, "12+5×√(3^2+4^2)");
        window.snapshot(format!("standard-bracket-{name}"));
        all.extend_harness(&mut window);
    }
    let mut window = programmer();
    type_in(&mut window, "7+3*(200+100)");
    window.snapshot("programmer-bracket-dark");
    all.extend_harness(&mut window);
    let mut window = long_mistake();
    window.snapshot("standard-long-mistake-dark");
    all.extend_harness(&mut window);
}

fn long_mistake() -> Window {
    let mut window = window();
    type_in(&mut window, &format!("2+{}(3)=", "calculator".repeat(40)));
    window
}

#[test]
fn the_history_marks_what_was_cut() {
    let mut window = programmer();
    act(&mut window, Action::Size(Size::Bits8));
    type_in(&mut window, "100+100=");
    type_in(&mut window, "1+1=");
    click(&mut window, &["History"]);
    assert_eq!(window.query_all_by_label_contains("100+100 = ").count(), 1);
    let name = window.get_by_label_contains("100+100 = ");
    assert!(format!("{name:?}").contains("cut"));
    let name = window.get_by_label_contains("1+1 = ");
    assert!(!format!("{name:?}").contains("cut"));
}

#[test]
fn the_small_window_remembers_scientific_mode() {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Scientific));
    type_in(&mut window, "1+1=");
    act(&mut window, Action::Mode(Mode::Programmer));
    click(&mut window, &["Keep on top"]);
    click(&mut window, &["Back to full view"]);
    assert_eq!(window.state().session().mode(), Mode::Programmer);
    act(&mut window, Action::Recall(0));
    assert_eq!(window.state().session().mode(), Mode::Scientific);
}

/// Whether the system is asked for its on-screen keyboard.
fn wants_keyboard(window: &Window) -> bool {
    window.output().platform_output.ime.is_some()
}

/// Touches a widget. Returns whether the system was asked for its keyboard at any time.
fn tap(window: &mut Window, name: &str) -> bool {
    let pos = window.get_by_label(name).rect().center();
    let touch = |phase| Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos,
        force: None,
    };
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut is_wanted = false;
    // In a browser, the pointer is pressed before anything tells that it is a finger.
    for event in [
        button(true),
        touch(TouchPhase::Start),
        button(false),
        Event::PointerGone,
        touch(TouchPhase::End),
    ] {
        window.event(event);
        window.step();
        is_wanted |= wants_keyboard(window);
    }
    settle(window);
    is_wanted
}

#[test]
fn a_finger_on_a_key_does_not_open_the_keyboard() {
    let mut window = phone();
    assert!(!wants_keyboard(&window));
    assert!(!tap(&mut window, "7"));
    assert!(!tap(&mut window, "8"));
    // Keys of a real keyboard still work.
    type_in(&mut window, "+1");
    assert_eq!(answer(&window), "79");
    assert!(!wants_keyboard(&window));
}

#[test]
fn a_finger_on_the_line_opens_the_keyboard() {
    let mut window = phone();
    tap(&mut window, "7");
    tap(&mut window, "Calculation");
    assert!(wants_keyboard(&window));
    type_in(&mut window, "+1");
    assert!(wants_keyboard(&window));
    tap(&mut window, "2");
    assert!(!wants_keyboard(&window));
    // It was touched left of the 7.
    assert_eq!(line(&window), "+127");
    assert!(!tap(&mut window, "3"));
}

const HANDLE: &str = "Cursor handle";

fn cursor(window: &Window) -> (usize, usize) {
    window.state().session().line().selection()
}

fn handle(window: &Window) -> Rect {
    window.get_by_label(HANDLE).rect()
}

/// Puts a finger on the handle, and moves it there in five steps. Returns whether the keyboard was
/// wanted in every frame.
fn hold(window: &mut Window, to: Pos2) -> bool {
    hold_named(window, HANDLE, to)
}

fn hold_named(window: &mut Window, name: &str, to: Pos2) -> bool {
    let from = window.get_by_label(name).rect().center();
    let button = Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    let mut frames = vec![vec![button], vec![finger(TouchPhase::Start, from)]];
    for step in 1..=5 {
        let pos = from + (to - from) * (step as f32 / 5.0);
        frames.push(vec![
            Event::PointerMoved(pos),
            finger(TouchPhase::Move, pos),
        ]);
    }
    let mut is_wanted = true;
    for events in frames {
        events.into_iter().for_each(|event| window.event(event));
        window.step();
        is_wanted &= wants_keyboard(window);
    }
    is_wanted
}

/// Holds the handle, and lets go of it there.
fn drag_handle(window: &mut Window, to: Pos2) -> bool {
    drag_named(window, HANDLE, to)
}

fn drag_named(window: &mut Window, name: &str, to: Pos2) -> bool {
    let mut is_wanted = hold_named(window, name, to);
    let button = Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    };
    for event in [button, Event::PointerGone, finger(TouchPhase::End, to)] {
        window.event(event);
        window.step();
        is_wanted &= wants_keyboard(window);
    }
    settle(window);
    is_wanted && wants_keyboard(window)
}

fn finger(phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos,
        force: None,
    }
}

/// A phone where the line was touched.
fn touched(text: &str) -> Window {
    let mut window = phone();
    type_in(&mut window, text);
    assert!(window.query_by_label(HANDLE).is_none());
    tap(&mut window, "Calculation");
    window
}

#[test]
fn a_finger_on_the_line_shows_a_handle() {
    let window = touched("12345");
    let place = handle(&window);
    let whole = Rect::from_min_size(Pos2::ZERO, vec2(360.0, 640.0));
    assert!(whole.contains_rect(place), "{place}");
    let texts = painted(&window);
    let (_, text, _) = texts.iter().find(|(text, ..)| text == "12345").unwrap();
    assert!(place.top() >= text.bottom() - 1.0, "{place} {text}");
}

#[test]
fn a_mouse_shows_no_handle() {
    let mut window = window();
    type_in(&mut window, "12345");
    click(&mut window, &["Calculation"]);
    assert!(window.query_by_label(HANDLE).is_none());
}

#[test]
fn the_handle_goes_away() {
    let steps: [fn(&mut Window); 4] = [
        |window| type_in(window, "1"),
        |window| type_in(window, "="),
        |window| {
            tap(window, "7");
        },
        |window| {
            tap(window, "Menu");
        },
    ];
    for (index, step) in steps.into_iter().enumerate() {
        let mut window = touched("12345");
        handle(&window);
        step(&mut window);
        assert!(window.query_by_label(HANDLE).is_none(), "{index}");
    }
}

#[test]
fn the_handle_moves_the_cursor() {
    let text = "2π+√(9)";
    let mut window = touched(text);
    let place = window.get_by_label("Calculation").rect();
    assert!(drag_handle(&mut window, place.left_center()));
    assert_eq!(cursor(&window), (0, 0));
    assert!(drag_handle(
        &mut window,
        place.right_center() + vec2(0.0, 200.0)
    ));
    assert_eq!(cursor(&window), (text.len(), text.len()));
    assert_eq!(line(&window), text);
    handle(&window);
}

#[test]
fn a_tap_on_the_handle_keeps_the_keyboard() {
    let mut window = touched("12345");
    let before = cursor(&window);
    let place = handle(&window).center();
    assert!(drag_handle(&mut window, place));
    assert_eq!(cursor(&window), before);
    handle(&window);
}

#[test]
fn a_held_handle_goes_with_the_finger() {
    let mut window = touched("1234567890");
    let place = window.get_by_label("Calculation").rect();
    drag_handle(&mut window, place.left_center());
    let from = handle(&window).center();
    let mut before = 0;
    for x in [20.0, 40.0, 60.0] {
        drag_handle(&mut window, from + vec2(x, 0.0));
        let (_, now) = cursor(&window);
        assert!(now > before, "{x}: {now}");
        before = now;
        drag_handle(&mut window, place.left_center());
        assert_eq!(cursor(&window), (0, 0));
    }
}

#[test]
fn a_handle_grabbed_at_its_side_does_not_jump() {
    let mut window = touched("1234567890");
    let before = cursor(&window);
    // More than a digit away from the cursor.
    let side = handle(&window).center() + vec2(18.0, 0.0);
    let button = Event::PointerButton {
        pos: side,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    for event in [button, finger(TouchPhase::Start, side)] {
        window.event(event);
        window.step();
    }
    let slightly = side + vec2(1.0, 0.0);
    window.event(Event::PointerMoved(slightly));
    window.event(finger(TouchPhase::Move, slightly));
    window.step();
    window.step();
    assert_eq!(cursor(&window), before);
    let far = side + vec2(40.0, 0.0);
    window.event(Event::PointerMoved(far));
    window.event(finger(TouchPhase::Move, far));
    window.step();
    window.step();
    assert!(cursor(&window).1 > before.1);
}

#[test]
fn the_handle_scrolls_a_long_line() {
    let mut window = touched(&"1234567890".repeat(20));
    let place = window.get_by_label("Calculation").rect();
    for (edge, end) in [(place.left_center(), 0), (place.right_center(), 200)] {
        hold(&mut window, edge);
        let (_, first) = cursor(&window);
        assert_ne!(first, end);
        for _ in 0..300 {
            window.step();
        }
        assert_eq!(cursor(&window), (end, end));
        window.event(Event::PointerGone);
        window.event(finger(TouchPhase::End, edge));
        settle(&mut window);
    }
}

#[test]
fn a_still_finger_does_not_scroll_the_line() {
    let mut window = touched(&"1234567890".repeat(20));
    let place = window.get_by_label("Calculation").rect();
    drag_handle(&mut window, place.left_center());
    let (_, before) = cursor(&window);
    assert!(before > 0);
    let still = handle(&window).center();
    hold(&mut window, still);
    for _ in 0..20 {
        window.step();
    }
    assert_eq!(cursor(&window), (before, before));
    // Away from the edge, the cursor goes with the finger.
    window.event(Event::PointerMoved(still + vec2(40.0, 0.0)));
    window.event(finger(TouchPhase::Move, still + vec2(40.0, 0.0)));
    window.step();
    window.step();
    assert!(cursor(&window).1 > before);
}

#[test]
fn a_cancelled_touch_stops_the_handle() {
    let mut window = touched(&"1234567890".repeat(20));
    let edge = (window.get_by_label("Calculation").rect()).left_center();
    hold(&mut window, edge);
    // Browsers tell nothing else, for example when a call comes in.
    window.event(finger(TouchPhase::Cancel, edge));
    window.step();
    window.step();
    let before = cursor(&window);
    assert!(before.1 > 0);
    for _ in 0..20 {
        window.step();
    }
    assert_eq!(cursor(&window), before);
}

#[test]
fn a_dragged_handle_repairs_a_finished_line() {
    let mut window = phone();
    type_in(&mut window, "12+34=");
    assert!(is_final(&window));
    tap(&mut window, "Calculation");
    let place = window.get_by_label("Calculation").rect();
    drag_handle(&mut window, place.left_center());
    type_in(&mut window, "5");
    assert_eq!(line(&window), "512+34");
}

#[test]
fn curves_have_a_handle_too() {
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Graphing));
    type_in(&mut window, "x^2");
    tap(&mut window, "Curve 1");
    handle(&window);
}

#[test]
fn a_mouse_keeps_text_input_on() {
    // Without it, a browser does not combine accents and other input of several keys.
    let mut window = window();
    assert!(wants_keyboard(&window));
    tap(&mut window, "7");
    click(&mut window, &["8"]);
    assert!(wants_keyboard(&window));
}

#[test]
fn a_finger_hides_the_keyboard_on_a_computer_too() {
    let mut window = window();
    tap(&mut window, "7");
    assert!(!wants_keyboard(&window));
    assert!(!tap(&mut window, "8"));
}

fn phone() -> Window {
    let mut window = Harness::builder()
        .with_size(vec2(360.0, 640.0))
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| App::with_session(&cc.egui_ctx, Session::default()).for_touch());
    settle(&mut window);
    window
}

#[test]
fn the_ti_calculator_is_a_mode() {
    let mut window = window();
    type_in(&mut window, "1/3");
    click(&mut window, &["Menu", "TI calculator"]);
    assert_eq!(window.state().session().mode(), Mode::TiCalculator);
    assert!(window.query_by_label("Calculation").is_none());
    type_in(&mut window, "7");
    press(&mut window, Key::Escape);
    window.key_press_modifiers(Modifiers::COMMAND, Key::M);
    window.event(Event::Paste("5".into()));
    settle(&mut window);
    assert!(window.state().session().memory().is_empty());
    assert_eq!(copied(&mut window), None);
    window.key_press_modifiers(Modifiers::ALT, Key::Num1);
    settle(&mut window);
    assert_eq!(line(&window), "1÷3");
    window.key_press_modifiers(Modifiers::ALT, Key::Num7);
    settle(&mut window);
    assert_eq!(window.state().session().mode(), Mode::TiCalculator);
    let choice = "Start with the TI calculator";
    click(&mut window, &["Menu", "Settings", choice]);
    let settings = window.state().session().settings();
    assert_eq!(settings.start_mode, Some(Mode::TiCalculator));
}

#[test]
fn the_small_window_goes_back_to_the_ti_calculator() {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::TiCalculator));
    click(&mut window, &["Keep on top"]);
    type_in(&mut window, "7");
    assert_eq!(line(&window), "7");
    click(&mut window, &["Back to full view"]);
    assert_eq!(window.state().session().mode(), Mode::TiCalculator);
}

/// Phones on their side, with and without the bars of a browser. The last but one was measured on a
/// real phone, whose status bar and address bar take a third of the height.
const LOW: [(f32, f32); 5] = [
    (800.0, 360.0),
    (740.0, 290.0),
    (568.0, 280.0),
    (640.0, 247.0),
    (568.0, 240.0),
];

fn low(size: (f32, f32), mode: Mode) -> Window {
    let mut window = window_with(size, Theme::Dark);
    act(&mut window, Action::Mode(mode));
    window
}

#[test]
fn low_windows_have_the_keys_beside_the_line() {
    let modes: [(Mode, Vec<&keypad::Key>, &[&str]); 4] = [
        (
            Mode::Standard,
            keypad::STANDARD.iter().flatten().collect(),
            &["Memory store", "History"],
        ),
        (
            Mode::Scientific,
            keypad::SCIENTIFIC.iter().flatten().collect(),
            &["Memory store", "Angle unit: degrees", "Trigonometry"],
        ),
        (
            Mode::Programmer,
            keypad::PROGRAMMER.iter().flatten().collect(),
            &["Memory store", "Bitwise", "BIN: "],
        ),
        (
            Mode::Converter,
            keypad::CONVERTER.iter().flatten().collect(),
            &["Swap", "Feet: 3.8333"],
        ),
    ];
    for size in LOW {
        let whole = Rect::from_min_size(Default::default(), size.into());
        for (mode, keys, others) in &modes {
            let mut window = low(size, *mode);
            type_in(&mut window, "12+34");
            let line = window.get_by_label("Calculation").rect();
            for key in keys {
                let place = window.get_by_label(key.name).rect();
                let name = format!("{mode:?} {size:?} {}: {place}", key.name);
                assert!(whole.contains_rect(place), "{name}");
                assert!(place.height() >= 27.0, "{name}");
                assert!(place.left() >= line.right(), "{name}");
            }
            for name in *others {
                let place = window.get_by_label_contains(name).rect();
                assert!(whole.contains_rect(place), "{mode:?} {size:?} {name}");
            }
            let answer = window.state().answer_area();
            assert!(answer.height() >= 32.0, "{mode:?} {size:?} {answer}");
            for (text, place, visible) in painted(&window) {
                let visible = visible.intersect(whole).expand(1.0);
                assert!(
                    visible.contains_rect(place) || !visible.intersects(place),
                    "{mode:?} {size:?} {text} {place}"
                );
                // Units that are not in sight can be reached by scrolling.
                assert!(
                    *mode == Mode::Converter || whole.intersects(place),
                    "{mode:?} {size:?} {text} {place}"
                );
            }
        }
    }
}

#[test]
fn low_windows_show_a_list_over_the_keys() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
    ] {
        let mut window = low(LOW[1], mode);
        type_in(&mut window, "1+2=");
        let line = window.get_by_label("Calculation").rect();
        click(&mut window, &["History"]);
        assert!(window.query_by_label("Equals").is_none(), "{mode:?}");
        assert_eq!(window.get_by_label("Calculation").rect(), line);
        press(&mut window, Key::Escape);
        window.get_by_label("Equals");
    }
}

#[test]
fn windows_that_are_not_low_have_the_keys_below_the_line() {
    // The second one is wide, but too narrow for two columns.
    for size in [(800.0, 460.0), (490.0, 440.0), (430.0, 440.0)] {
        let window = low(size, Mode::Scientific);
        let line = window.get_by_label("Calculation").rect();
        let key = window.get_by_label("Pi").rect();
        assert!(key.top() > line.bottom() && key.left() < line.right());
    }
}

#[test]
fn pictures_of_low_windows() {
    let mut all = egui_kittest::SnapshotResults::new();
    let mut take = |mut window: Window, name: &str| {
        window.snapshot(format!("low-{name}"));
        all.extend_harness(&mut window);
    };
    for (mode, name) in [
        (Mode::Standard, "standard"),
        (Mode::Scientific, "scientific"),
        (Mode::Programmer, "programmer"),
        (Mode::Converter, "converter"),
    ] {
        let mut window = low(LOW[0], mode);
        type_in(&mut window, "12+34");
        take(window, name);
    }
    let mut window = low(LOW[2], Mode::Programmer);
    type_in(&mut window, "12+34=");
    take(window, "programmer-smallest");
    let mut window = low(LOW[2], Mode::Scientific);
    type_in(&mut window, "√(8)/6=");
    take(window, "scientific-smallest");
    for (mode, name) in [
        (Mode::Programmer, "programmer-phone"),
        (Mode::Converter, "converter-phone"),
    ] {
        let mut window = low(LOW[3], mode);
        type_in(&mut window, "12+34");
        take(window, name);
    }
    let mut window = low(LOW[1], Mode::Scientific);
    type_in(&mut window, "√(8)/6=1+2=");
    click(&mut window, &["History"]);
    take(window, "history");
}

#[test]
fn the_window_and_its_address_agree() {
    let mut window = window_with((340.0, 580.0), Theme::Dark);
    let follow = |window: &mut Window, hash: &str| {
        let ctx = window.ctx.clone();
        let written = window.state_mut().follow_address(&ctx, hash);
        window.run_steps(3);
        written
    };
    type_in(&mut window, "1+2");
    click(&mut window, &["Menu", "Settings"]);
    assert_eq!(follow(&mut window, "#graphing"), None);
    assert_eq!(window.state().session().mode(), Mode::Graphing);
    // The settings would hide it.
    window.get_by_label("Graph");
    act(&mut window, Action::Mode(Mode::Converter));
    let written = follow(&mut window, "#graphing");
    assert_eq!(written.as_deref(), Some("#converter"));
}

/// The date calculator on 27 December 2026.
fn dates_with(size: (f32, f32), theme: Theme) -> Window {
    let mut window = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_os(eframe::egui::os::OperatingSystem::Windows)
        .with_step_dt(0.01)
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| {
            let mut session = Session::default();
            let settings = Settings {
                theme,
                ..Settings::default()
            };
            session.act(Action::Change(settings));
            session.act(Action::Mode(Mode::Date));
            App::with_session(&cc.egui_ctx, session).with_today(day(2026, 12, 27))
        });
    settle(&mut window);
    window
}

fn dates() -> Window {
    dates_with((340.0, 580.0), Theme::Dark)
}

fn day(year: u16, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

/// Presses a key together with others.
fn chord(window: &mut Window, modifiers: Modifiers, key: Key) {
    window.key_press_modifiers(modifiers, key);
    settle(window);
}

/// Types in a field, as after a click on it.
fn fill(window: &mut Window, field: &str, text: &str) {
    // Nothing happens if no field is open.
    press(window, Key::Escape);
    let name = format!("{field}: ");
    window.get_by_label_contains(&name).click();
    settle(window);
    window.event(Event::Paste(text.into()));
    settle(window);
}

fn is_focused(window: &Window, name: &str) -> bool {
    let node = window.query_by_label(name);
    node.is_some_and(|node| node.accesskit_node().is_focused())
}

#[test]
fn dates_are_a_mode() {
    let mut window = window();
    type_in(&mut window, "1+2");
    let modes = [
        Mode::Standard,
        Mode::Scientific,
        Mode::Graphing,
        Mode::Programmer,
        Mode::Converter,
        Mode::TiCalculator,
        Mode::Date,
    ];
    let keys = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num6,
        Key::Num7,
        Key::Num5,
    ];
    for (mode, key) in modes.into_iter().zip(keys) {
        chord(&mut window, Modifiers::ALT, key);
        assert_eq!(window.state().session().mode(), mode);
    }
    window.get_by_label("Answer: Same date");
    click(&mut window, &["Menu", "Standard"]);
    assert_eq!(line(&window), "1+2");
    click(
        &mut window,
        &["Menu", "Date", "Form: Difference", "Add or subtract"],
    );
    window.get_by_label("Form: Add or subtract");
    window.get_by_label("Months: 0");
    click(&mut window, &["Form: Add or subtract", "Difference"]);
    window.get_by_label("Answer: Same date");
    let choice = "Start with the date calculator";
    click(&mut window, &["Menu", "Settings", choice]);
    let settings = window.state().session().settings();
    assert_eq!(settings.start_mode, Some(Mode::Date));
}

#[test]
fn dates_are_typed_in_fields() {
    let mut window = dates();
    // It has no line, so this goes nowhere.
    type_in(&mut window, "5");
    click(&mut window, &["From: 27 Dec 2026"]);
    type_in(&mut window, "2026-12-");
    // The answer to the date before is gone.
    window.get_by_label("Write a date as 2026-12-27 or 27 Dec 2026");
    assert!(window.query_by_label_contains("Answer").is_none());
    type_in(&mut window, "277");
    press(&mut window, Key::Backspace);
    press(&mut window, Key::Tab);
    window.get_by_label("From: 27 Dec 2026");
    assert!(is_focused(&window, "To"));
    type_in(&mut window, "1 Mar 2027");
    window.get_by_label("Answer: 2 months, 2 days");
    window.get_by_label("64 days");
    chord(&mut window, Modifiers::SHIFT, Key::Tab);
    assert!(is_focused(&window, "From"));
    window.get_by_label("To: 1 Mar 2027");
    // Enter and Escape end typing too.
    type_in(&mut window, "Mar 2, 2027");
    press(&mut window, Key::Enter);
    window.get_by_label("From: 2 Mar 2027");
    window.get_by_label("Answer: 1 day");
    click(&mut window, &["To: 1 Mar 2027"]);
    type_in(&mut window, "3 march 2027");
    press(&mut window, Key::Escape);
    window.get_by_label("To: 3 Mar 2027");
}

#[test]
fn a_click_elsewhere_ends_typing_a_date() {
    let mut window = dates();
    click(&mut window, &["To: 27 Dec 2026"]);
    type_in(&mut window, "2026-12-28");
    click(&mut window, &["Answer: 1 day"]);
    window.get_by_label("To: 28 Dec 2026");
    type_in(&mut window, "9");
    window.get_by_label("Answer: 1 day");
}

#[test]
fn what_is_no_date_stays_as_it_was_typed() {
    let mut window = dates();
    click(&mut window, &["To: 27 Dec 2026"]);
    type_in(&mut window, "3/4/2027=");
    press(&mut window, Key::Enter);
    window.get_by_label("To: 3/4/2027=");
    window.get_by_label("Write a date as 2026-12-27 or 27 Dec 2026");
    assert_eq!(copied(&mut window), None);
}

#[test]
fn a_day_is_chosen_from_a_month() {
    let mut window = dates();
    click(
        &mut window,
        &["Calendar for To", "Monday, 28 December 2026"],
    );
    window.get_by_label("Answer: 1 day");
    assert!(window.query_by_label("Month after").is_none(), "it closes");
    click(&mut window, &["Calendar for To", "Month after"]);
    window.get_by_label("Thursday, 28 January 2027");
    click(
        &mut window,
        &["Year after", "Month before", "Month before", "Year before"],
    );
    click(&mut window, &["Monday, 30 November 2026"]);
    window.get_by_label("To: 30 Nov 2026");
    click(&mut window, &["Calendar for To", "Today"]);
    window.get_by_label("Answer: Same date");

    for (text, before, after) in [("0001-01-31", true, false), ("9999-12-01", false, true)] {
        fill(&mut window, "From", text);
        click(&mut window, &["Calendar for From"]);
        for (name, is_off) in [
            ("Month before", before),
            ("Year before", before),
            ("Month after", after),
            ("Year after", after),
        ] {
            assert_eq!(is_disabled(&window, name), is_off, "{text} {name}");
        }
        press(&mut window, Key::Escape);
        assert!(window.query_by_label("Month after").is_none());
    }
    // From what is no date, it begins with today.
    fill(&mut window, "From", "soon");
    click(&mut window, &["Calendar for From"]);
    window.get_by_label("Sunday, 27 December 2026");
}

#[test]
fn time_is_added_and_subtracted() {
    let mut window = dates();
    click(&mut window, &["Form: Difference", "Add or subtract"]);
    window.get_by_label("Answer: Sunday, 27 December 2026");
    fill(&mut window, "From", "31 Jan 2027");
    fill(&mut window, "Months", "1");
    window.get_by_label("Answer: Sunday, 28 February 2027");
    window.get_by_label("February has no day 31");
    fill(&mut window, "From", "30 Apr 2027");
    fill(&mut window, "Months", "2");
    click(&mut window, &["Subtract"]);
    window.get_by_label("Answer: Sunday, 28 February 2027");
    window.get_by_label("February has no day 30");
    click(&mut window, &["Add"]);
    window.get_by_label("Answer: Wednesday, 30 June 2027");
    // It is not taken for 15.
    for text in ["1.5", "-5", "12345678"] {
        fill(&mut window, "Days", "");
        press(&mut window, Key::Delete);
        type_in(&mut window, text);
        window.get_by_label("Write a whole number of up to 7 digits");
        press(&mut window, Key::Enter);
        window.get_by_label(&format!("Days: {text}"));
        assert!(window.query_by_label_contains("Answer").is_none());
    }
    fill(&mut window, "Days", "9999999");
    window.get_by_label("The years go from 1 to 9999");
}

#[test]
fn dates_work_without_a_mouse() {
    let mut window = dates();
    tab_to(&mut window, "Form: Difference");
    press(&mut window, Key::Enter);
    press(&mut window, Key::ArrowDown);
    press(&mut window, Key::Enter);
    tab_to(&mut window, "From");
    type_in(&mut window, "31 Jan 2027");
    tab_to(&mut window, "Add");
    tab_to(&mut window, "Months");
    type_in(&mut window, "1");
    window.get_by_label("Answer: Sunday, 28 February 2027");
    tab_to(&mut window, "Subtract");
    press(&mut window, Key::Space);
    window.get_by_label("Answer: Thursday, 31 December 2026");
    tab_to(&mut window, "Calendar for From");
    press(&mut window, Key::Enter);
    assert!(is_focused(&window, "Sunday, 31 January 2027"));
    press(&mut window, Key::ArrowRight);
    assert!(is_focused(&window, "Monday, 1 February 2027"));
    press(&mut window, Key::ArrowDown);
    press(&mut window, Key::ArrowLeft);
    press(&mut window, Key::ArrowUp);
    press(&mut window, Key::ArrowUp);
    assert!(is_focused(&window, "Sunday, 24 January 2027"));
    press(&mut window, Key::Enter);
    window.get_by_label("From: 24 Jan 2027");
    for name in ["Month before", "Year after", "Today"] {
        tab_to(&mut window, "Calendar for From");
        press(&mut window, Key::Space);
        tab_to(&mut window, name);
        press(&mut window, Key::Escape);
    }
}

#[test]
fn arrows_stop_at_the_ends_of_the_calendar() {
    let mut window = dates();
    for (text, key, name) in [
        ("0001-01-01", Key::ArrowUp, "Monday, 1 January 0001"),
        ("9999-12-31", Key::ArrowRight, "Friday, 31 December 9999"),
    ] {
        fill(&mut window, "To", text);
        tab_to(&mut window, "Calendar for To");
        press(&mut window, Key::Enter);
        press(&mut window, key);
        assert!(is_focused(&window, name), "{name}");
        press(&mut window, Key::Enter);
    }
}

#[test]
fn typing_a_date_does_not_reach_other_lines() {
    let mut window = dates();
    for by_form in [false, true] {
        fill(&mut window, "From", "27 D");
        if by_form {
            click(&mut window, &["Form: Difference", "Add or subtract"]);
            type_in(&mut window, "7");
            window.get_by_label("Answer: Sunday, 27 December 2026");
        } else {
            window.key_press_modifiers(Modifiers::ALT, Key::Num1);
            window.event(Event::Text("6".into()));
            settle(&mut window);
            assert_eq!(line(&window), "6");
            type_in(&mut window, "7");
            assert_eq!(line(&window), "67");
            press(&mut window, Key::Escape);
            chord(&mut window, Modifiers::ALT, Key::Num5);
        }
    }
    chord(&mut window, Modifiers::ALT, Key::Num1);
    assert_eq!(line(&window), "");
}

#[test]
fn dates_have_no_memory_and_no_history() {
    let mut window = dates();
    let before = window.state().session().to_text();
    for is_typing in [false, true] {
        if is_typing {
            click(&mut window, &["From: 27 Dec 2026"]);
        }
        for key in [Key::M, Key::R, Key::P, Key::Q, Key::L, Key::H] {
            chord(&mut window, Modifiers::COMMAND, key);
        }
        for key in [Key::F3, Key::F4, Key::F5, Key::F9] {
            press(&mut window, key);
        }
        window.get_by_label("Answer: Same date");
        assert_eq!(window.state().session().to_text(), before);
    }
    assert!(window.query_by_label("History").is_none());
}

#[test]
fn the_answer_with_dates_is_copied() {
    let mut window = dates();
    fill(&mut window, "To", "1 Mar 2027");
    assert_eq!(copied(&mut window).as_deref(), Some("2 months, 2 days"));
    right_click(&mut window, "Answer: 2 months, 2 days");
    let answer = copied_by(&mut window, "Copy");
    assert_eq!(answer.as_deref(), Some("2 months, 2 days"));
    // What is selected in a field comes first.
    click(&mut window, &["To: 1 Mar 2027"]);
    assert_eq!(copied(&mut window).as_deref(), Some("1 Mar 2027"));
}

#[test]
fn only_a_finger_on_a_field_opens_the_keyboard() {
    let mut window = dates();
    assert!(!tap(&mut window, "Calendar for To"));
    assert!(!tap(&mut window, "Monday, 28 December 2026"));
    assert!(!tap(&mut window, "Answer: 1 day"));
    assert!(tap(&mut window, "To: 28 Dec 2026"));
    assert!(wants_keyboard(&window));
    type_in(&mut window, "2026-12-29");
    assert!(!tap(&mut window, "Answer: 2 days"));
    assert!(!wants_keyboard(&window));
    tap(&mut window, "Form: Difference");
    tap(&mut window, "Add or subtract");
    assert!(!wants_keyboard(&window));
    assert!(tap(&mut window, "Days: 0"));
}

#[test]
fn dates_fit_small_and_low_windows() {
    for size in [(300.0, 460.0), (800.0, 360.0), (568.0, 240.0)] {
        let whole = Rect::from_min_size(Default::default(), size.into());
        let check = |window: &Window, what: &str| {
            let painted = painted(window);
            for (text, place, visible) in &painted {
                let visible = visible.intersect(whole).expand(1.0);
                assert!(
                    visible.contains_rect(*place),
                    "{size:?} {what}: {text} {place}"
                );
            }
            for (index, (text, place, _)) in painted.iter().enumerate() {
                for (other, at, _) in &painted[index + 1..] {
                    let shared = place.shrink(1.0).intersect(at.shrink(1.0));
                    let is_apart = what == "calendar" || !shared.is_positive();
                    assert!(is_apart, "{size:?} {what}: {text} and {other}");
                }
            }
        };
        let mut window = dates_with(size, Theme::Dark);
        fill(&mut window, "From", "0001-01-01");
        fill(&mut window, "To", "9999-12-31");
        window.get_by_label("Answer: 9998 years, 11 months, 30 days");
        check(&window, "longest");
        fill(&mut window, "From", "1500-01-31");
        fill(&mut window, "To", "1500-02-28");
        window.get_by_label("February has no day 31");
        window.get_by_label("Counted with today's calendar, which began in 1582");
        check(&window, "both notes");
        fill(&mut window, "To", "soon");
        check(&window, "mistake");
        click(&mut window, &["Form: Difference", "Add or subtract"]);
        fill(&mut window, "From", "1500-08-31");
        fill(&mut window, "Months", "1");
        window.get_by_label("Answer: Sunday, 30 September 1500");
        check(&window, "adding");
        click(&mut window, &["Calendar for From"]);
        check(&window, "calendar");
        for name in [
            "Month before",
            "Year after",
            "Friday, 31 August 1500",
            "Today",
        ] {
            let place = window.get_by_label(name).rect();
            assert!(whole.contains_rect(place), "{size:?} {name} {place}");
        }
    }
}

#[test]
fn the_small_window_goes_back_to_the_dates() {
    let mut window = dates_with((420.0, 640.0), Theme::Dark);
    fill(&mut window, "To", "28 Dec 2026");
    click(&mut window, &["Keep on top"]);
    type_in(&mut window, "7");
    assert_eq!(line(&window), "7");
    click(&mut window, &["Back to full view"]);
    window.get_by_label("Answer: 1 day");
}

#[test]
fn dates_are_idle_too() {
    let mut window = dates();
    click(
        &mut window,
        &["Calendar for To", "Monday, 28 December 2026"],
    );
    window.run_steps(5);
    for _ in 0..60 {
        window.step();
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert_eq!(delay, Duration::MAX, "it asked for another frame");
    }
}

#[test]
fn pictures_of_the_dates() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = dates_with((340.0, 580.0), theme);
        fill(&mut window, "To", "1 Mar 2027");
        press(&mut window, Key::Enter);
        window.snapshot(format!("dates-difference-{name}"));
        click(&mut window, &["Calendar for To"]);
        window.snapshot(format!("dates-calendar-{name}"));
        press(&mut window, Key::Escape);
        fill(&mut window, "To", "1/3/2027");
        press(&mut window, Key::Enter);
        window.snapshot(format!("dates-mistake-{name}"));
        click(&mut window, &["Form: Difference", "Add or subtract"]);
        fill(&mut window, "From", "31 Jan 2027");
        fill(&mut window, "Months", "1");
        window.snapshot(format!("dates-add-{name}"));
        all.extend_harness(&mut window);
    }
    for (size, name) in [
        ((300.0, 460.0), "smallest"),
        ((800.0, 360.0), "low"),
        ((568.0, 240.0), "low-smallest"),
        ((900.0, 600.0), "wide"),
    ] {
        let mut window = dates_with(size, Theme::Dark);
        for (field, date) in [(DateField::From, day(1, 1, 31)), (DateField::To, Date::MAX)] {
            act(&mut window, Action::Dates(DatesAction::Set(field, date)));
        }
        window.snapshot(format!("dates-{name}"));
        act(&mut window, Action::Dates(DatesAction::Form(Form::Add)));
        click(&mut window, &["Calendar for From"]);
        window.snapshot(format!("dates-{name}-calendar"));
        all.extend_harness(&mut window);
    }
}

/// The window was left open over midnight.
#[test]
fn today_changes_only_its_own_field() {
    let mut window = dates();
    act(
        &mut window,
        Action::Dates(DatesAction::Today(day(2026, 12, 26))),
    );
    window.get_by_label("From: 26 Dec 2026");
    click(&mut window, &["Calendar for To", "Today"]);
    window.get_by_label("From: 26 Dec 2026");
    window.get_by_label("To: 27 Dec 2026");
    window.get_by_label("Answer: 1 day");
}

/// Phones only open their keyboard while they tell of the finger, so the next frame is too late.
#[test]
fn a_tap_on_a_field_opens_the_keyboard_at_once() {
    let mut window = dates();
    let pos = window.get_by_label("From: 27 Dec 2026").rect().center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let start = Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase: TouchPhase::Start,
        pos,
        force: None,
    };
    // Browsers tell of the press twice.
    for events in [vec![button(true)], vec![button(true), start]] {
        window.input_mut().events.extend(events);
        window.step();
        assert!(!wants_keyboard(&window));
    }
    window.input_mut().events.push(button(false));
    window.step();
    assert!(wants_keyboard(&window));
}

const ECB: &str = include_str!("rates/ecb.xml");
const FRANKFURTER: &str = include_str!("rates/frankfurter.json");

/// A network that answers when the test says so.
#[derive(Clone, Default)]
struct Network(Rc<RefCell<Traffic>>);

#[derive(Default)]
struct Traffic {
    requests: Vec<Source>,
    answers: VecDeque<Answer>,
}

impl Fetch for Network {
    fn start(&mut self, source: Source, _: Box<dyn Fn() + Send + Sync>) {
        self.0.borrow_mut().requests.push(source);
    }

    fn take(&mut self) -> Option<Answer> {
        self.0.borrow_mut().answers.pop_front()
    }
}

impl Network {
    fn count(&self) -> usize {
        self.0.borrow().requests.len()
    }

    /// Answers the last request.
    fn answer(&self, window: &mut Window, text: Option<&str>) {
        let source = *self.0.borrow().requests.last().unwrap();
        let answer = (source, text.map(String::from));
        self.0.borrow_mut().answers.push_back(answer);
        settle(window);
    }

    /// The same with the table of 24 December 2026.
    fn succeed(&self, window: &mut Window) {
        let source = *self.0.borrow().requests.last().unwrap();
        let text = match source {
            Source::CentralBank => ECB,
            Source::Frankfurter => FRANKFURTER,
        };
        self.answer(window, Some(text));
    }
}

/// So many days after 27 December 2026, at noon.
fn moment(days: u32) -> Moment {
    Moment {
        day: Date::from_number(day(2026, 12, 27).number() + days).unwrap(),
        seconds: 1_798_372_800 + u64::from(days) * 86_400,
    }
}

/// The converter on 27 December 2026, before anybody was asked about the internet.
fn online_with(size: (f32, f32), theme: Theme) -> (Window, Network) {
    let network = Network::default();
    let fetch = network.clone();
    let mut window = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_os(eframe::egui::os::OperatingSystem::Windows)
        .with_step_dt(0.01)
        .with_max_steps(MOST_STEPS)
        .build_eframe(move |cc| {
            let mut session = Session::default();
            session.act(Action::Change(Settings {
                theme,
                ..Settings::default()
            }));
            session.act(Action::Mode(Mode::Converter));
            let app = App::with_session(&cc.egui_ctx, session);
            app.with_today(day(2026, 12, 27))
                .with_fetch(Box::new(fetch))
        });
    settle(&mut window);
    (window, network)
}

fn online() -> (Window, Network) {
    online_with((340.0, 580.0), Theme::Dark)
}

/// The converter with rates, for lengths.
fn with_rates(size: (f32, f32), theme: Theme) -> Window {
    let (mut window, network) = online_with(size, theme);
    act(&mut window, Action::Quantity(Quantity::Currency));
    click(&mut window, &["Get rates"]);
    network.succeed(&mut window);
    act(&mut window, Action::Quantity(Quantity::Length));
    window
}

fn is_there(window: &Window, text: &str) -> bool {
    window.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn nothing_is_sent_before_the_question_is_answered() {
    let (mut window, network) = online();
    for quantity in Quantity::ALL {
        act(&mut window, Action::Quantity(quantity));
        type_in(&mut window, "1=");
        assert!(is_there(&window, "from ecb.europa.eu") == (quantity == Quantity::Currency));
    }
    // The keys still work.
    click(&mut window, &["Clear", "7", "8"]);
    assert_eq!(line(&window), "78");
    click(&mut window, &["Menu", "Settings", "Back"]);
    assert_eq!(network.count(), 0);

    click(&mut window, &["Get rates"]);
    assert_eq!(network.0.borrow().requests, [Source::CentralBank]);
    let fetching = |window: &Window| window.state().session().settings().fetching;
    assert_eq!(fetching(&window), Fetching::Daily);
    window.get_by_label("Getting exchange rates…");
    assert!(is_disabled(&window, "Get newer rates"));
    // Typing works meanwhile.
    press(&mut window, Key::Escape);
    type_in(&mut window, "100");
    network.succeed(&mut window);
    window.get_by_label("ECB, 24 Dec 2026");
    window.get_by_label("Answer: 93.50…");
    window.get_by_label("British pound: 78.28…");
    assert!(!is_there(&window, "Also:"));
    assert_eq!(network.count(), 1);
}

#[test]
fn rates_can_be_fetched_only_by_hand() {
    let (mut window, network) = online();
    act(&mut window, Action::Quantity(Quantity::Currency));
    click(&mut window, &["Only when I press the key for it"]);
    window.get_by_label("No exchange rates yet");
    type_in(&mut window, "100=");
    window.get_by_label("There are no exchange rates yet");
    assert_eq!(network.count(), 0);
    click(&mut window, &["Get newer rates"]);
    assert_eq!(network.count(), 1);
    network.answer(&mut window, None);
    window.get_by_label("No exchange rates yet. Is there a network?");
    click(&mut window, &["Get newer rates"]);
    network.succeed(&mut window);
    // `=` was waiting for them.
    window.get_by_label("Answer: 93.50…");
    assert!(is_final(&window));
    window.state_mut().set_now(moment(3));
    settle(&mut window);
    assert_eq!(network.count(), 2);
    click(&mut window, &["History"]);
    window.get_by_label("100 = 93.50…, USD → EUR, 24 Dec 2026");
}

#[test]
fn old_rates_do_not_look_like_new_ones() {
    let (mut window, network) = online_with((500.0, 640.0), Theme::Dark);
    act(&mut window, Action::Quantity(Quantity::Currency));
    click(&mut window, &["Get rates"]);
    network.succeed(&mut window);
    let color = |window: &Window| {
        let shapes = window.output().shapes.iter();
        let mut colors = shapes.filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text().starts_with("ECB, 24") => {
                Some(text.galley.job.sections[0].format.color)
            }
            _ => None,
        });
        colors.next().unwrap()
    };
    let normal = color(&window);
    window.state_mut().set_now(moment(4));
    settle(&mut window);
    assert_eq!(color(&window), normal);
    assert_eq!(network.count(), 2);
    network.answer(&mut window, None);
    window.get_by_label("ECB, 24 Dec 2026. Could not get newer ones");
    window.state_mut().set_now(moment(5));
    settle(&mut window);
    assert_ne!(color(&window), normal);
}

/// Nobody touches the window, but it is still drawn once an hour.
#[test]
fn an_open_window_gets_new_rates_on_the_next_day() {
    let (mut window, network) = online();
    act(&mut window, Action::Quantity(Quantity::Currency));
    click(&mut window, &["Get rates"]);
    network.succeed(&mut window);
    let hour = Duration::from_secs(3600);
    let delay = |window: &Window| window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
    for _ in 0..20 {
        window.step();
        let delay = delay(&window);
        assert!(delay <= hour && delay > hour / 2, "{delay:?}");
    }
    assert_eq!(network.count(), 1);
    window.state_mut().set_now(moment(1));
    window.step();
    assert_eq!(network.count(), 2);
    network.succeed(&mut window);
    window.run_steps(5);
    assert_eq!(network.count(), 2);
    // Nothing of this happens for other units.
    act(&mut window, Action::Quantity(Quantity::Length));
    window.state_mut().set_now(moment(2));
    window.run_steps(5);
    assert_eq!(delay(&window), Duration::MAX);
    assert_eq!(network.count(), 2);
}

#[test]
fn the_about_page_links_the_project_and_funding() {
    let mut window = window();
    click(&mut window, &["Menu", "About"]);
    for text in [
        "Source code",
        "GitHub Sponsors",
        "PayPal",
        "License of Selawik",
        "PedroM and its source",
        "Libraries and their licenses",
        "Full texts of their licenses",
    ] {
        assert!(is_there(&window, text), "{text}");
    }
    click(&mut window, &["Back"]);
}

#[test]
fn the_settings_say_where_rates_are_from() {
    let (mut window, network) = online();
    act(&mut window, Action::Quantity(Quantity::Currency));
    let settings = |window: &Window| window.state().session().settings().clone();
    click(&mut window, &["Menu", "Settings"]);
    for text in [
        "ecb.europa.eu",
        "api.frankfurter.dev",
        "The web version always uses it. Its traffic goes through Cloudflare, which sees your IP address.",
        "Rates are only for information",
    ] {
        assert!(is_there(&window, text), "{text}");
    }
    // It is far down.
    window.get_by_label("Frankfurter").scroll_to_me();
    settle(&mut window);
    click(&mut window, &["Get exchange rates daily"]);
    assert_eq!(settings(&window).fetching, Fetching::Daily);
    // Currencies are not shown now.
    assert_eq!(network.count(), 0);
    click(&mut window, &["Frankfurter", "Back"]);
    assert_eq!(network.0.borrow().requests, [Source::Frankfurter]);
    network.succeed(&mut window);
    window.get_by_label("ECB via Frankfurter, 24 Dec 2026");
    click(&mut window, &["Menu", "Settings"]);
    window.get_by_label("European Central Bank").scroll_to_me();
    settle(&mut window);
    click(
        &mut window,
        &["European Central Bank", "Never get exchange rates", "Back"],
    );
    assert_eq!(network.count(), 1);
    window.get_by_label("ECB via Frankfurter, 24 Dec 2026");
    assert!(!is_there(&window, "Get newer rates"));
    // The question is about the chosen source.
    let mut other = online().0;
    act(
        &mut other,
        Action::Change(Settings {
            source: Source::Frankfurter,
            ..Settings::default()
        }),
    );
    act(&mut other, Action::Quantity(Quantity::Currency));
    assert!(is_there(&other, "from api.frankfurter.dev"));
    assert!(is_there(&other, "Cloudflare"));
}

#[test]
fn without_leave_there_are_no_rates() {
    let (mut window, network) = online();
    act(&mut window, Action::Quantity(Quantity::Currency));
    let settings = window.state().session().settings().clone();
    act(
        &mut window,
        Action::Change(Settings {
            fetching: Fetching::Never,
            ..settings
        }),
    );
    window.get_by_label("No exchange rates. The settings do not allow to get them");
    assert!(!is_there(&window, "Get newer rates"));
    assert_eq!(network.count(), 0);
}

#[test]
fn rates_are_kept() {
    let mut window = with_rates((340.0, 580.0), Theme::Dark);
    act(&mut window, Action::Quantity(Quantity::Currency));
    let mut storage = Files::default();
    eframe::App::save(window.state_mut(), &mut storage);
    let open = |storage: Files| {
        let network = Network::default();
        let fetch = network.clone();
        let mut window = Harness::builder().build_eframe(move |cc| {
            let app = App::with_storage(&cc.egui_ctx, Some(&storage));
            app.with_today(day(2026, 12, 27))
                .with_fetch(Box::new(fetch))
        });
        type_in(&mut window, "100");
        (window, network)
    };
    let (window, network) = open(Files(storage.0.clone()));
    window.get_by_label("Answer: 93.50…");
    window.get_by_label("ECB, 24 Dec 2026");
    assert_eq!(network.count(), 0);
    // A broken text of rates costs nothing else.
    let key = storage.0.iter().find(|(_, text)| text.contains("1.0695"));
    let key = key.unwrap().0.clone();
    storage.0.insert(key, "(table:Some(".into());
    let (window, network) = open(storage);
    window.get_by_label("Quantity: Currency");
    window.get_by_label("Getting exchange rates…");
    assert_eq!(network.count(), 1);
}

/// Nobody looks for what is below the end of a menu that seems whole.
#[test]
fn the_menu_shows_every_quantity() {
    let mut window = converter();
    click(&mut window, &["Quantity: Length"]);
    let painted = painted(&window);
    for quantity in Quantity::ALL {
        let is_seen = |(text, place, visible): &(String, Rect, Rect)| {
            text == quantity.name() && visible.contains_rect(*place)
        };
        assert!(painted.iter().any(is_seen), "{quantity:?}");
    }
}

/// Everything about rates that can be seen, at the smallest sizes.
#[test]
fn rates_fit_every_window() {
    for size in [
        (300.0, 460.0),
        (800.0, 360.0),
        (568.0, 240.0),
        (340.0, 580.0),
    ] {
        for source in [Source::CentralBank, Source::Frankfurter] {
            let whole = Rect::from_min_size(Default::default(), vec2(size.0, size.1));
            let check = |window: &Window, what: &str| {
                let mut texts = 0;
                for (text, place, visible) in painted(window) {
                    // The line, the answer and the list scroll.
                    let is_ours = [
                        "exchange",
                        "ECB",
                        "newer",
                        "Get rates",
                        "Dec 2026",
                        "Only when",
                    ];
                    if is_ours.iter().any(|part| text.contains(part)) {
                        let seen = visible.intersect(whole).expand(1.0);
                        assert!(seen.contains_rect(place), "{size:?} {what}: {text} {place}");
                        texts += 1;
                    }
                }
                assert!(texts > 0, "{size:?} {what}");
                let keys = keypad::CONVERTER.iter().flatten();
                let keys = keys.map(|key| window.get_by_label(key.name).rect());
                let keys = keys.collect::<Vec<_>>();
                for (text, place, _) in painted(window) {
                    if text.contains("exchange") || text.contains("Dec 2026") {
                        let is_free = keys.iter().all(|key| !key.intersects(place));
                        assert!(is_free, "{size:?} {what}: {text}");
                    }
                }
            };
            let (mut window, network) = online_with(size, Theme::Dark);
            act(
                &mut window,
                Action::Change(Settings {
                    source,
                    ..Settings::default()
                }),
            );
            act(&mut window, Action::Quantity(Quantity::Currency));
            check(&window, "question");
            for (name, text) in [
                ("Get rates", "Get rates"),
                ("Only when I press the key for it", "Only when"),
            ] {
                let key = window.get_by_label(name).rect().shrink2(vec2(4.0, 0.0));
                let all = painted(&window);
                let on_key = all.iter().find(|(painted, ..)| painted.starts_with(text));
                assert!(key.contains_rect(on_key.unwrap().1), "{size:?}: {text}");
            }
            click(&mut window, &["Get rates"]);
            check(&window, "getting");
            network.answer(&mut window, None);
            check(&window, "failed");
            click(&mut window, &["Get newer rates"]);
            network.succeed(&mut window);
            type_in(&mut window, "123456789");
            check(&window, "rates");
            window.state_mut().set_now(moment(20));
            settle(&mut window);
            network.answer(&mut window, None);
            check(&window, "old rates");
            let settings = window.state().session().settings().clone();
            act(
                &mut window,
                Action::Change(Settings {
                    fetching: Fetching::Never,
                    ..settings
                }),
            );
            check(&window, "never");
        }
    }
}

#[test]
fn a_window_of_a_test_is_offline() {
    let mut window = converter();
    act(&mut window, Action::Quantity(Quantity::Currency));
    click(&mut window, &["Get rates"]);
    std::thread::sleep(Duration::from_millis(50));
    settle(&mut window);
    window.get_by_label("Getting exchange rates…");
}

#[test]
fn pictures_of_currencies() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let (mut window, network) = online_with((340.0, 580.0), theme);
        act(&mut window, Action::Quantity(Quantity::Currency));
        window.snapshot(format!("currency-question-{name}"));
        click(&mut window, &["Get rates"]);
        network.succeed(&mut window);
        type_in(&mut window, "100=");
        window.snapshot(format!("currency-{name}"));
        window.state_mut().set_now(moment(20));
        settle(&mut window);
        network.answer(&mut window, None);
        window.snapshot(format!("currency-old-{name}"));
        click(&mut window, &["Menu", "Settings"]);
        window.get_by_label("Frankfurter").scroll_to_me();
        settle(&mut window);
        window.snapshot(format!("currency-settings-{name}"));
        all.extend_harness(&mut window);
    }
    for (size, name) in [((300.0, 460.0), "smallest"), ((568.0, 240.0), "low")] {
        let (mut window, network) = online_with(size, Theme::Dark);
        act(&mut window, Action::Quantity(Quantity::Currency));
        window.snapshot(format!("currency-question-{name}"));
        click(&mut window, &["Get rates"]);
        network.answer(&mut window, None);
        window.snapshot(format!("currency-failed-{name}"));
        click(&mut window, &["Get newer rates"]);
        network.succeed(&mut window);
        type_in(&mut window, "100");
        window.snapshot(format!("currency-{name}"));
        all.extend_harness(&mut window);
    }
}

/// A window in the REPL, after something was typed. `=` is the equals key.
fn repl(text: &str) -> Window {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, text);
    window
}

#[test]
fn an_extra_bracket_can_be_typed_in_the_repl() {
    let mut window = repl("2)=");
    assert_eq!(line(&window), "2)");
    let Shown::Mistake(mistake) = window.state().session().shown() else {
        panic!("{:?}", window.state().session().shown());
    };
    assert_eq!(mistake.message, "This bracket has no partner");
    press(&mut window, Key::Escape);
    type_in(&mut window, "1=)");
    assert_eq!(line(&window), ")");
    // The other modes keep their rule.
    act(&mut window, Action::Mode(Mode::Standard));
    press(&mut window, Key::Escape);
    type_in(&mut window, "2)");
    assert_eq!(line(&window), "2");
}

#[test]
fn keys_wait_for_the_answer_in_the_repl() {
    let window = repl("5!=*2=");
    let session = window.state().session();
    let lines: Vec<_> = (session.pairs().into_iter())
        .map(|(_, entry)| entry.line())
        .collect();
    assert_eq!(lines, ["5!", "ans×2"]);
    assert_eq!((line(&window), answer(&window)), ("".into(), "240".into()));
}

#[test]
fn arrows_go_through_the_lines_of_the_repl() {
    let mut window = repl("1+1=2+2=3");
    press(&mut window, Key::ArrowUp);
    press(&mut window, Key::ArrowUp);
    assert_eq!(line(&window), "1+1");
    press(&mut window, Key::ArrowLeft);
    type_in(&mut window, "0");
    assert_eq!(line(&window), "1+01");
    press(&mut window, Key::ArrowDown);
    press(&mut window, Key::ArrowDown);
    assert_eq!(line(&window), "3");
    chord(&mut window, Modifiers::SHIFT, Key::ArrowUp);
    assert_eq!(line(&window), "3");
    // They choose from an open menu.
    click(&mut window, &["Menu"]);
    press(&mut window, Key::ArrowUp);
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "3");

    act(&mut window, Action::Mode(Mode::Standard));
    press(&mut window, Key::ArrowUp);
    assert_eq!(line(&window), "3");
}

#[test]
fn the_repl_is_a_mode() {
    let mut window = window();
    type_in(&mut window, "1+2");
    let modes = [
        (Key::Num9, Mode::Repl),
        (Key::Num8, Mode::HpCalculator),
        (Key::Num1, Mode::Standard),
        (Key::Num9, Mode::Repl),
    ];
    for (key, mode) in modes {
        chord(&mut window, Modifiers::ALT, key);
        assert_eq!(window.state().session().mode(), mode);
    }
    assert_eq!(line(&window), "1+2");
    act(&mut window, Action::Mode(Mode::Standard));
    // It is the last one.
    click(&mut window, &["Menu"]);
    let place = |name| window.get_by_label(name).rect().top();
    assert!(place("HP calculator") < place("REPL") && place("REPL") < place("Settings"));
    click(&mut window, &["REPL"]);
    assert_eq!(window.state().session().mode(), Mode::Repl);
    click(&mut window, &["Menu", "Settings", "Start with the REPL"]);
    let settings = window.state().session().settings();
    assert_eq!(settings.start_mode, Some(Mode::Repl));
}

/// The filled boxes that the last frame painted, with their colors.
fn boxes(window: &Window) -> Vec<(Rect, Color32)> {
    let shapes = window.output().shapes.iter();
    let boxes = shapes.filter_map(|clipped| match &clipped.shape {
        eframe::egui::Shape::Rect(shape) => Some((shape.rect, shape.fill)),
        _ => None,
    });
    boxes.collect()
}

#[test]
fn the_repl_shows_pairs_and_the_input() {
    for size in [(340.0, 580.0), (300.0, 460.0), (900.0, 400.0)] {
        let mut window = window_with(size, Theme::Dark);
        act(&mut window, Action::Mode(Mode::Repl));
        type_in(&mut window, "sin(60)=*2=1/3");
        let place = |name| window.get_by_label(name).rect();
        let first = place("sin(60) = sqrt(3)/2");
        let second = place("ans×2 = sqrt(3)");
        let input = place("Calculation");
        let preview = place("Answer: 1/3");
        assert!(first.bottom() < second.top(), "{size:?}");
        assert!(second.bottom() <= input.top(), "{size:?}");
        assert!(input.bottom() <= preview.top() + 0.5, "{size:?}");
        assert!(preview.bottom() <= size.1, "{size:?}");
        for gone in ["Equals", "7", "History", "Memory store"] {
            assert!(window.query_by_label(gone).is_none(), "{gone} {size:?}");
        }
        // The other form is there too, and the line is at the left.
        let texts = painted(&window);
        let find = |text: &str| {
            texts
                .iter()
                .find(|(painted, ..)| painted == text)
                .unwrap()
                .1
        };
        assert!(find("0.8660254037844386…").top() > find("sin(60)").bottom());
        assert!(find("sin(60)").left() < 40.0);
        // Nothing stands for an empty line.
        press(&mut window, Key::Escape);
        assert!(window.query_by_label("Answer: 0").is_none());
    }
}

#[test]
fn a_second_form_shows_the_base() {
    let mut window = repl("hex(FF)+1=");
    window.get_by_label("hex(FF)+1 = 256, also hex(100)");
    let texts = painted(&window);
    assert!(texts.iter().any(|(text, ..)| text == "hex(100)"));
    // It takes the place of the decimal.
    type_in(&mut window, "10/2 to bin");
    window.get_by_label("Answer: 5");
    window.get_by_label("Also: bin(101)");

    let mut window = scientific();
    type_in(&mut window, "0xFF+1=");
    window.get_by_label("Answer: 256");
    window.get_by_label("Also: 0x100");
}

#[test]
fn a_long_binary_form_wraps() {
    let digits = format!("bin(1{})", "0".repeat(180));
    let mut window = window_with((320.0, 580.0), Theme::Dark);
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, "2^180 to bin");
    window.get_by_label(&format!("Also: {digits}"));
    let texts = painted(&window);
    let (_, place, clip) = (texts.iter())
        .find(|(text, ..)| text.starts_with("bin(1") && text.ends_with('…'))
        .unwrap();
    assert!(clip.expand(0.5).contains_rect(*place), "{place} {clip}");

    type_in(&mut window, "=7=");
    let texts = painted(&window);
    let (_, place, clip) = texts.iter().find(|(text, ..)| *text == digits).unwrap();
    assert!(place.height() > 30.0, "{place}");
    assert!(clip.expand(0.5).contains_rect(*place), "{place} {clip}");
    let pair = window.get_by_label_contains(", also bin(1").rect();
    let next = window.get_by_label("7 = 7").rect();
    assert!(pair.expand(0.5).contains_rect(*place), "{place} {pair}");
    assert!(pair.bottom() <= next.top(), "{pair} {next}");
}

#[test]
fn a_whole_pair_is_pointed_at() {
    let mut window = repl("1/3=2/3=");
    let first = window.get_by_label("1÷3 = 1/3").rect();
    let second = window.get_by_label("2÷3 = 2/3").rect();
    let before = boxes(&window);
    let mut seen = Vec::new();
    for place in [
        first.left_top() + vec2(20.0, 12.0),
        first.center(),
        first.right_bottom() - vec2(20.0, 12.0),
        first.left_bottom() + vec2(20.0, -8.0),
    ] {
        window.hover_at(place);
        settle(&mut window);
        let new = boxes(&window).into_iter();
        let new: Vec<_> = new.filter(|shown| !before.contains(shown)).collect();
        assert_eq!(new.len(), 1, "{place}");
        assert_eq!(new[0].0, first);
        seen.push(new[0].1);
    }
    assert!(seen.iter().all(|color| *color == seen[0]));
    assert!(!first.intersects(second));
}

#[test]
fn a_pair_comes_back_with_a_click() {
    let mut window = repl("1+1=2+2=3+3=");
    click(&mut window, &["2+2 = 4"]);
    assert_eq!(line(&window), "2+2");
    let pair = window.get_by_label("2+2 = 4").rect();
    let bars = boxes(&window).into_iter();
    let bars: Vec<_> = bars.filter(|(bar, _)| bar.width() == 3.0).collect();
    assert_eq!(bars.len(), 1);
    assert!(pair.contains_rect(bars[0].0));
    type_in(&mut window, "0=");
    assert_eq!(answer(&window), "22");
    window.get_by_label("2+20 = 22");
}

#[test]
fn a_long_line_wraps_in_its_pair() {
    let long = "12+".repeat(66) + "12";
    let mut window = repl(&format!("1/3={long}=2/3="));
    act(&mut window, Action::Edit(Edit::Clear));
    let texts = painted(&window);
    let wrapped = texts.iter().find(|(text, ..)| *text == long).unwrap().1;
    assert!(
        wrapped.height() > 60.0 && wrapped.width() < 330.0,
        "{wrapped}"
    );
    for (index, (a, place, _)) in texts.iter().enumerate() {
        for (b, other, _) in &texts[index + 1..] {
            // Their boxes are higher than what is drawn.
            let [place, other] = [place, other].map(|place| place.shrink2(vec2(0.0, 5.0)));
            let shared = place.intersect(other);
            // Parts of a drawn fraction are close to each other.
            assert!(!shared.is_positive() || a.len() < 3, "{a} and {b}");
        }
    }
}

/// A REPL with many finished lines.
fn long_repl(count: usize) -> Window {
    let mut session = Session::default();
    session.act(Action::Change(Settings {
        history_limit: count,
        theme: Theme::Dark,
        ..Settings::default()
    }));
    session.act(Action::Mode(Mode::Repl));
    for number in 0..count {
        let text = match number % 3 {
            0 => format!("{number}"),
            1 => format!("{number}÷7"),
            _ => format!("{number}+{}", "10+".repeat(30) + "1"),
        };
        session.act(Action::Edit(Edit::Insert(text)));
        let job = session.act(Action::Equals).unwrap();
        session.finish(abacus::session::calculate(&job));
    }
    let mut window = Harness::builder()
        .with_size(vec2(340.0, 580.0))
        .with_os(eframe::egui::os::OperatingSystem::Windows)
        .with_step_dt(0.01)
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| App::with_session(&cc.egui_ctx, session));
    settle(&mut window);
    window
}

#[test]
fn a_new_answer_scrolls_to_the_end() {
    let mut window = long_repl(51);
    let input = window.get_by_label("Calculation").rect().top();
    let is_whole = |window: &Window, name: &str| {
        let pair = window.query_by_label(name).map(|pair| pair.rect());
        pair.is_some_and(|pair| pair.top() >= 40.0 && pair.bottom() <= input)
    };
    assert!(is_whole(&window, "49÷7 = 7"));
    for _ in 0..40 {
        press(&mut window, Key::PageUp);
    }
    assert!(is_whole(&window, "0 = 0") && !is_whole(&window, "49÷7 = 7"));
    // It stays there until something is new.
    type_in(&mut window, "4+4");
    assert!(is_whole(&window, "0 = 0"));
    assert_eq!(line(&window), "4+4");
    press(&mut window, Key::PageDown);
    assert!(!is_whole(&window, "0 = 0"));
    press(&mut window, Key::Enter);
    assert!(is_whole(&window, "4+4 = 8"));
    for _ in 0..12 {
        press(&mut window, Key::ArrowUp);
    }
    let stepped = line(&window);
    assert_eq!(stepped, "40÷7");
    assert!(is_whole(&window, "40÷7 = 40/7"));
    assert!(!is_whole(&window, "4+4 = 8"));
}

#[test]
fn a_long_history_is_quick() {
    let count = |window: &Window| window.output().shapes.len();
    let few = count(&long_repl(30));
    let mut window = long_repl(1000);
    assert!(count(&window) < 2 * few);
    let start = Instant::now();
    for _ in 0..60 {
        window.key_press(Key::PageUp);
        window.step();
        assert!(count(&window) < 2 * few);
    }
    // Even without optimization.
    let passed = start.elapsed();
    assert!(passed < Duration::from_secs(3), "{passed:?}");
}

#[test]
fn the_repl_has_the_angle_unit() {
    let mut window = repl("");
    click(&mut window, &["Angle unit: degrees"]);
    assert_eq!(window.state().session().angle(), AngleUnit::Radians);
    press(&mut window, Key::F5);
    window.get_by_label("Angle unit: gradians");
    press(&mut window, Key::F3);
    window.get_by_label("Angle unit: degrees");
    // The history is there already.
    type_in(&mut window, "12");
    chord(&mut window, Modifiers::COMMAND, Key::H);
    assert_eq!(line(&window), "12");
}

#[test]
fn a_finger_on_the_list_keeps_the_keyboard() {
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, "1+1=");
    type_in(&mut window, "2+2=");
    // It does not open it either.
    assert!(!tap(&mut window, "1+1 = 2"));
    assert_eq!(line(&window), "1+1");
    assert!(tap(&mut window, "Calculation"));
    assert!(tap(&mut window, "2+2 = 4"));
    assert_eq!(line(&window), "2+2");
    assert!(!tap(&mut window, "Angle unit: degrees"));
}

/// Every place of the REPL's list, with long and high answers.
fn full_repl(size: (f32, f32), theme: Theme) -> Window {
    let mut window = window_with(size, theme);
    act(&mut window, Action::Mode(Mode::Repl));
    let long = "12.5+".repeat(12) + "1/3";
    type_in(&mut window, "sin(60)+√(8)/6=");
    type_in(&mut window, &format!("{long}="));
    type_in(&mut window, "2^200+1/3=");
    type_in(&mut window, "0.1+0.2=");
    type_in(&mut window, "*3/7");
    window
}

#[test]
fn pictures_of_the_repl() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = full_repl((340.0, 580.0), theme);
        let place = window.get_by_label_contains("0.1+0.2 = ").rect().center();
        window.hover_at(place);
        settle(&mut window);
        window.snapshot(format!("repl-{name}"));
        all.extend_harness(&mut window);
    }
    let mut window = full_repl((340.0, 580.0), Theme::Dark);
    press(&mut window, Key::Escape);
    type_in(&mut window, "2×(3+)=");
    window.snapshot("repl-mistake-dark");
    all.extend_harness(&mut window);
    let mut window = full_repl((900.0, 500.0), Theme::Dark);
    press(&mut window, Key::ArrowUp);
    window.snapshot("repl-wide-dark");
    all.extend_harness(&mut window);
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = window_with((340.0, 580.0), theme);
        act(&mut window, Action::Mode(Mode::Repl));
        type_in(&mut window, "1/3+1/6=0.1+0.2=2*lo");
        window.snapshot(format!("complete-{name}"));
        all.extend_harness(&mut window);
    }
    let mut window = repl("1/3+1/6=5+an");
    window.snapshot("complete-ans-dark");
    all.extend_harness(&mut window);
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    window
        .state_mut()
        .set_visible(Some(Rangef::new(0.0, 380.0)));
    type_in(&mut window, "1/3+1/6=");
    tap(&mut window, "Calculation");
    type_in(&mut window, "co");
    window.snapshot("complete-phone-dark");
    all.extend_harness(&mut window);
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, "1/3+1/6=");
    type_in(&mut window, "*2=");
    type_in(&mut window, "ln(2");
    tap(&mut window, "Calculation");
    window.snapshot("repl-phone-dark");
    all.extend_harness(&mut window);
}

#[test]
fn pictures_of_bases() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = with_word(window_with((360.0, 560.0), theme));
        type_in(&mut window, "hex(FF)+1=");
        type_in(&mut window, "0xFF+1=");
        type_in(&mut window, "1000 to hex=");
        type_in(&mut window, "0b101*2");
        window.snapshot(format!("repl-bases-{name}"));
        all.extend_harness(&mut window);
    }
}

fn repl_lines(window: &Window) -> Vec<String> {
    let pairs = window.state().session().pairs().into_iter();
    pairs.map(|(_, entry)| entry.line().into()).collect()
}

#[test]
fn a_pair_has_a_menu() {
    let mut window = repl("5!=1/3+1/6=3+3=4");
    let name = "1÷3+1÷6 = 1/2";
    let items = ["Copy answer", "Copy line", "Delete", "Clear history"];
    right_click(&mut window, name);
    let places = items.map(|item| window.get_by_label(item).rect());
    assert!(places.is_sorted_by(|a, b| a.bottom() <= b.top()));
    assert_eq!(copied_by(&mut window, items[0]).as_deref(), Some("1/2"));
    assert!(window.query_by_label(items[0]).is_none());
    right_click(&mut window, name);
    assert_eq!(copied_by(&mut window, items[1]).as_deref(), Some("1÷3+1÷6"));
    // What is being typed stays.
    assert_eq!(line(&window), "4");
    right_click(&mut window, name);
    click(&mut window, &[items[2]]);
    assert_eq!(repl_lines(&window), ["5!", "3+3"]);
    right_click(&mut window, "5! = 120");
    click(&mut window, &[items[3]]);
    assert!(repl_lines(&window).is_empty());
    type_in(&mut window, "+1");
    assert_eq!(line(&window), "4+1");
}

/// The REPL after `FF+1` in 8 bits of programmer mode, and `2+2`.
fn with_word(mut window: Window) -> Window {
    act(&mut window, Action::Mode(Mode::Programmer));
    set_kind(&mut window, Size::Bits8, false);
    act(&mut window, Action::Base(Base::Hex));
    type_in(&mut window, "FF+1=");
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, "2+2=");
    window
}

const WORD: &str = "HEX, 8 bits, unsigned, cut: FF+1 = 0. Open in programmer mode";

#[test]
fn a_line_of_programmer_mode_opens_there() {
    let mut window = with_word(window());
    let pair = window.get_by_label(WORD).rect();
    assert!(pair.bottom() < window.get_by_label("2+2 = 4").rect().top());
    let texts = painted(&window);
    let place = |text: &str| texts.iter().find(|(found, ..)| found == text).unwrap().1;
    let (tag, line, answer) = (
        place("HEX, 8 bits, unsigned, cut"),
        place("FF+1"),
        place("0"),
    );
    assert!(tag.bottom() <= line.top() && line.bottom() <= answer.top());
    for place in [tag, line, answer] {
        assert!(pair.contains_rect(place), "{pair} {place}");
    }
    assert!(answer.right() > pair.right() - 20.0);
    click(&mut window, &[WORD]);
    assert_eq!(window.state().session().mode(), Mode::Programmer);
    assert_eq!(window.state().session().line().text(), "FF+1");
}

#[test]
fn a_line_of_programmer_mode_leaves_mini_mode() {
    let mut window = with_word(window_with((420.0, 640.0), Theme::Dark));
    act(&mut window, Action::Mode(Mode::Scientific));
    click(&mut window, &["Keep on top"]);
    window.set_size(vec2(300.0, 400.0));
    settle(&mut window);
    window.get_by_label(WORD).click();
    let commands = told(&mut window);
    assert!(commands.contains("InnerSize([420.0 640.0])"), "{commands}");
    window.set_size(vec2(420.0, 640.0));
    settle(&mut window);
    assert!(window.query_by_label("Back to full view").is_none());
    assert_eq!(window.state().session().mode(), Mode::Programmer);
    assert_eq!(line(&window), "FF+1");
}

#[test]
fn programmer_lines_have_a_menu() {
    let mut window = with_word(window());
    right_click(&mut window, WORD);
    window.get_by_label("Clear history");
    assert_eq!(
        copied_by(&mut window, "Copy answer").as_deref(),
        Some("0x0")
    );
    right_click(&mut window, WORD);
    assert_eq!(copied_by(&mut window, "Copy line").as_deref(), Some("FF+1"));
    right_click(&mut window, WORD);
    click(&mut window, &["Delete"]);
    assert_eq!(repl_lines(&window), ["2+2"]);
}

#[test]
fn long_words_are_whole_in_the_repl() {
    let mut window = window_with((300.0, 460.0), Theme::Dark);
    act(&mut window, Action::Mode(Mode::Programmer));
    act(&mut window, Action::Base(Base::Binary));
    type_in(&mut window, "~0=");
    act(&mut window, Action::Mode(Mode::Repl));
    let texts = painted(&window);
    let (text, place, clip) = (texts.iter())
        .find(|(text, ..)| text.starts_with("1111"))
        .unwrap();
    assert_eq!(text.matches('1').count(), 64);
    assert!(clip.expand(0.5).contains_rect(*place), "{place} {clip}");
}

#[test]
fn a_long_press_opens_the_menu_of_a_pair() {
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, "1+1=");
    let pos = window.get_by_label("1+1 = 2").rect().center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    window.event(button(true));
    window.event(finger(TouchPhase::Start, pos));
    for _ in 0..10 {
        window.step();
    }
    window.get_by_label("Copy line");
    for event in [
        button(false),
        Event::PointerGone,
        finger(TouchPhase::End, pos),
    ] {
        window.event(event);
        window.step();
    }
    settle(&mut window);
    window.get_by_label("Copy line");
    assert_eq!(line(&window), "");
}

#[test]
fn the_menu_opens_from_the_keyboard() {
    for (modifiers, key) in [(Modifiers::SHIFT, Key::F10), (Modifiers::NONE, Key::Menu)] {
        let mut window = repl("1+1=2+2=3");
        // It belongs to a pair.
        chord(&mut window, modifiers, key);
        assert!(window.query_by_label("Delete").is_none());
        press(&mut window, Key::ArrowUp);
        press(&mut window, Key::ArrowUp);
        chord(&mut window, modifiers, key);
        let menu = window.get_by_label("Copy answer").rect();
        let pair = window.get_by_label("1+1 = 2").rect();
        assert!(menu.intersects(pair), "{menu} {pair}");
        press(&mut window, Key::Escape);
        assert!(window.query_by_label("Delete").is_none());
        assert_eq!(line(&window), "1+1");
        chord(&mut window, modifiers, key);
        assert!(is_focused(&window, "Copy answer"));
        press(&mut window, Key::Tab);
        press(&mut window, Key::Tab);
        press(&mut window, Key::Enter);
        assert_eq!(repl_lines(&window), ["2+2"]);
        type_in(&mut window, "0");
        assert_eq!(line(&window), "1+10");
    }
}

#[test]
fn the_latest_pair_can_be_deleted_without_a_history() {
    let mut window = repl("");
    let settings = Settings {
        history_limit: 0,
        ..window.state().session().settings().clone()
    };
    act(&mut window, Action::Change(settings));
    type_in(&mut window, "1+1=2+2=");
    assert_eq!(repl_lines(&window), ["2+2"]);
    right_click(&mut window, "2+2 = 4");
    click(&mut window, &["Delete"]);
    assert!(repl_lines(&window).is_empty());
}

#[test]
fn the_repl_stays_above_the_keyboard() {
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    for number in 0..10 {
        type_in(&mut window, &format!("{number}+1="));
    }
    type_in(&mut window, "1/3");
    tap(&mut window, "Calculation");
    let names = ["Menu", "9+1 = 10", "Calculation", "Answer: 1/3", HANDLE];
    let places = |window: &Window| names.map(|name| window.get_by_label(name).rect());
    let before = places(&window);
    for (top, bottom) in [(0.0, 300.0), (120.0, 420.0)] {
        window
            .state_mut()
            .set_visible(Some(Rangef::new(top, bottom)));
        settle(&mut window);
        let shown = places(&window);
        for (name, place) in names.iter().zip(shown) {
            assert!(place.top() >= top && place.bottom() <= bottom, "{name}");
        }
        assert!(shown[1].bottom() <= shown[2].top());
    }
    // Nothing would fit there, or it is no keyboard.
    for visible in [Some(Rangef::new(0.0, 90.0)), None] {
        window.state_mut().set_visible(visible);
        settle(&mut window);
        assert_eq!(places(&window), before);
    }
    // The other modes have their line at the top.
    act(&mut window, Action::Mode(Mode::Standard));
    let before = window.get_by_label("Equals").rect();
    window
        .state_mut()
        .set_visible(Some(Rangef::new(0.0, 300.0)));
    settle(&mut window);
    assert_eq!(window.get_by_label("Equals").rect(), before);
}

#[test]
fn the_list_stays_at_its_end_while_it_grows() {
    let mut window = repl("");
    for number in 0..15 {
        type_in(&mut window, &format!("{number}+1="));
        let name = format!("{number}+1 = {}", number + 1);
        let pair = window.get_by_label(&name);
        let input = window.get_by_label("Calculation");
        let between = input.rect().top() - pair.rect().bottom();
        assert!((0.0..20.0).contains(&between), "{number}: {between}");
    }
}

#[test]
fn a_phone_on_its_side_has_room_for_the_input() {
    let mut window = phone();
    window.set_size(vec2(780.0, 330.0));
    act(&mut window, Action::Mode(Mode::Repl));
    type_in(&mut window, "1+1=");
    type_in(&mut window, "1/3");
    for bottom in [100.0, 120.0, 150.0, 200.0] {
        window
            .state_mut()
            .set_visible(Some(Rangef::new(0.0, bottom)));
        settle(&mut window);
        let input = window.get_by_label("Calculation").rect();
        let preview = window.get_by_label("Answer: 1/3").rect();
        assert!(input.top() >= 40.0 && input.height() >= 30.0, "{bottom}");
        assert!(preview.height() >= 14.0, "{bottom}: {preview}");
        assert!(input.bottom() <= preview.top() + 0.5 && preview.bottom() <= bottom);
    }
}

#[test]
fn a_click_during_a_calculation_brings_back_its_own_line() {
    let mut window = repl("");
    let settings = Settings {
        history_limit: 2,
        ..Settings::default()
    };
    act(&mut window, Action::Change(settings));
    type_in(&mut window, "1+1=");
    type_in(&mut window, "2+2=");
    type_in(&mut window, &slow_line());
    let place = window.get_by_label("2+2 = 4").rect().center();
    let button = |pressed| Event::PointerButton {
        pos: place,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    window.event(Event::PointerMoved(place));
    window.event(button(true));
    window.step();
    // The new answer pushes the oldest line out of the history before the click counts.
    let events = [Event::Text("=".into()), button(false)];
    window.input_mut().events.extend(events);
    settle(&mut window);
    assert!(window.query_by_label("1+1 = 2").is_none());
    assert_eq!(repl_lines(&window), ["2+2", &slow_line()]);
    assert_eq!(line(&window), "2+2");
}

#[test]
fn a_key_opens_the_menu_of_a_line_that_was_scrolled_away() {
    let mut window = repl("");
    for number in 0..15 {
        type_in(&mut window, &format!("{number}+1="));
    }
    for _ in 0..15 {
        press(&mut window, Key::ArrowUp);
    }
    for _ in 0..5 {
        press(&mut window, Key::PageDown);
    }
    assert!(window.query_by_label("0+1 = 1").is_none());
    window.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    settle(&mut window);
    window.get_by_label("0+1 = 1");
    window.get_by_label("Copy line");
}

#[test]
fn the_list_stays_out_of_the_input_in_a_low_window() {
    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    for number in 1..6 {
        type_in(&mut window, &format!("{number}+1="));
    }
    window
        .state_mut()
        .set_visible(Some(Rangef::new(0.0, 100.0)));
    settle(&mut window);
    let input = window.get_by_label("Calculation").rect();
    if let Some(pair) = window.query_by_label("5+1 = 6") {
        assert!(pair.rect().bottom() <= input.top(), "{:?}", pair.rect());
    }
}

/// The entries of the list of names, from the top. The first word is the name.
fn suggested(window: &Window) -> Vec<String> {
    let rows = window.query_all_by_role(Role::Button);
    let names = rows.filter_map(|row| {
        let label = row.accesskit_node().label()?;
        let (name, _) = label.split_once(": ")?;
        let is_row = name.contains('(') || name.contains(" = ") || name == "ans";
        is_row.then(|| name.split(['(', ' ']).next().unwrap().to_string())
    });
    names.collect()
}

/// The chosen entry.
fn chosen(window: &Window) -> Option<String> {
    let mut rows = window.query_all_by_role(Role::Button);
    let row = rows.find(|row| {
        let node = row.accesskit_node();
        let label = node.label().unwrap_or_default();
        label.contains(": ") && node.toggled() == Some(Toggled::True)
    })?;
    let label = row.accesskit_node().label()?;
    Some(label.split(['(', ' ']).next().unwrap().to_string())
}

fn has_line_focus(window: &Window) -> bool {
    is_focused(window, "Calculation")
}

#[test]
fn a_name_completes_with_tab() {
    let mut window = repl("2×lo");
    assert_eq!(suggested(&window), ["log", "floor"]);
    assert_eq!(chosen(&window).as_deref(), Some("log"));
    press(&mut window, Key::Tab);
    assert_eq!(line(&window), "2×log(");
    assert!(suggested(&window).is_empty());
    assert!(has_line_focus(&window));
    type_in(&mut window, "8)");
    assert_eq!(line(&window), "2×log(8)");

    // Nothing is left to complete.
    for text in ["2", "pi", "xyz", "l"] {
        let mut window = repl(text);
        press(&mut window, Key::Tab);
        assert_eq!(line(&window), text);
        assert!(!has_line_focus(&window), "{text}");
    }
    let mut window = repl("lo");
    window.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    settle(&mut window);
    assert_eq!(line(&window), "lo");
    assert!(!has_line_focus(&window));

    let mut window = self::window();
    type_in(&mut window, "lo");
    press(&mut window, Key::Tab);
    assert_eq!(line(&window), "lo");
    assert!(!has_line_focus(&window));
}

#[test]
fn the_arrows_choose_a_name() {
    let mut window = repl("sin");
    assert_eq!(suggested(&window), ["sin", "sinh", "asin", "asinh"]);
    press(&mut window, Key::ArrowDown);
    assert_eq!(chosen(&window).as_deref(), Some("sinh"));
    press(&mut window, Key::Tab);
    assert_eq!(line(&window), "sinh(");

    let mut window = repl("si");
    press(&mut window, Key::ArrowUp);
    assert_eq!(chosen(&window).as_deref(), Some("asinh"));
    press(&mut window, Key::ArrowDown);
    assert_eq!(chosen(&window).as_deref(), Some("sin"));
    press(&mut window, Key::ArrowDown);
    type_in(&mut window, "n");
    assert_eq!(chosen(&window).as_deref(), Some("sin"));
    press(&mut window, Key::Backspace);
    assert_eq!(chosen(&window).as_deref(), Some("sin"));
}

#[test]
fn enter_calculates_with_the_list_open() {
    let mut window = repl("ln(1)+sin");
    assert!(!suggested(&window).is_empty());
    press(&mut window, Key::Enter);
    assert_eq!(line(&window), "ln(1)+sin");
    assert!(matches!(
        window.state().session().shown(),
        Shown::Mistake(_)
    ));
    assert!(suggested(&window).is_empty());

    let mut window = repl("5+pi");
    assert_eq!(suggested(&window), ["pi"]);
    press(&mut window, Key::Enter);
    assert_eq!(repl_lines(&window), ["5+pi"]);

    // In one frame.
    let mut window = repl("5+p");
    let events = [Event::Text("i".into()), key(Key::Enter)];
    window.input_mut().events.extend(events);
    settle(&mut window);
    assert_eq!(repl_lines(&window), ["5+pi"]);
}

/// A key that is pressed.
fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn escape_closes_the_list_first() {
    let mut window = repl("2+lo");
    press(&mut window, Key::Escape);
    assert!(suggested(&window).is_empty());
    assert_eq!(line(&window), "2+lo");
    type_in(&mut window, "g");
    assert_eq!(suggested(&window), ["log"]);
    press(&mut window, Key::Escape);
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "");
}

#[test]
fn the_arrows_go_through_lines_without_a_list() {
    // With one entry, there is nothing to choose.
    for text in ["2+pi", "2", "2+xy"] {
        let mut window = repl(&format!("1+1={text}"));
        press(&mut window, Key::ArrowUp);
        assert_eq!(line(&window), "1+1", "{text}");
        assert!(suggested(&window).is_empty());
        press(&mut window, Key::ArrowDown);
        assert_eq!(line(&window), text);
        assert!(suggested(&window).is_empty());
    }
    let mut window = repl("1+1=pi+sin(2");
    type_in(&mut window, "+si");
    let events = [key(Key::Escape), key(Key::ArrowUp)];
    window.input_mut().events.extend(events);
    settle(&mut window);
    assert_eq!(line(&window), "1+1");
}

#[test]
fn a_name_completes_by_click_and_by_touch() {
    let mut window = repl("2×lo");
    window.get_by_label_contains("floor(x): ").click();
    settle(&mut window);
    assert_eq!(line(&window), "2×floor(");
    assert!(has_line_focus(&window));

    let mut window = phone();
    act(&mut window, Action::Mode(Mode::Repl));
    tap(&mut window, "Calculation");
    type_in(&mut window, "2×lo");
    let row = window.get_by_label_contains("floor(x): ");
    let name = row.accesskit_node().label().unwrap();
    assert!(tap(&mut window, &name));
    assert_eq!(line(&window), "2×floor(");
    assert!(wants_keyboard(&window));
}

#[test]
fn names_wait_for_the_answer() {
    let mut window = repl("");
    let slow = slow_line();
    let texts = [&slow, "=", "si"].map(|text| Event::Text(text.into()));
    window.input_mut().events.extend(texts);
    window.input_mut().events.push(key(Key::Tab));
    settle(&mut window);
    assert_eq!(repl_lines(&window).len(), 1);
    assert_eq!(line(&window), "sin(");
    assert!(has_line_focus(&window));
}

#[test]
fn the_list_can_be_turned_off() {
    let mut window = repl("1+1=2");
    let settings = Settings {
        suggests: false,
        ..window.state().session().settings().clone()
    };
    act(&mut window, Action::Change(settings));
    type_in(&mut window, "+lo");
    assert!(suggested(&window).is_empty());
    press(&mut window, Key::Tab);
    assert_eq!(line(&window), "2+log(");
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "");
    type_in(&mut window, "lo");
    press(&mut window, Key::ArrowUp);
    assert_eq!(line(&window), "1+1");

    click(&mut window, &["Menu", "Settings"]);
    let suggests = |window: &Window| window.state().session().settings().suggests;
    let text = window.state().session().to_text();
    assert!(!Session::from_text(&text).settings().suggests);
    // A file from before has no such setting.
    let old = text.replace("suggests:false,", "");
    assert_ne!(old, text);
    assert!(Session::from_text(&old).settings().suggests);
    let on = "Show a list of names in the REPL";
    window.get_by_label(on).scroll_to_me();
    settle(&mut window);
    click(&mut window, &[on]);
    assert!(suggests(&window));
}

#[test]
fn the_list_needs_room() {
    let mut window = repl("2×co");
    let top = |window: &Window| {
        let rows = window.query_all_by_role(Role::Button);
        let rows = rows.filter(|row| {
            let label = row.accesskit_node().label();
            label.is_some_and(|label| label.contains("): "))
        });
        rows.map(|row| row.rect().top()).fold(f32::MAX, f32::min)
    };
    let input = window.get_by_label("Calculation").rect().top();
    assert!(top(&window) >= 44.0 + (input - 44.0) / 2.0);
    assert!(suggested(&window).len() >= 4);

    // On a phone with its keyboard there is room for three. The others can be reached.
    window
        .state_mut()
        .set_visible(Some(Rangef::new(0.0, 380.0)));
    settle(&mut window);
    let count = window.state().session().suggestions().len();
    for _ in 1..count {
        press(&mut window, Key::ArrowDown);
    }
    let last = window.state().session().suggestions()[count - 1]
        .name
        .to_string();
    assert_eq!(chosen(&window), Some(last.clone()));
    let row = window.get_by_label_contains(&format!("{last}(x): ")).rect();
    let input = window.get_by_label("Calculation").rect();
    assert!(row.bottom() <= input.top() + 1.0, "{row} {input}");

    window
        .state_mut()
        .set_visible(Some(Rangef::new(0.0, 220.0)));
    settle(&mut window);
    assert!(suggested(&window).is_empty());
    // It still completes.
    press(&mut window, Key::Tab);
    assert_eq!(line(&window), "2×cos(");
}

#[test]
fn a_menu_closes_the_list() {
    let mut window = repl("2+si");
    assert!(!suggested(&window).is_empty());
    click(&mut window, &["Menu"]);
    assert!(suggested(&window).is_empty());
    press(&mut window, Key::Escape);
    assert!(!suggested(&window).is_empty());
    assert_eq!(line(&window), "2+si");
}

/// Whether the cursor of the line can be seen.
fn has_cursor(window: &Window) -> bool {
    let place = window.get_by_label("Calculation").rect().expand(4.0);
    let mut shapes = window.output().shapes.iter();
    shapes.any(|clipped| {
        let Shape::LineSegment { points: [a, b], .. } = clipped.shape else {
            return false;
        };
        a.x == b.x && (a.y - b.y).abs() > 12.0 && place.contains(a) && place.contains(b)
    })
}

#[test]
fn the_list_does_not_cover_the_line() {
    for text in ["2+pi", "2+flo", "2+lo", "2+co"] {
        let window = repl(text);
        let rows = window.query_all_by_role(Role::Button).filter(|row| {
            let label = row.accesskit_node().label().unwrap_or_default();
            label.contains(": ")
        });
        let bottom = rows.map(|row| row.rect().bottom()).fold(0.0, f32::max);
        let input = window.get_by_label("Calculation").rect().top();
        // Below the last entry is only the edge.
        assert!(
            (2.0..8.0).contains(&(input - bottom)),
            "{text}: {bottom} {input}"
        );
        let panel = window.ctx.layer_id_at(vec2(100.0, input + 4.0).to_pos2());
        let panel = panel.map(|layer| layer.order);
        assert_ne!(panel, Some(eframe::egui::Order::Foreground), "{text}");
    }
}

#[test]
fn a_composed_word_is_completed_once() {
    for by_tap in [false, true] {
        let mut window = phone();
        act(&mut window, Action::Mode(Mode::Repl));
        tap(&mut window, "Calculation");
        let composed = |text: &str| {
            Event::Ime(ImeEvent::Preedit {
                text: text.into(),
                active_range_chars: None,
            })
        };
        for text in ["l", "lo"] {
            window.event(composed(text));
            settle(&mut window);
        }
        assert_eq!(suggested(&window), ["log", "floor"]);
        // The keyboard must forget the word, or it would send it again.
        let mut is_ended = false;
        if by_tap {
            let place = window.get_by_label_contains("log(x), ").rect().center();
            for pressed in [true, false] {
                window.event(Event::PointerButton {
                    pos: place,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
        } else {
            window.event(key(Key::Tab));
        }
        for _ in 0..6 {
            window.step();
            let ime = window.output().platform_output.ime;
            is_ended |= ime.is_some_and(|ime| ime.should_interrupt_composition);
        }
        settle(&mut window);
        assert_eq!(line(&window), "log(");
        assert!(has_cursor(&window), "by tap: {by_tap}");
        assert!(is_ended, "by tap: {by_tap}");
        for event in [composed("5"), Event::Ime(ImeEvent::Commit("5".into()))] {
            window.event(event);
            settle(&mut window);
        }
        assert_eq!(line(&window), "log(5");
    }
}

#[test]
fn a_double_click_on_a_name_does_not_reach_the_lines_behind() {
    let lines = "1+1=2+2=3+3=4+4=5+5=6+6=7+7=8+8=9+9=";
    for clicks in [2, 3] {
        let mut window = repl(&format!("{lines}2×si"));
        let pos = window
            .get_by_label("sin(x): Sine of an angle")
            .rect()
            .center();
        for _ in 0..clicks {
            for pressed in [true, false] {
                window.event(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            // Until the list is gone.
            window.run_steps(5);
        }
        settle(&mut window);
        assert_eq!(line(&window), "2×sin(", "{clicks}");
    }
    // The same on a finished line brings it back.
    let mut window = repl(&format!("{lines}2"));
    let pos = window.get_by_label("9+9 = 18").rect().center();
    for pressed in [true, false, true, false] {
        window.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(&mut window);
    assert_eq!(line(&window), "9+9");

    let mut window = Harness::builder()
        .with_size(vec2(360.0, 640.0))
        // As fast as real taps.
        .with_step_dt(0.01)
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| App::with_session(&cc.egui_ctx, Session::default()).for_touch());
    act(&mut window, Action::Mode(Mode::Repl));
    for text in lines.split_inclusive('=') {
        type_in(&mut window, text);
    }
    type_in(&mut window, "co");
    let row = window.get_by_label("cos(x): Cosine of an angle");
    let pos = row.rect().center();
    let touch = |phase| Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos,
        force: None,
    };
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for _ in 0..2 {
        window.event(button(true));
        window.event(touch(TouchPhase::Start));
        window.event(button(false));
        window.event(touch(TouchPhase::End));
        window.run_steps(5);
    }
    settle(&mut window);
    assert_eq!(line(&window), "cos(");
}

#[test]
fn what_follows_a_composed_word_comes_after_it() {
    let composed = |text: &str| {
        Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        })
    };
    let commit = |text: &str| Event::Ime(ImeEvent::Commit(text.into()));
    let delete = Event::Ime(ImeEvent::DeleteSurrounding {
        before_chars: 2,
        after_chars: 0,
    });
    // All of them in one frame.
    for (before, events, after) in [
        ("l", vec![composed("lo"), key(Key::Tab)], "2+log("),
        ("lo", vec![commit("lo"), key(Key::Tab)], "2+log("),
        ("lo", vec![commit("lo"), Event::Text("g".into())], "2+log"),
        // A word that the keyboard offered.
        (
            "lo",
            vec![commit("lo"), delete.clone(), Event::Text("sin".into())],
            "2+sin",
        ),
    ] {
        let mut window = repl("2+");
        window.event(composed(before));
        settle(&mut window);
        window.input_mut().events.extend(events.clone());
        settle(&mut window);
        assert_eq!(line(&window), after, "{before} {events:?}");
    }
    let mut window = repl("2+lo");
    let events = [delete, Event::Text("sin".into())];
    window.input_mut().events.extend(events);
    settle(&mut window);
    assert_eq!(line(&window), "2+sin");

    // Text between two events of the keyboard.
    for (events, after) in [
        (
            vec![commit("lo"), Event::Text("+".into()), composed("g")],
            "2+lo+g",
        ),
        (
            vec![
                commit("lo"),
                Event::Text("g".into()),
                Event::Ime(ImeEvent::DeleteSurrounding {
                    before_chars: 1,
                    after_chars: 0,
                }),
                Event::Text("n".into()),
            ],
            "2+lon",
        ),
    ] {
        let mut window = repl("2+");
        window.event(composed("lo"));
        settle(&mut window);
        window.input_mut().events.extend(events.clone());
        settle(&mut window);
        assert_eq!(line(&window), after, "{events:?}");
    }

    let mut window = repl("2+");
    window.event(composed("p"));
    settle(&mut window);
    window
        .input_mut()
        .events
        .extend([commit("pi"), key(Key::Enter)]);
    settle(&mut window);
    assert_eq!(repl_lines(&window), ["2+pi"]);
    assert_eq!(line(&window), "");
}

#[test]
fn a_name_completes_before_a_function() {
    for before in ["", " "] {
        let mut window = repl(&format!("{before}sin(60)"));
        press(&mut window, Key::Home);
        type_in(&mut window, "ta");
        assert_eq!(chosen(&window).as_deref(), Some("tan"), "{before:?}");
        press(&mut window, Key::Tab);
        assert_eq!(line(&window), "tan(sin(60))", "{before:?}");
        type_in(&mut window, "+1");
        assert_eq!(line(&window), "tan(sin(60))+1", "{before:?}");
    }
}

/// What the window was told in the next frames.
fn told(window: &mut Window) -> String {
    let mut commands = String::new();
    for _ in 0..4 {
        window.step();
        let output = &window.output().viewport_output[&ViewportId::ROOT];
        commands += &format!("{:?}", output.commands);
    }
    settle(window);
    commands
}

/// A window of that size in mini mode, as on a computer.
fn mini(size: (f32, f32), text: &str) -> Window {
    let mut window = window();
    click(&mut window, &["Keep on top"]);
    window.set_size(vec2(size.0, size.1));
    type_in(&mut window, text);
    window
}

/// The finished lines that the REPL has.
fn pairs(window: &Window) -> Vec<String> {
    let pairs = window.state().session().pairs();
    pairs.iter().map(|(_, entry)| entry.line().into()).collect()
}

#[test]
fn mini_mode_shows_the_repl() {
    let mut window = window_with((420.0, 640.0), Theme::Dark);
    act(&mut window, Action::Mode(Mode::Scientific));
    type_in(&mut window, "1/3=");
    window.get_by_label("Keep on top").click();
    let commands = told(&mut window);
    for part in [
        "AlwaysOnTop",
        "MinInnerSize([220.0 200.0])",
        "InnerSize([300.0 240.0])",
    ] {
        assert!(commands.contains(part), "{part}: {commands}");
    }
    window.set_size(vec2(300.0, 240.0));
    type_in(&mut window, "2+3");
    for name in [
        "1÷3 = 1/3",
        "Calculation",
        "Answer: 5",
        "Angle unit: degrees",
        "Back to full view",
    ] {
        window.get_by_label(name);
    }
    for name in ["Menu", "7", "Trigonometry", "Keep on top"] {
        assert!(window.query_by_label(name).is_none(), "{name}");
    }
    press(&mut window, Key::Enter);
    window.get_by_label("2+3 = 5");
    assert_eq!(line(&window), "");
}

#[test]
fn mini_mode_brings_back_each_mode() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Graphing,
        Mode::Programmer,
        Mode::Date,
        Mode::Converter,
        Mode::TiCalculator,
        Mode::HpCalculator,
        Mode::Repl,
    ] {
        let mut window = window_with((420.0, 640.0), Theme::Dark);
        act(&mut window, Action::Mode(mode));
        if mode == Mode::Programmer {
            type_in(&mut window, "6");
        }
        click(&mut window, &["Keep on top"]);
        type_in(&mut window, "7*8=");
        window.get_by_label("7×8 = 56");
        window.get_by_label("Back to full view").click();
        let commands = told(&mut window);
        assert!(
            commands.contains("Normal") && commands.contains("InnerSize([420.0 640.0])"),
            "{mode:?}: {commands}"
        );
        assert_eq!(window.state().session().mode(), mode);
        window.get_by_label("Keep on top");
        if mode == Mode::Programmer {
            assert_eq!(line(&window), "6");
        }
    }
}

#[test]
fn another_mode_in_mini_mode_is_for_later() {
    let mut window = mini((300.0, 240.0), "");
    chord(&mut window, Modifiers::ALT, Key::Num4);
    window.get_by_label("Back to full view");
    assert_eq!(window.state().session().mode(), Mode::Repl);
    let ctx = window.ctx.clone();
    window.state_mut().follow_address(&ctx, "#graphing");
    settle(&mut window);
    window.get_by_label("Back to full view");
    assert_eq!(window.state().session().mode(), Mode::Repl);
    click(&mut window, &["Back to full view"]);
    assert_eq!(window.state().session().mode(), Mode::Graphing);
}

#[test]
fn an_unfinished_line_moves_along_to_mini_mode() {
    let mut window = window();
    type_in(&mut window, "12+3");
    click(&mut window, &["Keep on top"]);
    assert_eq!(line(&window), "12+3");
    type_in(&mut window, "4");
    click(&mut window, &["Back to full view"]);
    assert_eq!(line(&window), "12+34");
    window.get_by_label("Answer: 46");
}

#[test]
fn a_calculation_moves_along_to_mini_mode() {
    let mut window = window();
    window.event(Event::Paste(slow_line()));
    window.step();
    window.get_by_label("Keep on top").click();
    window.event(Event::Text("=".into()));
    settle(&mut window);
    window.get_by_label("Back to full view");
    assert_eq!(pairs(&window).len(), 1);
    assert_eq!(line(&window), "");
}

#[test]
fn closing_in_mini_mode_keeps_the_mode_and_the_size() {
    let mut window = window_with((420.0, 640.0), Theme::Dark);
    act(&mut window, Action::Mode(Mode::Graphing));
    click(&mut window, &["Keep on top"]);
    window.set_size(vec2(300.0, 240.0));
    settle(&mut window);
    let mut storage = Files::default();
    eframe::App::save(window.state_mut(), &mut storage);
    let ctx = eframe::egui::Context::default();
    let app = App::with_storage(&ctx, Some(&storage));
    let mut output = ctx.run_ui(Default::default(), |_| {});
    output.textures_delta.clear();
    let commands = format!("{:?}", output.viewport_output[&ViewportId::ROOT].commands);
    assert!(commands.contains("InnerSize([420.0 640.0])"), "{commands}");
    assert_eq!(app.session().mode(), Mode::Graphing);
}

#[test]
fn mini_mode_can_be_left_with_the_keyboard() {
    let mut window = mini((300.0, 240.0), "1+1=");
    press(&mut window, Key::Escape);
    window.get_by_label("Back to full view");
    let mut tabs = 0;
    while !window.get_by_label("Back to full view").is_focused() {
        press(&mut window, Key::Tab);
        tabs += 1;
        assert!(tabs <= 4);
    }
    press(&mut window, Key::Enter);
    window.get_by_label("Keep on top");
}

#[test]
fn everything_fits_mini_mode() {
    for size in [(300.0, 240.0), (220.0, 200.0)] {
        let whole = Rect::from_min_size(Default::default(), vec2(size.0, size.1));
        let mut window = mini(size, "√(8)/6+sin(60)=");
        type_in(&mut window, "2*(3+)=");
        let names = ["Back to full view", "Angle unit: degrees", "Calculation"];
        let mut places = names.map(|name| window.get_by_label(name).rect()).to_vec();
        places.push(window.get_by_label_contains("missing").rect());
        for (index, place) in places.iter().enumerate() {
            assert!(whole.contains_rect(*place), "{size:?} {index}: {place}");
            for other in &places[..index] {
                let both = place.shrink(1.0).intersect(*other);
                assert!(!both.is_positive(), "{size:?} {index}: {both}");
            }
        }
        let pair = window.get_by_label_contains("√(8)÷6+sin(60) = ").rect();
        let list = whole
            .with_min_y(places[0].bottom())
            .with_max_y(places[2].top());
        assert!(pair.intersect(list).height() > 40.0, "{size:?}: {pair}");
    }
}

#[test]
fn names_have_room_in_mini_mode() {
    let mut window = mini((300.0, 240.0), "2*si");
    assert!(suggested(&window).len() >= 3, "{:?}", suggested(&window));
    let whole = Rect::from_min_size(Default::default(), vec2(300.0, 240.0));
    assert!(whole.contains_rect(window.get_by_label_contains("asinh(x): ").rect()));
    press(&mut window, Key::Tab);
    assert_eq!(line(&window), "2×sin(");
    let mut window = repl("2*si");
    window.set_size(vec2(300.0, 240.0));
    settle(&mut window);
    assert!(suggested(&window).is_empty());
}

/// The names of the keys of standard mode, from the first to the last.
const STANDARD_KEYS: [&str; 24] = [
    "Percent",
    "Clear entry",
    "Clear",
    "Backspace",
    "Reciprocal",
    "Square",
    "Square root",
    "Divide",
    "7",
    "8",
    "9",
    "Multiply",
    "4",
    "5",
    "6",
    "Subtract",
    "1",
    "2",
    "3",
    "Add",
    "Change sign",
    "0",
    "Decimal point",
    "Equals",
];

#[test]
fn a_higher_mini_mode_has_keys() {
    let window = mini((300.0, 419.0), "5");
    assert!(window.query_by_label("7").is_none());
    for size in [
        (220.0, 420.0),
        (300.0, 420.0),
        (900.0, 430.0),
        (500.0, 1000.0),
    ] {
        let mut window = mini(size, "5");
        let whole = Rect::from_min_size(Default::default(), vec2(size.0, size.1));
        let preview = window.get_by_label("Answer: 5").rect().bottom();
        for name in STANDARD_KEYS {
            let place = window.get_by_label(name).rect();
            assert!(
                whole.contains_rect(place) && place.top() >= preview - 1.0,
                "{size:?} {name}: {place}"
            );
            assert!(place.height() >= 28.0, "{size:?} {name}: {place}");
        }
        press(&mut window, Key::Escape);
        click(&mut window, &["7", "Multiply", "8", "Equals"]);
        window.get_by_label("7×8 = 56");
        assert_eq!(line(&window), "");
    }
}

#[test]
fn a_key_and_enter_finish_once() {
    let mut window = mini((300.0, 480.0), "");
    click(&mut window, &["7"]);
    type_in(&mut window, "+1");
    press(&mut window, Key::Enter);
    assert_eq!(pairs(&window), ["7+1"]);
    click(&mut window, &["7"]);
    press(&mut window, Key::Enter);
    assert_eq!(pairs(&window), ["7+1", "7"]);
    assert_eq!(line(&window), "");
}

#[test]
fn the_list_keeps_room_above_the_keys() {
    for size in [(300.0, 420.0), (300.0, 600.0), (900.0, 430.0)] {
        let mut window = mini(size, "1/3+1/6=");
        let title = window.get_by_label("Back to full view").rect().bottom();
        let pair = window.get_by_label_contains("1÷3+1÷6 = ").rect();
        let input = window.get_by_label("Calculation").rect().top();
        assert!(
            pair.top() >= title && pair.bottom() <= input,
            "{size:?}: {pair}"
        );
        // The names have the place of the list, not that of the keys.
        type_in(&mut window, "co");
        if let Some(first) = window.query_by_label_contains("): Cosine") {
            assert!(first.rect().bottom() <= input + 1.0, "{size:?}");
        }
    }
}

#[test]
fn pictures_of_mini_mode() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, size, name) in [
        (Theme::Dark, (300.0, 240.0), "dark"),
        (Theme::Light, (300.0, 240.0), "light"),
        (Theme::Dark, (300.0, 480.0), "keys-dark"),
    ] {
        let mut window = window_with((340.0, 580.0), theme);
        click(&mut window, &["Keep on top"]);
        window.set_size(vec2(size.0, size.1));
        type_in(&mut window, "√(8)/6+sin(60)=");
        type_in(&mut window, "1/3+1/6=");
        type_in(&mut window, "5!+1");
        window.remove_cursor();
        settle(&mut window);
        window.snapshot(format!("mini-{name}"));
        all.extend_harness(&mut window);
    }
}

/// Tells the app the size of its page, and gives the harness the same size. A browser does both,
/// but the harness does not know that the scale makes its points larger.
fn fit_page(window: &mut Window, size: (f32, f32)) {
    window.state_mut().set_page(vec2(size.0, size.1));
    settle(window);
    window.set_size(vec2(size.0, size.1) / window.ctx.zoom_factor());
    settle(window);
}

/// A page of that size in a browser, in mini mode.
fn mini_page(size: (f32, f32), text: &str) -> Window {
    let mut window = window_with(size, Theme::Dark);
    fit_page(&mut window, size);
    click(&mut window, &["Mini mode"]);
    fit_page(&mut window, size);
    type_in(&mut window, text);
    window
}

#[test]
fn the_scale_follows_the_page() {
    let mut window = mini_page((1920.0, 1080.0), "");
    for (size, scale) in [
        ((1920.0, 1080.0), 3.6),
        ((3840.0, 2160.0), 7.2),
        ((768.0, 1024.0), 2.5),
        ((360.0, 640.0), 1.2),
        ((320.0, 200.0), 1.0),
        ((1920.0, 1080.0), 3.6),
    ] {
        fit_page(&mut window, size);
        let zoom = window.ctx.zoom_factor();
        assert!((zoom - scale).abs() < 0.001, "{size:?}: {zoom}");
    }
    click(&mut window, &["Back to full view"]);
    assert_eq!(window.ctx.zoom_factor(), 1.0);

    // On a computer, it belongs to the user.
    let mut window = mini((300.0, 240.0), "");
    window.ctx.set_zoom_factor(1.5);
    settle(&mut window);
    type_in(&mut window, "1+1");
    assert_eq!(window.ctx.zoom_factor(), 1.5);
    click(&mut window, &["Back to full view"]);
    assert_eq!(window.ctx.zoom_factor(), 1.5);
}

#[test]
fn a_page_shows_the_latest_pairs() {
    for size in [(1920.0, 1080.0), (768.0, 1024.0)] {
        let mut window = mini_page(size, "1+1=");
        type_in(&mut window, "7*8=");
        type_in(&mut window, "1/3");
        let title = window.get_by_label("Back to full view").rect().bottom();
        let inside = window.ctx.content_rect().with_min_y(title);
        for name in ["1+1 = 2", "7×8 = 56", "Calculation", "Answer: 1/3"] {
            let place = window.get_by_label(name).rect();
            assert!(inside.contains_rect(place), "{size:?} {name}: {place}");
        }
        assert!(window.query_by_label("7").is_none());
        press(&mut window, Key::Escape);
        type_in(&mut window, "√(8)/6+sin(60)=");
        let place = window.get_by_label_contains("√(8)÷6+sin(60) = ").rect();
        assert!(inside.contains_rect(place), "{size:?}: {place}");
    }
}

#[test]
fn every_mode_of_a_page_has_mini_mode() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Graphing,
        Mode::Programmer,
        Mode::Date,
        Mode::Converter,
        Mode::TiCalculator,
        Mode::HpCalculator,
        Mode::Repl,
    ] {
        for size in [(300.0, 460.0), (568.0, 240.0)] {
            let mut window = window_with(size, Theme::Dark);
            act(&mut window, Action::Mode(mode));
            fit_page(&mut window, size);
            assert!(window.query_by_label("Keep on top").is_none());
            let button = window.get_by_label("Mini mode").rect();
            for other in window.query_all_by_role(Role::Button) {
                let both = other.rect().shrink(1.0).intersect(button);
                let is_same = other.rect() == button;
                assert!(is_same || !both.is_positive(), "{mode:?} {size:?}: {both}");
            }
            click(&mut window, &["Mini mode"]);
            fit_page(&mut window, size);
            click(&mut window, &["Back to full view"]);
            assert_eq!(window.state().session().mode(), mode);
        }
    }
}

#[test]
fn escape_leaves_mini_mode_on_a_page() {
    let mut window = mini_page((1280.0, 720.0), "2*si");
    assert!(!suggested(&window).is_empty());
    press(&mut window, Key::Escape);
    assert!(suggested(&window).is_empty());
    assert_eq!(line(&window), "2×si");
    press(&mut window, Key::Escape);
    assert_eq!(line(&window), "");
    window.get_by_label("Back to full view");
    press(&mut window, Key::Escape);
    window.get_by_label("Mini mode");
    assert_eq!(window.state().session().mode(), Mode::Standard);

    // It first stops what is being calculated.
    let mut window = mini_page((1280.0, 720.0), "");
    window.event(Event::Paste(slow_line()));
    window.event(Event::Text("=".into()));
    window.step();
    assert!(window.state().session().is_working());
    press(&mut window, Key::Escape);
    assert!(!window.state().session().is_working());
    window.get_by_label("Back to full view");
    assert!(pairs(&window).is_empty());
    assert_eq!(line(&window), "");
}

#[test]
fn mini_mode_ends_with_full_screen() {
    let tell = |window: &mut Window, is_full| {
        let ctx = window.ctx.clone();
        let has_to_end = window.state_mut().set_full_screen(&ctx, is_full);
        settle(window);
        has_to_end
    };
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Scientific));
    fit_page(&mut window, (1280.0, 720.0));
    click(&mut window, &["Mini mode"]);
    type_in(&mut window, "12+3");
    // The browser has not decided yet, or it refused.
    assert!(!tell(&mut window, false));
    window.get_by_label("Back to full view");
    assert!(!tell(&mut window, true));
    window.get_by_label("Back to full view");
    assert!(!tell(&mut window, false));
    window.get_by_label("Mini mode");
    assert_eq!(window.state().session().mode(), Mode::Scientific);
    assert_eq!(line(&window), "12+3");
    assert_eq!(window.ctx.zoom_factor(), 1.0);
    // It came too late.
    assert!(tell(&mut window, true));
    assert!(!tell(&mut window, false));
    window.get_by_label("Mini mode");
}

#[test]
fn the_keyboard_leaves_room_in_mini_mode() {
    let page = (780.0, 330.0);
    let mut window = phone();
    fit_page(&mut window, page);
    tap(&mut window, "Mini mode");
    fit_page(&mut window, page);
    assert!(window.ctx.zoom_factor() > 1.05);
    type_in(&mut window, "1/3");
    for bottom in [110.0, 150.0, 200.0] {
        let visible = Some(Rangef::new(0.0, bottom));
        window.state_mut().set_visible(visible);
        fit_page(&mut window, page);
        assert_eq!(window.ctx.zoom_factor(), 1.0);
        let input = window.get_by_label("Calculation").rect();
        assert!(input.top() >= 0.0 && input.bottom() <= bottom, "{input}");
    }

    let page = (360.0, 640.0);
    window.state_mut().set_visible(None);
    fit_page(&mut window, page);
    type_in(&mut window, "=");
    window
        .state_mut()
        .set_visible(Some(Rangef::new(40.0, 400.0)));
    fit_page(&mut window, page);
    let scale = window.ctx.zoom_factor();
    assert!(scale > 1.05);
    for name in ["Back to full view", "1÷3 = 1/3", "Calculation"] {
        let place = window.get_by_label(name).rect() * scale;
        assert!(place.top() >= 40.0 && place.bottom() <= 400.0, "{name}");
    }

    // On a tablet, the letters are larger.
    let page = (1024.0, 768.0);
    let mut window = mini_page(page, "1/3+1/6=");
    type_in(&mut window, "5!");
    let visible = Some(Rangef::new(0.0, 400.0));
    window.state_mut().set_visible(visible);
    fit_page(&mut window, page);
    let scale = window.ctx.zoom_factor();
    assert!((scale - 1.3).abs() < 0.001, "{scale}");
    for name in ["Calculation", "Answer: 120"] {
        let place = window.get_by_label(name).rect() * scale;
        assert!(place.bottom() <= 400.0, "{name}: {place}");
    }
}

#[test]
fn a_page_starts_again_in_the_mode_from_before() {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Converter));
    fit_page(&mut window, (1280.0, 720.0));
    let ctx = window.ctx.clone();
    window.state_mut().follow_address(&ctx, "#converter");
    click(&mut window, &["Mini mode"]);
    let written = window.state_mut().follow_address(&ctx, "#converter");
    assert_eq!(written, None);
    window.get_by_label("Back to full view");
    let mut storage = Files::default();
    eframe::App::save(window.state_mut(), &mut storage);
    let ctx = eframe::egui::Context::default();
    let app = App::with_storage(&ctx, Some(&storage));
    assert_eq!(app.session().mode(), Mode::Converter);
}

#[test]
fn pictures_of_mini_mode_on_a_page() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (theme, size, name) in [
        (Theme::Dark, (1280.0, 720.0), "dark"),
        (Theme::Light, (1280.0, 720.0), "light"),
        (Theme::Dark, (360.0, 640.0), "phone-dark"),
    ] {
        let mut window = window_with(size, theme);
        fit_page(&mut window, size);
        click(&mut window, &["Mini mode"]);
        fit_page(&mut window, size);
        type_in(&mut window, "√(8)/6+sin(60)=");
        type_in(&mut window, "1/3+1/6=");
        type_in(&mut window, "5!+1");
        window.remove_cursor();
        settle(&mut window);
        window.snapshot(format!("mini-page-{name}"));
        all.extend_harness(&mut window);
    }
}

/// The line that is being edited, also if it is a curve.
fn edited(window: &Window) -> String {
    let session = window.state().session();
    match session.mode() {
        Mode::Graphing => session.graph().lines()[0].line().text().into(),
        _ => line(window),
    }
}

fn select_all(window: &mut Window) {
    window.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(window);
}

#[test]
fn an_open_bracket_keeps_what_is_selected() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
        Mode::Graphing,
        Mode::Repl,
    ] {
        for by_key in [false, true] {
            if by_key && matches!(mode, Mode::Standard | Mode::Repl) {
                // They have no key for it.
                continue;
            }
            let mut window = window();
            act(&mut window, Action::Mode(mode));
            if by_key && mode == Mode::Graphing {
                click(&mut window, &["Keypad"]);
            }
            type_in(&mut window, "1+2");
            select_all(&mut window);
            if by_key {
                click(&mut window, &["Open bracket"]);
            } else {
                type_in(&mut window, "(");
            }
            assert_eq!(edited(&window), "(1+2)", "{mode:?} {by_key}");
            type_in(&mut window, "×2");
            assert_eq!(edited(&window), "(1+2)×2", "{mode:?} {by_key}");
        }
        let mut window = window();
        act(&mut window, Action::Mode(mode));
        type_in(&mut window, "1+2");
        select_all(&mut window);
        window.event(Event::Paste("(".into()));
        settle(&mut window);
        assert_eq!(edited(&window), "(", "{mode:?}");
    }
}

#[test]
fn a_composed_word_gets_no_brackets() {
    let composed = Event::Ime(ImeEvent::Preedit {
        text: "lo".into(),
        active_range_chars: None,
    });
    let events = [
        composed,
        Event::Ime(ImeEvent::Commit("lo".into())),
        Event::Text("(".into()),
    ];
    for at_once in [true, false] {
        let mut window = repl("");
        for event in events.clone() {
            window.event(event);
            if !at_once {
                settle(&mut window);
            }
        }
        settle(&mut window);
        assert_eq!(line(&window), "lo(", "{at_once}");
    }
}

#[test]
fn a_phone_completes_around_a_selection() {
    let composed = |text: &str| {
        Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        })
    };
    for (before, words, entry, after) in [
        ("1+2", ["t", "ta"], "tan(x): ", "tan(1+2)"),
        ("", ["l", "lo"], "log(x), log(x, b): ", "log("),
    ] {
        let mut window = phone();
        act(&mut window, Action::Mode(Mode::Repl));
        tap(&mut window, "Calculation");
        type_in(&mut window, before);
        select_all(&mut window);
        for word in words {
            window.event(composed(word));
            settle(&mut window);
        }
        // `atan` has the same letters.
        let row = window.get_all_by_label_contains(entry).next().unwrap();
        let name = row.accesskit_node().label().unwrap();
        assert!(name.starts_with(entry), "{name}");
        tap(&mut window, &name);
        assert_eq!(line(&window), after);
    }
}

/// A phone with frames that are short enough for a double tap.
fn quick_phone(mode: Mode, text: &str) -> Window {
    let mut window = Harness::builder()
        .with_size(vec2(360.0, 640.0))
        .with_step_dt(0.03)
        .with_max_steps(MOST_STEPS)
        .build_eframe(|cc| App::with_session(&cc.egui_ctx, Session::default()).for_touch());
    settle(&mut window);
    act(&mut window, Action::Mode(mode));
    type_in(&mut window, text);
    window
}

/// Puts a finger there, or takes it away.
fn press_at(window: &mut Window, pos: Pos2, is_pressed: bool) {
    window.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: is_pressed,
        modifiers: Modifiers::NONE,
    });
    if is_pressed {
        window.event(finger(TouchPhase::Start, pos));
    } else {
        window.event(Event::PointerGone);
        window.event(finger(TouchPhase::End, pos));
    }
    window.step();
}

fn tap_at(window: &mut Window, pos: Pos2) {
    press_at(window, pos, true);
    press_at(window, pos, false);
}

/// Waits until the next tap is not a part of the last one.
fn pause(window: &mut Window) {
    (0..20).for_each(|_| window.step());
}

/// The middle of a character of the line, if that starts with `start`.
fn character(window: &Window, start: &str, index: usize) -> Pos2 {
    let drawn = window.output().shapes.iter();
    let mut texts = drawn.filter_map(|shape| match &shape.shape {
        Shape::Text(text) if text.galley.text().starts_with(start) => Some(text),
        _ => None,
    });
    let text = texts.next_back().unwrap();
    let place = |index| {
        let cursor = CCursor::new(index);
        text.galley.pos_from_cursor(cursor).center() + text.pos.to_vec2()
    };
    place(index).lerp(place(index + 1), 0.5)
}

/// What is selected in the line or the curve that is being edited.
fn selection(window: &Window) -> (usize, usize) {
    let session = window.state().session();
    let line = match session.mode() {
        Mode::Graphing => session.graph().lines()[0].line(),
        _ => session.line(),
    };
    let (anchor, cursor) = line.selection();
    (anchor.min(cursor), anchor.max(cursor))
}

const ITEMS: &str = "12.5+sin(60)×7";

#[test]
fn a_double_tap_selects_an_item() {
    for mode in [Mode::Standard, Mode::Repl, Mode::Graphing] {
        let mut window = quick_phone(mode, ITEMS);
        for (index, expected) in [(1, (0, 4)), (6, (5, 12)), (9, (9, 11))] {
            let at = character(&window, "12.5+", index);
            tap_at(&mut window, at);
            tap_at(&mut window, at);
            window.step();
            assert_eq!(selection(&window), expected, "{mode:?}");
            assert!(wants_keyboard(&window));
            pause(&mut window);
            assert_eq!(selection(&window), expected, "{mode:?}");
        }
        let at = character(&window, "12.5+", 1);
        (0..3).for_each(|_| tap_at(&mut window, at));
        window.step();
        assert_eq!(selection(&window), (0, ITEMS.len()), "{mode:?}");
    }
}

#[test]
fn a_double_click_selects_an_item() {
    let mut window = window();
    type_in(&mut window, ITEMS);
    let click_at = |window: &mut Window, pos, pressed| {
        window.event(Event::PointerMoved(pos));
        window.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        window.step();
    };
    let at = character(&window, "12.5+", 1);
    for pressed in [true, false, true, false] {
        click_at(&mut window, at, pressed);
    }
    settle(&mut window);
    assert_eq!(selection(&window), (0, 4));
    (0..50).for_each(|_| window.step());
    // The second press may be dragged on.
    for pressed in [true, false, true] {
        click_at(&mut window, at, pressed);
    }
    let end = character(&window, "12.5+", 9);
    window.event(Event::PointerMoved(end));
    window.step();
    click_at(&mut window, end, false);
    settle(&mut window);
    assert_eq!(selection(&window), (0, 11));
}

#[test]
fn a_long_press_selects_an_item() {
    for mode in [Mode::Standard, Mode::Repl] {
        let mut window = quick_phone(mode, ITEMS);
        let at = character(&window, "12.5+", 1);
        press_at(&mut window, at, true);
        (0..40).for_each(|_| window.step());
        assert_eq!(selection(&window), (0, 4), "{mode:?}");
        let moved = at + vec2(2.0, 0.0);
        window.event(Event::PointerMoved(moved));
        window.event(finger(TouchPhase::Move, moved));
        (0..3).for_each(|_| window.step());
        assert_eq!(selection(&window), (0, 4), "{mode:?}");
        press_at(&mut window, moved, false);
        pause(&mut window);
        assert_eq!(selection(&window), (0, 4), "{mode:?}");
        assert!(wants_keyboard(&window));
        // The next touch moves the cursor again.
        let at = character(&window, "12.5+", 9);
        tap_at(&mut window, at);
        pause(&mut window);
        let (start, end) = selection(&window);
        assert!(start == end && (9..=10).contains(&start), "{start} {end}");
    }
}

#[test]
fn words_are_selected_in_programmer_mode() {
    let mut window = quick_phone(Mode::Programmer, "");
    act(&mut window, Action::Base(Base::Hex));
    type_in(&mut window, "DEAD and 1F_FF");
    let at = character(&window, "DEAD and", 10);
    tap_at(&mut window, at);
    tap_at(&mut window, at);
    pause(&mut window);
    assert_eq!(selection(&window), (9, 14));
}

const START: &str = "Start of the selection";
const END: &str = "End of the selection";

/// Where the rings of the handles are, from left to right.
fn rings(window: &Window) -> Vec<Pos2> {
    let shapes = window.output().shapes.iter();
    let rings = shapes.filter_map(|shape| match &shape.shape {
        Shape::Circle(circle) if circle.radius == 8.0 => Some(circle.center),
        _ => None,
    });
    let mut rings: Vec<_> = rings.collect();
    rings.sort_by(|a, b| a.x.total_cmp(&b.x));
    rings
}

/// A phone where an item was selected by a finger.
fn selected(mode: Mode, text: &str, index: usize) -> Window {
    let mut window = quick_phone(mode, text);
    let start: String = text.chars().take(4).collect();
    let at = character(&window, &start, index);
    tap_at(&mut window, at);
    tap_at(&mut window, at);
    pause(&mut window);
    window
}

fn field(window: &Window) -> Rect {
    window.get_by_label("Calculation").rect()
}

#[test]
fn a_selection_has_two_handles() {
    for mode in [Mode::Standard, Mode::Repl, Mode::Graphing] {
        let window = selected(mode, ITEMS, 1);
        assert_eq!(selection(&window), (0, 4));
        assert!(window.query_by_label(HANDLE).is_none());
        for name in [START, END] {
            window.get_by_label(name);
        }
        let rings = rings(&window);
        let text = character(&window, "12.5+", 1);
        assert_eq!(rings.len(), 2, "{mode:?}");
        assert!(rings[1].x - rings[0].x >= 18.0, "{rings:?}");
        assert!(rings.iter().all(|ring| ring.y > text.y + 8.0), "{rings:?}");
        // Below the ends, which are far enough from each other.
        let ends = [0, 3].map(|index| character(&window, "12.5+", index).x);
        assert!((rings[0].x - ends[0]).abs() < 8.0, "{rings:?} {ends:?}");
        assert!((rings[1].x - ends[1]).abs() < 8.0, "{rings:?} {ends:?}");
    }
    let mut window = window();
    type_in(&mut window, ITEMS);
    select_all(&mut window);
    assert!(rings(&window).is_empty());
}

#[test]
fn each_handle_moves_its_end() {
    for mode in [Mode::Standard, Mode::Repl] {
        let mut window = selected(mode, ITEMS, 6);
        assert_eq!(selection(&window), (5, 12));
        let place = field(&window);
        assert!(drag_named(&mut window, START, place.left_center()));
        assert_eq!(selection(&window), (0, 12), "{mode:?}");
        assert!(drag_named(&mut window, END, place.right_center()));
        assert_eq!(selection(&window), (0, ITEMS.len()), "{mode:?}");
        assert_eq!(line(&window), ITEMS);
        // Back again, each alone.
        let to = character(&window, "12.5+", 8) + vec2(0.0, 30.0);
        drag_named(&mut window, START, to);
        let (start, end) = selection(&window);
        assert!(start > 4 && end == ITEMS.len(), "{mode:?} {start} {end}");
    }
}

#[test]
fn the_ends_never_meet() {
    let mut window = selected(Mode::Standard, ITEMS, 6);
    // The rings of a short selection are beside its ends.
    let place = field(&window).expand(10.0);
    drag_named(&mut window, START, place.right_center());
    assert_eq!(selection(&window), (11, 12));
    drag_named(&mut window, START, place.left_center());
    assert_eq!(selection(&window), (0, 12));
    drag_named(&mut window, END, place.left_center());
    assert_eq!(selection(&window), (0, 1));
    drag_named(&mut window, END, place.right_center());
    assert_eq!(selection(&window), (0, ITEMS.len()));
}

#[test]
fn close_handles_can_both_be_grabbed() {
    for name in [START, END] {
        let mut window = selected(Mode::Standard, "1+2+3+4+5+6", 4);
        assert_eq!(selection(&window), (4, 5));
        let rings = rings(&window);
        assert!(rings[1].x - rings[0].x >= 18.0, "{rings:?}");
        let [left, right] = [START, END].map(|name| window.get_by_label(name).rect());
        assert!(left.right() <= right.left(), "{left} {right}");
        let place = field(&window).expand(10.0);
        let (to, expected) = if name == START {
            (place.left_center(), (0, 5))
        } else {
            (place.right_center(), (4, 11))
        };
        drag_named(&mut window, name, to);
        assert_eq!(selection(&window), expected, "{name}");
    }
}

#[test]
fn the_first_end_scrolls_a_long_line() {
    let text = "1234567890+".repeat(20) + "7";
    for mode in [Mode::Standard, Mode::Repl] {
        let mut window = quick_phone(mode, &text);
        let place = field(&window);
        let at = place.center();
        tap_at(&mut window, at);
        tap_at(&mut window, at);
        pause(&mut window);
        let before = selection(&window);
        assert_eq!(before.1 - before.0, 10, "{before:?}");
        hold_named(&mut window, START, place.left_center());
        (0..800).for_each(|_| window.step());
        assert_eq!(selection(&window), (0, before.1), "{mode:?}");
        // The other end is out of sight now.
        window.get_by_label(START);
        assert!(window.query_by_label(END).is_none(), "{mode:?}");
        assert_eq!(rings(&window).len(), 1);
    }
}

#[test]
fn the_handles_go_away() {
    let steps: [fn(&mut Window); 3] = [
        |window| type_in(window, "1"),
        |window| type_in(window, "="),
        |window| {
            tap(window, "7");
        },
    ];
    for (index, step) in steps.into_iter().enumerate() {
        let mut window = selected(Mode::Standard, ITEMS, 1);
        assert_eq!(rings(&window).len(), 2);
        step(&mut window);
        assert!(rings(&window).is_empty(), "{index}");
    }
}

const BAR: [&str; 4] = ["Brackets", "Cut", "Copy", "Paste"];

/// Where the bar is, if it is shown.
fn bar(window: &Window) -> Option<Rect> {
    let places = BAR.map(|name| window.query_by_label(name).map(|button| button.rect()));
    let shown: Vec<Rect> = places.into_iter().flatten().collect();
    assert!(shown.is_empty() || shown.len() == BAR.len(), "{shown:?}");
    shown.into_iter().reduce(Rect::union)
}

/// Does one thing after the other. Returns what was copied in any of the frames.
fn copied_while(window: &mut Window, events: Vec<Event>) -> Option<String> {
    let mut copied = None;
    for event in events {
        window.event(event);
        window.step();
        assert!(wants_keyboard(window));
        copied = copied_now(window).or(copied);
    }
    copied
}

/// What the last frame copied.
fn copied_now(window: &Window) -> Option<String> {
    let mut commands = window.output().platform_output.commands.iter();
    commands.find_map(|command| match command {
        eframe::egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

/// What happens when a finger taps there.
fn tap_events(pos: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![
        button(true),
        finger(TouchPhase::Start, pos),
        button(false),
        Event::PointerGone,
        finger(TouchPhase::End, pos),
    ]
}

/// Taps a button of the bar. The keyboard must stay. Returns what was copied.
fn tap_bar(window: &mut Window, name: &str) -> Option<String> {
    let at = window.get_by_label(name).rect().center();
    let copied = copied_while(window, tap_events(at));
    pause(window);
    assert!(wants_keyboard(window), "{name}");
    copied
}

#[test]
fn a_selection_has_a_bar() {
    for mode in [Mode::Standard, Mode::Repl, Mode::Graphing] {
        for (name, after, expected) in [
            ("Brackets", "12.5+sin((60))×7", None),
            ("Cut", "12.5+sin()×7", Some("60")),
            ("Copy", ITEMS, Some("60")),
        ] {
            let mut window = selected(mode, ITEMS, 9);
            assert_eq!(selection(&window), (9, 11));
            let copied = tap_bar(&mut window, name);
            assert_eq!(copied.as_deref(), expected, "{mode:?} {name}");
            assert_eq!(edited(&window), after, "{mode:?} {name}");
            assert_eq!(bar(&window).is_some(), name == "Copy", "{mode:?} {name}");
            if name == "Copy" {
                assert_eq!(selection(&window), (9, 11));
            }
        }
    }
}

#[test]
fn the_bar_has_its_reasons() {
    let mut window = window();
    type_in(&mut window, ITEMS);
    select_all(&mut window);
    assert_eq!(bar(&window), None, "a mouse");

    let mut window = quick_phone(Mode::Repl, ITEMS);
    let at = character(&window, "12.5+", 9);
    tap_at(&mut window, at);
    pause(&mut window);
    window.get_by_label(HANDLE);
    assert_eq!(bar(&window), None, "only the cursor");
    window.event(Event::Ime(ImeEvent::Preedit {
        text: "lo".into(),
        active_range_chars: None,
    }));
    pause(&mut window);
    assert_eq!(bar(&window), None, "a composed word");

    let mut window = selected(Mode::Standard, ITEMS, 9);
    assert!(bar(&window).is_some());
    let to = field(&window).left_center();
    hold_named(&mut window, START, to);
    assert_eq!(bar(&window), None, "a held handle");
    press_at(&mut window, to, false);
    pause(&mut window);
    assert!(bar(&window).is_some());
    click(&mut window, &["Menu"]);
    assert_eq!(bar(&window), None, "a menu");
}

#[test]
fn the_bar_fits() {
    let check = |window: &Window, visible: Rect, what: &str| {
        let Some(bar) = bar(window) else {
            panic!("no bar: {what}");
        };
        assert!(visible.contains_rect(bar), "{what}: {bar}");
        let text = character(window, "12.5+", 9);
        let line = Rect::from_center_size(text, vec2(10.0, 20.0));
        assert!(!bar.intersects(line), "{what}: {bar} {line}");
        for ring in rings(window) {
            assert!(!bar.expand(8.0).contains(ring), "{what}: {bar} {ring}");
        }
    };
    let select = |window: &mut Window| {
        let at = character(window, "12.5+", 9);
        tap_at(window, at);
        tap_at(window, at);
        pause(window);
        assert_eq!(selection(window), (9, 11));
    };
    for size in [vec2(360.0, 640.0), vec2(640.0, 360.0)] {
        for mode in [Mode::Standard, Mode::Repl] {
            let mut window = quick_phone(mode, "");
            window.set_size(size);
            settle(&mut window);
            type_in(&mut window, ITEMS);
            select(&mut window);
            let whole = Rect::from_min_size(Pos2::ZERO, size);
            check(&window, whole, &format!("{mode:?} {size}"));
            if mode == Mode::Repl {
                let visible = Rangef::new(0.0, 200.0);
                window.state_mut().set_visible(Some(visible));
                pause(&mut window);
                let visible = whole.with_max_y(200.0);
                check(&window, visible, &format!("keyboard {size}"));
            }
        }
    }
    let mut window = quick_phone(Mode::Standard, "");
    click(&mut window, &["Keep on top"]);
    window.set_size(vec2(220.0, 200.0));
    settle(&mut window);
    type_in(&mut window, ITEMS);
    select(&mut window);
    let whole = Rect::from_min_size(Pos2::ZERO, vec2(220.0, 200.0));
    check(&window, whole, "mini mode");
}

#[test]
fn a_finished_line_is_not_cut() {
    let mut window = quick_phone(Mode::Standard, "1+1");
    let at = character(&window, "1+1", 0);
    tap_at(&mut window, at);
    tap_at(&mut window, at);
    pause(&mut window);
    assert_eq!(selection(&window), (0, 1));
    let at = window.get_by_label("Cut").rect().center();
    let mut events = tap_events(at);
    for event in events.drain(..2) {
        window.event(event);
    }
    window.step();
    // Both in one frame.
    let both = [Event::Text("=".into()), events.remove(0)];
    window.input_mut().events.extend(both);
    window.step();
    let mut copied = copied_now(&window);
    for event in events {
        window.event(event);
    }
    for _ in 0..50 {
        window.step();
        copied = copied.or(copied_now(&window));
    }
    // The bar went away with the `=`.
    assert_eq!(copied, None);
    assert_eq!(line(&window), "1+1");
    assert_eq!(pairs(&window), ["1+1"]);
}

#[test]
fn pictures_of_a_selection() {
    let mut all = egui_kittest::SnapshotResults::new();
    for (mode, theme, index, name) in [
        (Mode::Standard, Theme::Dark, 6, "selection-dark"),
        (Mode::Standard, Theme::Light, 6, "selection-light"),
        (Mode::Repl, Theme::Dark, 13, "selection-repl-dark"),
    ] {
        let mut window = quick_phone(mode, "");
        let settings = Settings {
            theme,
            ..Settings::default()
        };
        act(&mut window, Action::Change(settings));
        type_in(&mut window, ITEMS);
        let at = character(&window, "12.5+", index);
        tap_at(&mut window, at);
        tap_at(&mut window, at);
        pause(&mut window);
        window.snapshot(name);
        all.extend_harness(&mut window);
    }
}

/// A browser that cancels a touch does not say that the pointer is gone.
#[test]
fn a_cancelled_long_press_is_over() {
    for mode in [Mode::Standard, Mode::Repl] {
        let mut window = quick_phone(mode, ITEMS);
        let at = character(&window, "12.5+", 1);
        press_at(&mut window, at, true);
        (0..40).for_each(|_| window.step());
        assert_eq!(selection(&window), (0, 4));
        window.event(finger(TouchPhase::Cancel, at));
        pause(&mut window);
        let at = character(&window, "12.5+", 9);
        // As in a browser, each of the two comes in one frame.
        let mut press = tap_events(at);
        let release = press.split_off(2);
        for events in [press, release] {
            window.input_mut().events.extend(events);
            window.step();
        }
        pause(&mut window);
        let (start, end) = selection(&window);
        assert!(start == end && (9..=10).contains(&start), "{start} {end}");
    }
}

/// With its keyboard, a phone on its side has little room.
#[test]
fn the_bar_finds_its_place_above_a_keyboard() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
        Mode::Graphing,
        Mode::Repl,
    ] {
        for height in [100.0, 120.0, 140.0, 144.0, 150.0] {
            let mut window = quick_phone(mode, "");
            window.set_size(vec2(740.0, 360.0));
            settle(&mut window);
            type_in(&mut window, "123+4567+89");
            let at = character(&window, "123+", 5);
            tap_at(&mut window, at);
            tap_at(&mut window, at);
            pause(&mut window);
            let visible = Some(Rangef::new(0.0, height));
            window.state_mut().set_visible(visible);
            pause(&mut window);
            assert_eq!(selection(&window), (4, 8), "{mode:?} {height}");
            let bar = bar(&window);
            assert!(bar.is_some(), "{mode:?} {height}");
            let bar = bar.unwrap();
            let whole = Rect::from_min_size(Pos2::ZERO, vec2(740.0, height));
            assert!(whole.contains_rect(bar), "{mode:?} {height} {bar}");
            // In the line below the title, nothing of it is covered.
            let is_below = matches!(mode, Mode::Standard | Mode::Scientific | Mode::Converter);
            let shown = if is_below { 0..11 } else { 4..8 };
            for index in shown {
                let text = character(&window, "123+", index);
                let text = Rect::from_center_size(text, vec2(8.0, 14.0));
                assert!(!bar.intersects(text), "{mode:?} {height} {bar} {text}");
            }
            for ring in rings(&window) {
                assert!(
                    !bar.expand(8.0).contains(ring),
                    "{mode:?} {height} {bar} {ring}"
                );
            }
        }
    }
}

/// Taps "Paste". Returns whether the system was asked for its clipboard.
fn tap_paste(window: &mut Window) -> bool {
    let at = window.get_by_label("Paste").rect().center();
    let mut is_asked = false;
    for event in tap_events(at) {
        window.event(event);
        window.step();
        assert!(wants_keyboard(window));
        let viewports = window.output().viewport_output.values();
        let mut commands = viewports.flat_map(|viewport| &viewport.commands);
        is_asked |= commands.any(|command| format!("{command:?}") == "RequestPaste");
    }
    is_asked
}

fn offers_paste(window: &Window) -> bool {
    window.query_by_label("Paste").is_some()
}

#[test]
fn a_selection_can_be_replaced_by_pasting() {
    for mode in [Mode::Standard, Mode::Repl, Mode::Graphing] {
        let mut window = selected(mode, ITEMS, 9);
        assert!(tap_paste(&mut window));
        window.event(Event::Paste("45".into()));
        pause(&mut window);
        assert_eq!(edited(&window), "12.5+sin(45)×7", "{mode:?}");
        assert!(!offers_paste(&window));
    }
}

#[test]
fn a_tap_on_the_ring_offers_to_paste() {
    for mode in [Mode::Standard, Mode::Repl] {
        let mut window = quick_phone(mode, "1+2");
        let at = character(&window, "1+2", 2);
        tap_at(&mut window, at);
        pause(&mut window);
        assert!(!offers_paste(&window));
        let ring = handle(&window).center();
        tap_at(&mut window, ring);
        pause(&mut window);
        assert!(offers_paste(&window), "{mode:?}");
        for other in ["Brackets", "Cut", "Copy"] {
            assert!(window.query_by_label(other).is_none(), "{other}");
        }
        // Again, and it is gone. So it is after the cursor was moved.
        tap_at(&mut window, ring);
        pause(&mut window);
        assert!(!offers_paste(&window));
        let to = field(&window).right_center();
        drag_handle(&mut window, to);
        assert!(!offers_paste(&window));
        let ring = handle(&window).center();
        tap_at(&mut window, ring);
        pause(&mut window);
        assert!(tap_paste(&mut window));
        window.event(Event::Paste("45".into()));
        pause(&mut window);
        assert_eq!(line(&window), "1+245");
        assert!(!offers_paste(&window));
    }
}

#[test]
fn a_long_press_on_an_empty_line_offers_to_paste() {
    for mode in [Mode::Standard, Mode::Repl, Mode::Programmer] {
        let mut window = quick_phone(mode, "");
        let at = field(&window).center();
        press_at(&mut window, at, true);
        (0..40).for_each(|_| window.step());
        press_at(&mut window, at, false);
        pause(&mut window);
        assert!(offers_paste(&window), "{mode:?}");
        type_in(&mut window, "1");
        assert!(!offers_paste(&window));
    }
}

#[test]
fn a_tap_elsewhere_takes_the_offer_back() {
    let mut window = quick_phone(Mode::Standard, "1+2");
    let at = character(&window, "1+2", 2);
    tap_at(&mut window, at);
    pause(&mut window);
    let ring = handle(&window).center();
    tap_at(&mut window, ring);
    pause(&mut window);
    assert!(offers_paste(&window));
    tap_at(&mut window, at);
    pause(&mut window);
    assert!(!offers_paste(&window));
}

/// What the names of the user stand for, the newest first.
fn own(window: &Window) -> Vec<String> {
    let own = window.state().session().own().iter();
    own.map(|own| format!("{} = {}", own.form(), own.text()))
        .collect()
}

#[test]
fn names_can_be_defined_by_typing() {
    let mut window = repl("");
    // All in one frame, also right after a line that takes a while.
    for character in slow_line().chars() {
        window.event(Event::Text(character.into()));
    }
    window.key_press(Key::Enter);
    for part in ["a=5", "f(x)=a*x^2+1", "f(3)+a"] {
        for character in part.chars() {
            window.event(Event::Text(character.into()));
        }
        window.key_press(Key::Enter);
    }
    settle(&mut window);
    assert_eq!(own(&window), ["f(x) = a×x^2+1", "a = 5"]);
    assert_eq!(repl_lines(&window)[1..], ["a=5", "f(x)=a×x^2+1", "f(3)+a"]);
    type_in(&mut window, "+1=");
    assert_eq!(repl_lines(&window).last().unwrap(), "ans+1");

    // A phone sends a word, or the whole line.
    for parts in [&["rate=0.19"][..], &["rate", "=", "0.19"]] {
        let mut window = repl("");
        for part in parts {
            window.event(Event::Ime(ImeEvent::Commit((*part).into())));
            settle(&mut window);
        }
        press(&mut window, Key::Enter);
        assert_eq!(own(&window), ["rate = 0.19"], "{parts:?}");
    }
}

#[test]
fn a_word_of_a_phone_can_be_defined() {
    let mut window = repl("");
    window.event(Event::Ime(ImeEvent::Preedit {
        text: "rate".into(),
        active_range_chars: None,
    }));
    window.event(Event::Ime(ImeEvent::Commit("rate".into())));
    window.event(Event::Text("=".into()));
    settle(&mut window);
    type_in(&mut window, "2");
    assert_eq!(line(&window), "rate=2");
}

#[test]
fn the_converter_shows_a_formula() {
    let mut window = window();
    act(&mut window, Action::Mode(Mode::Converter));
    window.event(Event::Paste("f(x)=x+1".into()));
    settle(&mut window);
    window.get_by_label("Answer: x + 1");
    press(&mut window, Key::Enter);
    window.get_by_label("Answer: x + 1");
}

/// Writes a word the way the keyboard of a phone does.
fn compose(window: &mut Harness<'static, App>, text: &str) {
    window.event(Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    }));
    settle(window);
    window.event(Event::Ime(ImeEvent::Commit(text.into())));
    settle(window);
}

#[test]
fn an_equals_sign_that_a_phone_composes_is_the_key() {
    for parts in [&["1+1", "="][..], &["1+1="]] {
        let mut window = repl("");
        for part in parts {
            compose(&mut window, part);
        }
        assert_eq!(repl_lines(&window), ["1+1"], "{parts:?}");
        for part in ["rate", "=", "0.19"] {
            compose(&mut window, part);
        }
        assert_eq!(line(&window), "rate=0.19");
    }
    let mut window = window();
    compose(&mut window, "1+1=");
    assert_eq!(window.state().session().history().len(), 1);
}

#[test]
fn equals_still_calculates_in_other_lines() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Converter,
        Mode::Programmer,
        Mode::Repl,
    ] {
        let mut window = window();
        act(&mut window, Action::Mode(mode));
        type_in(&mut window, "1+1=");
        assert_eq!(window.state().session().history().len(), 1, "{mode:?}");
    }
}

#[test]
fn names_have_a_list() {
    let mut window = repl("1+1=");
    assert!(window.query_by_label("Names").is_none());
    for line in ["a=5", "f(x)=a*x^2+1"] {
        type_in(&mut window, line);
        press(&mut window, Key::Enter);
    }
    type_in(&mut window, "2*");
    click(&mut window, &["Names"]);
    let rows = ["Type f(x), a×x^2+1", "Type a, 5"];
    let places = rows.map(|row| window.get_by_label(row).rect());
    assert!(places[0].top() < places[1].top(), "the newest is first");
    assert!(
        window.query_by_label_contains("1+1 = 2").is_none(),
        "the lines are covered"
    );
    click(&mut window, &[rows[0]]);
    assert_eq!(line(&window), "2×f(");
    assert!(has_line_focus(&window));
    assert!(window.query_by_label(rows[0]).is_none(), "it closes");
    window.get_by_label("1+1 = 2");

    // Escape only closes it.
    click(&mut window, &["Names"]);
    press(&mut window, Key::Escape);
    assert!(window.query_by_label(rows[0]).is_none());
    assert_eq!(line(&window), "2×f(");

    press(&mut window, Key::Escape);
    type_in(&mut window, "a*2");
    click(&mut window, &["Names", "Delete a"]);
    assert_eq!(answer(&window), "2a");
    assert_eq!(own(&window), ["f(x) = a×x^2+1"]);
    window.get_by_label(rows[0]);
    click(&mut window, &["Delete f(x)"]);
    assert!(window.query_by_label("Names").is_none());
    window.get_by_label("1+1 = 2");
    assert!(has_line_focus(&window));
    assert_eq!(line(&window), "a×2");
}

#[test]
fn the_list_of_names_works_without_a_mouse() {
    let mut window = repl("a=5");
    press(&mut window, Key::Enter);
    tab_back_to(&mut window, "Names");
    press(&mut window, Key::Enter);
    tab_back_to(&mut window, "Type a, 5");
    press(&mut window, Key::Enter);
    assert_eq!(line(&window), "a");
    assert!(has_line_focus(&window));
}

fn tab_back_to(window: &mut Window, name: &str) {
    for _ in 0..40 {
        chord(window, Modifiers::SHIFT, Key::Tab);
        if window.get_by_label(name).accesskit_node().is_focused() {
            return;
        }
    }
    panic!("{name} cannot be reached");
}

#[test]
fn the_list_of_names_is_a_tab() {
    let mut window = repl("a=5");
    press(&mut window, Key::Enter);
    window.set_size(vec2(900.0, 580.0));
    for mode in [Mode::Standard, Mode::Scientific, Mode::Converter] {
        act(&mut window, Action::Mode(mode));
        press(&mut window, Key::Escape);
        click(&mut window, &["Names", "Type a, 5"]);
        assert_eq!(line(&window), "a", "{mode:?}");
        window.get_by_label("Type a, 5");
    }
    act(&mut window, Action::Mode(Mode::Programmer));
    assert!(window.query_by_label("Names").is_none());
    window.get_by_label("Clear history");
    act(&mut window, Action::Mode(Mode::Standard));
    click(&mut window, &["Delete a"]);
    window.get_by_label("There are no names yet");
}

#[test]
fn mini_mode_has_no_list_of_names() {
    let mut window = repl("a=5");
    press(&mut window, Key::Enter);
    click(&mut window, &["Names", "Keep on top"]);
    assert!(window.query_by_label("Names").is_none());
    assert!(window.query_by_label("Type a, 5").is_none());
    window.get_by_label("a=5");
}

#[test]
fn the_title_of_the_repl_has_room() {
    let mut window = repl("a=5");
    press(&mut window, Key::Enter);
    window.set_size(vec2(300.0, 460.0));
    settle(&mut window);
    let buttons = ["Menu", "Names", "Angle unit: degrees", "Keep on top"];
    let places = buttons.map(|name| window.get_by_label(name).rect());
    for pair in places.windows(2) {
        assert!(pair[0].right() <= pair[1].left() + 0.5, "{places:?}");
    }
    // The name of the mode is before them.
    assert!(places[1].left() >= places[0].right() + 60.0, "{places:?}");
}

#[test]
fn pictures_of_the_names() {
    let mut all = egui_kittest::SnapshotResults::new();
    let lines = [
        "a=5",
        "rate=1/3",
        "f(x)=a*x^2+1",
        "hyp(x, y)=√(x^2+y^2)",
        "long(x)=(x+1)*(x+2)*(x+3)*(x+4)*(x+5)",
    ];
    let filled = |window: &mut Window| {
        for line in lines {
            type_in(window, line);
            press(window, Key::Enter);
        }
    };
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut window = window_with((340.0, 580.0), theme);
        act(&mut window, Action::Mode(Mode::Repl));
        filled(&mut window);
        type_in(&mut window, "f(3)+a");
        click(&mut window, &["Names"]);
        window.hover_at(window.get_by_label("Type a, 5").rect().center());
        settle(&mut window);
        window.snapshot(format!("names-repl-{name}"));
        all.extend_harness(&mut window);
    }
    let mut window = window_with((900.0, 500.0), Theme::Light);
    act(&mut window, Action::Mode(Mode::Repl));
    filled(&mut window);
    act(&mut window, Action::Mode(Mode::Scientific));
    click(&mut window, &["Names"]);
    window.snapshot("names-wide-light");
    all.extend_harness(&mut window);
}

#[test]
fn the_answer_appears_in_place_of_the_names() {
    for end in ["", "="] {
        let mut window = repl("a=5");
        press(&mut window, Key::Enter);
        click(&mut window, &["Names"]);
        // More can be defined while they are shown.
        type_in(&mut window, "b=");
        window.get_by_label("Type a, 5");
        type_in(&mut window, "7=");
        window.get_by_label("Type b, 7");
        type_in(&mut window, &format!("a*3{end}"));
        if end.is_empty() {
            press(&mut window, Key::Enter);
        }
        window.get_by_label("a×3 = 15");
    }
}
