// © 2026 aiaiaiai · aiaiaiai.org

//! Provider-neutral command presentation. Transport and persistence remain outside this module.
//!
//! The main-slot rules stay in [`crate::start`] and [`crate::advance`]. [`gate`] only checks a
//! step against the invocation revision and the capabilities the adapter declared, so an unknown
//! send, the fingerprint and the pin/remove order are decided in one place.
//!
//! ```
//! use prism_bot_core::command::{gate, Capabilities, EditFallback, Revision, Surface};
//! use prism_bot_core::{Action, MainSlot, Request};
//!
//! let surface = Surface {
//!     capabilities: Capabilities { edit: true, pin: true, delete: true, ..Capabilities::default() },
//!     fallback: EditFallback::Reject,
//!     requires_private: false,
//! };
//! let revision = Revision { current: 1, requested: 1 };
//! let step = gate(prism_bot_core::start(MainSlot::default(), Request::open("v1")), revision, &surface);
//! assert_eq!(step.unwrap().action, Action::Send);
//! ```

use crate::{Action, Step, Trigger, next_action};

/// Localized metadata supplied by the product.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandDescriptor {
    /// Command name without the leading slash.
    pub command: String,
    /// Short localized title shown in the header.
    pub title: String,
    /// Localized usage instructions shown under the header; empty means none.
    pub instructions: String,
}

impl CommandDescriptor {
    /// Compose a complete plain-text snapshot; adapters own escaping and limits.
    ///
    /// The header always comes first. Empty instructions and an empty body are left out
    /// instead of producing blank sections.
    pub fn render(&self, body: &str) -> String {
        let header = format!("/{} — {}", self.command, self.title);
        [header.as_str(), self.instructions.as_str(), body]
            .into_iter()
            .filter(|section| !section.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

/// Delivery capabilities must be declared by the adapter, not inferred from the provider name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// A delivered message can be edited in place.
    pub edit: bool,
    /// A delivered message can be pinned.
    pub pin: bool,
    /// A delivered message can be deleted.
    pub delete: bool,
    /// The surface supports interactive elements such as buttons. Renderers use it; the
    /// main-slot gate does not.
    pub interactive: bool,
    /// The surface can reply privately to the requester.
    pub private_reply: bool,
}

/// Explicit policy for an edit on a surface that cannot edit in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditFallback {
    /// Refuse the edit.
    Reject,
    /// Turn the flow into an explicit replacement: send, pin, then remove the old panel.
    SendReplacement,
}

/// What the adapter declares about the surface a command answers on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// Declared delivery capabilities.
    pub capabilities: Capabilities,
    /// What to do when an edit is needed and the surface cannot edit.
    pub fallback: EditFallback,
    /// The response must reach only the requester. Never downgraded to a public reply.
    pub requires_private: bool,
}

/// The revision of the slot and the revision this invocation was started for.
///
/// The caller bumps `current` under the owner-scoped slot lock when a new invocation starts,
/// so a late completion of an older invocation can never update the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision {
    /// The revision stored with the slot.
    pub current: u64,
    /// The revision of the invocation asking to act.
    pub requested: u64,
}

/// A capability a main-slot action needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    /// Edit in place.
    Edit,
    /// Pin a message.
    Pin,
    /// Delete a message.
    Delete,
}

impl Capability {
    /// The stable name used at language boundaries: `edit`, `pin` or `delete`.
    pub fn name(self) -> &'static str {
        match self {
            Capability::Edit => "edit",
            Capability::Pin => "pin",
            Capability::Delete => "delete",
        }
    }

    /// The capability with this stable name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "edit" => Some(Capability::Edit),
            "pin" => Some(Capability::Pin),
            "delete" => Some(Capability::Delete),
            _ => None,
        }
    }
}

/// Why a step must not be performed. The caller stores nothing from a refused step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The invocation is older than the slot; a newer one owns it.
    Stale,
    /// The invocation is newer than the slot: the caller did not store the bumped revision.
    /// This is a caller bug, not a race.
    RevisionAhead,
    /// A private reply is required and the surface cannot give one.
    PrivateUnavailable,
    /// The surface lacks a capability the step needs.
    Unsupported(Capability),
}

impl Refusal {
    /// The stable name used at language boundaries, and the missing capability.
    pub fn parts(self) -> (&'static str, Option<Capability>) {
        match self {
            Refusal::Stale => ("stale", None),
            Refusal::RevisionAhead => ("revision_ahead", None),
            Refusal::PrivateUnavailable => ("private_unavailable", None),
            Refusal::Unsupported(capability) => ("unsupported", Some(capability)),
        }
    }

    /// The refusal with this stable name; the capability must be present exactly for
    /// `unsupported`.
    pub fn from_parts(name: &str, capability: Option<Capability>) -> Option<Self> {
        match (name, capability) {
            ("stale", None) => Some(Refusal::Stale),
            ("revision_ahead", None) => Some(Refusal::RevisionAhead),
            ("private_unavailable", None) => Some(Refusal::PrivateUnavailable),
            ("unsupported", Some(capability)) => Some(Refusal::Unsupported(capability)),
            _ => None,
        }
    }
}

