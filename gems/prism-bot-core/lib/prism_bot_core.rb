# frozen_string_literal: true

# © 2026 aiaiaiai · aiaiaiai.org

require_relative "prism_bot_core/version"
require_relative "prism_bot_core/prism_bot_core"

# Ruby interface to the shared Prism Bot message lifecycle engine (the `prism-bot-core` crate).
#
# The engine decides; the bot acts. Start a flow with `PrismBotCore.start`, perform `step.action`
# through the bot's channel adapter, report the result with `PrismBotCore.advance`, and repeat
# until `step.action.final?`. Store `step.slot` after every step and serialize the steps of one
# slot. No rule is implemented in Ruby.
module PrismBotCore
  # Stored state of a main slot. `Slot.new(**stored_hash)` restores one from `#to_h`.
  Slot = Data.define(:current, :candidate, :retired, :fingerprint, :send_unknown) do
    def initialize(current: nil, candidate: nil, retired: nil, fingerprint: nil, send_unknown: false)
      super
    end

    def to_native = [current, candidate, retired, fingerprint, send_unknown]
  end

  # `trigger` is `:open` (a person opens the panel), `:refresh` (background update) or `:reset`
  # (a person asks for a visible replacement). `fingerprint` changes whenever the content does.
  Request = Data.define(:trigger, :fingerprint) do
    def self.open(fingerprint) = new(trigger: :open, fingerprint:)
    def self.refresh(fingerprint) = new(trigger: :refresh, fingerprint:)
    def self.reset(fingerprint) = new(trigger: :reset, fingerprint:)

    def to_native = [trigger.to_s, fingerprint]
  end

  # `type` is `:send`, `:edit`, `:pin`, `:remove` (with a `message_id`), `:done` or `:needs_reset`.
  Action = Data.define(:type, :message_id) do
    def initialize(type:, message_id: nil)
      super
    end

    def final? = type == :done || type == :needs_reset
    def to_native = [type.to_s, message_id]
  end

  # `type` is `:sent` (with the new `message_id`), `:send_failed`, `:send_unknown`, `:edited`,
  # `:edit_missing`, `:edit_failed`, `:pinned`, `:pin_failed`, `:pin_missing`, `:removed` or
  # `:remove_failed`.
  Outcome = Data.define(:type, :message_id) do
    def initialize(type:, message_id: nil)
      super
    end

    def to_native = [type.to_s, message_id]
  end

  Step = Data.define(:slot, :request, :action) do
    def self.from_native((slot, (trigger, fingerprint), (type, message_id)))
      new(
        slot: Slot.new(*slot),
        request: Request.new(trigger: trigger.to_sym, fingerprint:),
        action: Action.new(type: type.to_sym, message_id:)
      )
    end

    def to_native = [slot.to_native, request.to_native, action.to_native]
  end

  module_function

  def start(slot, request)
    Step.from_native(Native.start(slot.to_native, request.to_native))
  end

  # Raises ArgumentError when the outcome does not answer the step's action.
  def advance(step, outcome)
    Step.from_native(Native.advance(step.to_native, outcome.to_native))
  end
end
