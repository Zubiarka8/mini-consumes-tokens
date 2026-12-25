from decimal import Decimal

from django.conf import settings
from django.db import models
from django.db.models import Sum
from django.urls import reverse

from products.models import Product


class Cart(models.Model):
    """A signed-in customer's cart (user set) or a guest cart referenced from the session."""

    user = models.OneToOneField(
        settings.AUTH_USER_MODEL,
        null=True,
        blank=True,
        on_delete=models.CASCADE,
        related_name="cart",
    )
    updated_at = models.DateTimeField(auto_now=True)

    def __str__(self) -> str:
        return f"Cart {self.pk} ({self.user or 'guest'})"


class CartItem(models.Model):
    cart = models.ForeignKey(Cart, on_delete=models.CASCADE, related_name="items")
    product = models.ForeignKey(Product, on_delete=models.CASCADE)
    quantity = models.PositiveIntegerField(default=1)

    class Meta:
        constraints = [
            models.UniqueConstraint(fields=["cart", "product"], name="one_line_per_product")
        ]

    @property
    def line_total(self) -> Decimal:
        return self.product.price * self.quantity


class ReturnPolicy(models.Model):
    """Versioned rules; each order keeps the version that was active when it was placed."""

    version = models.PositiveIntegerField(unique=True)
    window_days = models.PositiveIntegerField()
    restocking_fee_percent = models.PositiveSmallIntegerField(default=0)
    is_active = models.BooleanField(default=False)
    summary = models.TextField()

    class Meta:
        ordering = ["-version"]
        verbose_name_plural = "return policies"
        constraints = [
            models.UniqueConstraint(
                fields=["is_active"],
                condition=models.Q(is_active=True),
                name="one_active_return_policy",
            )
        ]

    def __str__(self) -> str:
        return f"Return policy v{self.version}"


class Order(models.Model):
    class Status(models.TextChoices):
        PAID = "paid", "Paid"
        SHIPPED = "shipped", "Shipped"
        DELIVERED = "delivered", "Delivered"
        CANCELLED = "cancelled", "Cancelled"

    user = models.ForeignKey(
        settings.AUTH_USER_MODEL, on_delete=models.PROTECT, related_name="orders"
    )
    number = models.CharField(max_length=20, unique=True)
    idempotency_key = models.CharField(max_length=64)
    status = models.CharField(max_length=20, choices=Status.choices, default=Status.PAID)
    shipping_address = models.TextField()
    subtotal = models.DecimalField(max_digits=10, decimal_places=2)
    discount = models.DecimalField(max_digits=10, decimal_places=2, default=Decimal("0"))
    shipping_fee = models.DecimalField(max_digits=10, decimal_places=2, default=Decimal("0"))
    total = models.DecimalField(max_digits=10, decimal_places=2)
    coupon = models.ForeignKey("promotions.Coupon", null=True, blank=True, on_delete=models.PROTECT)
    return_policy = models.ForeignKey(ReturnPolicy, null=True, on_delete=models.PROTECT)
    created_at = models.DateTimeField(auto_now_add=True)

    class Meta:
        ordering = ["-created_at", "-pk"]
        constraints = [
            models.UniqueConstraint(
                fields=["user", "idempotency_key"], name="one_order_per_checkout"
            )
        ]

    def __str__(self) -> str:
        return self.number

    def get_absolute_url(self) -> str:
        return reverse("orders:detail", args=[self.number])

    @property
    def can_cancel(self) -> bool:
        shipment = getattr(self, "shipment", None)
        return self.status == self.Status.PAID and (
            shipment is None or shipment.status in Shipment.CANCELLABLE
        )

    @property
    def refunded_total(self) -> Decimal:
        return self.refunds.aggregate(total=Sum("amount"))["total"] or Decimal("0")


class OrderLine(models.Model):
    order = models.ForeignKey(Order, on_delete=models.CASCADE, related_name="lines")
    product = models.ForeignKey(Product, on_delete=models.PROTECT)
    product_name = models.CharField(max_length=100)
    unit_price = models.DecimalField(max_digits=8, decimal_places=2)
    quantity = models.PositiveIntegerField()

    @property
    def line_total(self) -> Decimal:
        return self.unit_price * self.quantity

    @property
    def returned_quantity(self) -> int:
        """Units already in a return that was not rejected."""
        return (
            self.return_lines.exclude(request__status=ReturnRequest.Status.REJECTED).aggregate(
                total=Sum("quantity")
            )["total"]
            or 0
        )


class Payment(models.Model):
    order = models.ForeignKey(Order, on_delete=models.CASCADE, related_name="payments")
    idempotency_key = models.CharField(max_length=64, unique=True)
    amount = models.DecimalField(max_digits=10, decimal_places=2)
    reference = models.CharField(max_length=40)
    card_last4 = models.CharField(max_length=4)
    created_at = models.DateTimeField(auto_now_add=True)


class Shipment(models.Model):
    class Status(models.TextChoices):
        PENDING = "pending", "Awaiting packing"
        PACKED = "packed", "Packed"
        IN_TRANSIT = "in_transit", "In transit"
        DELIVERED = "delivered", "Delivered"
        CANCELLED = "cancelled", "Cancelled"

    CANCELLABLE = frozenset({Status.PENDING, Status.PACKED})

    order = models.OneToOneField(Order, on_delete=models.CASCADE, related_name="shipment")
    status = models.CharField(max_length=20, choices=Status.choices, default=Status.PENDING)
    carrier = models.CharField(max_length=40, default="Local Courier")
    tracking_number = models.CharField(max_length=30, blank=True)

    def __str__(self) -> str:
        return f"Shipment for {self.order}"


class ShipmentEvent(models.Model):
    shipment = models.ForeignKey(Shipment, on_delete=models.CASCADE, related_name="events")
    status = models.CharField(max_length=20, choices=Shipment.Status.choices)
    note = models.CharField(max_length=200, blank=True)
    occurred_at = models.DateTimeField()

    class Meta:
        ordering = ["occurred_at", "pk"]


class ReturnRequest(models.Model):
    class Status(models.TextChoices):
        REQUESTED = "requested", "Requested"
        REFUNDED = "refunded", "Approved and refunded"
        REJECTED = "rejected", "Rejected"

    order = models.ForeignKey(Order, on_delete=models.CASCADE, related_name="returns")
    policy = models.ForeignKey(ReturnPolicy, on_delete=models.PROTECT)
    status = models.CharField(max_length=20, choices=Status.choices, default=Status.REQUESTED)
    reason = models.TextField()
    created_at = models.DateTimeField(auto_now_add=True)

    def __str__(self) -> str:
        return f"Return {self.pk} for {self.order}"


class ReturnLine(models.Model):
    request = models.ForeignKey(ReturnRequest, on_delete=models.CASCADE, related_name="lines")
    order_line = models.ForeignKey(OrderLine, on_delete=models.CASCADE, related_name="return_lines")
    quantity = models.PositiveIntegerField()


class Refund(models.Model):
    order = models.ForeignKey(Order, on_delete=models.CASCADE, related_name="refunds")
    return_request = models.OneToOneField(
        ReturnRequest, null=True, blank=True, on_delete=models.CASCADE, related_name="refund"
    )
    amount = models.DecimalField(max_digits=10, decimal_places=2)
    reference = models.CharField(max_length=40)
    created_at = models.DateTimeField(auto_now_add=True)
