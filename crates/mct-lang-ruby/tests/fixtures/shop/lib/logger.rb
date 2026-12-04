module Shop
  class Logger
    def log(message)
      puts("[shop] #{message}")
    end

    def warn(message)
      log("warning: #{message}")
    end
  end
end