/// Check a step from [`crate::start`] or [`crate::advance`] before performing its action.
///
/// Call it while holding the owner-scoped slot lock, for every step of the flow. Final steps
/// (`Done`, `NeedsReset`) pass unchanged once the revision matches, so an unknown send still
/// ends in `NeedsReset` and is never turned into a send here.
///
/// A send needs pin and delete, because the main slot pins every sent panel and removes the
/// one it replaces; it is refused before anything is sent. An edit on a surface without edit
/// is refused, or with [`EditFallback::SendReplacement`] becomes an explicit replacement.
#[must_use = "a step that was not gated may break privacy or revision rules"]
pub fn gate(step: Step, revision: Revision, surface: &Surface) -> Result<Step, Refusal> {
    if revision.requested < revision.current {
        return Err(Refusal::Stale);
    }
    if revision.requested > revision.current {
        return Err(Refusal::RevisionAhead);
    }
    if step.action.is_final() {
        return Ok(step);
    }
    if surface.requires_private && !surface.capabilities.private_reply {
        return Err(Refusal::PrivateUnavailable);
    }

    let capabilities = surface.capabilities;
    let step = match step.action {
        Action::Edit(_) if !capabilities.edit => match surface.fallback {
            EditFallback::Reject => return Err(Refusal::Unsupported(Capability::Edit)),
            EditFallback::SendReplacement => replace(step),
        },
        _ => step,
    };

    match step.action {
        Action::Send if !capabilities.pin => Err(Refusal::Unsupported(Capability::Pin)),
        Action::Send if !capabilities.delete => Err(Refusal::Unsupported(Capability::Delete)),
        Action::Pin(_) if !capabilities.pin => Err(Refusal::Unsupported(Capability::Pin)),
        Action::Remove(_) if !capabilities.delete => Err(Refusal::Unsupported(Capability::Delete)),
        _ => Ok(step),
    }
}

