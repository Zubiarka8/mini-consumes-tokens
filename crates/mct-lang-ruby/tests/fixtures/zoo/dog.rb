require_relative 'animal'
require_relative 'walkable'

class Dog < Animal
  include Walkable

  def initialize(name, breed)
    super(name)
    @breed = breed
  end

  def speak
    super
    bark(2)
  end

  def bark(times)
    "woof " * times
  end
end

class Puppy < Dog
  def speak
    bark(1)
  end
end
