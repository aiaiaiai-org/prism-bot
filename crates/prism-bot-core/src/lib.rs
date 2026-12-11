// © 2026 aiaiaiai · aiaiaiai.org

//! Message lifecycle rules shared by Prism bots.
//!
//! The engine holds no transport, token, storage or product data. A bot gives it the stored
//! state of a slot and a request; it answers with the next action. The bot performs the
//! action through its channel adapter, reports a normalized [`Outcome`], and asks again
//! until the answer is [`Action::Done`] or [`Action::NeedsReset`]. The bot stores the
//! returned [`MainSlot`] after every step and serializes steps for one slot.
//!
//! ```
//! use prism_bot_core::{Action, MainSlot, Outcome, Request};
//!
//! let step = prism_bot_core::start(MainSlot::default(), Request::open("v1"));
//! assert_eq!(step.action, Action::Send);
//! let step = prism_bot_core::advance(&step, Outcome::Sent(42)).unwrap();
//! assert_eq!(step.action, Action::Pin(42));
//! let step = prism_bot_core::advance(&step, Outcome::Pinned).unwrap();
//! assert_eq!(step.action, Action::Done);
//! assert_eq!(step.slot.current, Some(42));
//! ```

pub mod command;

use std::fmt;

/// A provider message ID. The engine only compares and returns it.
pub type MessageId = i64;

/// Stored state of the main slot of one bot instance and conversation.
///
/// The slot key belongs to the bot; this value holds only the message pointers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainSlot {
    /// The pinned panel the person sees.
    pub current: Option<MessageId>,
    /// A sent replacement waiting to be pinned. It becomes `current` only after a pin.
    pub candidate: Option<MessageId>,
    /// A former panel replaced by a pinned candidate and not yet removed.
    pub retired: Option<MessageId>,
    /// Fingerprint of the content last written to the panel, supplied by the bot.
    pub fingerprint: Option<String>,
    /// A send ended with an unknown result. Only an explicit reset may send again.
    pub send_unknown: bool,
}

/// What started this flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// The person opened the panel (for example `/bank`). It may send a panel when the slot
    /// is empty or confirmed missing.
    Open,
    /// A background update. It edits an existing panel and never sends a new one.
    Refresh,
    /// The person asked for a visible replacement (for example `/bank reset`).
    Reset,
}

impl Trigger {
    /// The stable name used at language boundaries: `open`, `refresh` or `reset`.
    pub fn name(self) -> &'static str {
        match self {
            Trigger::Open => "open",
            Trigger::Refresh => "refresh",
            Trigger::Reset => "reset",
        }
    }

    /// The trigger with this stable name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "open" => Some(Trigger::Open),
            "refresh" => Some(Trigger::Refresh),
            "reset" => Some(Trigger::Reset),
            _ => None,
        }
    }
}

/// A request for the main slot: the trigger and a fingerprint of the content to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// What started this flow.
    pub trigger: Trigger,
    /// Any stable value that changes when the content changes, such as a digest.
    pub fingerprint: String,
}

impl Request {
    /// An open request.
    pub fn open(fingerprint: impl Into<String>) -> Self {
        Self::new(Trigger::Open, fingerprint)
    }

    /// A background refresh request.
    pub fn refresh(fingerprint: impl Into<String>) -> Self {
        Self::new(Trigger::Refresh, fingerprint)
    }

    /// An explicit reset request.
    pub fn reset(fingerprint: impl Into<String>) -> Self {
        Self::new(Trigger::Reset, fingerprint)
    }

    /// A request with the given trigger.
    pub fn new(trigger: Trigger, fingerprint: impl Into<String>) -> Self {
        Self {
            trigger,
            fingerprint: fingerprint.into(),
        }
    }
}

