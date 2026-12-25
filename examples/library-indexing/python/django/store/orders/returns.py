"""Partial returns under the policy version the order was placed with, and simulated refunds."""

from datetime import (
    datetime,
    timedelta,
)
from decimal import Decimal

from django.db import transaction
from django.utils import timezone

from products.inventory import (
    lock_products,
    release_stock,
)
from products.models import StockMovement
from promotions.rules import money

from .models import (
    Order,
    OrderLine,
    Refund,
    ReturnLine,
    ReturnPolicy,
    ReturnRequest,
)
from .payments import SimulatedGateway
from .payments import gateway as default_gateway
from .shipping import delivered_at


class ReturnRejected(Exception):
    pass


def return_deadline(order: Order) -> datetime | None:
    shipment = getattr(order, "shipment", None)
    delivered = delivered_at(shipment) if shipment else None
    if delivered is None or order.return_policy is None:
        return None
    return delivered + timedelta(days=order.return_policy.window_days)


def returnable_quantity(line: OrderLine) -> int:
    return line.quantity - line.returned_quantity


def refund_amount(
    order: Order, lines: list[tuple[OrderLine, int]], policy: ReturnPolicy
) -> Decimal:
    """Refund what was paid for the goods: order discounts apply pro rata, shipping is kept."""
    goods = sum((line.unit_price * quantity for line, quantity in lines), Decimal("0"))
    paid_share = (
        (order.subtotal - order.discount) / order.subtotal if order.subtotal else Decimal("0")
    )
    amount = money(goods * paid_share * (100 - policy.restocking_fee_percent) / 100)
    return min(amount, order.total - order.refunded_total)


@transaction.atomic
def request_return(
    order: Order, quantities: dict[int, int], reason: str, at: datetime | None = None
) -> ReturnRequest:
    """`quantities` maps OrderLine ids to units; lines left out or at zero stay with the customer."""
    order = Order.objects.select_for_update().get(pk=order.pk)
    if order.status != Order.Status.DELIVERED:
        raise ReturnRejected("Only delivered orders can be returned.")
    deadline = return_deadline(order)
    if deadline is None or (at or timezone.now()) > deadline:
        raise ReturnRejected(
            f"The return window of policy v{order.return_policy.version} has closed."
        )
    if not reason.strip():
        raise ReturnRejected("Tell us why you are returning the items.")
    chosen = []
    for line in order.lines.filter(pk__in=quantities):
        quantity = quantities[line.pk]
        if quantity < 0 or quantity > returnable_quantity(line):
            raise ReturnRejected(
                f"You can return at most {returnable_quantity(line)} of {line.product_name}."
            )
        if quantity:
            chosen.append((line, quantity))
    if not chosen:
        raise ReturnRejected("Choose at least one item to return.")
    request = ReturnRequest.objects.create(
        order=order, policy=order.return_policy, reason=reason.strip()
    )
    ReturnLine.objects.bulk_create(
        ReturnLine(request=request, order_line=line, quantity=quantity) for line, quantity in chosen
    )
    return request


def approve_return(
    return_request: ReturnRequest, gateway: SimulatedGateway | None = None
) -> Refund:
    gateway = gateway or default_gateway
    with transaction.atomic():
        return_request = (
            ReturnRequest.objects.select_for_update()
            .select_related("order", "policy")
            .get(pk=return_request.pk)
        )
        if return_request.status != ReturnRequest.Status.REQUESTED:
            raise ReturnRejected("This return was already processed.")
        lines = [
            (item.order_line, item.quantity)
            for item in return_request.lines.select_related("order_line")
        ]
        order = return_request.order
        amount = refund_amount(order, lines, return_request.policy)
        products = lock_products([line.product_id for line, _ in lines])
        for line, quantity in lines:
            release_stock(
                products[line.product_id],
                quantity,
                reference=order.number,
                reason=StockMovement.Reason.RETURN,
            )
        return_request.status = ReturnRequest.Status.REFUNDED
        return_request.save(update_fields=["status"])
        payment = order.payments.get()
        return Refund.objects.create(
            order=order,
            return_request=return_request,
            amount=amount,
            reference=gateway.refund(payment.reference, amount, f"return-{return_request.pk}"),
        )


def reject_return(return_request: ReturnRequest) -> ReturnRequest:
    updated = ReturnRequest.objects.filter(
        pk=return_request.pk, status=ReturnRequest.Status.REQUESTED
    ).update(status=ReturnRequest.Status.REJECTED)
    if not updated:
        raise ReturnRejected("This return was already processed.")
    return_request.refresh_from_db()
    return return_request
