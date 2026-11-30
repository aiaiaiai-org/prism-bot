# © 2026 aiaiaiai · aiaiaiai.org
# SPDX-License-Identifier: Apache-2.0

module PrismBot
  module Interfaces
    module HTTP
      class OutboundDeliveryEndpoint
        JSON_HEADERS = {
          "cache-control" => "no-store",
          "content-type" => "application/json; charset=utf-8"
        }.freeze
        DELIVERY_HEADER = "HTTP_X_PRISM_BOT_DELIVERY_SECRET".freeze
        PRIVATE_MESSAGE_FIELDS = %w[chat_id idempotency_key message_thread_id text].freeze
        PRIVATE_DELIVERY_KEY = /\A[0-9a-f]{64}\z/
        MAX_PRIVATE_TEXT_CHARACTERS = 4_096
        MAX_PRIVATE_RECEIPTS = 10_000

        def initialize(secret:, message_sender:, max_body_bytes:, private_chat_only: false)
          @secret = secret
          @message_sender = message_sender
          @max_body_bytes = Integer(max_body_bytes)
          if @max_body_bytes <= 0
            raise ConfigurationError.new(
              "bot.delivery.max_body.invalid",
              "delivery body limit must be positive"
            )
          end
          @private_chat_only = private_chat_only
          @receipts = {}
          @receipt_lock = Mutex.new
        end

        def call(environment)
          return response(404, "status" => "error", "error" => {"code" => "bot.route.not_found"}) unless
            environment.fetch("REQUEST_METHOD") == "POST" && environment.fetch("PATH_INFO") == "/api/v1/delivery"

          unless @secret.valid?(environment[DELIVERY_HEADER])
            return response(401, "status" => "error", "error" => {"code" => "bot.delivery.secret.invalid"})
          end
          unless media_type(environment["CONTENT_TYPE"]) == "application/json"
            return response(415, "status" => "error", "error" => {"code" => "bot.content_type.invalid"})
          end

          source = environment.fetch("rack.input").read(@max_body_bytes + 1).to_s
          if source.bytesize > @max_body_bytes
            return response(413, "status" => "error", "error" => {"code" => "bot.payload.too_large"})
          end

          value = JSON.parse(source)
          raise TypeError unless value.is_a?(Hash)

          message = {
            chat_id: value.fetch("chat_id"),
            text: value.fetch("text"),
            idempotency_key: value.fetch("idempotency_key"),
            message_thread_id: value["message_thread_id"]
          }
          result = if @private_chat_only
            deliver_private(value, message)
          else
            @message_sender.deliver_message(**message)
          end

          response(
            200,
            "status" => "ok",
            "delivery" => {
              "provider_message_id" => result.provider_message_id,
              "idempotency_key" => result.idempotency_key
            }
          )
        rescue JSON::ParserError
          response(400, "status" => "error", "error" => {"code" => "bot.json.invalid"})
        rescue KeyError, ArgumentError, TypeError
          response(400, "status" => "error", "error" => {"code" => "bot.delivery.request.invalid"})
        rescue InputError => error
          # A payload this sender rejects is permanently invalid, not a transient failure.
          # Hub maps 400 to a terminal outbox failure and any 5xx to a retry, so letting
          # this escape as a 500 would put an unsendable message into an endless retry loop.
          response(400, "status" => "error", "error" => {"code" => error.code})
        rescue DeliveryRateLimited => error
          response(
            429,
            "status" => "error",
            "error" => {
              "code" => error.code,
              "retry_after_seconds" => error.retry_after_seconds
            }
          )
        rescue MessageDeliveryError => error
          response(502, "status" => "error", "error" => {"code" => error.code})
        end

        private

        def deliver_private(value, message)
          chat_id = message.fetch(:chat_id)
          text = message.fetch(:text)
          key = message.fetch(:idempotency_key)
          unless value.keys.sort == PRIVATE_MESSAGE_FIELDS &&
              chat_id.is_a?(Integer) && chat_id.positive? && message[:message_thread_id].nil? &&
              text.is_a?(String) && !text.strip.empty? && text.length <= MAX_PRIVATE_TEXT_CHARACTERS &&
              key.is_a?(String) && PRIVATE_DELIVERY_KEY.match?(key)
            raise InputError.new("bot.delivery.request.invalid", "private Telegram delivery is invalid")
          end

          fingerprint = Digest::SHA256.hexdigest(JSON.generate([chat_id, text]))
          @receipt_lock.synchronize do
            receipt = @receipts[key]
            if receipt
              unless receipt.first == fingerprint
                raise InputError.new("bot.delivery.idempotency_key.conflict", "delivery key already used for a different message")
              end
              return receipt.last
            end

            result = @message_sender.deliver_message(**message)
            unless result.is_a?(Domain::DeliveryResult) && result.idempotency_key == key
              raise MessageDeliveryError.new("bot.delivery.receipt.invalid", "sender returned an invalid delivery receipt")
            end

            @receipts.shift while @receipts.size >= MAX_PRIVATE_RECEIPTS
            @receipts[key] = [fingerprint, result]
            result
          end
        end

        def media_type(value)
          String(value).split(";", 2).first.to_s.strip.downcase
        end

        def response(status, value)
          # Rack 3 hands the headers hash to middleware that may add to it (Rack::ContentLength),
          # so every response gets its own mutable copy.
          [status, JSON_HEADERS.dup, [JSON.generate(value)]]
        end
      end
    end
  end
end
