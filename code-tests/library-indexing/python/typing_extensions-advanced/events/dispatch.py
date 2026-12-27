import functools
from typing import Callable, TypeVar

from typing_extensions import ParamSpec, TypeIs, assert_never

from events.handlers import Handler, PlacedHandler, ShippedHandler
from events.types import Event, OrderPlaced

P = ParamSpec("P")
R = TypeVar("R")


def logged(fn: Callable[P, R]) -> Callable[P, R]:
    @functools.wraps(fn)
    def wrapper(*args: P.args, **kwargs: P.kwargs) -> R:
        result = fn(*args, **kwargs)
        print(f"{fn.__name__} -> {result}")
        return result

    return wrapper


def is_placed(event: Event) -> TypeIs[OrderPlaced]:
    return event["kind"] == "placed"


def pick_handler(event: Event) -> Handler:
    if is_placed(event):
        return PlacedHandler()
    if event["kind"] == "shipped":
        return ShippedHandler()
    assert_never(event)


@logged
def dispatch(event: Event) -> str:
    handler = pick_handler(event)
    assert isinstance(handler, Handler)
    return handler.handle(event)
