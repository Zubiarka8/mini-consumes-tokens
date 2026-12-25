from django.apps import AppConfig


class CatalogConfig(AppConfig):
    name = "catalog"

    def ready(self):
        # Importing the module connects its @receiver handlers.
        from . import signals  # noqa: F401
