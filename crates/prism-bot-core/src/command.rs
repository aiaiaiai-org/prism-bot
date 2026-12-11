// © 2026 aiaiaiai · aiaiaiai.org

//! Provider-neutral command presentation. Transport and persistence remain outside this module.

/// Localized metadata supplied by the product.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandDescriptor {
    pub command: String,
    pub title: String,
    pub instructions: String,
}

impl CommandDescriptor {
    /// Compose a complete plain-text snapshot; adapters own escaping and limits.
    pub fn render(&self, body: &str) -> String {
        format!(
            "/{} — {}\n\n{}\n\n{}",
            self.command, self.title, self.instructions, body
        )
    }
}

/// Delivery capabilities must be declared by the adapter, not inferred from the provider name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub edit: bool,
    pub pin: bool,
    pub delete: bool,
    pub interactive: bool,
    pub private_reply: bool,
}

/// Explicit policy for an already delivered response on a non-editable surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditFallback {
    Reject,
    SendReplacement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Send,
    Edit,
    Unsupported,
    Stale,
    Unchanged,
}

impl Delivery {
    pub fn name(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Edit => "edit",
            Self::Unsupported => "unsupported",
            Self::Stale => "stale",
            Self::Unchanged => "unchanged",
        }
    }
}

/// Plan a delivery while the caller holds the owner-scoped slot lock.
/// A revision belongs to the current invocation; an old completion must never update it.
/// Unknown send outcomes must be resolved by the caller before requesting another send.
pub fn plan(
    current_revision: u64,
    requested_revision: u64,
    has_message: bool,
    unchanged: bool,
    requires_private: bool,
    capabilities: Capabilities,
    fallback: EditFallback,
) -> Delivery {
    if current_revision != requested_revision {
        return Delivery::Stale;
    }
    if requires_private && !capabilities.private_reply {
        return Delivery::Unsupported;
    }
    if !has_message {
        return Delivery::Send;
    }
    if unchanged {
        return Delivery::Unchanged;
    }
    if capabilities.edit {
        Delivery::Edit
    } else if fallback == EditFallback::SendReplacement {
        Delivery::Send
    } else {
        Delivery::Unsupported
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_survives_every_body() {
        let command = CommandDescriptor {
            command: "watch_list".into(),
            title: "Subscriptions".into(),
            instructions: "Choose a trader.".into(),
        };
        for body in ["Loading", "Result", "Empty", "Error", "Retry"] {
            assert_eq!(
                command.render(body),
                format!("/watch_list — Subscriptions\n\nChoose a trader.\n\n{body}")
            );
        }
    }

    #[test]
    fn capability_and_revision_gate() {
        let editable = Capabilities {
            edit: true,
            private_reply: true,
            ..Capabilities::default()
        };
        let none = Capabilities::default();
        let reject = EditFallback::Reject;
        assert_eq!(
            plan(2, 1, true, false, false, editable, reject),
            Delivery::Stale
        );
        assert_eq!(
            plan(2, 2, false, false, true, none, reject),
            Delivery::Unsupported
        );
        assert_eq!(
            plan(2, 2, false, false, false, none, reject),
            Delivery::Send
        );
        assert_eq!(
            plan(2, 2, true, true, false, none, reject),
            Delivery::Unchanged
        );
        assert_eq!(
            plan(2, 2, true, false, false, editable, reject),
            Delivery::Edit
        );
        assert_eq!(
            plan(2, 2, true, false, false, none, reject),
            Delivery::Unsupported
        );
        assert_eq!(
            plan(2, 2, true, false, false, none, EditFallback::SendReplacement),
            Delivery::Send
        );
    }
}
