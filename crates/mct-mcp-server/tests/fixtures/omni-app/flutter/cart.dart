import 'package:flutter/widgets.dart';

class Cart extends ChangeNotifier {
  final List<int> items = [];

  void add(int price) {
    items.add(price);
    notifyListeners();
  }

  int total() => items.fold(0, (a, b) => a + b);
}

Cart emptyCart() => Cart();
