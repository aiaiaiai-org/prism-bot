// © 2026 aiaiaiai · aiaiaiai.org

//! Native binding for `prism-bot-core`. It converts plain Ruby arrays to engine values and back;
//! every rule stays in the engine. `PrismBotCore` in Ruby wraps these arrays in value objects.

use magnus::{Error, Ruby, function, prelude::*};
use prism_bot_core::{Action, MainSlot, Outcome, Request, Step, Trigger};

/// `[current, candidate, retired, fingerprint, send_unknown]`
type SlotParts = (Option<i64>, Option<i64>, Option<i64>, Option<String>, bool);
/// `[trigger, fingerprint]`
type RequestParts = (String, String);
/// `[name, message_id]`
type ActionParts = (String, Option<i64>);
/// `[slot, request, action]`
type StepParts = (SlotParts, RequestParts, ActionParts);

fn argument_error(ruby: &Ruby, message: String) -> Error {
    Error::new(ruby.exception_arg_error(), message)
}

fn slot_from(parts: SlotParts) -> MainSlot {
    let (current, candidate, retired, fingerprint, send_unknown) = parts;
    MainSlot {
        current,
        candidate,
        retired,
        fingerprint,
        send_unknown,
    }
}

fn request_from(ruby: &Ruby, (trigger, fingerprint): RequestParts) -> Result<Request, Error> {
    let trigger = Trigger::from_name(&trigger)
        .ok_or_else(|| argument_error(ruby, format!("unknown trigger {trigger:?}")))?;
    Ok(Request::new(trigger, fingerprint))
}

fn step_parts(step: Step) -> StepParts {
    let slot = step.slot;
    let (action, message_id) = step.action.parts();
    (
        (
            slot.current,
            slot.candidate,
            slot.retired,
            slot.fingerprint,
            slot.send_unknown,
        ),
        (
            step.request.trigger.name().to_owned(),
            step.request.fingerprint,
        ),
        (action.to_owned(), message_id),
    )
}

fn start(ruby: &Ruby, slot: SlotParts, request: RequestParts) -> Result<StepParts, Error> {
    let request = request_from(ruby, request)?;
    Ok(step_parts(prism_bot_core::start(slot_from(slot), request)))
}

fn advance(
    ruby: &Ruby,
    (slot, request, (action, message_id)): StepParts,
    (outcome, outcome_id): ActionParts,
) -> Result<StepParts, Error> {
    let step = Step {
        slot: slot_from(slot),
        request: request_from(ruby, request)?,
        action: Action::from_parts(&action, message_id)
            .ok_or_else(|| argument_error(ruby, format!("unknown action {action:?}")))?,
    };
    let outcome = Outcome::from_parts(&outcome, outcome_id)
        .ok_or_else(|| argument_error(ruby, format!("unknown outcome {outcome:?}")))?;
    prism_bot_core::advance(&step, outcome)
        .map(step_parts)
        .map_err(|mismatch| argument_error(ruby, mismatch.to_string()))
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let native = ruby
        .define_module("PrismBotCore")?
        .define_module("Native")?;
    native.define_singleton_method("start", function!(start, 2))?;
    native.define_singleton_method("advance", function!(advance, 2))?;
    Ok(())
}
