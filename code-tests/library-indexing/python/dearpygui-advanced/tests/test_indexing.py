"""Integration test for the advanced Dear PyGui project's indexing."""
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

    def test_the_render_loop_refreshes_through_the_callbacks_module(self):
        check_index(PROJECT, "find_references", {"symbol": "refresh"},
                    "monitor/app.py,22,13,python,run,calls,refresh,1,resolved,declared,1,monitor/callbacks.py:16",
                    "monitor/app.py", "monitor/callbacks.py")

    def test_item_callbacks_are_references(self):
        # `callback=` takes local and imported functions as values.
        pause = self.call("find_references", {"symbol": "toggle_pause"})
        self.assertIn("monitor/ui.py,23,55,python,build_window,references,toggle_pause,1,resolved,declared,1,L6", pause)
        self.assertIn("monitor/ui.py,30,64,python,build_window,references,toggle_pause,1,resolved,declared,1,L6", pause)
        self.assertIn("monitor/ui.py,20,39,python,build_window,references,on_threshold,1,resolved,declared,1,monitor/callbacks.py:7",
                      self.call("find_references", {"symbol": "on_threshold"}))
        self.assertIn("monitor/ui.py,22,52,python,build_window,references,on_clear,1,resolved,declared,1,monitor/callbacks.py:11",
                      self.call("find_references", {"symbol": "on_clear"}))

    def test_helpers_resolve_across_modules(self):
        refresh = self.call("find_calls", {"function": "refresh"})
        self.assertIn("monitor/callbacks.py,19,15,python,refresh,calls,moving_average,1,resolved,declared,1,monitor/samples.py:16", refresh)
        self.assertIn("monitor/callbacks.py,21,47,python,refresh,calls,over_threshold,1,resolved,declared,1,monitor/samples.py:23", refresh)
        run = self.call("find_calls", {"function": "run"})
        self.assertIn("monitor/app.py,13,5,python,run,calls,build_window,1,resolved,declared,1,monitor/ui.py:16", run)
        self.assertIn("monitor/app.py,11,24,python,run,calls,SampleBuffer,1,resolved,declared,1,monitor/samples.py:5", run)

    def test_dearpygui_calls_stay_unresolved(self):
        # Negative cases: context managers, item constructors and the loop are Dear PyGui's.
        window = self.call("find_calls", {"function": "build_window"})
        self.assertIn("monitor/ui.py,18,14,python,build_window,calls,window,1,unresolved,,0,", window)
        self.assertIn("monitor/ui.py,28,21,python,build_window,calls,add_line_series,1,unresolved,,0,", window)
        self.assertIn("monitor/ui.py,29,14,python,build_window,calls,handler_registry,1,unresolved,,0,", window)
        run = self.call("find_calls", {"function": "run"})
        self.assertIn("monitor/app.py,19,15,python,run,calls,is_dearpygui_running,1,unresolved,,0,", run)
        self.assertIn("monitor/app.py,23,13,python,run,calls,render_dearpygui_frame,1,unresolved,,0,", run)

    def test_values_in_a_state_dict_keep_receiver_evidence(self):
        # Limitation: `state["buffer"].push(...)` has no static type, so the
        # only project candidate is kept as `ambiguous,receiver`.
        self.assertIn("monitor/app.py,21,29,python,run,calls,push,1,ambiguous,receiver,1,monitor/samples.py:9 in SampleBuffer",
                      self.call("find_calls", {"function": "run"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "monitor"}))
        self.assertIn("circular dependencies: none", self.call("get_dependency_graph", {"module": "main.py"}))


if __name__ == "__main__":
    unittest.main()
