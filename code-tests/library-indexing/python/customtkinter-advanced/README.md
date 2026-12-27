# CustomTkinter advanced indexing example

A notes app built with CustomTkinter 5.2, next to the basic
[`customtkinter`](../customtkinter) example:

- `notes/app.py` subclasses `CTk`, lays widgets out with `grid` and
  `grid_columnconfigure`, watches a `StringVar` with `trace_add`, and wires
  `CTkOptionMenu`/`CTkSegmentedButton` `command` callbacks.
- `notes/widgets.py` subclasses `CTkScrollableFrame`, `CTkFrame` and
  `CTkToplevel`, creates buttons with `lambda` commands and binds a key event.
- `notes/store.py` keeps notes in a JSON file.

The code follows the [CustomTkinter documentation](https://customtkinter.tomschimansky.com/documentation/)
(`CTk`, `CTkFrame`, `CTkScrollableFrame`, `CTkToplevel`, `CTkEntry`,
`CTkTextbox`, `CTkOptionMenu`, `CTkSegmentedButton`, appearance mode and
themes). The CustomTkinter repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/customtkinter-advanced/tests
```

The store tests run without a display or CustomTkinter installed.

## What the index shows

- Widgets are built across modules (`NoteList`, `Editor`, `ConfirmDialog`),
  and handlers reach the store and the editor.
- Methods given as `command=`, `on_pick=`, `trace_add(...)` and `bind(...)`
  values are resolved `references` rows; a call inside a `lambda` command
  still links.
- Negative cases: widget constructors, `StringVar`, `trace_add`,
  `set_appearance_mode` and `mainloop` are unresolved. `command=ctk.set_appearance_mode`
  passes a library function and records no project row. `CTk`,
  `CTkScrollableFrame`, `CTkFrame` and `CTkToplevel` are unresolved bases.
- Limitation: a callback received as a parameter (`on_confirm()`) is
  unresolved.
