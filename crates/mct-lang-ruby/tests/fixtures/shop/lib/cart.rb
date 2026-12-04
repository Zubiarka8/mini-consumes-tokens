require_relative 'logger'

module Shop
  class Cart
    def initialize(logger)
      @logger = logger
      @items = []
    end

    def add(item)
      @items.push(item)
      @logger.log("added #{item}")
    end

    def remove(item)
      @items.delete(item)
      @logger.log("removed #{item}")
    end
  end
end
