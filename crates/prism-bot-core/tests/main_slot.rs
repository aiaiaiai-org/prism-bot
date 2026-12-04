// © 2026 aiaiaiai · aiaiaiai.org

//! Main slot transitions, run from the conformance cases that the Ruby gem also runs.

use prism_bot_core::{
    Action, MainSlot, Outcome, OutcomeMismatch, Request, Trigger, advance, start,
};
use serde_json::Value;

const CASES: &str = include_str!("../conformance/main-slot.json");

fn slot(value: &Value) -> MainSlot {
    let id = |key: &str| value.get(key).and_then(Value::as_i64);
    MainSlot {
        current: id("current"),
        candidate: id("candidate"),
        retired: id("retired"),
        fingerprint: value
            .get("fingerprint")
            .and_then(Value::as_str)
            .map(str::to_owned),
        send_unknown: value
            .get("send_unknown")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

/// Splits `pin:10` into `("pin", Some(10))`.
fn parts(code: &Value) -> (&str, Option<i64>) {
    let code = code.as_str().expect("code is a string");
    match code.split_once(':') {
        Some((name, id)) => (name, Some(id.parse().expect("numeric message ID"))),
        None => (code, None),
    }
}

#[test]
fn conformance_cases() {
    let cases: Value = serde_json::from_str(CASES).expect("valid conformance JSON");
    let cases = cases["cases"].as_array().expect("cases");
    assert!(!cases.is_empty());

    for case in cases {
        let name = case["name"].as_str().expect("name");
        let mut current = slot(&case["slot"]);

        for flow in case["flows"].as_array().expect("flows") {
            let trigger = Trigger::from_name(flow["request"][0].as_str().expect("trigger"))
                .expect("known trigger");
            let request = Request::new(trigger, flow["request"][1].as_str().expect("fingerprint"));

            let mut step = start(current, request);
            let mut actions = vec![step.action];
            for outcome in flow["outcomes"].as_array().expect("outcomes") {
                let (kind, id) = parts(outcome);
                let outcome = Outcome::from_parts(kind, id).expect("known outcome");
                step = advance(&step, outcome).unwrap_or_else(|error| panic!("{name}: {error}"));
                actions.push(step.action);
            }

            let expected: Vec<Action> = flow["actions"]
                .as_array()
                .expect("actions")
                .iter()
                .map(|code| {
                    let (kind, id) = parts(code);
                    Action::from_parts(kind, id).expect("known action")
                })
                .collect();
            assert_eq!(actions, expected, "{name}");
            assert!(step.action.is_final(), "{name}: flow did not finish");
            current = step.slot;
        }

        assert_eq!(current, slot(&case["slot_after"]), "{name}");
    }
}

#[test]
fn an_outcome_must_answer_the_action() {
    let step = start(MainSlot::default(), Request::open("a"));
    assert_eq!(
        advance(&step, Outcome::Pinned),
        Err(OutcomeMismatch {
            action: Action::Send,
            outcome: Outcome::Pinned
        })
    );

    let done = start(
        MainSlot {
            current: Some(10),
            fingerprint: Some("a".into()),
            ..MainSlot::default()
        },
        Request::open("a"),
    );
    assert!(advance(&done, Outcome::Edited).is_err());
}

#[test]
fn boundary_names_round_trip() {
    for action in [
        Action::Send,
        Action::Edit(1),
        Action::Pin(2),
        Action::Remove(3),
        Action::Done,
        Action::NeedsReset,
    ] {
        let (name, id) = action.parts();
        assert_eq!(Action::from_parts(name, id), Some(action));
    }
    for outcome in [
        Outcome::Sent(1),
        Outcome::SendFailed,
        Outcome::SendUnknown,
        Outcome::Edited,
        Outcome::EditMissing,
        Outcome::EditFailed,
        Outcome::Pinned,
        Outcome::PinFailed,
        Outcome::PinMissing,
        Outcome::Removed,
        Outcome::RemoveFailed,
    ] {
        let (name, id) = outcome.parts();
        assert_eq!(Outcome::from_parts(name, id), Some(outcome));
    }
    for trigger in [Trigger::Open, Trigger::Refresh, Trigger::Reset] {
        assert_eq!(Trigger::from_name(trigger.name()), Some(trigger));
    }

    assert_eq!(Outcome::from_parts("sent", None), None);
    assert_eq!(Outcome::from_parts("pinned", Some(1)), None);
    assert_eq!(Action::from_parts("pin", None), None);
    assert_eq!(Trigger::from_name("Open"), None);
}
