class Logger {
  final String prefix;

  Logger(this.prefix);

  void log(String message) {
    print('$prefix $message');
  }

  void warn(String message) {
    log('warning: $message');
  }
}
