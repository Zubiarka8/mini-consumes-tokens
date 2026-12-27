# Advanced PySide6 indexing example

A Qt for Python task tracker: a `QAbstractListModel` with a `Property`, a
`QSortFilterProxyModel` filter, a `QRunnable` loader that reports through a
`WorkerSignals` object on `QThreadPool`, a main window with `QAction`s and
`QSettings`, and Qt-free persistence in `tracker/store.py`.

```sh
python -m pip install -r requirements.txt
python -m unittest discover -s tests
```

`tests/test_store.py` needs no Qt and no display. `tests/test_indexing.py` needs
`mct-cli` (built at the repository root, or set `MCT_CLI`). It pins these
findings:

- Slots connected through `self` (`returnPressed.connect(self.add_from_input)`,
  `triggered.connect(...)`) and the `Property` getter are `references`.
- Another object's method as a slot (`connect(self.model.replace_all)`) records
  nothing. Neither do signal fields (`countChanged.emit()`) or the virtual
  overrides that Qt calls (`rowCount`, `roleNames`).
- `self.sourceModel().data(...)` links to `TaskListModel.data` by receiver,
  ambiguous.
- `find_calls` for `run` merges the application `run` with `QRunnable.run`.
