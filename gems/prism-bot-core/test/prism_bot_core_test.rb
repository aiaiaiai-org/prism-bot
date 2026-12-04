# frozen_string_literal: true

# © 2026 aiaiaiai · aiaiaiai.org

require "test_helper"

class PrismBotCoreTest < Minitest::Test
  def test_a_flow_returns_value_objects
    step = PrismBotCore.start(PrismBotCore::Slot.new, PrismBotCore::Request.open("a"))
    assert_equal PrismBotCore::Action.new(type: :send), step.action
    assert_equal :open, step.request.trigger

    step = PrismBotCore.advance(step, PrismBotCore::Outcome.new(type: :sent, message_id: 10))
    assert_equal PrismBotCore::Action.new(type: :pin, message_id: 10), step.action
    assert_equal 10, step.slot.candidate
  end

  def test_a_stored_slot_round_trips
    slot = PrismBotCore::Slot.new(current: 10, fingerprint: "a")

    assert_equal slot, PrismBotCore::Slot.new(**slot.to_h)
    assert_equal({current: 10, candidate: nil, retired: nil, fingerprint: "a", send_unknown: false}, slot.to_h)
  end

  def test_an_outcome_must_answer_the_action
    step = PrismBotCore.start(PrismBotCore::Slot.new, PrismBotCore::Request.open("a"))

    error = assert_raises(ArgumentError) { PrismBotCore.advance(step, PrismBotCore::Outcome.new(type: :pinned)) }
    assert_match(/does not answer/, error.message)
  end

  def test_unknown_names_are_rejected
    assert_raises(ArgumentError) do
      PrismBotCore.start(PrismBotCore::Slot.new, PrismBotCore::Request.new(trigger: :reopen, fingerprint: "a"))
    end

    step = PrismBotCore.start(PrismBotCore::Slot.new, PrismBotCore::Request.open("a"))
    assert_raises(ArgumentError) { PrismBotCore.advance(step, PrismBotCore::Outcome.new(type: :sent)) }
  end

  def test_wrong_types_are_rejected
    assert_raises(TypeError) do
      PrismBotCore.start(PrismBotCore::Slot.new(current: "10"), PrismBotCore::Request.open("a"))
    end
  end
end
