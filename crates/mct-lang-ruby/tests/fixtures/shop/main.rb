require_relative 'lib/cart'

def checkout(items)
  cart = Shop::Cart.new(Shop::Logger.new)
  items.each { |item| cart.add(item) }
  cart
end
