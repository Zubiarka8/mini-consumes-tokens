package example.storefront.service

import example.storefront.data.Category
import example.storefront.data.Db
import example.storefront.data.Product
import example.storefront.data.ProductImage
import example.storefront.data.StoreException
import java.sql.ResultSet

data class Page<T>(val items: List<T>, val page: Int, val pages: Int, val total: Int)

private const val PRODUCT_SELECT = "SELECT p.*, c.Name AS CategoryName FROM Products p JOIN Categories c ON c.Id = p.CategoryId"

private fun ResultSet.toProduct() = Product(
    getInt("Id"), getString("CategoryName"), getString("Name"), getString("Slug"), getString("Description"), getString("ShortDescription"),
    getLong("PriceCents"), getInt("Stock"), getInt("MembersOnly") == 1,
)

class Catalog(private val db: Db) {
    fun categories(): List<Category> = db.read("SELECT * FROM Categories ORDER BY Name") { Category(it.getInt("Id"), it.getString("Name"), it.getString("Slug")) }

    fun search(q: String?, category: String?, inStock: Boolean, sort: String?, page: Int): Page<Product> {
        val where = mutableListOf("1 = 1")
        val args = mutableListOf<Any?>()
        if (!q.isNullOrBlank()) {
            val like = "%" + q.trim().replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%"
            where += "(p.Name LIKE ? ESCAPE '\\' OR p.Description LIKE ? ESCAPE '\\')"
            args += like; args += like
        }
        if (!category.isNullOrBlank()) { where += "c.Slug = ?"; args += category }
        if (inStock) where += "p.Stock > 0"
        val order = when (sort) { "price-asc" -> "p.PriceCents, p.Id"; "price-desc" -> "p.PriceCents DESC, p.Id"; else -> "p.Name" }
        val filter = where.joinToString(" AND ")
        val total = db.one("SELECT COUNT(*) FROM Products p JOIN Categories c ON c.Id = p.CategoryId WHERE $filter", *args.toTypedArray()) { it.getInt(1) }!!
        val pages = maxOf(1, (total + PAGE_SIZE - 1) / PAGE_SIZE)
        val current = page.coerceIn(1, pages)
        val rows = db.read("$PRODUCT_SELECT WHERE $filter ORDER BY $order LIMIT $PAGE_SIZE OFFSET ${(current - 1) * PAGE_SIZE}", *args.toTypedArray()) { it.toProduct() }
        return Page(withImages(rows), current, pages, total)
    }

    fun bySlug(slug: String): Product? = db.one("$PRODUCT_SELECT WHERE p.Slug = ?", slug) { it.toProduct() }?.let { withImages(listOf(it)).first() }

    fun byId(id: Int): Product? = db.one("$PRODUCT_SELECT WHERE p.Id = ?", id) { it.toProduct() }?.let { withImages(listOf(it)).first() }

    fun all(q: String?): List<Product> =
        withImages(db.read("$PRODUCT_SELECT WHERE p.Name LIKE ? ORDER BY p.Id", "%${q?.trim().orEmpty()}%") { it.toProduct() })

    fun favoriteIds(userId: Int): Set<Int> = db.read("SELECT ProductId FROM Favorites WHERE UserId = ?", userId) { it.getInt(1) }.toSet()

    fun favorites(userId: Int): List<Product> =
        withImages(db.read("$PRODUCT_SELECT JOIN Favorites f ON f.ProductId = p.Id WHERE f.UserId = ? ORDER BY p.Name", userId) { it.toProduct() })

    fun addFavorite(userId: Int, productId: Int) {
        if (byId(productId) == null) throw StoreException("That product does not exist.")
        db.update("INSERT OR IGNORE INTO Favorites (UserId, ProductId) VALUES (?, ?)", userId, productId)
    }

    fun removeFavorite(userId: Int, productId: Int) {
        db.update("DELETE FROM Favorites WHERE UserId = ? AND ProductId = ?", userId, productId)
    }

    private fun withImages(products: List<Product>): List<Product> {
        if (products.isEmpty()) return products
        val ids = products.joinToString(",") { it.id.toString() }
        val images = db.read("SELECT ProductId, Path, AltText FROM ProductImages WHERE ProductId IN ($ids) ORDER BY ProductId, Position") {
            it.getInt(1) to ProductImage(it.getString(2), it.getString(3))
        }.groupBy({ it.first }, { it.second })
        return products.map { it.copy(images = images[it.id].orEmpty()) }
    }

    companion object {
        const val PAGE_SIZE = 6
    }
}
