import 'animal.dart';
import 'walkable.dart';

class Dog extends Animal with Walkable {
  final String breed;

  Dog(String name, this.breed) : super(name);

  @override
  String speak() {
    super.speak();
    return bark(2);
  }

  String bark(int times) {
    return 'woof ' * times;
  }
}

class Puppy extends Dog {
  Puppy(String name) : super(name, 'mixed');

  @override
  String speak() {
    return bark(1);
  }
}
