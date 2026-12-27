"""Business-rule exceptions and the HTTP error handlers."""

from flask import render_template, request
from werkzeug.exceptions import HTTPException


class StoreError(Exception):
    """A rule was broken. `field` names the form field at fault; `status` is the HTTP answer."""

    status = 422

    def __init__(self, message: str, field: str = "", status: int | None = None) -> None:
        super().__init__(message)
        self.message = message
        self.field = field
        self.status = status or type(self).status


class OutOfStock(StoreError):
    status = 409


class CouponRejected(StoreError):
    def __init__(self, message: str) -> None:
        super().__init__(message, field="coupon")


class PaymentDeclined(StoreError):
    status = 402

    def __init__(self, message: str = "The card was declined.") -> None:
        super().__init__(message, field="card_number")


class InvalidTransition(StoreError):
    status = 409


class ReturnRejected(StoreError):
    pass


def handle_http_error(error):
    """JSON under /api, the HTML error page elsewhere."""
    if request.path.startswith("/api/"):
        return {"error": error.name, "status": error.code}, error.code
    return render_template("error.html", error=error), error.code


def register_error_handlers(app) -> None:
    app.register_error_handler(HTTPException, handle_http_error)
