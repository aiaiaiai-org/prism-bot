# Message and webhook limits

Each [channel adapter](channel-adapters.md) owns its own limits. Keep these three quantities separate:
incoming HTTP body bytes, outgoing serialized HTTP request bytes, and the
character limit of a particular outgoing text field. File sizes and captions
are separate from plain-text limits. The numbers below were checked against
provider documentation on 2026-12-03.

| Provider | Incoming webhook body | Outgoing JSON request | Outgoing plain text |
| --- | --- | --- | --- |
| Telegram Bot API | The public [Update and webhook reference](https://core.telegram.org/bots/api#update) does not specify a numeric JSON body cap. Prism Bot currently applies its own 1 MiB default. | No general JSON cap assumed here. Check the method contract separately. | [`sendMessage`](https://core.telegram.org/bots/api#sendmessage): 1–4,096 characters after entity parsing. |
| WhatsApp Business Platform Cloud API | Meta documents up to [3 MB per webhook payload](https://developers.facebook.com/documentation/business-messaging/whatsapp/webhooks/overview#payload-size). | No general outgoing JSON cap assumed here. Check the message-type contract separately. | [Plain text `text.body`](https://developers.facebook.com/documentation/business-messaging/whatsapp/messages/text-messages): up to 4,096 characters. |
| Viber REST Bot API | No numeric incoming cap established from the [Callbacks reference](https://developers.viber.com/docs/api/rest-bot-api/#callbacks). | [`send_message`](https://developers.viber.com/docs/api/rest-bot-api/#send-message): Viber labels the serialized JSON cap `30kb`. This is an outgoing limit; do not reuse it as a webhook cap. | [Text message](https://developers.viber.com/docs/api/rest-bot-api/#text-message): up to 7,000 characters, also subject to the outgoing JSON cap. |

Prism Bot currently uses `PRISM_BOT_MAX_WEBHOOK_BYTES` with a default of
`1048576` bytes for Telegram webhook requests and shares that setting with
its internal Hub-to-bot delivery endpoint. The `1024`-byte default in the
webhook test helper is just a local test value. Neither number is a Telegram
provider limit.

For a future adapter, configure its ingress limit independently and document
both the provider budget and Prism's local policy. Proxy and application
limits must agree for the event types enabled; a Telegram default must not
accidentally reject a valid larger WhatsApp batch. When a provider does not
publish a numeric ceiling, choose an explicit, bounded local limit based
on the supported events and measure real payloads before deployment. Preserve
provider units when their exact byte conversion is not documented. Validate
outgoing text and, if applicable, the encoded JSON size separately.

This document does not add WhatsApp or Viber adapters, change today's defaults,
or imply parity for editing, deleting, or private visibility.

<!-- © 2026 aiaiaiai · aiaiaiai.org -->
