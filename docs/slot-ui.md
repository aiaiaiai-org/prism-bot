# Slot UI v1

Proposed cross-client message behavior for Prism Bot and compatible products.
This document defines the desired behavior; it does not assert that existing
bots already implement every rule.

## One main panel

Each bot instance and conversation surface has exactly one logical `main`
slot. A private surface is scoped to its authorized actor; a group or topic,
if supported by the product, has its own separately authorized scope. A
slot key is independent of the provider's message ID. The message ID is
only the pointer needed by the adapter to edit the current message.

The main panel is created once, then **edited in place** as its content,
screen, or state changes. Navigation must not routinely send a new main
message and delete the old one. Identical content is a no-op. Serialize
updates to the same slot. An ambiguous provider failure never authorizes
creating a second panel. If the provider definitively reports that the
panel is gone, record the slot as missing; a deliberate reopen may recreate
it once, under the same slot key. Recovery is not normal navigation.

The chosen UI controls must support editing in place. If a provider cannot
edit a given type of markup, keep those controls separate or choose a
compatible representation; do not relax the invariant silently.

## Optional messages

The main panel can be the only message. There is no preallocated second
or third message, and no global `1 + 2` requirement. A product may show a
small number of useful named auxiliary slots, each with an independent
purpose and lifetime. An authorization prompt belongs to a particular
request, not to the main panel. Resolving or expiring an auxiliary message
does not replace or delete the main message. Products decide whether to
edit an auxiliary item to a final state or remove it, as appropriate.

No slot owns authorization, product data, or real-world event logic. The
engine handles message identity, ordering, updates, and cleanup. Product
code supplies content, lifecycle, permissions, and scope. [Command scope](telegram-surface-context.md#command-scope) is a separate policy. This contract does not require Ruby and Rust
to execute inside one another.

## Proposed runtime choices

- **Prism Bot and Prism Hubot: Ruby.** Hubot already composes Prism Bot as
  a Ruby gem. Extend that composition rather than reimplementing its
  Telegram adapter, command routing, or group policy. The current Hubot is
  a group Whisper client; this profile does not add a private accounts UI.
- **HUA Bot: Rust.** Keep the current runtime and its adapter to Prism Hub.
  Apply the common message behavior locally. Passing the same conformance
  cases does not mean the bot runs the Ruby gem, and the shared profile
  must not absorb HUA product policy.
- **0x1 Bot: Rust.** Keep the existing Telegram client and its integration
  with the Rust 0x1 ecosystem. Slot UI applies to the private panel; a
  group or zone policy remains separate.
- **Trading Lab and new bots:** start with the stack they already depend on.
  Prefer Ruby for a concrete client of the Prism Bot gem, Rust for a
  client that depends on an existing Rust runtime or domain library.
  Do not migrate a bot simply to adopt a behavior profile.

Prism Bot owns the versioned written profile and, in a later change, a
shared set of language-neutral conformance fixtures. Each runtime owns its
adapter and should run the same cases using a fake transport before
adoption. No FFI, shared bot process, or rewrite is required. Introduce
an inter-process API only if a product later needs a shared running
service, not merely to share these rules.

## Product examples

| Surface | Main panel | Optional messages |
| --- | --- | --- |
| 0x1 private bot | Game home and navigation, edited in place | A distinct, expiring sign-in confirmation. Existing sign-in and verification rules remain authoritative. |
| HUA Bot | Private conversation panel | Product-defined auxiliary notices; the engine does not interpret them. |
| Trading Lab | Suggested default: Bank with a summary of subscriptions | A separate list of followed traders or follow suggestions when useful. No auxiliary message is required when there is nothing to show. Individual positions belong to a separate entity-message profile; they do not count as panel slots. |
| Prism Hubot (future) | User and services panel | A connection or permission prompt, if needed. Showing linked Telegram, Instagram, Threads, Facebook or X accounts is deferred. |

Bank is a recommendation, not a binding decision for Trading Lab. The
profile does not implement provider linking, add group functions, or change
any notification contract.

## Replacing a command that showed no result

An action may finish without presenting anything to the person. A result
can be a new visible message or an update to a visible panel. A webhook
acknowledgment, an empty handler return, or an asynchronous job being
queued is not by itself a visible result. In particular, a command that
is still running is not a finished command with no result.

In a surface where cleanup is allowed, keep at most one previous finished
command with no visible result as the cleanup candidate. When the same
actor sends the next recognized, authorized command in that same bot
instance, chat, and topic, attempt to remove the previous command's
message. Run the new command normally even if removal fails. This
replaces the old command in the conversation only: it does not cancel,
repeat, or undo the old action and does not replace the main panel.

Do not remove another actor's message, a result message, ordinary text,
or a command from a different scope. A duplicate delivery of the same
update is not a new command. Automatic cleanup is off in groups unless a
concrete product explicitly enables it for that surface. If a command does
show a result, the existing cleanup-after-reply rule applies instead.

## Conformance cases

1. Create a panel; navigate twice. The provider message ID stays unchanged.
2. Change no content. No additional message is sent.
3. With no optional content, the panel remains the only message. Add and
   resolve an auxiliary prompt; the main message ID stays unchanged.
4. A timeout or permission error does not cause a second main message.
5. A confirmed missing panel is recreated only through the reopen path.
6. Different actors, chats, topics, and bot instances cannot update one
   another's slots.
7. Ten position updates may edit ten distinct entity messages without
   creating or replacing a main panel.
8. A finished command with no visible result is removed when the next
   authorized command arrives in the same scope. Cleanup failure must not
   prevent that command from running. An in-flight command is not removed.

<!-- © 2026 aiaiaiai · aiaiaiai.org -->
