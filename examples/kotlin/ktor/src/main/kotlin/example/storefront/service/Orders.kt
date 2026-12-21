package example.storefront.service

import example.storefront.data.Db
import example.storefront.data.Order
import example.storefront.data.OrderLine
import example.storefront.data.OrderStatus
import example.storefront.data.StoreException
import example.storefront.data.TrackingEvent
import java.sql.ResultSet
import java.time.Instant

private const val ORDER_SELECT = "SELECT o.*, u.Email AS UserEmail FROM Orders o JOIN Users u ON u.Id = o.UserId"

private fun ResultSet.toOrder() = Order(
    getInt("Id"), getInt("UserId"), getString("UserEmail"), getString("Status"), getLong("SubtotalCents"), getLong("DiscountCents"), getLong("ShippingCents"),
    getLong("TotalCents"), getString("CouponCode"), getInt("PolicyVersion"), getString("PlacedAt"), getString("DeliveredAt"), getString("ShipTo"),
    getString("TrackingNumber"), getLong("RefundedCents"),
)

class Orders(private val db: Db, private val inventory: Inventory) {
    fun find(id: Int): Order? = db.one("$ORDER_SELECT WHERE o.Id = ?", id) { it.toOrder() }?.let { detail(listOf(it)).first() }

    fun forUser(userId: Int): List<Order> = detail(db.read("$ORDER_SELECT WHERE o.UserId = ? ORDER BY o.Id DESC", userId) { it.toOrder() })

    fun search(q: String?, status: String?): List<Order> {
        val where = mutableListOf("1 = 1")
        val args = mutableListOf<Any?>()
        if (!q.isNullOrBlank()) { where += "(u.Email LIKE ? OR CAST(o.Id AS TEXT) = ?)"; args += "%${q.trim()}%"; args += q.trim() }
        if (!status.isNullOrBlank()) { where += "o.Status = ?"; args += status }
        return db.read("$ORDER_SELECT WHERE ${where.joinToString(" AND ")} ORDER BY o.Id DESC", *args.toTypedArray()) { it.toOrder() }
    }

    fun detail(orders: List<Order>): List<Order> = orders.map { order ->
        order.copy(
            lines = db.read("SELECT * FROM OrderLines WHERE OrderId = ? ORDER BY Id", order.id) {
                OrderLine(it.getInt("Id"), it.getInt("ProductId"), it.getString("ProductName"), it.getLong("UnitPriceCents"), it.getInt("Quantity"), it.getInt("ReturnedQuantity"))
            },
            events = db.read("SELECT * FROM TrackingEvents WHERE OrderId = ? ORDER BY Id", order.id) {
                TrackingEvent(it.getString("Status"), it.getString("Note"), it.getString("OccurredAt"))
            },
        )
    }

    /** Cancels before dispatch only, releases stock and refunds in full, exactly once. */
    fun cancel(orderId: Int): Order = db.tx {
        val order = find(orderId) ?: throw StoreException("That order does not exist.")
        if (!order.cancellable) throw StoreException("This order can no longer be cancelled.")
        for (line in order.lines.sortedBy { it.productId }) inventory.adjust(line.productId, line.quantity, "cancellation", "order ${order.id}")
        db.update("UPDATE Orders SET RefundedCents = TotalCents WHERE Id = ?", order.id)
        move(order.id, OrderStatus.CANCELLED, "Order cancelled and refunded")
        find(orderId)!!
    }

    /** Advances pending, packed, in transit, delivered; every move is a tracking event and anything else is rejected. */
    fun advance(orderId: Int): Order = db.tx {
        val order = find(orderId) ?: throw StoreException("That order does not exist.")
        val next = when (order.status) {
            OrderStatus.PENDING -> OrderStatus.PACKED
            OrderStatus.PACKED -> OrderStatus.IN_TRANSIT
            OrderStatus.IN_TRANSIT -> OrderStatus.DELIVERED
            else -> throw StoreException("A ${order.status} order cannot move on.")
        }
        if (next == OrderStatus.IN_TRANSIT) db.update("UPDATE Orders SET TrackingNumber = ? WHERE Id = ?", "TRK%08d".format(order.id), order.id)
        if (next == OrderStatus.DELIVERED) db.update("UPDATE Orders SET DeliveredAt = ? WHERE Id = ?", Instant.now().toString(), order.id)
        move(order.id, next, "Order $next")
        find(orderId)!!
    }

    fun move(orderId: Int, status: String, note: String) {
        db.update("UPDATE Orders SET Status = ? WHERE Id = ?", status, orderId)
        db.insert("INSERT INTO TrackingEvents (OrderId, Status, Note, OccurredAt) VALUES (?, ?, ?, ?)", orderId, status, note, Instant.now().toString())
    }
}
