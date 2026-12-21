package example.storefront.data

import java.sql.ResultSet
import java.time.Instant

object Money {
    const val CURRENCY_SYMBOL = "$"
    fun format(cents: Long): String = "$CURRENCY_SYMBOL${cents / 100}.${(cents % 100).toString().padStart(2, '0')}"
}

object Roles {
    const val CUSTOMER = "Customer"
    const val SUPPORT = "Support"
    const val MANAGER = "Manager"
}

object OrderStatus {
    const val PENDING = "Pending"
    const val PACKED = "Packed"
    const val IN_TRANSIT = "InTransit"
    const val DELIVERED = "Delivered"
    const val CANCELLED = "Cancelled"
}

data class Plan(val id: Int, val code: String, val name: String, val monthlyFeeCents: Long, val discountPercent: Int, val freeShipping: Boolean) {
    val fee: String get() = Money.format(monthlyFeeCents)
}

data class User(val id: Int, val email: String, val name: String, val role: String, val plan: Plan?) {
    val member: Boolean get() = plan != null
    val staff: Boolean get() = role == Roles.SUPPORT || role == Roles.MANAGER
    val manager: Boolean get() = role == Roles.MANAGER
}

data class Address(val id: Int, val userId: Int, val line1: String, val city: String, val postalCode: String, val primary: Boolean) {
    val oneLine: String get() = "$line1, $postalCode $city"
}

data class ProductImage(val path: String, val altText: String)

data class Product(
    val id: Int, val categoryName: String, val name: String, val slug: String, val description: String, val shortDescription: String,
    val priceCents: Long, val stock: Int, val membersOnly: Boolean, val images: List<ProductImage> = emptyList(),
) {
    val price: String get() = Money.format(priceCents)
    val primary: ProductImage get() = images.firstOrNull() ?: ProductImage("/img/placeholder.svg", name)
}

data class Category(val id: Int, val name: String, val slug: String)

data class CartLine(val product: Product, val quantity: Int) {
    val totalCents: Long get() = product.priceCents * quantity
    val total: String get() = Money.format(totalCents)
}

enum class CouponKind { Percent, Fixed }

data class Coupon(
    val id: Int, val code: String, val kind: CouponKind, val value: Int, val minSubtotalCents: Long, val membersOnly: Boolean,
    val validFrom: Instant, val validUntil: Instant, val maxRedemptions: Int?, val redemptions: Int,
)

data class ReturnPolicy(val id: Int, val version: Int, val windowDays: Int, val restockingFeePercent: Int, val active: Boolean, val summary: String)

data class OrderLine(
    val id: Int, val productId: Int, val productName: String, val unitPriceCents: Long, val quantity: Int, val returnedQuantity: Int,
) {
    val returnable: Int get() = quantity - returnedQuantity
    val unitPrice: String get() = Money.format(unitPriceCents)
}

data class TrackingEvent(val status: String, val note: String, val occurredAt: String)

data class Order(
    val id: Int, val userId: Int, val userEmail: String, val status: String, val subtotalCents: Long, val discountCents: Long, val shippingCents: Long,
    val totalCents: Long, val couponCode: String?, val policyVersion: Int, val placedAt: String, val deliveredAt: String?, val shipTo: String,
    val trackingNumber: String?, val refundedCents: Long, val lines: List<OrderLine> = emptyList(), val events: List<TrackingEvent> = emptyList(),
) {
    val subtotal: String get() = Money.format(subtotalCents)
    val discount: String get() = Money.format(discountCents)
    val shipping: String get() = Money.format(shippingCents)
    val total: String get() = Money.format(totalCents)
    val refunded: String get() = Money.format(refundedCents)
    val cancellable: Boolean get() = status == OrderStatus.PENDING || status == OrderStatus.PACKED
    val advanceable: Boolean get() = status in setOf(OrderStatus.PENDING, OrderStatus.PACKED, OrderStatus.IN_TRANSIT)
    val returnable: Boolean get() = status == OrderStatus.DELIVERED && lines.any { it.returnable > 0 }
}

data class ReturnRequest(val id: Int, val orderId: Int, val status: String, val refundCents: Long, val createdAt: String, val lines: List<ReturnLineView> = emptyList()) {
    val refund: String get() = Money.format(refundCents)
}

data class ReturnLineView(val orderLineId: Int, val productId: Int, val productName: String, val quantity: Int)

fun ResultSet.instant(column: String): Instant = Instant.parse(getString(column))
