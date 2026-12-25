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
