"""One of each Python construct the index should hold."""

import os
from dataclasses import dataclass
from enum import Enum
from typing import Final, Optional, override

# Globals: a variable, a `Final` constant and an annotated variable.
retries = 3
MAX_ITEMS: Final = 16
registry: dict[str, int] = {}


# Functions with and without parameters and return types.
def ping():
    print("ping")


def greet(name, times=1):
    for _ in range(times):
        print(f"hello {name}")


def now() -> float:
    return 0.0


def clamp(value: int, limit: int = 10) -> int:
    bounded = min(value, limit)
    return bounded


def collect(*items: str, **options: bool) -> list[str]:
    return list(items)


async def fetch_all(urls: list[str]) -> Optional[str]:
    return None


square = lambda x: x * x


# Classes, superclasses and methods.
class Animal:
    kingdom = "animalia"

    def __init__(self, name: str, legs: int = 4) -> None:
        self.name = name
        self.legs = legs

    def speak(self) -> str:
        return "..."

    def describe(self) -> str:
        sound = self.speak()
        return f"{self.name} says {sound}"

    @staticmethod
    def create(name: str) -> "Animal":
        return Animal(name)

    @property
    def label(self) -> str:
        return self.name.upper()


class Dog(Animal):
    @override
    def speak(self) -> str:
        return "woof"

    def fetch(self, item):
        def wag(times):
            return "wag" * times

        ping()
        return wag(2), item


# Language features: dataclasses, enums, decorators and nested classes.
@dataclass
class Point:
    x: int
    y: int = 0

    class Meta:
        ordering = "x"


class Color(Enum):
    RED = 1
    GREEN = 2


def main():
    dog = Dog("rex")
    print(dog.describe(), clamp(5), os.getcwd())
