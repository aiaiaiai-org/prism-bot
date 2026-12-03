# © 2026 aiaiaiai · aiaiaiai.org

module PrismBot
  module Channels
    module Telegram
      module Handlers
        class Help
          def initialize(message_sender:, presenter:)
            @message_sender = message_sender
            @presenter = presenter
          end

          def call(update:, arguments:)
            @message_sender.send_message(**update.reply_target, text: @presenter.help)
            CommandRouter::REPLY_DELIVERED
          end
        end
      end
    end
  end
end
