module Tools
  def shared; end
  module_function :shared
  def private_step; end
  def self.run_shared; shared; end
  def self.run_step; private_step; end
end
