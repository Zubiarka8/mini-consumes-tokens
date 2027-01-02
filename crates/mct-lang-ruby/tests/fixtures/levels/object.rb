class Holder
  def self.make; end
  class << Object.new
    def of_object; make; end
  end
  def NAMED.of_named; make; end
  class << self
    def of_holder; make; end
  end
end
