"""Integration test for the advanced Django project's indexing."""
import sys
from pathlib import Path
import unittest

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT.parent))
from indexing_test_helper import check_index, index_project  # noqa: E402

# Wired by Django through a convention, a dotted string, a decorator on an
# attribute or a call on the class: none of them is a recorded reference.
CONVENTION_WIRED = [
    "class,ProductAdmin,catalog/admin.py,",               # @admin.register(Product)
    "class,CatalogConfig,catalog/apps.py,",               # INSTALLED_APPS string
    "class,Command,catalog/management/commands/seed_products.py,",  # manage.py seed_products
    "class,RequestTimingMiddleware,catalog/middleware.py,",  # MIDDLEWARE string
    "class,ProductQuerySet,catalog/models.py,",           # ProductQuerySet.as_manager()
    "function,record_price,catalog/signals.py,",          # @receiver(post_save, ...)
    "function,eur,catalog/templatetags/catalog_extras.py,",  # @register.filter, {{ x|eur }}
    "class,ProductListView,catalog/views.py,",            # views.ProductListView.as_view()
    "class,ProductDetailView,catalog/views.py,",
    "class,ProductCreateView,catalog/views.py,",
]


class IndexingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.call = staticmethod(index_project(PROJECT))

    def test_model_property_calls_the_pricing_module(self):
        check_index(PROJECT, "find_references", {"symbol": "with_vat"},
                    "catalog/models.py,41,16,python,gross_cents,calls,with_vat,1,resolved,declared,1,catalog/pricing.py:7",
                    "catalog/models.py", "catalog/pricing.py")

    def test_queryset_methods_link_through_the_manager(self):
        self.assertIn("catalog/views.py,13,36,python,get_queryset,calls,published,1,resolved,name,1,catalog/models.py:9 in ProductQuerySet",
                      self.call("find_references", {"symbol": "published"}))
        self.assertIn("catalog/views.py,16,33,python,get_queryset,calls,cheaper_than,1,ambiguous,receiver,1,catalog/models.py:12 in ProductQuerySet",
                      self.call("find_references", {"symbol": "cheaper_than"}))
        # The template filter's body still resolves its import.
        self.assertIn("catalog/templatetags/catalog_extras.py,10,12,python,eur,calls,format_eur,1,resolved,declared,1,catalog/pricing.py:12",
                      self.call("find_references", {"symbol": "format_eur"}))
        # `ready()` imports the signals module for its side effect.
        self.assertIn("catalog/apps.py,9,23,python,ready,imports,signals,1,resolved,name,1,catalog/signals.py:1",
                      self.call("find_references", {"symbol": "signals"}))

    def test_convention_wiring_leaves_false_dead_code(self):
        dead = self.call("find_dead_code", {"path": "catalog"})
        for row in CONVENTION_WIRED:
            self.assertIn(row, dead)
        self.assertIn("detected: 12", dead)  # the ten above plus two inner `Meta` classes
        self.assertNotIn("declared_entry_points", dead)
        for name in ("ProductListView", "RequestTimingMiddleware", "CatalogConfig", "record_price", "eur"):
            self.assertIn("No reference(s) found", self.call("find_references", {"symbol": name}))
        self.assertIn("catalog/urls.py,8,36,python,urls,calls,as_view,1,unresolved,",
                      self.call("find_references", {"symbol": "as_view"}))

    def test_include_string_adds_no_edge(self):
        root = self.call("get_dependency_graph", {"module": "config/urls.py"})
        self.assertIn("edges[0]", root)
        app = self.call("get_dependency_graph", {"module": "catalog/urls.py"})
        self.assertIn("catalog/urls.py,catalog/views.py,1", app)

    def test_status(self):
        status = self.call("get_indexing_status", {})
        self.assertIn("python: 23 files", status)
        self.assertIn("html: 4 files", status)
        self.assertIn("Dependencies: 1 manifests, 1 declared", status)


if __name__ == "__main__":
    unittest.main()
