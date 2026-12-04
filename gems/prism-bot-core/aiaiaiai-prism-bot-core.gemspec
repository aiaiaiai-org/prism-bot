# frozen_string_literal: true

# © 2026 aiaiaiai · aiaiaiai.org

require_relative "lib/prism_bot_core/version"

Gem::Specification.new do |spec|
  spec.name = "aiaiaiai-prism-bot-core"
  spec.version = PrismBotCore::VERSION
  spec.authors = ["aiaiaiai"]
  spec.email = ["engineering@aiaiaiai.org"]
  spec.summary = "Ruby interface to the shared Prism Bot message lifecycle engine"
  spec.homepage = "https://github.com/aiaiaiai-org/prism-bot"
  spec.required_ruby_version = Gem::Requirement.new(">= 3.3", "< 4.1")
  # The extension builds against ../../crates/prism-bot-core, so install from a checkout of
  # the whole repository (a Bundler git source), not from a packaged gem.
  spec.files = Dir["lib/**/*.rb", "ext/**/*.{rb,rs,toml,lock}"]
  spec.require_paths = ["lib"]
  spec.extensions = ["ext/prism_bot_core/extconf.rb"]

  spec.add_dependency "rb_sys", "~> 0.9.130"
end
