# © 2026 aiaiaiai · aiaiaiai.org
# SPDX-License-Identifier: Apache-2.0

require_relative "../../test_helper"

class OutboundDeliveryEndpointTest < Minitest::Test
  class MessageSender
    attr_reader :request

    def deliver_message(**request)
      @request = request
      PrismBot::Domain::DeliveryResult.new(
        provider_message_id: 12345,
        idempotency_key: request.fetch(:idempotency_key)
      )
    end
  end

  def setup
    @sender = MessageSender.new
    @app = PrismBot::Interfaces::HTTP::OutboundDeliveryEndpoint.new(
      secret: PrismBot::Interfaces::HTTP::SharedSecret.new("d" * 32),
      message_sender: @sender,
      max_body_bytes: 1024
    )
  end

  def test_delivers_authenticated_request
    response = request(
      "d" * 32,
      JSON.generate(
        "chat_id" => -100123,
        "text" => "Hello",
        "idempotency_key" => "delivery-1",
        "message_thread_id" => 42
      )
    )

    assert_equal 200, response.status
    assert_equal(
      {
        chat_id: -100123,
        text: "Hello",
        idempotency_key: "delivery-1",
        message_thread_id: 42
      },
      @sender.request
    )
    assert_equal 12345, JSON.parse(response.body).dig("delivery", "provider_message_id")
    assert_equal "delivery-1", JSON.parse(response.body).dig("delivery", "idempotency_key")
  end

  def test_responses_satisfy_rack_lint
    status, headers, body = Rack::Lint.new(@app).call(
      Rack::MockRequest.env_for("/api/v1/delivery", method: "POST", input: "{}")
    )
    body.close

    refute_equal 500, status
    refute_predicate headers, :frozen?
  end

  def test_rejects_invalid_secret_before_delivery
    response = request(
      "x" * 32,
      JSON.generate("chat_id" => -100123, "text" => "Hello", "idempotency_key" => "delivery-1")
    )

    assert_equal 401, response.status
    refute @sender.request
  end

  def test_rejects_invalid_json
    response = request("d" * 32, "{")

    assert_equal 400, response.status
    assert_equal "bot.json.invalid", JSON.parse(response.body).dig("error", "code")
  end

  def test_maps_rate_limit
    sender = Object.new
    sender.define_singleton_method(:deliver_message) do |**|
      raise PrismBot::DeliveryRateLimited.new(
        "bot.telegram.rate_limited",
        "rate limited",
        retry_after_seconds: 17
      )
    end
    app = PrismBot::Interfaces::HTTP::OutboundDeliveryEndpoint.new(
      secret: PrismBot::Interfaces::HTTP::SharedSecret.new("d" * 32),
      message_sender: sender,
      max_body_bytes: 1024
    )

    response = Rack::MockRequest.new(app).post(
      "/api/v1/delivery",
      "CONTENT_TYPE" => "application/json",
      "HTTP_X_PRISM_BOT_DELIVERY_SECRET" => "d" * 32,
      input: JSON.generate("chat_id" => -100123, "text" => "Hello", "idempotency_key" => "delivery-1")
    )

    assert_equal 429, response.status
    assert_equal 17, JSON.parse(response.body).dig("error", "retry_after_seconds")
  end

  def test_sender_input_rejection_is_terminal_rather_than_retryable
    app = PrismBot::Interfaces::HTTP::OutboundDeliveryEndpoint.new(
      secret: PrismBot::Interfaces::HTTP::SharedSecret.new("d" * 32),
      message_sender: PrismBot::Adapters::Telegram::BotApiClient.new(
        token: "test-token",
        transport: ->(**) { flunk("an oversized payload must never reach Telegram") }
      ),
      max_body_bytes: 262_144
    )

    response = Rack::MockRequest.new(app).post(
      "/api/v1/delivery",
      "CONTENT_TYPE" => "application/json",
      "HTTP_X_PRISM_BOT_DELIVERY_SECRET" => "d" * 32,
      input: JSON.generate(
        "chat_id" => -100123,
        "text" => "x" * (PrismBot::Adapters::Telegram::BotApiClient::MAX_MESSAGE_CHARACTERS + 1),
        "idempotency_key" => "delivery-1"
      )
    )

    assert_equal 400, response.status
    assert_equal "bot.telegram.delivery.invalid", JSON.parse(response.body).dig("error", "code")
  end

  def test_private_delivery_rejects_groups_topics_and_non_message_payloads
    app = private_endpoint(@sender)
    invalid_fields = [
      {"chat_id" => -100123},
      {"chat_id" => "@channel"},
      {"message_thread_id" => 42},
      {"text" => "  "},
      {"text" => "x" * 4_097},
      {"idempotency_key" => "delivery-1"},
      {"reply_markup" => {}}
    ]

    invalid_fields.each do |fields|
      assert_equal 400, private_request(app, fields).status, fields.keys.join(", ")
    end
    assert_equal 400, private_request(app, {}, body: "[]").status
    refute @sender.request
  end

  def test_private_delivery_replays_the_receipt_and_rejects_changes_to_the_message
    requests = []
    sender = Object.new
    sender.define_singleton_method(:deliver_message) do |**fields|
      requests << fields
      PrismBot::Domain::DeliveryResult.new(provider_message_id: 12345, idempotency_key: fields.fetch(:idempotency_key))
    end
    app = private_endpoint(sender)

    first = private_request(app)
    retry_response = private_request(app)
    conflict = private_request(app, {"chat_id" => 5678})

    assert_equal 200, first.status
    assert_equal first.body, retry_response.body
    assert_equal 400, conflict.status
    assert_equal "bot.delivery.idempotency_key.conflict", JSON.parse(conflict.body).dig("error", "code")
    assert_equal 1, requests.length
    assert_equal 1234, requests.first.fetch(:chat_id)
  end

  def test_private_delivery_retries_after_a_transient_sender_failure
    attempts = 0
    sender = Object.new
    sender.define_singleton_method(:deliver_message) do |**fields|
      attempts += 1
      if attempts == 1
        raise PrismBot::MessageDeliveryError.new("bot.telegram.unavailable", "Telegram is unavailable")
      end

      PrismBot::Domain::DeliveryResult.new(provider_message_id: 12345, idempotency_key: fields.fetch(:idempotency_key))
    end
    app = private_endpoint(sender)

    assert_equal 502, private_request(app).status
    assert_equal 200, private_request(app).status
    assert_equal 2, attempts
  end

  private

  def private_endpoint(sender)
    PrismBot::Interfaces::HTTP::OutboundDeliveryEndpoint.new(
      secret: PrismBot::Interfaces::HTTP::SharedSecret.new("d" * 32),
      message_sender: sender,
      max_body_bytes: 16_384,
      private_chat_only: true
    )
  end

  def private_request(app, fields = {}, body: nil)
    payload = {"chat_id" => 1234, "message_thread_id" => nil, "text" => "Hello", "idempotency_key" => "a" * 64}
    Rack::MockRequest.new(app).post(
      "/api/v1/delivery",
      "CONTENT_TYPE" => "application/json",
      "HTTP_X_PRISM_BOT_DELIVERY_SECRET" => "d" * 32,
      input: body || JSON.generate(payload.merge(fields))
    )
  end

  def request(secret, body)
    Rack::MockRequest.new(@app).post(
      "/api/v1/delivery",
      "CONTENT_TYPE" => "application/json",
      "HTTP_X_PRISM_BOT_DELIVERY_SECRET" => secret,
      input: body
    )
  end
end
