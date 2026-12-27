# typing_extensions advanced indexing example

An order-event dispatcher typed with typing_extensions 4.12, next to the
basic [`typing_extensions`](../typing_extensions) example:

- `events/types.py` declares `TypedDict`s with `Required`, `NotRequired`,
  `ReadOnly`, `Literal` and `total=False`, and a `TypeAlias` union.
- `events/handlers.py` declares a `@runtime_checkable` `Protocol`, a method
  returning `Self`, an `@override`, and a `@deprecated` class.
- `events/dispatch.py` narrows with a `TypeIs` function, ends with
  `assert_never`, and wraps a function with a `ParamSpec` decorator.
- `events/text.py` holds the plain formatting.

The code follows the [typing_extensions documentation](https://typing-extensions.readthedocs.io/en/latest/)
for 4.12 (`TypedDict`, `ReadOnly`, `Protocol`, `runtime_checkable`, `Self`,
`override`, `deprecated`, `TypeIs`, `assert_never`, `ParamSpec`,
`TypeAlias`). The typing_extensions repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/typing_extensions-advanced/tests
```

The text tests run without typing_extensions installed.

## What the index shows

- `TypedDict` and `Protocol` names used in annotations, and the `@logged`
  decorator, are resolved `references` rows. An `@override` method has an
  `overrides` row to its project base.
- `handler.handle(...)` on the protocol is `ambiguous,receiver` with the
  protocol method and both implementations.
- Negative cases: `assert_never` and `ParamSpec` are unresolved; `TypedDict`
  and `Protocol` are unresolved bases.
- Limitations: a `Self` return is not followed, so
  `LegacyHandler().renamed(...).describe()` keeps two candidates. Classes that
  match a `Protocol` structurally get no hierarchy row to it.
