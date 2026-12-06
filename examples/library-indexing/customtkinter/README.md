# customtkinter indexing example

A small graphical application with an entry point, configuration, customtkinter-specific
interface, counter model and tests. The indexing test checks representative calls
and imports; the counter test runs without opening a graphical window.

```sh
python -m pip install -r requirements.txt
python -m unittest discover -s tests
```

Run from this directory after building `mct-cli` at the repository root. GUI
rendering and interaction require a graphical environment and are not tested here.
