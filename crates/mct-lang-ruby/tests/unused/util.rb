module Util
  def self.used_helper(x)
    same_file_helper(x) + 1
  end

  def self.same_file_helper(x)
    x * 2
  end
end

class Account
  def initialize(balance)
    @balance = balance
  end

  def deposit(amount)
    @balance += amount
  end
end

def global_unused
  0
end

class LegacyExporter
  def export(rows)
    rows.size
  end
end

def bare_helper
  1
end

def symbol_helper
  2
end

class Marker
end