/// Turn an edit into an explicit reset of the same content. The engine answers `Edit` only
/// when there is no unknown send, candidate or retired panel, so this cannot bypass them.
fn replace(mut step: Step) -> Step {
    step.request.trigger = Trigger::Reset;
    step.action = next_action(&step.slot, &step.request);
    step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MainSlot, Outcome, Request, advance, start};

    fn descriptor(instructions: &str) -> CommandDescriptor {
        CommandDescriptor {
            command: "watch_list".into(),
            title: "Subscriptions".into(),
            instructions: instructions.into(),
        }
    }

    #[test]
    fn render_keeps_header_first() {
        let command = descriptor("Choose a trader.");
        assert_eq!(
            command.render("Loading"),
            "/watch_list — Subscriptions\n\nChoose a trader.\n\nLoading"
        );
        assert_eq!(
            command.render("Line one\n\nLine two"),
            "/watch_list — Subscriptions\n\nChoose a trader.\n\nLine one\n\nLine two"
        );
        assert_eq!(
            command.render("/other — Fake"),
            "/watch_list — Subscriptions\n\nChoose a trader.\n\n/other — Fake"
        );
        assert_eq!(
            command.render(""),
            "/watch_list — Subscriptions\n\nChoose a trader."
        );
    }

    #[test]
    fn render_skips_empty_instructions() {
        assert_eq!(
            descriptor("").render("Empty"),
            "/watch_list — Subscriptions\n\nEmpty"
        );
        assert_eq!(descriptor("").render(""), "/watch_list — Subscriptions");
    }

    const SAME: Revision = Revision {
        current: 2,
        requested: 2,
    };

    fn all() -> Capabilities {
        Capabilities {
            edit: true,
            pin: true,
            delete: true,
            interactive: true,
            private_reply: true,
        }
    }

    fn surface(capabilities: Capabilities, fallback: EditFallback) -> Surface {
        Surface {
            capabilities,
            fallback,
            requires_private: false,
        }
    }

    fn shown(fingerprint: &str) -> MainSlot {
        MainSlot {
            current: Some(7),
            fingerprint: Some(fingerprint.into()),
            ..MainSlot::default()
        }
    }

    #[test]
    fn stale_and_ahead_revisions_are_refused_first() {
        let private = Surface {
            requires_private: true,
            ..surface(Capabilities::default(), EditFallback::Reject)
        };
        let step = start(MainSlot::default(), Request::open("v1"));
        let older = Revision {
            current: 2,
            requested: 1,
        };
        let newer = Revision {
            current: 2,
            requested: 3,
        };
        assert_eq!(gate(step.clone(), older, &private), Err(Refusal::Stale));
        assert_eq!(gate(step, newer, &private), Err(Refusal::RevisionAhead));
    }

    #[test]
    fn privacy_is_never_downgraded() {
        let mut capabilities = all();
        capabilities.private_reply = false;
        let mut private = surface(capabilities, EditFallback::SendReplacement);
        private.requires_private = true;
        let step = start(MainSlot::default(), Request::open("v1"));
        assert_eq!(
            gate(step.clone(), SAME, &private),
            Err(Refusal::PrivateUnavailable)
        );

        private.capabilities.private_reply = true;
        assert_eq!(gate(step, SAME, &private).unwrap().action, Action::Send);
    }

    #[test]
    fn unknown_send_is_never_resent() {
        let step = start(MainSlot::default(), Request::open("v1"));
        let step = advance(&step, Outcome::SendUnknown).unwrap();
        let open = start(step.slot.clone(), Request::open("v1"));
        let refresh = start(step.slot, Request::refresh("v2"));
        for fallback in [EditFallback::Reject, EditFallback::SendReplacement] {
            let replacing = surface(
                Capabilities {
                    edit: false,
                    ..all()
                },
                fallback,
            );
            assert_eq!(
                gate(open.clone(), SAME, &replacing).unwrap().action,
                Action::NeedsReset
            );
            assert_eq!(
                gate(refresh.clone(), SAME, &replacing).unwrap().action,
                Action::Done
            );
        }
    }

    #[test]
    fn unchanged_content_needs_no_capability() {
        let step = start(shown("v1"), Request::refresh("v1"));
        let none = surface(Capabilities::default(), EditFallback::Reject);
        assert_eq!(gate(step, SAME, &none).unwrap().action, Action::Done);
    }

    #[test]
    fn edit_follows_capability_then_fallback() {
        let step = start(shown("v1"), Request::open("v2"));
        let editable = surface(all(), EditFallback::SendReplacement);
        assert_eq!(
            gate(step.clone(), SAME, &editable).unwrap().action,
            Action::Edit(7)
        );

        let fixed = Capabilities {
            edit: false,
            ..all()
        };
        assert_eq!(
            gate(step.clone(), SAME, &surface(fixed, EditFallback::Reject)),
            Err(Refusal::Unsupported(Capability::Edit))
        );

        let replaced = gate(step, SAME, &surface(fixed, EditFallback::SendReplacement)).unwrap();
        assert_eq!(replaced.action, Action::Send);
        assert_eq!(replaced.request, Request::reset("v2"));
    }

    #[test]
    fn replacement_completes_through_the_engine() {
        let replacing = surface(
            Capabilities {
                edit: false,
                ..all()
            },
            EditFallback::SendReplacement,
        );
        let step = gate(start(shown("v1"), Request::open("v2")), SAME, &replacing).unwrap();
        let step = gate(advance(&step, Outcome::Sent(8)).unwrap(), SAME, &replacing).unwrap();
        assert_eq!(step.action, Action::Pin(8));
        let step = gate(advance(&step, Outcome::Pinned).unwrap(), SAME, &replacing).unwrap();
        assert_eq!(step.action, Action::Remove(7));
        let step = gate(advance(&step, Outcome::Removed).unwrap(), SAME, &replacing).unwrap();
        assert_eq!(step.action, Action::Done);
        assert_eq!(step.slot.current, Some(8));
        assert_eq!(step.slot.fingerprint.as_deref(), Some("v2"));
    }

    #[test]
    fn send_needs_pin_and_delete_before_anything_is_sent() {
        let step = start(MainSlot::default(), Request::open("v1"));
        let no_pin = surface(
            Capabilities {
                pin: false,
                ..all()
            },
            EditFallback::Reject,
        );
        let no_delete = surface(
            Capabilities {
                delete: false,
                ..all()
            },
            EditFallback::Reject,
        );
        assert_eq!(
            gate(step.clone(), SAME, &no_pin),
            Err(Refusal::Unsupported(Capability::Pin))
        );
        assert_eq!(
            gate(step, SAME, &no_delete),
            Err(Refusal::Unsupported(Capability::Delete))
        );
    }

    #[test]
    fn pending_pin_and_remove_check_their_capability() {
        let pending = MainSlot {
            candidate: Some(8),
            ..MainSlot::default()
        };
        let retired = MainSlot {
            current: Some(8),
            retired: Some(7),
            ..MainSlot::default()
        };
        let none = surface(Capabilities::default(), EditFallback::Reject);
        assert_eq!(
            gate(start(pending, Request::refresh("v1")), SAME, &none),
            Err(Refusal::Unsupported(Capability::Pin))
        );
        assert_eq!(
            gate(start(retired, Request::refresh("v1")), SAME, &none),
            Err(Refusal::Unsupported(Capability::Delete))
        );
    }

    #[test]
    fn names_round_trip() {
        for capability in [Capability::Edit, Capability::Pin, Capability::Delete] {
            assert_eq!(Capability::from_name(capability.name()), Some(capability));
        }
        for refusal in [
            Refusal::Stale,
            Refusal::RevisionAhead,
            Refusal::PrivateUnavailable,
            Refusal::Unsupported(Capability::Pin),
        ] {
            let (name, capability) = refusal.parts();
            assert_eq!(Refusal::from_parts(name, capability), Some(refusal));
        }
        assert_eq!(Refusal::from_parts("unsupported", None), None);
        assert_eq!(Refusal::from_parts("stale", Some(Capability::Edit)), None);
        assert_eq!(Capability::from_name("send"), None);
    }
}
