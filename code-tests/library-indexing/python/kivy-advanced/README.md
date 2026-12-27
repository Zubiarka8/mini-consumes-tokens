# Kivy advanced indexing example

A two-screen stopwatch built with Kivy 2.3, next to the basic [`kivy`](../kivy)
example:

- `stopwatch/engine.py` is an `EventDispatcher` with Kivy properties, a custom
  event registered with `register_event_type` and fired with `dispatch`, an
  `on_<property>` handler and a `Clock.schedule_interval` callback.
- `stopwatch/screens.py` loads KV rules with `Builder.load_string`, declares
  `Screen` subclasses with properties and binds the stopwatch's property and
  event to its methods.
- `stopwatch/app.py` builds a `ScreenManager` in `App.build`.
- `stopwatch/laps.py` holds the pure lap logic.

The code follows the Kivy 2.3 docs for
[events and properties](https://kivy.org/doc/stable/guide/events.html),
[the KV language](https://kivy.org/doc/stable/guide/lang.html),
[`Clock`](https://kivy.org/doc/stable/api-kivy.clock.html) and
[`ScreenManager`](https://kivy.org/doc/stable/api-kivy.uix.screenmanager.html).
The Kivy repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/kivy-advanced/tests
```

The lap tests run without installing Kivy.

## What the index shows

- `build` creates `Stopwatch`, `TimerScreen` and `HistoryScreen` across
  modules (resolved). Handlers reach `format_seconds` and `LapLog.record`.
- Methods passed as values, `Clock.schedule_interval(self._tick, ...)` and
  `bind(elapsed=self._show, on_lap=self._record)`, are resolved `references`
  rows.
- Negative cases: `schedule_interval`, `dispatch`, `bind`, `add_widget` and
  `register_event_type` are unresolved; `EventDispatcher`, `Screen` and `App`
  stop the hierarchy as unresolved bases.
- Limitations: names reached by string are not linked: `dispatch("on_lap")`
  to `on_lap`, the `on_running` property handler, and calls in the KV string
  such as `root.stopwatch.toggle()`.
