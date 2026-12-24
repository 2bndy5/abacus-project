//! How long a saved file takes.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::{Action, Edit::Insert, MemoryKey, Session, calculate};
use std::time::Instant;

fn stored(line: &str) -> Session {
    let mut session = Session::default();
    for action in [Action::Edit(Insert(line.into())), Action::Equals] {
        if let Some(job) = session.act(action) {
            session.finish(calculate(&job));
        }
    }
    let _ = session.act(Action::Memory(MemoryKey::Store));
    assert_eq!(
        (session.memory().len(), session.history().len()),
        (1, 1),
        "{line}"
    );
    session
}

#[test]
fn slow_values_are_read_quickly() {
    let roots: Vec<_> = (0..40)
        .map(|n| format!("√(10^800+{})", 2 * n + 1))
        .collect();
    let start = Instant::now();
    let session = stored(&roots.join("+"));
    let calculating = start.elapsed();
    let text = session.to_text();
    let start = Instant::now();
    let back = Session::from_text(&text);
    let reading = start.elapsed();
    println!("{calculating:?} to calculate, {reading:?} to read");
    assert_eq!(back.memory(), session.memory());
    assert_eq!(back.history(), session.history());
    assert!(
        reading < calculating / 5,
        "{reading:?} in place of {calculating:?}"
    );
}

#[test]
fn a_value_read_quickly_is_the_same() {
    for line in [
        // Roots whose factors are above the few that are tried first.
        "√(1009×1013)+1009^(1÷3)",
        "√(1009)×1009^(1÷3)×√(1013)",
        "(1009^2×1013)^(1÷3)÷√(1009)",
        "1018081^(1÷4)+√(1022117)",
        "√(1009)×√(1013)-√(2018)",
        "(999983^2×2)^(1÷6)",
        "√(1000003×1000033)+√(1000003)",
        "e^(√(1009×1013))÷ln(1018081)",
        "sin(√(1009))+asin(1÷√(1009))",
        "sin(20)×x+cos(π÷7)",
        "0.1+√(5000)÷3",
    ] {
        let session = stored(line);
        let text = session.to_text();
        let back = Session::from_text(&text);
        assert_eq!(back.memory(), session.memory(), "{line}");
        assert_eq!(back.history(), session.history(), "{line}");
        assert_eq!(back.to_text(), text, "{line}");
    }
}
