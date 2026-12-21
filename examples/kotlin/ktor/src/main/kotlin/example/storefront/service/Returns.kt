package example.storefront.service

import example.storefront.data.Db
import example.storefront.data.OrderStatus
import example.storefront.data.ReturnLineView
import example.storefront.data.ReturnRequest
import example.storefront.data.StoreException
import java.time.Instant
import java.time.temporal.ChronoUnit

object ReturnStatus {
    const val REQUESTED = "Requested"
    const val APPROVED = "Approved"
    const val REJECTED = "Rejected"
}

class Returns(private val db: Db, private val orders: Orders, private val inventory: Inventory) {
    fun pending(): List<ReturnRequest> = load("WHERE Status = ?", ReturnStatus.REQUESTED)

    fun forOrder(orderId: Int): List<ReturnRequest> = load("WHERE OrderId = ?", orderId)

    /** Partial return per line, after delivery and inside the window of the policy version stored on the order. */
    fun request(orderId: Int, quantities: Map<Int, Int>): ReturnRequest = db.tx {
        val order = orders.find(orderId) ?: throw StoreException("That order does not exist.")
        if (order.status != OrderStatus.DELIVERED) throw StoreException("Only delivered orders can be returned.")
        val policy = db.one("SELECT WindowDays, RestockingFeePercent FROM ReturnPolicies WHERE Version = ?", order.policyVersion) { it.getInt(1) to it.getInt(2) }!!
        if (Instant.now() > Instant.parse(order.deliveredAt!!).plus(policy.first.toLong(), ChronoUnit.DAYS)) {
            throw StoreException("The ${policy.first}-day return window has closed.")
        }
        var goods = 0L
        val chosen = mutableListOf<Pair<Int, Int>>()
        for (line in order.lines) {
            val quantity = quantities[line.id] ?: 0
            if (quantity < 0) throw StoreException("Enter a whole number.", "qty-${line.id}")
            if (quantity > line.returnable) throw StoreException("You can return at most ${line.returnable} of ${line.productName}.", "qty-${line.id}")
            if (quantity == 0) continue
            chosen += line.id to quantity
            goods += line.unitPriceCents * quantity
        }
        if (chosen.isEmpty()) throw StoreException("Choose at least one item to return.", order.lines.firstOrNull { it.returnable > 0 }?.let { "qty-${it.id}" })
        // Pro rata to discounts: the share of what was actually paid for those goods, minus the restocking fee.
        val paidShare = goods * (order.subtotalCents - order.discountCents) / order.subtotalCents
        val refund = paidShare - paidShare * policy.second / 100
        val id = db.insert("INSERT INTO ReturnRequests (OrderId, Status, RefundCents, CreatedAt) VALUES (?, ?, ?, ?)", order.id, ReturnStatus.REQUESTED, refund, Instant.now().toString())
        for ((lineId, quantity) in chosen) {
            db.insert("INSERT INTO ReturnLines (ReturnRequestId, OrderLineId, Quantity) VALUES (?, ?, ?)", id, lineId, quantity)
            db.update("UPDATE OrderLines SET ReturnedQuantity = ReturnedQuantity + ? WHERE Id = ?", quantity, lineId)
        }
        load("WHERE Id = ?", id).first()
    }

    /** Never refunds more than was paid; approval restocks. */
    fun approve(requestId: Int): ReturnRequest = db.tx {
        val request = pendingRequest(requestId)
        val order = orders.find(request.orderId)!!
        val refund = minOf(request.refundCents, order.totalCents - order.refundedCents)
        db.update("UPDATE Orders SET RefundedCents = RefundedCents + ? WHERE Id = ?", refund, order.id)
        db.update("UPDATE ReturnRequests SET Status = ?, RefundCents = ? WHERE Id = ?", ReturnStatus.APPROVED, refund, requestId)
        for (line in request.lines.sortedBy { it.productId }) inventory.adjust(line.productId, line.quantity, "return", "return $requestId")
        load("WHERE Id = ?", requestId).first()
    }

    fun reject(requestId: Int): ReturnRequest = db.tx {
        val request = pendingRequest(requestId)
        for (line in request.lines) db.update("UPDATE OrderLines SET ReturnedQuantity = ReturnedQuantity - ? WHERE Id = ?", line.quantity, line.orderLineId)
        db.update("UPDATE ReturnRequests SET Status = ? WHERE Id = ?", ReturnStatus.REJECTED, requestId)
        load("WHERE Id = ?", requestId).first()
    }

    private fun pendingRequest(id: Int): ReturnRequest {
        val request = load("WHERE Id = ?", id).firstOrNull() ?: throw StoreException("That return request does not exist.")
        if (request.status != ReturnStatus.REQUESTED) throw StoreException("That return has already been decided.")
        return request
    }

    private fun load(filter: String, arg: Any): List<ReturnRequest> =
        db.read("SELECT * FROM ReturnRequests $filter ORDER BY Id", arg) {
            ReturnRequest(it.getInt("Id"), it.getInt("OrderId"), it.getString("Status"), it.getLong("RefundCents"), it.getString("CreatedAt"))
        }.map { request ->
            request.copy(
                lines = db.read(
                    "SELECT l.OrderLineId, o.ProductId, o.ProductName, l.Quantity FROM ReturnLines l JOIN OrderLines o ON o.Id = l.OrderLineId WHERE l.ReturnRequestId = ? ORDER BY l.Id",
                    request.id,
                ) { ReturnLineView(it.getInt(1), it.getInt(2), it.getString(3), it.getInt(4)) },
            )
        }
}
