"""Catalog queries used by the storefront pages."""

from django.conf import settings
from django.core.paginator import (
    Page,
    Paginator,
)
from django.db.models import (
    Q,
    QuerySet,
)

from .models import Product

SORT_ORDERS = {"name": "name", "price": "price", "-price": "-price", "newest": "-created_at"}


def search_products(
    query: str = "", category: str | None = None, sort: str = "name", in_stock_only: bool = False
) -> QuerySet[Product]:
    products = Product.objects.available().select_related("category")
    if query:
        products = products.filter(Q(name__icontains=query) | Q(description__icontains=query))
    if category:
        products = products.filter(category__slug=category)
    if in_stock_only:
        products = products.in_stock()
    return products.order_by(SORT_ORDERS.get(sort, "name"), "pk")


def paginate(
    products: QuerySet[Product], page: str | int | None, per_page: int | None = None
) -> Page:
    paginator = Paginator(products, per_page or settings.STORE_PAGE_SIZE)
    return paginator.get_page(page)
