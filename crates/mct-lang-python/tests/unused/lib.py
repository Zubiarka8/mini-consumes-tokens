from enum import Enum


class Shape:
    def area(self) -> float:
        return 0.0


class Square(Shape):
    def __init__(self, side: float) -> None:
        self.side = side

    def area(self) -> float:
        return self.side * self.side


class UnusedShape(Shape):
    pass


class Mode(Enum):
    ON = 1


def used_helper(value: int) -> int:
    return same_file_helper(value)


def same_file_helper(value: int) -> int:
    return value + 1


def unused_helper() -> None:
    pass


def decorated_unused(fn):
    return fn


callbacks = {"double": lambda x: x * 2}
