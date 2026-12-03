# © 2026 aiaiaiai · aiaiaiai.org

require_relative "../../test_helper"

class WebhookCommandCleanupTest < Minitest::Test
  include PrismBotTestSupport

  def test_cleans_only_the_incoming_command_after_help_and_context_replies
    %w[/help /context].each do |command|
      calls = []
      app = build_app(calls:)
      status, = app.call(webhook_environment(payload(command:)))
      assert_equal 200, status
      assert_equal [[:reply, 7], [:delete, 7, 94]], calls
    end
  end

  def test_keeps_command_when_the_reply_fails_or_has_not_been_delivered
    calls = []
    app = build_app(calls:, delivery_fails: true)
    assert_equal 200, app.call(webhook_environment(payload)).first
    assert_equal [[:reply, 7]], calls

    calls.clear
    app = build_app(calls:)
    assert_equal 200, app.call(webhook_environment(payload(command: "/pending"))).first
    assert_empty calls
  end

  def test_never_tries_to_delete_group_commands_or_ephemeral_input
    calls = []
    app = build_app(calls:)
    group = payload(chat_id: -1001, chat_type: "supergroup")
    group["message"]["message_thread_id"] = 42
    assert_equal 200, app.call(webhook_environment(group)).first
    assert_equal [[:reply, -1001]], calls

    calls.clear
    ephemeral = payload
    ephemeral["message"].merge!("message_id" => 0, "ephemeral_message_id" => 95)
    assert_equal 200, app.call(webhook_environment(ephemeral)).first
    assert_equal [[:reply, 7]], calls
  end

  def test_delete_failure_does_not_resend_the_result
    errors = [
      RuntimeError.new("unexpected cleanup failure"),
      PrismBot::MessageDeliveryError.new("bot.telegram.delete_failed", "Telegram rejected message removal")
    ]
    errors.each do |error|
      calls = []
      app = build_app(calls:, cleanup_error: error)
      assert_equal 200, app.call(webhook_environment(payload)).first
      assert_equal [[:reply, 7], [:delete, 7, 94]], calls
    end
  end

  private

  def payload(command: "/help", chat_id: 7, chat_type: "private")
    data = telegram_payload(text: command, chat_id: chat_id, user_id: 7)
    data["message"]["chat"]["type"] = chat_type
    data["message"]["message_id"] = 94
    data
  end

  def build_app(calls:, delivery_fails: false, cleanup_error: nil)
    sender = FakeMessageSender.new
    sender.define_singleton_method(:send_message) do |chat_id:, **|
      calls << [:reply, chat_id]
      raise PrismBot::MessageDeliveryError.new("failed", "test failure") if delivery_fails
    end
    sender.define_singleton_method(:delete_message) do |chat_id:, message_id:|
      calls << [:delete, chat_id, message_id]
      raise cleanup_error if cleanup_error
    end
    telegram = PrismBot::Channels::Telegram
    presenter = telegram::ResultPresenter.new
    router = telegram::CommandRouter.new(
      handlers: {
        "help" => telegram::Handlers::Help.new(message_sender: sender, presenter: presenter),
        "context" => telegram::Handlers::Context.new(message_sender: sender, presenter: presenter),
        "pending" => ->(update:, arguments:) { :queued }
      },
      fallback: ->(update:, arguments:) { }
    )
    lifecycle = telegram::MessageLifecycle.new(
      telegram: sender, delivery_error: PrismBot::MessageDeliveryError, logger: nil
    )
    webhook_app(router: router, sender: sender, message_lifecycle: lifecycle)
  end
end
