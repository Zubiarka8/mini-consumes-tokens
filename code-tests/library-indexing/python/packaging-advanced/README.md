# packaging advanced indexing example

A lock-file checker built with packaging 24.2, next to the basic
[`packaging`](../packaging) example:

- `lockcheck/requirements.py` parses `Requirement` strings, skips
  `InvalidRequirement`, evaluates environment markers against
  `default_environment()` and keys names with `canonicalize_name`.
- `lockcheck/pins.py` parses `Version` pins, skips `InvalidVersion`, and reads
  pins from wheel file names with `parse_wheel_filename`.
- `lockcheck/check.py` tests versions against specifiers, including the
  pre-release rule, and filters versions with `SpecifierSet.filter`.
- `lockcheck/report.py` holds the pure report formatting.

The code follows the packaging 24.2 docs for
[versions](https://packaging.pypa.io/en/24.2/version.html),
[specifiers](https://packaging.pypa.io/en/24.2/specifiers.html),
[requirements](https://packaging.pypa.io/en/24.2/requirements.html),
[markers](https://packaging.pypa.io/en/24.2/markers.html) and
[utilities](https://packaging.pypa.io/en/24.2/utils.html). The packaging
repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/packaging-advanced/tests
```

The report tests run without packaging installed.

## What the index shows

- `check` reaches `parse_requirements`, `parse_pins`, `pins_from_wheels`,
  `verdict`, `status_line` and `summary` across modules.
- Negative cases: `Requirement`, `marker.evaluate`, `default_environment`,
  `canonicalize_name`, `Version`, `parse_wheel_filename`, `SpecifierSet` and
  `InvalidVersion` are unresolved.
- Limitation: `from lockcheck.check import check` names both the module and
  its function, so the import row is `ambiguous` with two candidates. The
  call still resolves to the function.
