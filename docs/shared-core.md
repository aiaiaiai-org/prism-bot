# Prism Bot shared core

**Status:** being implemented. This replaces the earlier [Slot UI](slot-ui.md#runtime)
proposal of a shared Ruby component next to an independent Rust
implementation. Existing bots are not migrated yet.

## Goal

Prism Bot is a library that bots are built on. Shared code, not copied
documentation, enforces the message lifecycle rules. Each bot pins a version of
the library and deploys on its own. Prism Bot needs no separate server, network
call or shared process.

## How bots use it

- **Rust bots** depend on the `prism-bot-core` crate ([`crates/prism-bot-core`](../crates/prism-bot-core)).
- **Ruby bots** (Ruby 3.3 or 4.0) depend on the `aiaiaiai-prism-bot-core` gem
  ([`gems/prism-bot-core`](../gems/prism-bot-core)), a native wrapper over the
  same crate. It is separate from the `aiaiaiai-prism-bot` gem, so a bot gets
  the engine without Rack, Hub or Telegram code. The gem keeps a convenient
  Ruby interface and does not reimplement Slot UI rules.
- **Build:** the crate and the gem are released from one tag. For the first
  client, its CI or Docker build compiles the native part, and the gem must load
  in the same image that goes to production. No registry, service or
  multi-platform package is needed at first.

`Rust bot → Rust core`; `Ruby bot → Ruby gem → the same Rust core`.

A Ruby bot installs the gem from a tagged checkout of this repository, because
the extension builds against `crates/prism-bot-core`. The image needs a Rust
toolchain and libclang at build time:

```ruby
gem "aiaiaiai-prism-bot-core",
  git: "https://github.com/aiaiaiai-org/prism-bot", tag: "vX.Y.Z",
  glob: "gems/prism-bot-core/*.gemspec"
```

```ruby
step = PrismBotCore.start(PrismBotCore::Slot.new(**stored), PrismBotCore::Request.open(digest))
until step.action.final?
  store(step.slot.to_h)
  outcome = perform(step.action) # the bot's Telegram adapter returns a PrismBotCore::Outcome
  step = PrismBotCore.advance(step, outcome)
end
store(step.slot.to_h)
```

[`conformance/main-slot.json`](../crates/prism-bot-core/conformance/main-slot.json)
holds the cases both the crate and the gem run, so a Ruby call and a direct
Rust call give the same transitions.

## Ownership

| Layer | Responsibility |
| --- | --- |
| **Prism Engine** (`prism-bot-core`) | From the slot state and the result of the previous action, decides the next action: send, edit, pin, retry or remove a former panel. Shared by every client. |
| **Channels** | Perform platform actions and return a normalized outcome. The first Telegram adapter may stay in the product; the core needs no tokens, HTTP or provider JSON. |
| **Product** (for example Market Bot) | Checks access, renders text and buttons, calls the core, stores the slot state and serializes operations for one chat. |
| **Data services** (for example Trading Lab) | Supply budgets, subscriptions and positions. Their accounting and domain rules never move into Prism Bot. |

Only plain data crosses the Ruby/Rust boundary: the stored state, a request
and the next action. The Ruby side performs the action and reports its
outcome; it does not decide what to do after a failure. Network and storage
never pass through the native wrapper.

## Main slot rules

The engine API is `start(slot, request)` followed by `advance(step, outcome)`
until the action is `Done` or `NeedsReset`. The product stores `step.slot`
after every step.

- **Open** (for example `/bank`) and **Refresh** (background) edit the same
  message ID; unchanged content is a no-op. Refresh never sends a panel.
- **Open** sends a panel only when the slot is empty or the provider confirmed
  the old one is gone. A successful edit does not prove the person sees the
  panel, for example after clearing the history.
- **Reset** (for example `/bank reset`) sends a visible replacement. The new
  message is stored as a candidate and pinned; only after the pin succeeds is
  the former panel removed. If the pin fails, the former panel stays and the
  next request retries the pin of the same candidate. If the provider reports
  the candidate gone, it is dropped and the next reset sends a new one.
- A send with an unknown result is never followed by another automatic send;
  Open answers `NeedsReset` until the person resets.
- An ambiguous edit failure creates nothing.

Optional panels, temporary confirmations and the positions feed (one card per
position from opening to closing) come after the main slot.

## Delivery order

1. `prism-bot-core`: main slot rules and tests (first open, edit, recovery,
   pin failure).
2. A thin Ruby wrapper with a check that Ruby calls produce the same
   transitions as direct Rust calls. Hubot is unchanged.
3. Market Bot moves only the paper bank panel, keeping its storage and stored
   IDs. One mechanism controls the panel at any time. Verify `/bank` in a
   private Telegram chat on iPhone, including after clearing the history.
4. 0x1 Bot connects its private panel directly from Rust; then Hubot migrates
   in a small change. HUA Bot connects separately without moving its domain
   rules into the core.

**Success:** Market Bot and 0x1 Bot use the same crate, ordinary updates create
no duplicates, recovery returns a visible pinned panel, and the library knows
nothing about paper money or game rules.

<!-- © 2026 aiaiaiai · aiaiaiai.org -->
