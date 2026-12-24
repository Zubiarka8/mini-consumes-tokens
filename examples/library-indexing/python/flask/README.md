# Flask indexing example

A Flask application factory with a blueprint, catalogue service and model,
list and detail routes, templates, static assets and separate indexing tests.

```sh
python -m pip install -r requirements.txt
python -m unittest discover -s tests
```

Run from this directory after building `mct-cli` at the repository root. Tests
exercise Flask's test client as well as an indexed call and import edge.
