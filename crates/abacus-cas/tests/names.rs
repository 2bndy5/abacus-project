//! The constants and functions that the library says it has.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use std::collections::HashSet;

use abacus_cas::{Builtin, Constant, Limits, Radix, Settings, TypedView, parse};

#[test]
fn every_name_is_listed_once() {
    let functions = Builtin::ALL.iter().map(|function| function.name());
    let constants = Constant::ALL.iter().map(|constant| constant.name());
    let bases = Radix::ALL.iter().map(|radix| radix.name());
    let names: Vec<_> = functions.chain(constants).chain(bases).collect();
    let different: HashSet<_> = names.iter().collect();
    assert_eq!((names.len(), different.len()), (33, 33));
    for constant in Constant::ALL {
        let typed = parse(constant.name(), &Limits::DEFAULT).unwrap();
        assert!(matches!(typed.view(), TypedView::Constant(found) if found == constant));
    }
}

#[test]
fn every_form_can_be_typed() {
    for function in Builtin::ALL {
        let mut counts = Vec::new();
        for form in function.forms() {
            let typed = parse(form, &Limits::DEFAULT).unwrap();
            let TypedView::Call(found, arguments) = typed.view() else {
                panic!("{form} is not a call");
            };
            assert_eq!(found, function, "{form}");
            counts.push(arguments.len());
        }
        let name = function.name();
        let calls =
            [1, 2, 3].map(|count| (count, format!("{name}({})", vec!["1"; count].join(","))));
        let accepted = calls
            .iter()
            .filter(|(_, call)| parse(call, &Limits::DEFAULT).is_ok());
        let accepted: Vec<_> = accepted.map(|(count, _)| *count).collect();
        assert_eq!(counts, accepted, "{name}");
    }
}

#[test]
fn every_name_has_a_short_help() {
    let functions = Builtin::ALL.iter().map(|function| function.help());
    let constants = Constant::ALL.iter().map(|constant| constant.help());
    let bases = Radix::ALL.iter().map(|radix| radix.help());
    for help in functions.chain(constants).chain(bases) {
        assert!((1..=44).contains(&help.chars().count()), "{help}");
        assert!(!help.contains('`') && !help.ends_with('.'), "{help}");
    }
}

/// What the help of these functions promises.
#[test]
fn help_tells_the_truth() {
    let settings = Settings::default();
    let tidy = |text: &str| {
        let typed = parse(text, &settings.limits).unwrap();
        typed.tidy(&settings).unwrap()
    };
    for (text, expected) in [
        ("mod(-7,3)", "2"),
        ("mod(7,-3)", "-2"),
        ("sign(-3)", "-1"),
        ("sign(0)", "0"),
        ("floor(-2.5)", "-3"),
        ("ceil(-2.5)", "-2"),
        ("root(-8,3)", "-2"),
        ("log(1000)", "3"),
        ("log(8,2)", "3"),
        ("asin(1)", "pi/2"),
    ] {
        assert_eq!(tidy(text).to_string(), expected, "{text}");
    }
    for text in ["sec(1)-1/cos(1)", "csc(1)-1/sin(1)", "cot(1)-1/tan(1)"] {
        let difference = tidy(text).approx(10, &[], &settings.limits).unwrap();
        assert_eq!(difference.to_string(), "0", "{text}");
    }
}

#[test]
fn the_readme_lists_all_names() {
    let readme = include_str!("../README.md");
    let list = readme.split("- Functions:").nth(1).unwrap();
    let list = list.split("\n- ").next().unwrap();
    let words: HashSet<_> = list.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    for function in Builtin::ALL {
        assert!(words.contains(function.name()), "{}", function.name());
    }
}