/// The next thing the bot must do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Send the panel content as a new message.
    Send,
    /// Edit this message to the current content.
    Edit(MessageId),
    /// Pin this message silently.
    Pin(MessageId),
    /// Remove this former panel (unpin and delete).
    Remove(MessageId),
    /// Nothing left to do.
    Done,
    /// A previous send has an unknown result; only a reset may send a new panel.
    NeedsReset,
}

impl Action {
    /// Whether the flow has ended and no outcome is expected.
    pub fn is_final(self) -> bool {
        matches!(self, Action::Done | Action::NeedsReset)
    }

    /// The stable name used at language boundaries, and the message ID it targets.
    pub fn parts(self) -> (&'static str, Option<MessageId>) {
        match self {
            Action::Send => ("send", None),
            Action::Edit(id) => ("edit", Some(id)),
            Action::Pin(id) => ("pin", Some(id)),
            Action::Remove(id) => ("remove", Some(id)),
            Action::Done => ("done", None),
            Action::NeedsReset => ("needs_reset", None),
        }
    }

    /// The action with this stable name and message ID; the ID must be present exactly when
    /// the action targets a message.
    pub fn from_parts(name: &str, id: Option<MessageId>) -> Option<Self> {
        match (name, id) {
            ("send", None) => Some(Action::Send),
            ("edit", Some(id)) => Some(Action::Edit(id)),
            ("pin", Some(id)) => Some(Action::Pin(id)),
            ("remove", Some(id)) => Some(Action::Remove(id)),
            ("done", None) => Some(Action::Done),
            ("needs_reset", None) => Some(Action::NeedsReset),
            _ => None,
        }
    }
}

/// The normalized result of the action the bot just performed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The message was sent with this ID.
    Sent(MessageId),
    /// The provider definitively rejected the send.
    SendFailed,
    /// It is not known whether the message was sent (for example a timeout).
    SendUnknown,
    /// The message was edited, or the provider reported it unchanged.
    Edited,
    /// The provider definitively reported that the message is gone.
    EditMissing,
    /// The edit failed for another or an unknown reason.
    EditFailed,
    /// The message was pinned.
    Pinned,
    /// The pin failed.
    PinFailed,
    /// The provider definitively reported that the message to pin is gone.
    PinMissing,
    /// The former panel was removed.
    Removed,
    /// The former panel could not be removed. The engine does not retry.
    RemoveFailed,
}

impl Outcome {
    /// The stable name used at language boundaries, and the sent message ID.
    pub fn parts(self) -> (&'static str, Option<MessageId>) {
        match self {
            Outcome::Sent(id) => ("sent", Some(id)),
            Outcome::SendFailed => ("send_failed", None),
            Outcome::SendUnknown => ("send_unknown", None),
            Outcome::Edited => ("edited", None),
            Outcome::EditMissing => ("edit_missing", None),
            Outcome::EditFailed => ("edit_failed", None),
            Outcome::Pinned => ("pinned", None),
            Outcome::PinFailed => ("pin_failed", None),
            Outcome::PinMissing => ("pin_missing", None),
            Outcome::Removed => ("removed", None),
            Outcome::RemoveFailed => ("remove_failed", None),
        }
    }

    /// The outcome with this stable name; only `sent` carries a message ID.
    pub fn from_parts(name: &str, id: Option<MessageId>) -> Option<Self> {
        let outcome = match name {
            "sent" => return id.map(Outcome::Sent),
            "send_failed" => Outcome::SendFailed,
            "send_unknown" => Outcome::SendUnknown,
            "edited" => Outcome::Edited,
            "edit_missing" => Outcome::EditMissing,
            "edit_failed" => Outcome::EditFailed,
            "pinned" => Outcome::Pinned,
            "pin_failed" => Outcome::PinFailed,
            "pin_missing" => Outcome::PinMissing,
            "removed" => Outcome::Removed,
            "remove_failed" => Outcome::RemoveFailed,
            _ => return None,
        };
        id.is_none().then_some(outcome)
    }
}

