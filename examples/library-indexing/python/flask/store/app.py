from flask import Flask, session

from shop import cli
from shop.config import Config
from shop.db import close_db
from shop.errors import register_error_handlers
from shop.services import format_money
from shop.views import BLUEPRINTS
from shop.views.api import register_api
from shop.web import active_cart, check_csrf, csrf_token, current_user


def create_app(config=None):
    app = Flask(__name__, template_folder="shop/templates", static_folder="shop/static")
    app.config.from_object(Config)
    if config is None:
        app.config.from_prefixed_env()  # FLASK_SECRET_KEY and friends override Config
    else:
        app.config.update(config)
    app.teardown_appcontext(close_db)
    app.before_request(check_csrf)
    for blueprint in BLUEPRINTS:
        app.register_blueprint(blueprint)
    register_api(app)
    cli.register(app)

    @app.context_processor
    def inject():
        return {
            "user": current_user(),
            "cart_count": active_cart().count(),
            "csrf_token": csrf_token,
            "status": session.pop("status", None),
            "money": format_money,
        }

    register_error_handlers(app)
    return app
