# Channel adapters

Proposed boundary for Prism Bot. Telegram is the current executable adapter;
WhatsApp and Viber are examples, not announced runtime support. Keep one
repository and one deployable application by default. The boundaries below
describe what depends on what, not how many processes to deploy.

```text
Provider webhook
  -> channel adapter (verify and translate)
  -> shared bot application (commands, state, product policy)
  -> product handler (Hubot, or another concrete bot)
  -> reply intent
  -> channel adapter (validate capabilities and deliver)
```

## What lives where

| Layer | Owns | Does not own |
| --- | --- | --- |
| `channels/<provider>` | Webhook endpoint, incoming byte budget and authentication, normalization, provider payload types, output encoding and size limits, provider API calls, retries and rate-limit handling. | Product commands, access policy, or shared interaction state. |
| Shared bot application | Command routing and declared scope, identity resolution through ports, interaction lifecycle, logical message slots and idempotency rules. It receives verified context and emits provider-neutral reply intents. | Provider tokens, SDK types, raw webhooks, or assumptions that all providers can edit, delete, thread, or answer privately. |
| Concrete bot | User-facing commands, access rules, content, and profile selection (for example Slot UI). | Provider request construction, webhook authentication or retry policy. |
| Composition | Registers adapters, supplies each account's credentials and policy, and binds routes, transports and stores. | Domain behavior or duplicated provider rules. |

Verify each provider's webhook at its edge before passing a normalized event
to shared code. The normalized event carries the configured bot instance and
surface, an opaque actor reference, and the provider event identity needed for
deduplication. It does not grant permissions. Provider-specific reply handles
stay at the adapter boundary or travel through shared code as opaque values.

Model provider capabilities explicitly. A command can request a private reply,
an edit, or another delivery behavior; the adapter either supports it or
reports that it cannot. For example, an unsupported private reply must never
fall back to the public chat. A channel without in-place editing does not
silently claim Slot UI conformance.

## Scale the busy part when it needs it

1. **Start with a modular monolith.** Register only needed adapters, use
   separate webhook routes and [limits](message-limits.md), and keep the
   application rules testable without providers. Do not start by creating
   three services or three copies of the command layer.
2. **Isolate a busy adapter's work.** If traffic or retries begin to affect
   other channels, put durable work behind that adapter and scale its workers
   separately. Acknowledge an asynchronously handled event only after it has
   been accepted durably. Keep retry and rate budgets per provider and bot
   account; preserve ordering only within the conversation or logical slot
   that requires it. Watch backlog age, throttle responses, and error rates
   before adding capacity.
3. **Split deployment, not product logic, if needed.** A busy or differently
   secured provider may need a separate worker deployment from the same code.
   An unneeded provider can stay disabled. A separate service is a later
   decision justified by workload or isolation, not a requirement of adding
   another language or adapter.

For the existing Ruby implementation, evolve the current
`channels/telegram` boundary and keep the provider API implementation behind
its ports. Do not move working files just to match a folder diagram. Other
runtimes may implement the same behavior contract without embedding Ruby.

<!-- © 2026 aiaiaiai · aiaiaiai.org -->