/// One step of a flow: the state to store, the request being served and the next action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The state to store before performing `action`.
    pub slot: MainSlot,
    /// The request this flow still serves. A reset becomes an open once a new panel is pinned.
    pub request: Request,
    /// The next action.
    pub action: Action,
}

/// An outcome that does not belong to the action of the step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutcomeMismatch {
    /// The action of the step.
    pub action: Action,
    /// The reported outcome.
    pub outcome: Outcome,
}

impl fmt::Display for OutcomeMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "outcome {:?} does not answer action {:?}",
            self.outcome, self.action
        )
    }
}

impl std::error::Error for OutcomeMismatch {}

/// Starts a flow for a request.
pub fn start(slot: MainSlot, request: Request) -> Step {
    let action = next_action(&slot, &request);
    Step {
        slot,
        request,
        action,
    }
}

/// Applies the outcome of `step.action` and returns the next step.
pub fn advance(step: &Step, outcome: Outcome) -> Result<Step, OutcomeMismatch> {
    let mut slot = step.slot.clone();
    let mut request = step.request.clone();
    let mismatch = OutcomeMismatch {
        action: step.action,
        outcome,
    };

    let action = match (step.action, outcome) {
        (Action::Send, Outcome::Sent(id)) => {
            slot.candidate = Some(id);
            slot.fingerprint = Some(request.fingerprint.clone());
            slot.send_unknown = false;
            next_action(&slot, &request)
        }
        (Action::Send, Outcome::SendUnknown) => {
            slot.send_unknown = true;
            Action::Done
        }
        (Action::Send, Outcome::SendFailed) => Action::Done,

        (Action::Edit(_), Outcome::Edited) => {
            slot.fingerprint = Some(request.fingerprint.clone());
            next_action(&slot, &request)
        }
        (Action::Edit(_), Outcome::EditMissing) => {
            slot.current = None;
            slot.fingerprint = None;
            next_action(&slot, &request)
        }
        (Action::Edit(_), Outcome::EditFailed) => Action::Done,

        (Action::Pin(id), Outcome::Pinned) => {
            slot.retired = slot.current.filter(|current| *current != id);
            slot.current = Some(id);
            slot.candidate = None;
            if request.trigger == Trigger::Reset {
                request.trigger = Trigger::Open;
            }
            next_action(&slot, &request)
        }
        // Keep the candidate and the old panel; a later open or refresh pins the same candidate.
        (Action::Pin(_), Outcome::PinFailed) => Action::Done,
        // A gone candidate is dropped, so a later reset can send a new one. The flow ends here,
        // and the content of the current panel is no longer known, so the next request edits it.
        (Action::Pin(id), Outcome::PinMissing) => {
            if slot.candidate == Some(id) {
                slot.candidate = None;
            }
            slot.fingerprint = None;
            Action::Done
        }

        (Action::Remove(_), Outcome::Removed | Outcome::RemoveFailed) => {
            slot.retired = None;
            next_action(&slot, &request)
        }

        _ => return Err(mismatch),
    };

    Ok(Step {
        slot,
        request,
        action,
    })
}

fn next_action(slot: &MainSlot, request: &Request) -> Action {
    if let Some(retired) = slot.retired {
        return Action::Remove(retired);
    }
    if let Some(candidate) = slot.candidate {
        return Action::Pin(candidate);
    }
    if slot.send_unknown {
        return match request.trigger {
            Trigger::Reset => Action::Send,
            Trigger::Open => Action::NeedsReset,
            Trigger::Refresh => Action::Done,
        };
    }
    if request.trigger == Trigger::Reset {
        return Action::Send;
    }
    match slot.current {
        Some(_) if slot.fingerprint.as_deref() == Some(request.fingerprint.as_str()) => {
            Action::Done
        }
        Some(current) => Action::Edit(current),
        None if request.trigger == Trigger::Open => Action::Send,
        None => Action::Done,
    }
}
