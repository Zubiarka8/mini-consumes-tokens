"""Console output helpers for the command-line interface."""

from __future__ import annotations

from typing import TextIO

from store.catalog.models.product import Product
from store.common.text import format_amount, format_table
from store.orders.models import Order


def write_line(stream: TextIO, text: str = "") -> None:
    stream.write(text + "\n")


def product_rows(products: list[Product]) -> str:
    rows = [(product.sku, product.name, product.kind.value, format_amount(product.base_price))
            for product in products]
    return format_table(["sku", "name", "kind", "price"], rows)


def order_summary(order: Order) -> str:
    lines = [f"Order {order.id} [{order.status.value}] for {order.customer_id}"]
    for line in order.lines:
        lines.append(f"  {line.quantity} x {line.name} @ {line.unit_price} = {line.total}")
    lines.append(f"  subtotal {order.subtotal}, discounts -{order.discount_total}, "
                 f"tax {order.tax_total}, shipping {order.shipping_cost}")
    lines.append(f"  TOTAL {order.total}")
    return "\n".join(lines)
