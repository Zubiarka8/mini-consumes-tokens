require 'json'

module Billing
  class Ledger
    attr_reader :entries

    def initialize
      @entries = []
    end

    def post(amount)
      @entries << amount
      audit(amount)
    end

    def audit(amount)
      puts amount
    end
  end
end
