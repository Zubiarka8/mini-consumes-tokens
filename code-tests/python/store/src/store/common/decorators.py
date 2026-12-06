"""Function decorators and context managers."""

from __future__ import annotations

import functools
import time
import warnings
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from typing import Any, TypeVar

F = TypeVar("F", bound=Callable[..., Any])

CALL_LOG: list[str] = []


def logged(function: F) -> F:
    """Record every call of the wrapped function in :data:`CALL_LOG`."""

    @functools.wraps(function)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        CALL_LOG.append(function.__qualname__)
        return function(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


def retry(times: int = 3, *, exceptions: tuple[type[Exception], ...] = (Exception,)) -> Callable[[F], F]:
    """Retry the wrapped function a few times before giving up."""

    def decorator(function: F) -> F:
        @functools.wraps(function)
        def wrapper(*args: Any, **kwargs: Any) -> Any:
            last_error: Exception | None = None
            for _attempt in range(times):
                try:
                    return function(*args, **kwargs)
                except exceptions as error:
                    last_error = error
            assert last_error is not None
            raise last_error

        return wrapper  # type: ignore[return-value]

    return decorator


def deprecated(reason: str) -> Callable[[F], F]:
    def decorator(function: F) -> F:
        @functools.wraps(function)
        def wrapper(*args: Any, **kwargs: Any) -> Any:
            warnings.warn(f"{function.__name__} is deprecated: {reason}", DeprecationWarning, stacklevel=2)
            return function(*args, **kwargs)

        return wrapper  # type: ignore[return-value]

    return decorator


@contextmanager
def timed(label: str, sink: list[tuple[str, float]]) -> Iterator[None]:
    """Append ``(label, seconds)`` to ``sink`` when the block finishes."""
    started = time.perf_counter()
    try:
        yield
    finally:
        sink.append((label, time.perf_counter() - started))


@contextmanager
def suppress_store_errors(handler: Callable[[Exception], None]) -> Iterator[None]:
    from store.common.errors import StoreError

    try:
        yield
    except StoreError as error:
        handler(error)
