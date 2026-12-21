package example.storefront.service

import example.storefront.data.Db
import example.storefront.data.StoreException

/** Every stock change is a movement with a reason: sale, cancellation, return or restock. */
class Inventory(private val db: Db) {
    fun adjust(productId: Int, delta: Int, reason: String, reference: String) = db.tx {
        val changed = db.update("UPDATE Products SET Stock = Stock + ? WHERE Id = ? AND Stock + ? >= 0", delta, productId, delta)
        if (changed == 0) throw StoreException("Not enough stock for that product.")
        db.insert("INSERT INTO StockMovements (ProductId, Delta, Reason, Reference, CreatedAt) VALUES (?, ?, ?, ?, ?)", productId, delta, reason, reference, java.time.Instant.now().toString())
    }

    fun restock(productId: Int, quantity: Int) {
        if (quantity !in 1..10_000) throw StoreException("Enter a number from 1 to 10000.", "quantity")
        adjust(productId, quantity, "restock", "admin")
    }
}
