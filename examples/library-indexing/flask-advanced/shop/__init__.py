"""Application factory: configuration, database, blueprints and handlers."""
import os

from flask import Flask

from . import api, auth, catalog, db
from .errors import register_error_handlers


def create_app(test_config=None):
    app = Flask(__name__, instance_relative_config=True)
    app.config.from_mapping(
        SECRET_KEY="dev",
        DATABASE=os.path.join(app.instance_path, "shop.sqlite"),
    )
    if test_config is None:
        # FLASK_SECRET_KEY, FLASK_DATABASE, ... override the defaults.
        app.config.from_prefixed_env()
    else:
        app.config.update(test_config)
    os.makedirs(app.instance_path, exist_ok=True)

    db.init_app(app)
    app.register_blueprint(auth.bp)
    app.register_blueprint(catalog.bp)
    api.register_api(app)
    register_error_handlers(app)
    return app
