from flask import Flask, render_template, session

from store import cli
from store.config import Config
from store.db import close_db
from store.services import format_money
from store.views import BLUEPRINTS
from store.web import active_cart, check_csrf, csrf_token, current_user


def create_app(config=None):
    app = Flask(__name__, template_folder="store/templates", static_folder="store/static")
    app.config.from_object(Config)
    app.config.update(config or {})
    app.teardown_appcontext(close_db)
    app.before_request(check_csrf)
    for blueprint in BLUEPRINTS:
        app.register_blueprint(blueprint)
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

    for code in (400, 403, 404):
        app.register_error_handler(code, error_page)
    return app


def error_page(error):
    return render_template("error.html", error=error), error.code
