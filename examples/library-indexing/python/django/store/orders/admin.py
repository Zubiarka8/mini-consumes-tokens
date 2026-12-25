from django.contrib import (
    admin,
    messages,
)

from .models import (
    Order,
    OrderLine,
    Payment,
    Refund,
    ReturnLine,
    ReturnPolicy,
    ReturnRequest,
    Shipment,
    ShipmentEvent,
)
from .workflows import (
    InvalidTransition,
    ReturnRejected,
    advance_shipment,
    approve_return,
    reject_return,
)


class OrderLineInline(admin.TabularInline):
    model = OrderLine
    extra = 0
    readonly_fields = ["product", "product_name", "unit_price", "quantity"]
    can_delete = False


class PaymentInline(admin.TabularInline):
    model = Payment
    extra = 0
    readonly_fields = ["amount", "reference", "card_last4", "idempotency_key", "created_at"]
    can_delete = False


class RefundInline(admin.TabularInline):
    model = Refund
    extra = 0
    readonly_fields = ["amount", "reference", "return_request", "created_at"]
    can_delete = False


def _shipment_action(status: str, label: str):
    @admin.action(description=f"Mark shipment {label}")
    def action(modeladmin, request, queryset) -> None:
        moved = 0
        for order in queryset.select_related("shipment"):
            try:
                advance_shipment(
                    order.shipment, status, note=f"Admin: {request.user.get_username()}"
                )
                moved += 1
            except InvalidTransition as error:
                modeladmin.message_user(request, f"{order.number}: {error}", messages.WARNING)
        modeladmin.message_user(request, f"Updated {moved} shipment(s).", messages.SUCCESS)

    action.__name__ = f"mark_{status}"
    return action


@admin.register(Order)
class OrderAdmin(admin.ModelAdmin):
    list_display = ["number", "user", "status", "total", "created_at"]
    list_filter = ["status", "created_at"]
    search_fields = ["number", "user__username", "user__email"]
    readonly_fields = [
        "number",
        "user",
        "idempotency_key",
        "subtotal",
        "discount",
        "shipping_fee",
        "total",
        "coupon",
        "return_policy",
        "shipping_address",
        "status",
    ]
    inlines = [OrderLineInline, PaymentInline, RefundInline]
    actions = [
        _shipment_action(Shipment.Status.PACKED, "packed"),
        _shipment_action(Shipment.Status.IN_TRANSIT, "in transit"),
        _shipment_action(Shipment.Status.DELIVERED, "delivered"),
    ]


class ShipmentEventInline(admin.TabularInline):
    model = ShipmentEvent
    extra = 0
    readonly_fields = ["status", "note", "occurred_at"]
    can_delete = False


@admin.register(Shipment)
class ShipmentAdmin(admin.ModelAdmin):
    list_display = ["order", "status", "carrier", "tracking_number"]
    list_filter = ["status", "carrier"]
    readonly_fields = ["status", "tracking_number"]
    inlines = [ShipmentEventInline]


class ReturnLineInline(admin.TabularInline):
    model = ReturnLine
    extra = 0
    readonly_fields = ["order_line", "quantity"]


@admin.register(ReturnRequest)
class ReturnRequestAdmin(admin.ModelAdmin):
    list_display = ["pk", "order", "status", "policy", "created_at"]
    list_filter = ["status", "policy"]
    readonly_fields = ["order", "policy", "status", "reason"]
    inlines = [ReturnLineInline]
    actions = ["approve", "reject"]

    @admin.action(description="Approve and refund")
    def approve(self, request, queryset) -> None:
        for return_request in queryset:
            try:
                refund = approve_return(return_request)
                self.message_user(
                    request, f"Refunded {refund.amount} ({refund.reference}).", messages.SUCCESS
                )
            except ReturnRejected as error:
                self.message_user(request, f"Return {return_request.pk}: {error}", messages.WARNING)

    @admin.action(description="Reject")
    def reject(self, request, queryset) -> None:
        for return_request in queryset:
            try:
                reject_return(return_request)
            except ReturnRejected as error:
                self.message_user(request, f"Return {return_request.pk}: {error}", messages.WARNING)


@admin.register(ReturnPolicy)
class ReturnPolicyAdmin(admin.ModelAdmin):
    list_display = ["version", "window_days", "restocking_fee_percent", "is_active"]
