package example.storefront.service

import example.storefront.data.CouponKind
import example.storefront.data.Db
import example.storefront.data.Roles
import example.storefront.data.StoreException
import java.security.SecureRandom
import java.time.Instant

data class SeedItem(val name: String, val priceCents: Long, val stock: Int, val membersOnly: Boolean)

/** Deterministic fictional data. Safe to run repeatedly; it also resets the demo passwords. */
class Seed(
    private val db: Db, private val accounts: Accounts, private val cart: Cart, private val checkout: Checkout, private val orders: Orders, private val inventory: Inventory,
) {
    /** Seeds with the given password, or a generated all-digit one; returns the password in use. */
    fun run(password: String?): String {
        val effective = if (password.isNullOrBlank()) generate() else password
        if (!Passwords.isValid(effective)) throw StoreException(Passwords.RULE, "password")
        db.tx { catalog(); promotions() }
        user(Roles.MANAGER, "maria.manager@storefront.example", "Maria", null, effective)
        user(Roles.SUPPORT, "sam.support@storefront.example", "Sam", null, effective)
        user(Roles.CUSTOMER, "alice@storefront.example", "Alice", null, effective)
        user(Roles.CUSTOMER, "bruno@storefront.example", "Bruno", "plus", effective)
        sampleOrder()
        return effective
    }

    private fun generate() = (1..12).map { RANDOM.nextInt(10) }.joinToString("")

    private fun catalog() {
        for ((categoryName, items) in ITEMS) {
            val categorySlug = slug(categoryName)
            db.update("INSERT INTO Categories (Name, Slug) VALUES (?, ?) ON CONFLICT (Slug) DO UPDATE SET Name = excluded.Name", categoryName, categorySlug)
            val categoryId = db.one("SELECT Id FROM Categories WHERE Slug = ?", categorySlug) { it.getInt(1) }!!
            for (item in items) {
                val productSlug = slug(item.name)
                val created = db.one("SELECT 1 FROM Products WHERE Slug = ?", productSlug) { 1 } == null
                db.update(
                    """INSERT INTO Products (CategoryId, Name, Slug, Description, ShortDescription, PriceCents, Stock, MembersOnly) VALUES (?, ?, ?, ?, ?, ?, 0, ?)
                       ON CONFLICT (Slug) DO UPDATE SET CategoryId = excluded.CategoryId, Name = excluded.Name, Description = excluded.Description,
                       ShortDescription = excluded.ShortDescription, PriceCents = excluded.PriceCents, MembersOnly = excluded.MembersOnly""",
                    categoryId, item.name, productSlug, "${item.name}, part of our ${categoryName.lowercase()} range.", "${item.name} from the ${categoryName.lowercase()} range.", item.priceCents, item.membersOnly,
                )
                val id = db.one("SELECT Id FROM Products WHERE Slug = ?", productSlug) { it.getInt(1) }!!
                db.update("DELETE FROM ProductImages WHERE ProductId = ?", id)
                PHOTOS[productSlug].orEmpty().forEachIndexed { i, alt ->
                    db.insert("INSERT INTO ProductImages (ProductId, Position, Path, AltText) VALUES (?, ?, ?, ?)", id, i, "/img/photos/$productSlug-${i + 1}.jpg", alt)
                }
                if (created && item.stock > 0) inventory.adjust(id, item.stock, "restock", "seed")
            }
        }
    }

    private fun promotions() {
        plan("basic", "Basic", 399, 5, false)
        plan("plus", "Plus", 799, 10, true)
        // Value is a percent for percent coupons and whole currency units for fixed ones.
        coupon("WELCOME10", CouponKind.Percent, 10, 0, false, FAR_FUTURE, null)
        coupon("PLUS15", CouponKind.Percent, 15, 0, true, FAR_FUTURE, null)
        coupon("BIG20", CouponKind.Fixed, 20, 10_000, false, FAR_FUTURE, 500)
        coupon("EXPIRED5", CouponKind.Fixed, 5, 0, false, Instant.parse("2026-01-31T00:00:00Z"), null)
        policy(1, 14, 0, false, "Unused items can be returned within 14 days of delivery.")
        policy(2, 30, 10, true, "Return within 30 days of delivery; a 10% restocking fee applies.")
    }

    private fun plan(code: String, name: String, fee: Long, percent: Int, freeShipping: Boolean) {
        db.update(
            """INSERT INTO Plans (Code, Name, MonthlyFeeCents, DiscountPercent, FreeShipping) VALUES (?, ?, ?, ?, ?)
               ON CONFLICT (Code) DO UPDATE SET Name = excluded.Name, MonthlyFeeCents = excluded.MonthlyFeeCents, DiscountPercent = excluded.DiscountPercent, FreeShipping = excluded.FreeShipping""",
            code, name, fee, percent, freeShipping,
        )
    }

    private fun coupon(code: String, kind: CouponKind, value: Int, minimum: Long, membersOnly: Boolean, until: Instant, limit: Int?) {
        db.update(
            """INSERT INTO Coupons (Code, Kind, Value, MinSubtotalCents, MembersOnly, ValidFrom, ValidUntil, MaxRedemptions, Redemptions) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0)
               ON CONFLICT (Code) DO UPDATE SET Kind = excluded.Kind, Value = excluded.Value, MinSubtotalCents = excluded.MinSubtotalCents, MembersOnly = excluded.MembersOnly,
               ValidFrom = excluded.ValidFrom, ValidUntil = excluded.ValidUntil, MaxRedemptions = excluded.MaxRedemptions""",
            code, kind.name, value, minimum, membersOnly, EPOCH.toString(), until.toString(), limit,
        )
    }

    private fun policy(version: Int, days: Int, fee: Int, active: Boolean, summary: String) {
        db.update(
            """INSERT INTO ReturnPolicies (Version, WindowDays, RestockingFeePercent, Active, Summary) VALUES (?, ?, ?, ?, ?)
               ON CONFLICT (Version) DO UPDATE SET WindowDays = excluded.WindowDays, RestockingFeePercent = excluded.RestockingFeePercent, Active = excluded.Active, Summary = excluded.Summary""",
            version, days, fee, active, summary,
        )
    }

    private fun user(role: String, email: String, name: String, planCode: String?, password: String) {
        val existing = accounts.findByEmail(email) ?: accounts.register(name, email, password, role)
        accounts.reset(existing.id, role, password, planCode)
        if (accounts.addresses(existing.id).isEmpty()) accounts.addAddress(existing.id, "12 Harbour Street", "Portville", "40100")
    }

    /** One delivered order for Alice, so returns can be tried straight away. */
    private fun sampleOrder() {
        val alice = accounts.findByEmail("alice@storefront.example")!!
        if (orders.forUser(alice.id).isNotEmpty()) return
        cart.add(alice, productId("enamel-mug"), 2)
        cart.add(alice, productId("dot-grid-notebook"), 1)
        val order = checkout.placeOrder(alice.id, accounts.addresses(alice.id).first().id, "4242 4242 4242 4242", "seed-sample-order", null)
        repeat(3) { orders.advance(order.id) }
    }

    private fun productId(slug: String) = db.one("SELECT Id FROM Products WHERE Slug = ?", slug) { it.getInt(1) }!!

    companion object {
        private val RANDOM = SecureRandom()
        val EPOCH: Instant = Instant.parse("2026-01-01T00:00:00Z")
        val FAR_FUTURE: Instant = Instant.parse("2030-01-01T00:00:00Z")

        fun slug(name: String) = name.lowercase().split(" ").filter { it.isNotEmpty() }.joinToString("-")

        val ITEMS: Map<String, List<SeedItem>> = sortedMapOf(
            "Stationery" to listOf(SeedItem("Dot Grid Notebook", 550, 40, false), SeedItem("Fountain Pen", 2800, 12, false), SeedItem("Brass Pencil Case", 1990, 0, false), SeedItem("Archival Ink Set", 3400, 6, true)),
            "Kitchen" to listOf(SeedItem("Enamel Mug", 1200, 30, false), SeedItem("Pour-over Kettle", 4850, 8, false), SeedItem("Walnut Cutting Board", 3900, 5, false), SeedItem("Copper Saucepan", 12900, 3, true)),
            "Outdoors" to listOf(SeedItem("Trail Water Bottle", 1600, 25, false), SeedItem("Wool Beanie", 2200, 18, false), SeedItem("Compact Tent", 18900, 2, false), SeedItem("Field Binoculars", 9500, 4, false)),
        )

        // Alt text per bundled photo in gallery order; credits are in static/img/photos/CREDITS.md.
        val PHOTOS: Map<String, List<String>> = mapOf(
            "dot-grid-notebook" to listOf("Close-up of a spiral notebook binding", "Hand writing in an open notebook"),
            "fountain-pen" to listOf("Close-up of a two-tone fountain pen nib", "Fountain pen writing on paper"),
            "brass-pencil-case" to listOf("Assorted school pencil cases", "Pencil case filled with pencils"),
            "archival-ink-set" to listOf("Old glass inkwell", "Decorative metal inkwell"),
            "enamel-mug" to listOf("White enamel mug", "Enamel mug on a table"),
            "pour-over-kettle" to listOf("Cast iron tea kettle", "Pour-over coffee setup with a kettle"),
            "walnut-cutting-board" to listOf("Wooden cutting board", "Chopping onions on a wooden cutting board"),
            "trail-water-bottle" to listOf("Several reusable water bottles"),
            "wool-beanie" to listOf("Knit cap with a matching loop scarf", "Knit cap with a neck warmer"),
            "compact-tent" to listOf("Dome tent at a lakeside campsite", "Tent pitched beside a mountain trail"),
            "field-binoculars" to listOf("Pair of binoculars", "Compact 8x30 binoculars"),
        )
    }
}
