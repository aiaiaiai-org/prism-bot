# frozen_string_literal: true

# © 2026 aiaiaiai · aiaiaiai.org

require "test_helper"
require "json"

# Runs through Ruby the same cases the crate runs directly, so both give the same transitions.
class ConformanceTest < Minitest::Test
  CASES = JSON.parse(
    File.read(File.expand_path("../../../crates/prism-bot-core/conformance/main-slot.json", __dir__))
  ).fetch("cases")

  def test_cases_are_present
    refute_empty CASES
  end

  CASES.each do |kase|
    define_method("test_#{kase.fetch("name").tr(" ", "_")}") do
      slot = slot_from(kase.fetch("slot"))

      kase.fetch("flows").each do |flow|
        trigger, fingerprint = flow.fetch("request")
        step = PrismBotCore.start(slot, PrismBotCore::Request.new(trigger: trigger.to_sym, fingerprint:))
        actions = [code(step.action)]
        flow.fetch("outcomes").each do |outcome|
          type, message_id = parts(outcome)
          step = PrismBotCore.advance(step, PrismBotCore::Outcome.new(type:, message_id:))
          actions << code(step.action)
        end

        assert_equal flow.fetch("actions"), actions
        assert_predicate step.action, :final?
        slot = step.slot
      end

      assert_equal slot_from(kase.fetch("slot_after")), slot
    end
  end

  private

  def slot_from(hash)
    PrismBotCore::Slot.new(**hash.transform_keys(&:to_sym))
  end

  def parts(code)
    type, message_id = code.split(":")
    [type.to_sym, message_id && Integer(message_id)]
  end

  def code(action)
    [action.type, action.message_id].compact.join(":")
  end
end
