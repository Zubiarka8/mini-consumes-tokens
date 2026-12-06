"""Integration test for the advanced Flask project's indexing."""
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

    def test_factory_registers_error_handlers_from_its_module(self):
        check_index(PROJECT, "find_calls", {"function": "create_app"},
                    "shop/__init__.py,27,5,python,create_app,calls,register_error_handlers,1,resolved,declared,1,shop/errors.py:12",
                    "shop/__init__.py", "shop/errors.py")

    def test_module_attribute_calls_and_callbacks_resolve(self):
        calls = self.call("find_calls", {"function": "create_app"})
        self.assertIn(",create_app,calls,init_app,1,resolved,name,1,shop/db.py:40", calls)
        self.assertIn(",create_app,calls,register_api,1,resolved,name,1,shop/api.py:28", calls)
        self.assertIn(",create_app,calls,register_blueprint,1,unresolved,", calls)
        # Functions passed by value to Flask hooks are references to the local definition.
        self.assertIn("shop/db.py,41,29,python,init_app,references,close_db,1,resolved,declared,1,L27",
                      self.call("find_references", {"symbol": "close_db"}))
        self.assertIn(",init_app,references,init_db_command,1,resolved,declared,1,L34",
                      self.call("find_references", {"symbol": "init_db_command"}))
        self.assertIn(",register_error_handlers,references,handle_http_error,1,resolved,declared,1,L6",
                      self.call("find_references", {"symbol": "handle_http_error"}))

    def test_decorators_and_receivers(self):
        # A bare decorator is a reference; `@bp.before_app_request` is not.
        self.assertIn("shop/catalog.py,26,1,python,create,references,login_required,1,resolved,declared,1,shop/auth.py:13",
                      self.call("find_references", {"symbol": "login_required"}))
        self.assertIn("No reference(s) found", self.call("find_references", {"symbol": "load_logged_in_user"}))
        # A repository method called on a fresh instance links by receiver.
        self.assertIn("shop/api.py,25,44,python,post,calls,insert,1,ambiguous,receiver,1,shop/repository.py:21 in ProductRepository",
                      self.call("find_references", {"symbol": "insert"}))
        # `ProductApi.as_view(...)` records no reference to the class.
        self.assertIn("No reference(s) found", self.call("find_references", {"symbol": "ProductApi"}))
        self.assertIn(",register_api,calls,as_view,1,unresolved,", self.call("find_references", {"symbol": "as_view"}))
        self.assertIn("1,shop/api.py,9,python,ProductApi,extends,MethodView,unresolved,",
                      self.call("type_hierarchy", {"symbol": "ProductApi"}))

    def test_dead_code_and_routes(self):
        dead = self.call("find_dead_code", {"path": "shop"})
        self.assertIn("class,ProductApi,shop/api.py,9,", dead)
        self.assertIn("function,load_logged_in_user,shop/auth.py,24,", dead)
        self.assertIn("detected: 2", dead)
        # Blueprint routes are entry points; the blueprint's url_prefix is not applied.
        self.assertIn("login,shop/auth.py,30,possible entry point: http POST /login", dead)
        self.assertIn("detail,shop/catalog.py,18,possible entry point: http GET /products/{}", dead)
        self.assertNotIn("/auth/login", dead)
        # MethodView verbs are not entry points.
        self.assertNotIn("shop/api.py", dead.split("declared_entry_points")[1])

    def test_status(self):
        status = self.call("get_indexing_status", {})
        self.assertIn("html: 6 files", status)
        self.assertIn("Dependencies: 1 manifests, 1 declared", status)


if __name__ == "__main__":
    unittest.main()
