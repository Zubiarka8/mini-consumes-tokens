from .workflows import (
    get_cart,
    summarize,
)


def cart_summary(request) -> dict:
    if request.path.startswith("/admin/"):
        return {}
    return {"cart_count": summarize(get_cart(request, create=False)).count}
