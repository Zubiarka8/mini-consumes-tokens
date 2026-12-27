"""Integration test for the advanced Kivy project's indexing."""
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

    def test_the_app_builds_screens_from_the_screens_module(self):
        check_index(PROJECT, "find_references", {"symbol": "TimerScreen"},
                    "stopwatch/app.py,13,28,python,build,calls,TimerScreen,1,resolved,declared,1,stopwatch/screens.py:26",
                    "stopwatch/app.py", "stopwatch/screens.py")

    def test_bound_and_scheduled_methods_are_references(self):
        # `Clock.schedule_interval(self._tick, ...)` and `bind(elapsed=self._show)`
        # pass methods of the class as values.
        self.assertIn("stopwatch/engine.py,26,56,python,on_running,references,_tick,1,resolved,declared,1,L34 in Stopwatch",
                      self.call("find_references", {"symbol": "_tick"}))
        self.assertIn("stopwatch/screens.py,34,37,python,__init__,references,_show,1,resolved,declared,1,L36 in TimerScreen",
                      self.call("find_references", {"symbol": "_show"}))
        self.assertIn("stopwatch/screens.py,34,56,python,__init__,references,_record,1,resolved,declared,1,L39 in TimerScreen",
                      self.call("find_references", {"symbol": "_record"}))

    def test_handlers_reach_project_helpers(self):
        record = self.call("find_calls", {"function": "_record"})
        self.assertIn("stopwatch/screens.py,41,30,python,_record,calls,format_seconds,1,resolved,declared,1,stopwatch/laps.py:4", record)
        self.assertIn("stopwatch/screens.py,40,26,python,_record,calls,record,1,resolved,name,1,stopwatch/laps.py:17 in LapLog", record)
        self.assertIn("stopwatch/app.py,10,26,python,build,calls,Stopwatch,1,resolved,declared,1,stopwatch/engine.py:6",
                      self.call("find_calls", {"function": "build"}))

    def test_kivy_calls_stay_unresolved(self):
        # Negative cases: clock, event and widget methods belong to Kivy.
        self.assertIn("stopwatch/engine.py,26,33,python,on_running,calls,schedule_interval,1,unresolved,,0,",
                      self.call("find_calls", {"function": "on_running"}))
        self.assertIn("stopwatch/engine.py,21,14,python,lap,calls,dispatch,1,unresolved,,0,",
                      self.call("find_calls", {"function": "lap"}))
        self.assertIn("stopwatch/app.py,13,17,python,build,calls,add_widget,1,unresolved,,0,",
                      self.call("find_calls", {"function": "build"}))

    def test_hierarchy_stops_at_kivy_bases(self):
        self.assertIn("1,stopwatch/engine.py,6,python,Stopwatch,extends,EventDispatcher,unresolved,",
                      self.call("type_hierarchy", {"symbol": "Stopwatch"}))
        self.assertIn("1,stopwatch/screens.py,26,python,TimerScreen,extends,Screen,unresolved,",
                      self.call("type_hierarchy", {"symbol": "TimerScreen"}))

    def test_names_used_by_string_are_not_linked(self):
        # Limitations: `dispatch("on_lap")`, the `on_running` property handler and
        # `root.stopwatch.toggle()` in the KV string reach methods by name only.
        self.assertNotIn("stopwatch/engine.py,21,", self.call("find_references", {"symbol": "on_lap"}))
        self.assertNotIn("stopwatch/screens.py,", self.call("find_references", {"symbol": "toggle"}))

    def test_no_dead_code_and_entry_point_dependencies(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "stopwatch"}))
        graph = self.call("get_dependency_graph", {"module": "main.py"})
        self.assertIn("main.py,stopwatch/app.py,1", graph)
        self.assertIn("stopwatch/app.py,stopwatch/screens.py,2", graph)


if __name__ == "__main__":
    unittest.main()
