"""Integration test for the advanced typing_extensions project's indexing."""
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

    def test_dispatch_picks_handlers_from_the_handlers_module(self):
        check_index(PROJECT, "find_references", {"symbol": "PlacedHandler"},
                    "events/dispatch.py,29,16,python,pick_handler,calls,PlacedHandler,1,resolved,declared,1,events/handlers.py:21",
                    "events/dispatch.py", "events/handlers.py")

    def test_annotations_and_decorators_link_to_project_types(self):
        # TypedDict and Protocol names used in annotations are references.
        self.assertIn("events/dispatch.py,23,39,python,is_placed,references,OrderPlaced,1,resolved,declared,1,events/types.py:6",
                      self.call("find_references", {"symbol": "OrderPlaced"}))
        self.assertIn("events/dispatch.py,27,35,python,pick_handler,references,Handler,1,resolved,declared,1,events/handlers.py:8",
                      self.call("find_references", {"symbol": "Handler"}))
        self.assertIn("events/dispatch.py,35,1,python,dispatch,references,logged,1,resolved,declared,1,L13",
                      self.call("find_references", {"symbol": "logged"}))
        # `@override` sits on a method that overrides its project base.
        self.assertIn("events/handlers.py,23,9,python,describe,overrides,describe,1,resolved,declared,1,L13 in BaseHandler",
                      self.call("find_references", {"symbol": "describe"}))

    def test_a_protocol_call_keeps_every_implementation(self):
        # `handler.handle(...)` on a `Handler` keeps the protocol and both handlers.
        self.assertIn('events/dispatch.py,39,20,python,dispatch,calls,handle,1,ambiguous,receiver,3,"events/handlers.py:9 in Handler, events/handlers.py:26 in PlacedHandler, events/handlers.py:31 in ShippedHandler"',
                      self.call("find_calls", {"function": "dispatch"}))

    def test_typing_extensions_names_stay_unresolved(self):
        # Negative cases: `assert_never`, `ParamSpec` and the special-form bases are library names.
        self.assertIn("events/dispatch.py,32,5,python,pick_handler,calls,assert_never,1,unresolved,,0,",
                      self.call("find_calls", {"function": "pick_handler"}))
        self.assertIn("1,events/types.py,12,python,OrderShipped,extends,TypedDict,unresolved,",
                      self.call("type_hierarchy", {"symbol": "OrderShipped"}))
        self.assertIn("1,events/handlers.py,8,python,Handler,extends,Protocol,unresolved,",
                      self.call("type_hierarchy", {"symbol": "Handler"}))
        self.assertIn("1,events/handlers.py,36,python,LegacyHandler,extends,PlacedHandler,resolved,L21",
                      self.call("type_hierarchy", {"symbol": "LegacyHandler"}))

    def test_self_returns_are_not_followed(self):
        # Limitation: `renamed()` returns `Self`, but the chained `describe()`
        # keeps both project candidates instead of the subclass's override.
        self.assertIn('main.py,7,45,python,main,calls,describe,1,ambiguous,receiver,2,"events/handlers.py:13 in BaseHandler, events/handlers.py:23 in PlacedHandler"',
                      self.call("find_references", {"symbol": "describe"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "events"}))


if __name__ == "__main__":
    unittest.main()
