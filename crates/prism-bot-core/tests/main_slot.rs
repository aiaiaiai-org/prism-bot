// © 2026 aiaiaiai · aiaiaiai.org

//! Main slot transitions: first open, edits, recovery and pin failures.

use prism_bot_core::{Action, MainSlot, Outcome, OutcomeMismatch, Request, Step, advance, start};

/// Runs a flow, answering each action with the next scripted outcome.
fn run(slot: MainSlot, request: Request, outcomes: &[Outcome]) -> (Vec<Action>, Step) {
    let mut step = start(slot, request);
    let mut actions = vec![step.action];
    for outcome in outcomes {
        assert!(
            !step.action.is_final(),
            "no outcome expected after {:?}",
            step.action
        );
        step = advance(&step, *outcome).expect("outcome answers the action");
        actions.push(step.action);
    }
    assert!(
        step.action.is_final(),
        "flow did not finish: {:?}",
        step.action
    );
    (actions, step)
}

fn pinned(id: i64, fingerprint: &str) -> MainSlot {
    MainSlot {
        current: Some(id),
        fingerprint: Some(fingerprint.into()),
        ..MainSlot::default()
    }
}

#[test]
fn first_open_sends_once_and_pins() {
    let (actions, step) = run(
        MainSlot::default(),
        Request::open("a"),
        &[Outcome::Sent(10), Outcome::Pinned],
    );

    assert_eq!(actions, [Action::Send, Action::Pin(10), Action::Done]);
    assert_eq!(step.slot, pinned(10, "a"));
}

#[test]
fn open_and_refresh_edit_the_same_message() {
    let (actions, step) = run(pinned(10, "a"), Request::open("b"), &[Outcome::Edited]);
    assert_eq!(actions, [Action::Edit(10), Action::Done]);

    let (actions, step) = run(step.slot, Request::refresh("c"), &[Outcome::Edited]);
    assert_eq!(actions, [Action::Edit(10), Action::Done]);
    assert_eq!(step.slot, pinned(10, "c"));
}

#[test]
fn unchanged_content_is_a_no_op() {
    for request in [Request::open("a"), Request::refresh("a")] {
        let (actions, step) = run(pinned(10, "a"), request, &[]);
        assert_eq!(actions, [Action::Done]);
        assert_eq!(step.slot, pinned(10, "a"));
    }
}

#[test]
fn refresh_never_creates_a_panel() {
    let (actions, _) = run(MainSlot::default(), Request::refresh("a"), &[]);
    assert_eq!(actions, [Action::Done]);

    let (actions, step) = run(
        pinned(10, "a"),
        Request::refresh("b"),
        &[Outcome::EditMissing],
    );
    assert_eq!(actions, [Action::Edit(10), Action::Done]);
    assert_eq!(step.slot, MainSlot::default());
}

#[test]
fn open_recreates_a_confirmed_missing_panel() {
    let (actions, step) = run(
        pinned(10, "a"),
        Request::open("b"),
        &[Outcome::EditMissing, Outcome::Sent(11), Outcome::Pinned],
    );

    assert_eq!(
        actions,
        [
            Action::Edit(10),
            Action::Send,
            Action::Pin(11),
            Action::Done
        ]
    );
    assert_eq!(step.slot, pinned(11, "b"));
}

#[test]
fn ambiguous_edit_failure_creates_nothing() {
    let (actions, step) = run(pinned(10, "a"), Request::open("b"), &[Outcome::EditFailed]);

    assert_eq!(actions, [Action::Edit(10), Action::Done]);
    assert_eq!(step.slot, pinned(10, "a"));
}

#[test]
fn reset_pins_the_replacement_before_removing_the_old_panel() {
    let (actions, step) = run(
        pinned(10, "a"),
        Request::reset("a"),
        &[Outcome::Sent(11), Outcome::Pinned, Outcome::Removed],
    );

    assert_eq!(
        actions,
        [
            Action::Send,
            Action::Pin(11),
            Action::Remove(10),
            Action::Done
        ]
    );
    assert_eq!(step.slot, pinned(11, "a"));
}

