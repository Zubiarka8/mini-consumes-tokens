import 'logger.dart';

class Cart {
  final Logger logger;
  final List<String> items = [];

  Cart(this.logger);

  void add(String item) {
    items.add(item);
    logger.log('added $item');
  }

  void remove(String item) {
    items.remove(item);
    logger.log('removed $item');
  }
}
