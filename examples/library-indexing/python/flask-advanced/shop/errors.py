"""JSON errors under /api, HTML pages elsewhere."""
from flask import render_template, request
from werkzeug.exceptions import HTTPException


def handle_http_error(error):
    if request.path.startswith("/api/"):
        return {"error": error.name, "status": error.code}, error.code
    return render_template("error.html", error=error), error.code


def register_error_handlers(app):
    app.register_error_handler(HTTPException, handle_http_error)
