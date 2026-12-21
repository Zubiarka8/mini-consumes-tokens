package example.storefront.service

import example.storefront.data.CartLine
import example.storefront.data.Db
import example.storefront.data.Product
import example.storefront.data.StoreException
import example.storefront.data.User

/** A guest cart travels in the session as `productId:quantity,...`. */
object GuestCart {
    fun parse(text: String): Map<Int, Int> =
        text.split(",").mapNotNull { part -> part.split(":").takeIf { it.size == 2 }?.let { (id, qty) -> id.toIntOrNull()?.let { i -> qty.toIntOrNull()?.let { q -> i to q } } } }.toMap()

    fun format(cart: Map<Int, Int>): String = cart.entries.joinToString(",") { "${it.key}:${it.value}" }
}

class Cart(private val db: Db, private val catalog: Catalog) {
    fun lines(userId: Int): List<CartLine> =
        db.read("SELECT ProductId, Quantity FROM CartItems WHERE UserId = ? ORDER BY ProductId", userId) { it.getInt(1) to it.getInt(2) }
            .mapNotNull { (id, qty) -> catalog.byId(id)?.let { CartLine(it, qty) } }

    fun guestLines(cart: Map<Int, Int>): List<CartLine> = cart.toSortedMap().mapNotNull { (id, qty) -> catalog.byId(id)?.let { CartLine(it, qty) } }

    /** Reads the current quantity and writes the sum inside one transaction, so parallel adds keep every increment. */
    fun add(user: User, productId: Int, quantity: Int) = db.tx {
        val product = product(productId, user.member)
        val current = db.one("SELECT Quantity FROM CartItems WHERE UserId = ? AND ProductId = ?", user.id, productId) { it.getInt(1) } ?: 0
        write(user.id, product, current + quantity)
    }

    fun addGuest(cart: Map<Int, Int>, productId: Int, quantity: Int): Map<Int, Int> {
        val product = product(productId, member = false)
        val total = (cart[productId] ?: 0) + quantity
        withinStock(product, total)
        return cart + (productId to total)
    }

    fun set(user: User, productId: Int, quantity: Int) = db.tx {
        if (quantity == 0) remove(user.id, productId) else write(user.id, product(productId, user.member), quantity)
    }

    fun setGuest(cart: Map<Int, Int>, productId: Int, quantity: Int): Map<Int, Int> {
        if (quantity == 0) return cart - productId
        withinStock(product(productId, member = false), quantity)
        return cart + (productId to quantity)
    }

    fun remove(userId: Int, productId: Int) { db.update("DELETE FROM CartItems WHERE UserId = ? AND ProductId = ?", userId, productId) }

    fun empty(userId: Int) { db.update("DELETE FROM CartItems WHERE UserId = ?", userId) }

    /** Guest items join the account cart on login, capped at stock; all of it or none of it. */
    fun merge(user: User, guest: Map<Int, Int>) = db.tx {
        for ((productId, quantity) in guest.toSortedMap()) {
            val product = catalog.byId(productId) ?: continue
            if (product.membersOnly && !user.member) continue
            val current = db.one("SELECT Quantity FROM CartItems WHERE UserId = ? AND ProductId = ?", user.id, productId) { it.getInt(1) } ?: 0
            val capped = minOf(current + quantity, product.stock, MAX_QUANTITY)
            if (capped > 0 && capped != current) upsert(user.id, productId, capped)
        }
    }

    private fun product(id: Int, member: Boolean): Product {
        val product = catalog.byId(id) ?: throw StoreException("That product does not exist.")
        if (product.membersOnly && !member) throw StoreException("${product.name} is for members only.")
        return product
    }

    private fun withinStock(product: Product, quantity: Int) {
        if (quantity > MAX_QUANTITY) throw StoreException(Rules.QUANTITY_MESSAGE, "quantity")
        if (product.stock == 0) throw StoreException("${product.name} is out of stock.")
        if (quantity > product.stock) throw StoreException("Only ${product.stock} of ${product.name} in stock.", "quantity")
    }

    private fun write(userId: Int, product: Product, quantity: Int) {
        withinStock(product, quantity)
        upsert(userId, product.id, quantity)
    }

    private fun upsert(userId: Int, productId: Int, quantity: Int) {
        db.update(
            "INSERT INTO CartItems (UserId, ProductId, Quantity) VALUES (?, ?, ?) ON CONFLICT (UserId, ProductId) DO UPDATE SET Quantity = excluded.Quantity",
            userId, productId, quantity,
        )
    }

    companion object {
        const val MAX_QUANTITY = 99
    }
}
