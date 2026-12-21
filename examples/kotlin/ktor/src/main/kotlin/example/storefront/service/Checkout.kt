package example.storefront.service

import example.storefront.data.Db
import example.storefront.data.Order
import example.storefront.data.OrderStatus
import example.storefront.data.StoreException
import java.time.Instant

class Checkout(
    private val db: Db, private val accounts: Accounts, private val cart: Cart, private val pricing: Pricing,
    private val inventory: Inventory, private val payments: PaymentGateway, private val mailer: OrderMailer, private val orders: Orders,
) {
    /**
     * One transaction: reserve stock in product-id order, charge last, so a decline rolls everything back.
     * A repeated idempotency key returns the first order without charging again.
     */
    fun placeOrder(userId: Int, addressId: Int, card: String, idempotencyKey: String, couponCode: String?): Order {
        if (idempotencyKey.isBlank() || idempotencyKey.length > MAX_KEY_LENGTH) throw StoreException("This form has expired. Reload the page and try again.")
        // The key is namespaced by customer: the same text from another customer is a different key and never finds their order.
        val scopedKey = "$userId:$idempotencyKey"
        var placed = false
        val orderId = db.tx {
            db.one("SELECT Id FROM Orders WHERE UserId = ? AND IdempotencyKey = ?", userId, scopedKey) { it.getInt(1) }?.let { return@tx it }
            val user = accounts.find(userId)!!
            val address = accounts.addresses(userId).firstOrNull { it.id == addressId } ?: throw StoreException("Choose one of your own addresses.", "addressId")
            val lines = cart.lines(userId).sortedBy { it.product.id }
            if (lines.isEmpty()) throw StoreException("Your cart is empty.")
            val quote = pricing.quote(user, lines, couponCode)
            val now = Instant.now().toString()
            val policy = db.one("SELECT Version FROM ReturnPolicies WHERE Active = 1") { it.getInt(1) }!!
            val id = db.insert(
                """INSERT INTO Orders (UserId, IdempotencyKey, Status, SubtotalCents, DiscountCents, ShippingCents, TotalCents, CouponCode, PolicyVersion, PlacedAt, ShipTo, RefundedCents)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)""",
                userId, scopedKey, OrderStatus.PENDING, quote.subtotalCents, quote.discountCents, quote.shippingCents, quote.totalCents, quote.coupon?.code, policy, now, address.oneLine,
            )
            for (line in lines) {
                if (line.product.membersOnly && !user.member) throw StoreException("${line.product.name} is for members only.")
                inventory.adjust(line.product.id, -line.quantity, "sale", "user $userId")
                db.insert(
                    "INSERT INTO OrderLines (OrderId, ProductId, ProductName, UnitPriceCents, Quantity, ReturnedQuantity) VALUES (?, ?, ?, ?, ?, 0)",
                    id, line.product.id, line.product.name, line.product.priceCents, line.quantity,
                )
            }
            db.insert("INSERT INTO TrackingEvents (OrderId, Status, Note, OccurredAt) VALUES (?, ?, ?, ?)", id, OrderStatus.PENDING, "Order placed", now)
            quote.coupon?.let {
                db.update("UPDATE Coupons SET Redemptions = Redemptions + 1 WHERE Id = ?", it.id)
                db.insert("INSERT INTO CouponUses (CouponId, UserId) VALUES (?, ?)", it.id, userId)
            }
            cart.empty(userId)
            payments.charge(card, quote.totalCents)
            placed = true
            id
        }
        val order = orders.find(orderId)!!
        if (placed) mailer.confirm(order.userEmail, order.id, order.totalCents)
        return order
    }

    companion object {
        const val MAX_KEY_LENGTH = 100
    }
}
