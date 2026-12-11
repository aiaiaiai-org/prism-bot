# Changelog

## Unreleased

### Changed

- Rack moved from 3.2.8 to 3.2.9, which fixes three multipart parser advisories
  (GHSA-frgv-948x-h96g, GHSA-r243-pfwh-7rpx, GHSA-58mf-c3jj-277p) that fail the dependency audit.
- Pinned Hub contract moved from `0.1.0-alpha.8` to `0.1.0-alpha.10` (Hub `7462ba7`). The
  additions are alert subscriptions (`alert_subscriptions:*`) and the Telegram surface bind
  endpoint with an optional `bot_instance_id`. This bot uses none of them, so the generated
  client changes only in its contract digest, and no operation it calls was altered.

### Added

- `prism-bot-core::command`: a plain-text command renderer that keeps the localized header first,
  declared surface capabilities, and `gate`, which checks every main-slot step against the
  invocation revision, privacy and those capabilities. It decides no actions of its own: an
  unknown send still ends in `needs_reset`, and an edit on a non-editable surface is refused or,
  by explicit policy, becomes a reset. Refusals have stable names for the language boundary. No
  bot or binding uses it yet.
- `prism-bot-core` outcome `pin_missing`: a candidate the provider reports gone is dropped, so a
  later reset sends a new one instead of retrying the pin forever.
- `prism-bot-core`, a Rust crate with the main-slot rules of Slot UI: open and background refresh
  edit one message, refresh never sends, reset pins a replacement before removing the old panel,
  a failed pin is retried on the same candidate, and an unknown send result blocks automatic
  sends. It holds no transport or storage. No bot uses it yet; the Ruby wrapper comes next.
- `aiaiaiai-prism-bot-core`, a separate Ruby 3.3/4.0 gem with a native wrapper over
  `prism-bot-core` (`PrismBotCore.start`, `.advance` and immutable value objects). It holds no
  rules of its own. The crate and the gem run the same conformance cases from
  `crates/prism-bot-core/conformance/main-slot.json`, and the crate names its triggers, actions
  and outcomes for both. No bot uses the gem yet.

- Group message observers. `Composition#observers` receive an immutable `Observation` (human
  text or caption, original date, author, chat and topic; edits flagged) for ordinary group
  messages, before actor authorization and without changing command handling. Private updates,
  bots, channels and anonymous senders are never observed; a failing observer is isolated.
- `Ports::ChatMemberLookup` and `Adapters::Telegram::ChatMemberClient` (`getChatMember`), exposed
  as `Client::Services#chat_member_lookup`, with `Domain::ChatMembership#administrator?`. A lookup
  Telegram does not confirm raises instead of reporting an administrator. `Client::Services.new`
  now requires `chat_member_lookup`.
- Private updates. Ephemeral commands and button presses (`callback_query`) parse into an
  `Update` that is `private?`; its `reply_target` carries an ephemeral target, so handlers and the
  webhook's own notices reply only to the sender and never publicly. `Services#message_sender` is
  now a `PrivateReplySender`; `MessageSender#send_message` accepts `ephemeral:`.
- `Composition#callback_handlers` and `CallbackRouter`, routing a press by the start of its
  `callback_data`; `Ports::CallbackAnswerer` (`answerCallbackQuery`) called by the webhook after
  every press.
- Ephemeral and native voice delivery ports (`Ports::EphemeralMessageSender`, `Ports::VoiceSender`)
  with `Adapters::Telegram::EphemeralBotApiClient`, exposed through
  `Client::Services#ephemeral_message_sender` and `#voice_sender`. Private delivery is verified
  from the Telegram response and never falls back to a public message. `Client::Services.new`
  now requires both services.
- Telegram shared positions, including live ones (delivered by Telegram as edits of the sharing
  message), parse into an update with an immutable `Domain::Location` and no text, so a client
  composition can route them. `send_message` accepts `location_request:`, the label of a
  one-tap "share position" keyboard. prism-bot only carries the position: it does not store it
  or interpret it.
- Telegram SurfaceContext and `/context` cards with topic-preserving replies.
- Actor-authorized local context diagnostics available while paused or disabled.

- Modular Telegram webhook foundation.
- Generated Prism Hub API client and pinned contract.
- Multi-channel text publication command.
- Paginated Hub channel discovery with capability validation and request correlation.
- Hub-resolved Telegram human actors with canonical identity and workspace role.
- Optional Telegram chat-context restriction separated from human authorization.
- Hub actor onboarding and read-only personal actor client operations.
- Explicit Telegram `/start` onboarding with idempotent Hub-backed identity creation.
- Hub-backed per-user bot lifecycle commands `/status`, `/stop`, and `/resume`.
- Central lifecycle gating that blocks ordinary commands for paused or disabled personal instances.
- Public immutable `PrismBot::Client::Composition` and safe client services for concrete bot products.
- Explicit interaction-state key, state, transition, and state-store contracts for multi-message flows.
- Interaction routing that preserves command priority while deterministically routing ordinary follow-up messages.

### Changed

- Interaction state is isolated by chat, topic, and canonical actor; old provider-only state must restart and be cleaned up by the store operator.
- Channel notices require an explicit chat allowlist; the default emits no channel replies.
- Context Card titles normalize Unicode whitespace to prevent forged lines.

- Telegram user authorization now resolves through Prism Hub identity bindings;
  the former local user allow-list is rejected at configuration time.
- Existing Telegram actor authorization now uses Hub personal actor resolution,
  so the client no longer needs to know a human workspace before authorization.
- Ordinary Telegram commands never fall back to onboarding when actor resolution
  denies the sender; identity creation remains exclusive to `/start`.
- The pinned Hub contract is now `0.1.0-alpha.8` and includes personal lifecycle operations.
- `/stop` persists a personal pause in Hub and never terminates the shared webhook process.
- `PrismBot::Bootstrap` now composes the default Telegram client through the same
  public client boundary available to external products instead of hardcoding
  handlers and presentation inside bootstrap wiring.

<!-- © 2026 aiaiaiai · aiaiaiai.org -->
