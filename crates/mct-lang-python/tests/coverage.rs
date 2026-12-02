//! Indexing coverage: `tests/coverage/core.py` holds one of each Python
//! construct, and `flask_app.py`, `fastapi_app.py` and `django_app.py` the
//! library patterns (HTTP routes, models, views, URL patterns);
//! `tests/coverage/expected.toon` lists what must (and must not) be indexed
//! from them. See `mct_corpus::coverage`.

use mct_lang_python::PythonParser;

#[test]
fn indexes_every_listed_construct() {
    mct_corpus::coverage::check(&PythonParser, env!("CARGO_MANIFEST_DIR"));
}
