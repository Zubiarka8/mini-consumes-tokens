import 'lib/cart.dart';
import 'lib/logger.dart';

Cart checkout(List<String> items) {
  final cart = Cart(Logger('[shop]'));
  for (final item in items) {
    cart.add(item);
  }
  return cart;
}
