# Django indexing example

A small store with project configuration, admin, model, migration, search form,
service, view, templates, static assets and separate indexing and Django tests.
Django 5.1 requires a supported Python version; the tests below were run on 3.11.

```sh
python -m pip install -r requirements.txt
python manage.py test products
python -m unittest discover -s tests -p test_indexing.py
```

Run from this directory after building `mct-cli` at the repository root. The
indexing test checks representative calls and imports, not complete coverage.
The included secret is solely for this local fixture.
