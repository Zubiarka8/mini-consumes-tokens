# Dear PyGui advanced indexing example

A live CPU-load monitor built with Dear PyGui 2.0, next to the basic
[`dearpygui`](../dearpygui) example:

- `monitor/ui.py` builds a window with nested context managers (`window`,
  `group`, `plot`, `plot_axis`), a theme, item callbacks with `user_data`
  and a key-press handler in a `handler_registry`.
- `monitor/callbacks.py` holds callbacks with the `(sender, app_data,
  user_data)` signature and refreshes items by tag with `set_value`.
- `monitor/app.py` sets up the context and viewport and runs a manual render
  loop with `is_dearpygui_running`/`render_dearpygui_frame`.
- `monitor/samples.py` holds the pure sample logic.

The code follows the [Dear PyGui documentation](https://dearpygui.readthedocs.io/en/latest/)
([item callbacks](https://dearpygui.readthedocs.io/en/latest/documentation/item-callbacks.html),
[item handlers and registries](https://dearpygui.readthedocs.io/en/latest/documentation/io-handlers-state.html),
[plots](https://dearpygui.readthedocs.io/en/latest/documentation/plots.html),
[themes](https://dearpygui.readthedocs.io/en/latest/documentation/themes.html)
and the [render loop](https://dearpygui.readthedocs.io/en/latest/documentation/render-loop.html)).
The Dear PyGui repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/dearpygui-advanced/tests
```

The sample tests run without Dear PyGui installed.

## What the index shows

- `run` reaches `build_window`, `SampleBuffer` and `refresh` across modules;
  `refresh` reaches `moving_average` and `over_threshold`.
- `callback=` values are resolved `references` rows, for a local function
  (`toggle_pause`) and for imported ones (`on_threshold`, `on_clear`).
- Negative cases: context managers, `add_*` item constructors, `set_value`
  and render-loop functions are unresolved.
- Limitations: `state["buffer"].push(...)` keeps its only candidate as
  `ambiguous,receiver`. Item tags (`"series"`, `"alert"`) are strings and
  link nothing.
