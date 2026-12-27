"""Integration test for the advanced CustomTkinter project's indexing."""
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

    def test_the_window_builds_widgets_from_the_widgets_module(self):
        check_index(PROJECT, "find_references", {"symbol": "Editor"},
                    "notes/app.py,23,23,python,__init__,calls,Editor,1,resolved,declared,1,notes/widgets.py:25",
                    "notes/app.py", "notes/widgets.py")

    def test_callbacks_given_as_values_are_references(self):
        # `command=`, `on_pick=`, `trace_add(...)` and `bind(...)` take methods as values.
        self.assertIn("notes/app.py,26,86,python,__init__,references,_on_tool,1,resolved,declared,1,L33 in NotesApp",
                      self.call("find_references", {"symbol": "_on_tool"}))
        self.assertIn("notes/app.py,21,49,python,__init__,references,open_note,1,resolved,declared,1,L30 in NotesApp",
                      self.call("find_references", {"symbol": "open_note"}))
        self.assertIn("notes/app.py,17,44,python,__init__,references,_refresh,1,resolved,declared,1,L45 in NotesApp",
                      self.call("find_references", {"symbol": "_refresh"}))
        self.assertIn("notes/widgets.py,36,45,python,__init__,references,_update_status,1,resolved,declared,1,L48 in Editor",
                      self.call("find_references", {"symbol": "_update_status"}))

    def test_handlers_and_lambdas_reach_the_store_and_widgets(self):
        tool = self.call("find_calls", {"function": "_on_tool"})
        self.assertIn("notes/app.py,34,35,python,_on_tool,calls,content,1,resolved,name,1,notes/widgets.py:45 in Editor", tool)
        self.assertIn("notes/app.py,36,24,python,_on_tool,calls,save,1,resolved,name,1,notes/store.py:18 in NoteStore", tool)
        self.assertIn("notes/app.py,39,13,python,_on_tool,calls,ConfirmDialog,1,resolved,declared,1,notes/widgets.py:52", tool)
        # A call inside a `lambda` given as a callback still links.
        self.assertIn("notes/app.py,39,66,python,_on_tool,calls,_delete,1,resolved,name,1,L41 in NotesApp", tool)
        self.assertIn("notes/widgets.py,49,39,python,_update_status,calls,word_count,1,resolved,declared,1,notes/store.py:6",
                      self.call("find_calls", {"function": "_update_status"}))

    def test_customtkinter_calls_stay_unresolved(self):
        # Negative cases: widget constructors, variables and theme functions are library code.
        run = self.call("find_calls", {"function": "run"})
        self.assertIn("notes/app.py,50,9,python,run,calls,set_appearance_mode,1,unresolved,,0,", run)
        self.assertIn("notes/app.py,52,31,python,run,calls,mainloop,1,unresolved,,0,", run)
        self.assertIn("notes/app.py,17,20,python,__init__,calls,trace_add,1,unresolved,,0,",
                      self.call("find_calls", {"function": "__init__"}))
        # `command=ctk.set_appearance_mode` passes a library function: no project row.
        self.assertNotIn("notes/app.py,19,", self.call("find_references", {"symbol": "set_appearance_mode"}))

    def test_hierarchy_stops_at_customtkinter_bases(self):
        self.assertIn("1,notes/widgets.py,6,python,NoteList,extends,CTkScrollableFrame,unresolved,",
                      self.call("type_hierarchy", {"symbol": "NoteList"}))
        self.assertIn("1,notes/widgets.py,52,python,ConfirmDialog,extends,CTkToplevel,unresolved,",
                      self.call("type_hierarchy", {"symbol": "ConfirmDialog"}))
        self.assertIn("1,notes/app.py,7,python,NotesApp,extends,CTk,unresolved,",
                      self.call("type_hierarchy", {"symbol": "NotesApp"}))

    def test_injected_callbacks_stay_unresolved(self):
        # Limitation: a callback received as a parameter has no declaration to link.
        self.assertIn("notes/widgets.py,61,9,python,_confirm,calls,on_confirm,1,unresolved,,0,",
                      self.call("find_calls", {"function": "_confirm"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "notes"}))


if __name__ == "__main__":
    unittest.main()
