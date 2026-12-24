"""Integration test for the advanced PySide6 project's indexing."""
import sys
from pathlib import Path
import unittest

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT.parent))
from indexing_test_helper import check_index, index_project  # noqa: E402


class IndexingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.call = staticmethod(index_project(PROJECT))

    def test_worker_loads_tasks_from_the_store(self):
        check_index(PROJECT, "find_references", {"symbol": "load_tasks"},
                    "tracker/worker.py,22,21,python,run,calls,load_tasks,1,resolved,declared,1,tracker/store.py:13",
                    "tracker/worker.py", "tracker/store.py")

    def test_slots_connected_through_self_are_references(self):
        # `returnPressed.connect(self.add_from_input)` and `triggered.connect(...)`.
        refs = self.call("find_references", {"symbol": "add_from_input"})
        self.assertIn("tracker/window.py,27,47,python,__init__,references,add_from_input,1,resolved,declared,1,L54 in MainWindow", refs)
        self.assertIn("tracker/window.py,35,36,python,__init__,references,add_from_input,1,resolved,declared,1,L54 in MainWindow", refs)
        self.assertIn(",start_loading,references,show_error,1,resolved,declared,1,L61 in MainWindow",
                      self.call("find_references", {"symbol": "show_error"}))
        # A Property getter passed by value is a reference too.
        self.assertIn(",TaskListModel,references,_get_count,1,resolved,declared,1,L40 in TaskListModel",
                      self.call("find_references", {"symbol": "_get_count"}))

    def test_slots_of_another_object_and_signals_record_nothing(self):
        # Negative cases: `connect(self.model.replace_all)` and
        # `connect(self.proxy.setFilterFixedString)` name another object's method.
        self.assertIn("No reference(s) found", self.call("find_references", {"symbol": "replace_all"}))
        self.assertIn("No reference(s) found", self.call("find_references", {"symbol": "setFilterFixedString"}))
        # `self.countChanged.emit()` and `signals.loaded.connect(...)` do not reference the Signal fields.
        for signal in ("countChanged", "loaded", "failed"):
            self.assertIn("No reference(s) found", self.call("find_references", {"symbol": signal}), signal)
        # Qt calls the model overrides; nothing in the project does.
        for override in ("rowCount", "roleNames"):
            self.assertIn("No reference(s) found", self.call("find_references", {"symbol": override}), override)

    def test_calls_on_attributes_link_by_name_or_receiver(self):
        self.assertIn(",add_from_input,calls,add_task,1,resolved,name,1,tracker/models.py:56 in TaskListModel",
                      self.call("find_references", {"symbol": "add_task"}))
        self.assertIn(",closeEvent,calls,save_tasks,1,resolved,declared,1,tracker/store.py:19",
                      self.call("find_references", {"symbol": "save_tasks"}))
        # `self.sourceModel().data(...)` in the proxy is linked to the list model by receiver, unproven.
        self.assertIn(",filterAcceptsRow,calls,data,1,ambiguous,receiver,1,L27 in TaskListModel",
                      self.call("find_references", {"symbol": "data"}))

    def test_qt_bases_and_name_collisions(self):
        for cls, base in (("TaskListModel", "QAbstractListModel"), ("OpenTaskFilter", "QSortFilterProxyModel"),
                          ("LoadTasksWorker", "QRunnable"), ("WorkerSignals", "QObject"), ("MainWindow", "QMainWindow")):
            self.assertIn(f",{cls},extends,{base},unresolved,", self.call("type_hierarchy", {"symbol": cls}))
        # `find_calls` by name merges the app's `run` with `QRunnable.run`.
        calls = self.call("find_calls", {"function": "run"})
        self.assertIn("tracker/app.py,9,11,python,run,calls,QApplication,1,unresolved,", calls)
        self.assertIn("tracker/worker.py,22,21,python,run,calls,load_tasks,", calls)

    def test_dead_code_and_graph(self):
        # Methods are not dead-code candidates, and every class is referenced.
        self.assertIn("detected: 0", self.call("find_dead_code", {"path": "tracker"}))
        graph = self.call("get_dependency_graph", {"module": "tracker/window.py"})
        for edge in ("tracker/window.py,tracker/models.py,1", "tracker/window.py,tracker/worker.py,1",
                     "tracker/worker.py,tracker/store.py,2"):
            self.assertIn(edge, graph)


if __name__ == "__main__":
    unittest.main()