#[test]
fn reset_with_new_content_sends_it_once() {
    let (actions, step) = run(
        pinned(10, "a"),
        Request::reset("b"),
        &[Outcome::Sent(11), Outcome::Pinned, Outcome::RemoveFailed],
    );

    assert_eq!(
        actions,
        [
            Action::Send,
            Action::Pin(11),
            Action::Remove(10),
            Action::Done
        ]
    );
    assert_eq!(step.slot, pinned(11, "b"));
}

#[test]
fn pin_failure_keeps_the_old_panel_and_retries_the_same_candidate() {
    let (actions, step) = run(
        pinned(10, "a"),
        Request::reset("a"),
        &[Outcome::Sent(11), Outcome::PinFailed],
    );
    assert_eq!(actions, [Action::Send, Action::Pin(11), Action::Done]);
    assert_eq!(step.slot.current, Some(10));
    assert_eq!(step.slot.candidate, Some(11));

    // Neither a background refresh nor another reset sends a second candidate.
    let (actions, step) = run(step.slot, Request::refresh("a"), &[Outcome::PinFailed]);
    assert_eq!(actions, [Action::Pin(11), Action::Done]);

    let (actions, step) = run(
        step.slot,
        Request::reset("a"),
        &[Outcome::Pinned, Outcome::Removed],
    );
    assert_eq!(actions, [Action::Pin(11), Action::Remove(10), Action::Done]);
    assert_eq!(step.slot, pinned(11, "a"));
}

#[test]
fn a_pinned_candidate_receives_content_that_changed_meanwhile() {
    let slot = MainSlot {
        current: Some(10),
        candidate: Some(11),
        fingerprint: Some("a".into()),
        ..MainSlot::default()
    };

    let (actions, step) = run(
        slot,
        Request::refresh("b"),
        &[Outcome::Pinned, Outcome::Removed, Outcome::Edited],
    );

    assert_eq!(
        actions,
        [
            Action::Pin(11),
            Action::Remove(10),
            Action::Edit(11),
            Action::Done
        ]
    );
    assert_eq!(step.slot, pinned(11, "b"));
}

#[test]
fn unknown_send_blocks_automatic_sends_until_reset() {
    let (actions, step) = run(
        MainSlot::default(),
        Request::open("a"),
        &[Outcome::SendUnknown],
    );
    assert_eq!(actions, [Action::Send, Action::Done]);
    assert!(step.slot.send_unknown);

    let (actions, _) = run(step.slot.clone(), Request::open("a"), &[]);
    assert_eq!(actions, [Action::NeedsReset]);

    let (actions, _) = run(step.slot.clone(), Request::refresh("a"), &[]);
    assert_eq!(actions, [Action::Done]);

    let (actions, step) = run(
        step.slot,
        Request::reset("a"),
        &[Outcome::Sent(12), Outcome::Pinned],
    );
    assert_eq!(actions, [Action::Send, Action::Pin(12), Action::Done]);
    assert_eq!(step.slot, pinned(12, "a"));
}

#[test]
fn definitive_send_failure_changes_nothing() {
    let (actions, step) = run(
        MainSlot::default(),
        Request::open("a"),
        &[Outcome::SendFailed],
    );

    assert_eq!(actions, [Action::Send, Action::Done]);
    assert_eq!(step.slot, MainSlot::default());
}

#[test]
fn an_interrupted_replacement_finishes_its_cleanup() {
    let slot = MainSlot {
        retired: Some(10),
        ..pinned(11, "a")
    };

    let (actions, step) = run(slot, Request::refresh("a"), &[Outcome::Removed]);

    assert_eq!(actions, [Action::Remove(10), Action::Done]);
    assert_eq!(step.slot, pinned(11, "a"));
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

    let done = start(pinned(10, "a"), Request::open("a"));
    assert!(advance(&done, Outcome::Edited).is_err());
}
