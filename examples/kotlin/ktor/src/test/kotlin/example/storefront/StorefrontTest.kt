package example.storefront

import example.storefront.data.Db
import example.storefront.data.OrderStatus
import example.storefront.data.StoreException
import example.storefront.service.ReturnStatus
import io.ktor.client.HttpClient
import io.ktor.client.plugins.cookies.HttpCookies
import io.ktor.client.request.forms.submitForm
import io.ktor.client.request.get
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpStatusCode
import io.ktor.http.parameters
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import java.nio.file.Files
import java.time.Duration
import java.time.Instant
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private const val PASSWORD = "12345678"
private const val ALICE = "alice@storefront.example"
private const val BRUNO = "bruno@storefront.example"
private const val MARIA = "maria.manager@storefront.example"
private const val SAM = "sam.support@storefront.example"
private const val CARD = "4242 4242 4242 4242"
private val REAL: String = String(charArrayOf('r'))

/** Functional tests: each one runs the real routes and templates over its own seeded SQLite file. */
class StorefrontTest {
    private fun withApp(block: suspend ApplicationTestBuilder.(Services) -> Unit) {
        val services = Services(Files.createTempDirectory("ktor-storefront")).also { it.seed.run(PASSWORD) }
        testApplication {
            application { storefront(services) }
            block(services)
        }
    }

    private fun ApplicationTestBuilder.browser(): HttpClient = createClient { install(HttpCookies); followRedirects = false }

    private suspend fun HttpClient.token(path: String = "/login"): String =
        Regex("name=\"_csrf\" value=\"([^\"]+)\"").find(get(path).bodyAsText())!!.groupValues[1]

    /** Posts a form with the session's own token; [token] overrides it (a null [token] sends none). */
    private suspend fun HttpClient.send(path: String, vararg fields: Pair<String, String>, token: String? = REAL): HttpResponse {
        val sent = if (token === REAL) token() else token
        return submitForm(path, parameters { sent?.let { append("_csrf", it) }; fields.forEach { (k, v) -> append(k, v) } })
    }

    private suspend fun HttpClient.login(email: String, password: String = PASSWORD) = send("/login", "email" to email, "password" to password)

    private suspend fun ApplicationTestBuilder.signedIn(email: String): HttpClient = browser().also { assertEquals(HttpStatusCode.Found, it.login(email).status) }

    private fun Services.stock(slug: String) = db.one("SELECT Stock FROM Products WHERE Slug = ?", slug) { it.getInt(1) }!!
    private fun Services.id(slug: String) = db.one("SELECT Id FROM Products WHERE Slug = ?", slug) { it.getInt(1) }!!
    private fun Services.count(table: String) = db.one("SELECT COUNT(*) FROM $table") { it.getInt(1) }!!
    private fun Services.user(email: String) = accounts.findByEmail(email)!!

    private fun Services.assertStockMatchesMovements() {
        val mismatches = db.read(
            "SELECT p.Slug FROM Products p LEFT JOIN StockMovements m ON m.ProductId = p.Id GROUP BY p.Id HAVING p.Stock <> COALESCE(SUM(m.Delta), 0)",
        ) { it.getString(1) }
        assertTrue(mismatches.isEmpty(), "stock differs from its movements for $mismatches")
    }

    private suspend fun HttpClient.checkout(s: Services, email: String, key: String, card: String = CARD, coupon: String = ""): HttpResponse =
        send("/checkout", "addressId" to "${s.accounts.addresses(s.user(email).id).first().id}", "card" to card, "key" to key, "couponCode" to coupon)

    // --- seed and catalog ---------------------------------------------------------------------

    @Test
    fun `seed is repeatable and refuses a password that is not digits`() = withApp { s ->
        s.seed.run("87654321")
        assertEquals(listOf(3, 12, 2, 4, 2, 4, 1), listOf("Categories", "Products", "Plans", "Coupons", "ReturnPolicies", "Users", "Orders").map { s.count(it) })
        assertEquals(1, s.db.one("SELECT COUNT(*) FROM ReturnPolicies WHERE Active = 1") { it.getInt(1) })
        assertNotNull(s.accounts.authenticate(ALICE, "87654321"))
        assertEquals(null, s.accounts.authenticate(ALICE, PASSWORD))
        assertFailsWith<StoreException> { s.seed.run("abc12345") }
        s.assertStockMatchesMovements()
    }

    @Test
    fun `catalog filters search sort and paginate and the product page shows stock and gallery`() = withApp {
        val guest = browser()
        val all = guest.get("/").bodyAsText()
        assertTrue("Dot Grid Notebook" in all && "page=2" in all)
        assertTrue("Out of stock" !in guest.get("/?inStock=1&category=stationery").bodyAsText())
        assertTrue("Out of stock" in guest.get("/?category=stationery").bodyAsText())
        val found = guest.get("/?q=mug").bodyAsText()
        assertTrue("Enamel Mug" in found && "Fountain Pen" !in found)
        val byPrice = guest.get("/?sort=price-desc").bodyAsText()
        assertTrue("Compact Tent" in byPrice && "Dot Grid Notebook" !in byPrice, "the dearest items come first")
        val product = guest.get("/products/enamel-mug").bodyAsText()
        assertTrue("28 in stock" in product && "/img/photos/enamel-mug-2.jpg" in product && "White enamel mug" in product)
        assertEquals(HttpStatusCode.NotFound, guest.get("/products/nothing-here").status)
        assertEquals(HttpStatusCode.OK, guest.get("/css/store.css").status)
        assertEquals(HttpStatusCode.OK, guest.get("/img/placeholder.svg").status)
    }

    // --- accounts and forms -------------------------------------------------------------------

    @Test
    fun `registration shows each error on the page and keeps input`() = withApp { s ->
        val c = browser()
        val empty = c.send("/register", "name" to "", "email" to "", "password" to "", "confirm" to "")
        assertEquals(HttpStatusCode.UnprocessableEntity, empty.status)
        val html = empty.bodyAsText()
        for (message in listOf("Enter your name.", "Enter your email address.", "Enter a password.")) assertTrue(message in html, message)
        assertTrue("id=\"form-summary\" role=\"alert\"" in html && "aria-invalid=\"true\"" in html && "aria-describedby=\"email-error\"" in html)

        val bad = c.send("/register", "name" to "Dana", "email" to "dana@", "password" to "abc12345", "confirm" to "x").bodyAsText()
        assertTrue("Enter a valid email address, like name@example.com." in bad && "Use 8 to 64 digits (0-9) only" in bad && "The two passwords do not match." in bad)
        assertTrue("value=\"Dana\"" in bad && "value=\"dana@\"" in bad)
        assertTrue("abc12345" !in bad, "passwords are never echoed")

        assertTrue("Use 8 to 64 digits" in c.send("/register", "name" to "Dana", "email" to "dana@example.com", "password" to "1234567", "confirm" to "1234567").bodyAsText())
        assertTrue("already exists" in c.send("/register", "name" to "Al", "email" to ALICE, "password" to PASSWORD, "confirm" to PASSWORD).bodyAsText())
        assertEquals(4, s.count("Users"))

        val ok = c.send("/register", "name" to "Dana", "email" to "dana@example.com", "password" to "00001234", "confirm" to "00001234")
        assertEquals(HttpStatusCode.Found, ok.status)
        assertNotNull(s.accounts.authenticate("dana@example.com", "00001234"), "leading zeros survive")
    }

    @Test
    fun `login failures are visible and generic`() = withApp {
        val c = browser()
        val format = c.login("not-an-email", "")
        assertEquals(HttpStatusCode.UnprocessableEntity, format.status)
        val formatHtml = format.bodyAsText()
        assertTrue("Enter a valid email address" in formatHtml && "Enter your password." in formatHtml)

        val wrong = c.login(ALICE, "00000000")
        val unknown = c.login("nobody@storefront.example", PASSWORD)
        assertEquals(HttpStatusCode.Unauthorized, wrong.status)
        assertEquals(wrong.status, unknown.status)
        val wrongHtml = wrong.bodyAsText()
        assertTrue("Email or password is incorrect." in wrongHtml && "Email or password is incorrect." in unknown.bodyAsText())
        assertTrue("value=\"$ALICE\"" in wrongHtml && "00000000" !in wrongHtml)

        assertEquals(HttpStatusCode.Found, c.login(ALICE).status)
        assertTrue("Alice" in c.get("/profile").bodyAsText())
    }

    @Test
    fun `addresses keep exactly one default`() = withApp { s ->
        val c = signedIn(ALICE)
        val rejected = c.send("/profile/addresses", "line1" to "", "city" to "Portville", "postalCode" to "")
        assertEquals(HttpStatusCode.UnprocessableEntity, rejected.status)
        assertTrue("Enter the street address." in rejected.bodyAsText())
        assertEquals(HttpStatusCode.Found, c.send("/profile/addresses", "line1" to "3 Mill Road", "city" to "Portville", "postalCode" to "40100").status)
        val second = s.accounts.addresses(s.user(ALICE).id).first { !it.primary }
        assertEquals(HttpStatusCode.Found, c.send("/profile/addresses/${second.id}/default").status)
        assertEquals(listOf(second.id), s.accounts.addresses(s.user(ALICE).id).filter { it.primary }.map { it.id })
        val brunoAddress = s.accounts.addresses(s.user(BRUNO).id).first().id
        assertEquals(HttpStatusCode.UnprocessableEntity, c.send("/profile/addresses/$brunoAddress/default").status)
    }

    // --- authorization ------------------------------------------------------------------------

    @Test
    fun `roles decide who sees what`() = withApp { s ->
        val guest = browser()
        val redirect = guest.get("/orders")
        assertEquals(HttpStatusCode.Found, redirect.status)
        assertTrue(redirect.headers["Location"]!!.startsWith("/login?returnUrl="))
        assertEquals(HttpStatusCode.Found, guest.get("/admin/orders").status)
        assertEquals(HttpStatusCode.Found, guest.get("/favorites").status)

        val order = s.orders.forUser(s.user(ALICE).id).first()
        val bruno = signedIn(BRUNO)
        assertEquals(HttpStatusCode.Forbidden, bruno.get("/orders/${order.id}").status)
        assertEquals(HttpStatusCode.Forbidden, bruno.send("/orders/${order.id}/cancel").status)
        assertEquals(HttpStatusCode.Forbidden, bruno.get("/admin/orders").status)
        assertEquals(HttpStatusCode.NotFound, bruno.get("/orders/9999").status)

        val alice = signedIn(ALICE)
        assertEquals(HttpStatusCode.OK, alice.get("/orders/${order.id}").status)
        assertEquals(HttpStatusCode.Forbidden, alice.get("/admin/returns").status)

        val sam = signedIn(SAM)
        assertEquals(HttpStatusCode.OK, sam.get("/orders/${order.id}").status)
        assertEquals(HttpStatusCode.OK, sam.get("/admin/orders").status)
        assertEquals(HttpStatusCode.Forbidden, sam.get("/admin/products").status)
        assertEquals(HttpStatusCode.Forbidden, sam.get("/admin/returns").status)
        assertEquals(HttpStatusCode.Forbidden, sam.send("/orders/${order.id}/return", "qty-1" to "1").status)

        val maria = signedIn(MARIA)
        for (page in listOf("/admin/orders", "/admin/products", "/admin/returns", "/admin/promotions")) assertEquals(HttpStatusCode.OK, maria.get(page).status, page)
    }

    @Test
    fun `a post without the session token is refused and writes nothing`() = withApp { s ->
        val c = signedIn(ALICE)
        assertEquals(HttpStatusCode.Forbidden, c.send("/cart/add", "productId" to "1", "quantity" to "1", token = "forged").status)
        assertEquals(HttpStatusCode.Forbidden, c.send("/cart/add", "productId" to "1", "quantity" to "1", token = null).status)
        assertEquals(0, s.count("CartItems"))
        val fresh = browser()
        val oldToken = fresh.token()
        assertEquals(HttpStatusCode.Found, fresh.login(BRUNO).status)
        assertEquals(HttpStatusCode.Forbidden, fresh.send("/cart/add", "productId" to "1", "quantity" to "1", token = oldToken).status, "the token from before login is useless")
    }

    // --- favorites and cart -------------------------------------------------------------------

    @Test
    fun `favorites are stored per account`() = withApp { s ->
        assertTrue("Log in to save favorites" in browser().get("/").bodyAsText())
        val c = signedIn(ALICE)
        val mug = s.id("enamel-mug")
        assertEquals(HttpStatusCode.Found, c.send("/favorites/$mug", "next" to "/products/enamel-mug").status)
        assertTrue("Remove from favorites" in c.get("/products/enamel-mug").bodyAsText())
        assertTrue("Enamel Mug" in c.get("/favorites").bodyAsText())
        assertTrue("Enamel Mug" !in signedIn(BRUNO).get("/favorites").bodyAsText())
        c.send("/favorites/$mug/remove")
        assertEquals(0, s.count("Favorites"))
    }

    @Test
    fun `cart rejections are 422 pages with the message on the field and the submitted value kept`() = withApp { s ->
        val c = browser()
        val tent = s.id("compact-tent")
        suspend fun add(id: Int, qty: String) = c.send("/cart/add", "productId" to "$id", "quantity" to qty, "next" to "/")
        // A malformed quantity is bound to the quantity input, with the accessible markup and the typed text kept.
        val bad = add(tent, "abc")
        assertEquals(HttpStatusCode.UnprocessableEntity, bad.status)
        val html = bad.bodyAsText()
        assertTrue(Regex("id=\"qty-$tent-error\"[^>]*>Enter a number from 1 to 99\\.<").containsMatchIn(html), "message sits in the field's own slot")
        val input = Regex("<input[^>]*id=\"qty-$tent\"[^>]*>").find(html)!!.value
        assertTrue("value=\"abc\"" in input && "aria-describedby=\"qty-$tent-error\"" in input && "aria-invalid=\"true\"" in input, input)
        assertTrue("id=\"form-summary\" role=\"alert\"" in html && "data-for=\"qty-$tent\"" in html)
        val tooMany = add(tent, "5")
        assertEquals(HttpStatusCode.UnprocessableEntity, tooMany.status)
        assertTrue("Only 2 of Compact Tent in stock." in tooMany.bodyAsText() && "value=\"5\"" in tooMany.bodyAsText())
        // Rules without a field go to the summary, still as a 422.
        val soldOut = add(s.id("brass-pencil-case"), "1")
        assertEquals(HttpStatusCode.UnprocessableEntity, soldOut.status)
        assertTrue("Brass Pencil Case is out of stock." in soldOut.bodyAsText())
        val members = add(s.id("archival-ink-set"), "1")
        assertEquals(HttpStatusCode.UnprocessableEntity, members.status)
        assertTrue("Archival Ink Set is for members only." in members.bodyAsText())
        // The rejected page's own form still works: its redirect target is the product, not the POST address.
        assertTrue("name=\"next\" value=\"/products/compact-tent\"" in html)
        // Success keeps redirecting, and a second add counts what the cart holds.
        assertEquals(HttpStatusCode.Found, add(tent, "2").status)
        val again = add(tent, "1")
        assertEquals(HttpStatusCode.UnprocessableEntity, again.status)
        assertTrue("Only 2 of Compact Tent in stock." in again.bodyAsText())
        assertEquals(0, s.count("CartItems"), "a guest cart never touches the database")
    }

    @Test
    fun `a rejected cart update shows the message on that line and keeps the typed value`() = withApp { s ->
        val c = signedIn(ALICE)
        val notebook = s.id("dot-grid-notebook")
        val pen = s.id("fountain-pen")
        c.send("/cart/add", "productId" to "$notebook", "quantity" to "3", "next" to "/")
        c.send("/cart/add", "productId" to "$pen", "quantity" to "1", "next" to "/")
        val r = c.send("/cart/update", "productId" to "$notebook", "quantity" to "500")
        assertEquals(HttpStatusCode.UnprocessableEntity, r.status)
        val html = r.bodyAsText()
        assertTrue(Regex("id=\"quantity-$notebook-error\"[^>]*>Enter a whole number\\.<").containsMatchIn(html))
        assertTrue(Regex("<input[^>]*id=\"quantity-$notebook\"[^>]*value=\"500\"").containsMatchIn(html) && "aria-invalid=\"true\"" in html)
        assertTrue(Regex("<input[^>]*id=\"quantity-$pen\"[^>]*aria-invalid").containsMatchIn(html).not(), "the other line stays valid")
        assertEquals(3, s.cart.lines(s.user(ALICE).id).first { it.product.id == notebook }.quantity)
        val over = c.send("/cart/update", "productId" to "$pen", "quantity" to "99")
        assertEquals(HttpStatusCode.UnprocessableEntity, over.status)
        assertTrue("Only 12 of Fountain Pen in stock." in over.bodyAsText())
        assertEquals(HttpStatusCode.Found, c.send("/cart/update", "productId" to "$notebook", "quantity" to "4").status)
    }

    @Test
    fun `a rejected return binds the message to its own quantity input`() = withApp { s ->
        val alice = signedIn(ALICE)
        val order = s.orders.forUser(s.user(ALICE).id).single()
        val mug = order.lines.first { it.productName == "Enamel Mug" }
        val notebook = order.lines.first { it.productName == "Dot Grid Notebook" }
        val r = alice.send("/orders/${order.id}/return", "qty-${mug.id}" to "3", "qty-${notebook.id}" to "1")
        assertEquals(HttpStatusCode.UnprocessableEntity, r.status)
        val html = r.bodyAsText()
        assertTrue(Regex("id=\"qty-${mug.id}-error\"[^>]*>You can return at most 2 of Enamel Mug\\.<").containsMatchIn(html))
        assertTrue(Regex("<input[^>]*id=\"qty-${mug.id}\"[^>]*value=\"3\"[^>]*aria-describedby=\"qty-${mug.id}-error\"[^>]*aria-invalid=\"true\"").containsMatchIn(html))
        assertTrue(Regex("<input[^>]*id=\"qty-${notebook.id}\"[^>]*aria-invalid").containsMatchIn(html).not() && "id=\"qty-${notebook.id}\"" in html)
        assertTrue("data-for=\"qty-${mug.id}\"" in html)
        assertTrue("value=\"1\"" in html, "the other typed value is kept")
        val text = alice.send("/orders/${order.id}/return", "qty-${mug.id}" to "x").bodyAsText()
        assertTrue(Regex("id=\"qty-${mug.id}-error\"[^>]*>Enter a whole number\\.<").containsMatchIn(text))
        val none = alice.send("/orders/${order.id}/return", "qty-${mug.id}" to "0", "qty-${notebook.id}" to "0").bodyAsText()
        assertTrue(Regex("id=\"qty-${mug.id}-error\"[^>]*>Choose at least one item to return\\.<").containsMatchIn(none))
        assertEquals(0, s.count("ReturnRequests"))
        assertEquals(0, s.orders.find(order.id)!!.lines.sumOf { it.returnedQuantity })
    }

    @Test
    fun `rejected cancel restock and shipment actions are 422 pages and write nothing`() = withApp { s ->
        val order = s.orders.forUser(s.user(ALICE).id).single()
        val alice = signedIn(ALICE)
        val cancel = alice.send("/orders/${order.id}/cancel")
        assertEquals(HttpStatusCode.UnprocessableEntity, cancel.status)
        assertTrue("This order can no longer be cancelled." in cancel.bodyAsText())
        assertEquals(OrderStatus.DELIVERED, s.orders.find(order.id)!!.status)
        val maria = signedIn(MARIA)
        val pencilCase = s.id("brass-pencil-case")
        val restock = maria.send("/admin/products/$pencilCase/restock", "quantity" to "-3")
        assertEquals(HttpStatusCode.UnprocessableEntity, restock.status)
        val html = restock.bodyAsText()
        assertTrue(Regex("id=\"restock-$pencilCase-error\"[^>]*>Enter a number from 1 to 10000\\.<").containsMatchIn(html))
        assertTrue(Regex("<input[^>]*id=\"restock-$pencilCase\"[^>]*value=\"-3\"[^>]*aria-invalid=\"true\"").containsMatchIn(html))
        assertEquals(0, s.stock("brass-pencil-case"))
        val advance = signedIn(SAM).send("/admin/orders/${order.id}/advance")
        assertEquals(HttpStatusCode.UnprocessableEntity, advance.status)
        assertTrue("cannot move on" in advance.bodyAsText())
        assertEquals(4, s.orders.find(order.id)!!.events.size)
    }

    @Test
    fun `guest cart merges into the account cart on login capped at stock`() = withApp { s ->
        val bottle = s.id("trail-water-bottle")
        val tent = s.id("compact-tent")
        s.cart.add(s.user(ALICE), bottle, 24)
        val c = browser()
        c.send("/cart/add", "productId" to "$bottle", "quantity" to "5", "next" to "/")
        c.send("/cart/add", "productId" to "$tent", "quantity" to "1", "next" to "/")
        assertEquals(HttpStatusCode.Found, c.login(ALICE).status)
        assertEquals(mapOf(bottle to 25, tent to 1), s.cart.lines(s.user(ALICE).id).associate { it.product.id to it.quantity })
        assertTrue("Cart (26)" in c.get("/cart").bodyAsText())
    }

    @Test
    fun `cart updates remove and empty`() = withApp { s ->
        val c = signedIn(ALICE)
        val notebook = s.id("dot-grid-notebook")
        c.send("/cart/add", "productId" to "$notebook", "quantity" to "3", "next" to "/")
        c.send("/cart/update", "productId" to "$notebook", "quantity" to "5")
        assertEquals(5, s.cart.lines(s.user(ALICE).id).single().quantity)
        c.send("/cart/update", "productId" to "$notebook", "quantity" to "500")
        assertEquals(5, s.cart.lines(s.user(ALICE).id).single().quantity)
        c.send("/cart/update", "productId" to "$notebook", "quantity" to "0")
        assertEquals(0, s.count("CartItems"))
        c.send("/cart/add", "productId" to "$notebook", "quantity" to "1", "next" to "/")
        c.send("/cart/empty")
        assertEquals(0, s.count("CartItems"))
    }

    // --- checkout, orders, shipping -----------------------------------------------------------

    @Test
    fun `checkout reserves stock once per idempotency key and records the movement`() = withApp { s ->
        val c = signedIn(BRUNO)
        c.send("/cart/add", "productId" to "${s.id("fountain-pen")}", "quantity" to "2", "next" to "/")
        assertTrue("Pay " in c.get("/checkout").bodyAsText())
        val first = c.checkout(s, BRUNO, "key-1")
        assertEquals(HttpStatusCode.Found, first.status)
        val again = c.checkout(s, BRUNO, "key-1")
        assertEquals(first.headers["Location"], again.headers["Location"], "a retry returns the first order")
        assertEquals(2, s.count("Orders"))
        assertEquals(10, s.stock("fountain-pen"))
        val order = s.orders.forUser(s.user(BRUNO).id).single()
        // Plus member: 10% off 5600 = 560, free shipping.
        assertEquals(listOf(5600L, 560L, 0L, 5040L), listOf(order.subtotalCents, order.discountCents, order.shippingCents, order.totalCents))
        assertEquals(2, s.db.one("SELECT -Delta FROM StockMovements WHERE Reason = 'sale' AND Reference = ?", "user ${s.user(BRUNO).id}") { it.getInt(1) })
        assertEquals(0, s.count("CartItems"))
        assertTrue(Files.exists(s.dataDir.resolve("mail/order-${order.id}.txt")))
        s.assertStockMatchesMovements()
    }

    @Test
    fun `a declined card and a bad card number roll everything back`() = withApp { s ->
        val c = signedIn(ALICE)
        c.send("/cart/add", "productId" to "${s.id("pour-over-kettle")}", "quantity" to "1", "next" to "/")
        val declined = c.checkout(s, ALICE, "key-declined", "4000 0000 0000 0002", "WELCOME10")
        assertEquals(HttpStatusCode.UnprocessableEntity, declined.status)
        val declinedHtml = declined.bodyAsText()
        assertTrue("Your card was declined." in declinedHtml && "value=\"WELCOME10\"" in declinedHtml && "4000" !in declinedHtml)
        assertEquals(8, s.stock("pour-over-kettle"))
        assertEquals(1, s.cart.lines(s.user(ALICE).id).size)
        assertEquals(1, s.count("Orders"))
        assertEquals(0, s.db.one("SELECT Redemptions FROM Coupons WHERE Code = 'WELCOME10'") { it.getInt(1) })

        assertTrue("Enter a 16-digit card number." in c.checkout(s, ALICE, "key-bad", "1234").bodyAsText())
        assertEquals(1, s.count("Orders"))
        assertEquals(HttpStatusCode.Found, c.checkout(s, ALICE, "key-ok").status)
        assertEquals(7, s.stock("pour-over-kettle"))
    }

    @Test
    fun `each coupon rule has its own message and a valid coupon is used once`() = withApp { s ->
        val c = signedIn(ALICE)
        val pen = "${s.id("fountain-pen")}"
        c.send("/cart/add", "productId" to pen, "quantity" to "1", "next" to "/")
        val cases = mapOf(
            "NOPE" to "That coupon code does not exist.", "EXPIRED5" to "That coupon has expired.", "PLUS15" to "That coupon is for members only.",
            "BIG20" to "Spend at least \$100.00 to use that coupon.",
        )
        for ((code, message) in cases) {
            val r = c.checkout(s, ALICE, "key-$code", coupon = code)
            assertEquals(HttpStatusCode.UnprocessableEntity, r.status, code)
            assertTrue(message in r.bodyAsText(), code)
        }
        assertEquals(HttpStatusCode.Found, c.checkout(s, ALICE, "key-welcome", coupon = "WELCOME10").status)
        c.send("/cart/add", "productId" to pen, "quantity" to "1", "next" to "/")
        assertTrue("You have already used that coupon." in c.checkout(s, ALICE, "key-welcome-2", coupon = "WELCOME10").bodyAsText())
        assertEquals(1, s.db.one("SELECT Redemptions FROM Coupons WHERE Code = 'WELCOME10'") { it.getInt(1) })
    }

    @Test
    fun `cancellation releases stock and refunds in full only before dispatch`() = withApp { s ->
        val c = signedIn(BRUNO)
        val sam = signedIn(SAM)
        val board = s.id("walnut-cutting-board")
        suspend fun order(key: String): Int {
            c.send("/cart/add", "productId" to "$board", "quantity" to "2", "next" to "/")
            return c.checkout(s, BRUNO, key).headers["Location"]!!.substringAfterLast("/").toInt()
        }
        val first = order("k1")
        assertEquals(3, s.stock("walnut-cutting-board"))
        assertEquals(HttpStatusCode.Found, c.send("/orders/$first/cancel").status)
        val cancelled = s.orders.find(first)!!
        assertEquals(OrderStatus.CANCELLED, cancelled.status)
        assertEquals(cancelled.totalCents, cancelled.refundedCents)
        assertEquals(5, s.stock("walnut-cutting-board"))
        c.send("/orders/$first/cancel")
        assertEquals(5, s.stock("walnut-cutting-board"), "a second cancellation releases nothing")

        val second = order("k2")
        sam.send("/admin/orders/$second/advance")
        sam.send("/admin/orders/$second/advance")
        assertEquals(OrderStatus.IN_TRANSIT, s.orders.find(second)!!.status)
        assertEquals("TRK%08d".format(second), s.orders.find(second)!!.trackingNumber)
        c.send("/orders/$second/cancel")
        assertEquals(OrderStatus.IN_TRANSIT, s.orders.find(second)!!.status)
        assertEquals(3, s.stock("walnut-cutting-board"))
        s.assertStockMatchesMovements()
    }

    @Test
    fun `shipments move forward only and every move is a tracking event`() = withApp { s ->
        val sam = signedIn(SAM)
        val order = s.orders.forUser(s.user(ALICE).id).single()
        assertEquals(OrderStatus.DELIVERED, order.status)
        assertEquals(4, order.events.size)
        sam.send("/admin/orders/${order.id}/advance")
        assertEquals(4, s.orders.find(order.id)!!.events.size)
        assertFailsWith<StoreException> { s.orders.advance(order.id) }
        val list = sam.get("/admin/orders?status=Delivered").bodyAsText()
        assertTrue("#${order.id}" in list && "alice@" in list)
        assertTrue("No orders match." in sam.get("/admin/orders?q=nobody").bodyAsText())
    }

    // --- returns ------------------------------------------------------------------------------

    @Test
    fun `a partial return refunds pro rata minus the fee and approval restocks`() = withApp { s ->
        val alice = signedIn(ALICE)
        val order = s.orders.forUser(s.user(ALICE).id).single()
        val mugLine = order.lines.first { it.productName == "Enamel Mug" }
        val stockBefore = s.stock("enamel-mug")

        val tooMany = alice.send("/orders/${order.id}/return", "qty-${mugLine.id}" to "3")
        assertEquals(HttpStatusCode.UnprocessableEntity, tooMany.status)
        assertTrue("You can return at most 2 of Enamel Mug." in tooMany.bodyAsText())
        assertTrue("Choose at least one item to return." in alice.send("/orders/${order.id}/return", "qty-${mugLine.id}" to "0").bodyAsText())
        assertEquals(0, s.count("ReturnRequests"))

        assertEquals(HttpStatusCode.Found, alice.send("/orders/${order.id}/return", "qty-${mugLine.id}" to "1").status)
        val request = s.returns.pending().single()
        // 1200 of goods, no discount on the sample order, 10% restocking fee: 1080.
        assertEquals(1080L, request.refundCents)
        assertEquals(stockBefore, s.stock("enamel-mug"), "stock waits for approval")

        assertEquals(HttpStatusCode.Forbidden, alice.send("/admin/returns/${request.id}/approve").status)
        val maria = signedIn(MARIA)
        assertTrue("Enamel Mug" in maria.get("/admin/returns").bodyAsText())
        assertEquals(HttpStatusCode.Found, maria.send("/admin/returns/${request.id}/approve").status)
        assertEquals(stockBefore + 1, s.stock("enamel-mug"))
        assertEquals(1080L, s.orders.find(order.id)!!.refundedCents)
        assertEquals(ReturnStatus.APPROVED, s.returns.forOrder(order.id).single().status)
        maria.send("/admin/returns/${request.id}/approve")
        assertEquals(stockBefore + 1, s.stock("enamel-mug"), "a decided return cannot be approved twice")

        // One mug is left to return: asking for two is refused, and a rejection frees the quantity again.
        assertEquals(HttpStatusCode.UnprocessableEntity, alice.send("/orders/${order.id}/return", "qty-${mugLine.id}" to "2").status)
        alice.send("/orders/${order.id}/return", "qty-${mugLine.id}" to "1")
        maria.send("/admin/returns/${s.returns.pending().single().id}/reject")
        assertEquals(1, s.orders.find(order.id)!!.lines.first { it.id == mugLine.id }.returnedQuantity)
        s.assertStockMatchesMovements()
    }

    @Test
    fun `returns need a delivered order inside the window of the stored policy`() = withApp { s ->
        val order = s.orders.forUser(s.user(ALICE).id).single()
        val line = order.lines.first()
        s.db.update("UPDATE Orders SET DeliveredAt = ? WHERE Id = ?", Instant.now().minus(Duration.ofDays(20)).toString(), order.id)
        // Policy 1 (14 days) becomes the active one, but the order keeps policy 2 (30 days), so day 20 is still inside.
        s.db.update("UPDATE ReturnPolicies SET Active = CASE Version WHEN 1 THEN 1 ELSE 0 END")
        assertNotNull(s.returns.request(order.id, mapOf(line.id to 1)))
        s.db.update("UPDATE Orders SET DeliveredAt = ? WHERE Id = ?", Instant.now().minus(Duration.ofDays(31)).toString(), order.id)
        assertEquals("The 30-day return window has closed.", assertFailsWith<StoreException> { s.returns.request(order.id, mapOf(line.id to 1)) }.message)
        s.db.update("UPDATE Orders SET Status = 'Packed' WHERE Id = ?", order.id)
        assertEquals("Only delivered orders can be returned.", assertFailsWith<StoreException> { s.returns.request(order.id, mapOf(line.id to 1)) }.message)
    }

    // --- membership and admin -----------------------------------------------------------------

    @Test
    fun `membership unlocks members only products and coupons`() = withApp { s ->
        val c = signedIn(ALICE)
        assertTrue("Enter a 16-digit card number." in c.send("/membership/join", "plan" to "basic", "card" to "42").bodyAsText())
        assertTrue("Your card was declined." in c.send("/membership/join", "plan" to "basic", "card" to "4000 0000 0000 0002").bodyAsText())
        assertEquals(null, s.user(ALICE).plan)
        assertEquals(HttpStatusCode.Found, c.send("/membership/join", "plan" to "plus", "card" to CARD).status)
        assertEquals("plus", s.user(ALICE).plan?.code)
        c.send("/cart/add", "productId" to "${s.id("archival-ink-set")}", "quantity" to "1", "next" to "/")
        assertEquals(1, s.cart.lines(s.user(ALICE).id).size)
        assertEquals("PLUS15", s.pricing.validateCoupon(s.user(ALICE), "PLUS15", 1000).code)
    }

    @Test
    fun `restock adds a movement and rejects bad quantities`() = withApp { s ->
        val maria = signedIn(MARIA)
        val pencilCase = s.id("brass-pencil-case")
        assertEquals(HttpStatusCode.Found, maria.send("/admin/products/$pencilCase/restock", "quantity" to "7").status)
        assertEquals(7, s.stock("brass-pencil-case"))
        maria.send("/admin/products/$pencilCase/restock", "quantity" to "-3")
        maria.send("/admin/products/$pencilCase/restock", "quantity" to "x")
        assertEquals(7, s.stock("brass-pencil-case"))
        assertTrue("Brass Pencil Case" in maria.get("/admin/products?q=pencil").bodyAsText())
        assertTrue("WELCOME10" in maria.get("/admin/promotions").bodyAsText())
        assertEquals(HttpStatusCode.Forbidden, signedIn(ALICE).send("/admin/products/$pencilCase/restock", "quantity" to "1").status)
        s.assertStockMatchesMovements()
    }

    // --- idempotency scope --------------------------------------------------------------------

    @Test
    fun `an idempotency key only finds the order of the customer who placed it`() = withApp { s ->
        val alice = signedIn(ALICE)
        val bruno = signedIn(BRUNO)
        val pen = "${s.id("fountain-pen")}"
        bruno.send("/cart/add", "productId" to pen, "quantity" to "1", "next" to "/")
        val brunoOrder = bruno.checkout(s, BRUNO, "shared-key").headers["Location"]!!
        val orders = s.count("Orders")
        val stock = s.stock("fountain-pen")
        val mails = Files.list(s.dataDir.resolve("mail")).use { it.count() }

        alice.send("/cart/add", "productId" to pen, "quantity" to "1", "next" to "/")
        val aliceOrder = alice.checkout(s, ALICE, "shared-key").headers["Location"]!!
        assertTrue(aliceOrder != brunoOrder, "another customer's key must not return their order")
        assertEquals(orders + 1, s.count("Orders"))
        assertEquals(stock - 1, s.stock("fountain-pen"), "her own order debits her own stock")
        assertEquals(s.user(ALICE).id, s.orders.find(aliceOrder.substringAfterLast("/").toInt())!!.userId)
        assertEquals(s.user(BRUNO).id, s.orders.find(brunoOrder.substringAfterLast("/").toInt())!!.userId)
        assertEquals(mails + 1, Files.list(s.dataDir.resolve("mail")).use { it.count() })
        assertEquals(HttpStatusCode.Forbidden, alice.get(brunoOrder).status)

        // A retry by the owner returns the same order and repeats nothing: no order, debit, movement or email.
        val movements = s.count("StockMovements")
        assertEquals(aliceOrder, alice.checkout(s, ALICE, "shared-key").headers["Location"])
        assertEquals(orders + 1, s.count("Orders"))
        assertEquals(stock - 1, s.stock("fountain-pen"))
        assertEquals(movements, s.count("StockMovements"))
        assertEquals(mails + 1, Files.list(s.dataDir.resolve("mail")).use { it.count() })
        s.assertStockMatchesMovements()
    }

    @Test
    fun `a retry with another customer's key never returns or charges their order`() = withApp { s ->
        val alice = s.user(ALICE)
        val bruno = s.user(BRUNO)
        val seeded = s.orders.forUser(alice.id).single()
        s.cart.add(bruno, s.id("dot-grid-notebook"), 1)
        val placed = s.checkout.placeOrder(bruno.id, s.accounts.addresses(bruno.id).first().id, CARD, "seed-sample-order", null)
        assertTrue(placed.id != seeded.id && placed.userId == bruno.id, "Alice's seed key is not Bruno's key")
        assertEquals(1, s.orders.forUser(alice.id).size)
        // Long keys stay valid, and a retry of one still returns its order once.
        s.cart.add(bruno, s.id("dot-grid-notebook"), 1)
        val longKey = "k".repeat(300)
        val first = s.checkout.placeOrder(bruno.id, s.accounts.addresses(bruno.id).first().id, CARD, longKey, null)
        assertEquals(first.id, s.checkout.placeOrder(bruno.id, s.accounts.addresses(bruno.id).first().id, CARD, longKey, null).id)
        s.assertStockMatchesMovements()
    }

    @Test
    fun `migration 2 keeps every legacy key owner and dependent row and enforces the new scope`() {
        val dir = Files.createDirectories(Files.createTempDirectory("ktor-legacy"))
        val v1 = Db::class.java.getResource("/db/migration/V1__storefront.sql")!!.readText()
        // Legacy keys include lookalikes of any scoped format and a long one; V1 made them globally unique.
        val legacy = listOf(7 to "old-key", 7 to "7:old-key", 8 to "7:7:old-key", 8 to "8:", 7 to "", 8 to "k".repeat(300), 7 to "8:x")
        java.sql.DriverManager.getConnection("jdbc:sqlite:${dir.resolve("store.db")}").use { c ->
            c.createStatement().use { st ->
                st.execute("CREATE TABLE SchemaMigrations (Name TEXT PRIMARY KEY)")
                st.execute("INSERT INTO SchemaMigrations VALUES ('V1__storefront.sql')")
                for (sql in v1.split(";").map { it.trim() }.filter { it.isNotEmpty() }) st.execute(sql)
                for (id in listOf(7, 8)) st.execute("INSERT INTO Users (Id, Email, Name, PasswordHash, Role) VALUES ($id, 'u$id@x.example', 'U', 'x', 'Customer')")
                st.execute("INSERT INTO Categories (Id, Name, Slug) VALUES (1, 'C', 'c')")
                st.execute("INSERT INTO Products (Id, CategoryId, Name, Slug, Description, ShortDescription, PriceCents, Stock, MembersOnly) VALUES (1, 1, 'P', 'p', 'd', 'd', 100, 5, 0)")
                legacy.forEachIndexed { i, (user, key) ->
                    st.execute("INSERT INTO Orders (Id, UserId, IdempotencyKey, Status, SubtotalCents, DiscountCents, ShippingCents, TotalCents, PolicyVersion, PlacedAt, ShipTo, RefundedCents) VALUES (${i + 10}, $user, '$key', 'Pending', 100, 0, 0, 100, 1, 't', 's', 0)")
                    st.execute("INSERT INTO OrderLines (OrderId, ProductId, ProductName, UnitPriceCents, Quantity, ReturnedQuantity) VALUES (${i + 10}, 1, 'P', 100, 1, 0)")
                    st.execute("INSERT INTO TrackingEvents (OrderId, Status, Note, OccurredAt) VALUES (${i + 10}, 'Pending', 'n', 't')")
                }
                st.execute("INSERT INTO ReturnRequests (OrderId, Status, RefundCents, CreatedAt) VALUES (10, 'Requested', 1, 't')")
            }
        }
        val db = Db("jdbc:sqlite:${dir.resolve("store.db")}")
        assertEquals(legacy.mapIndexed { i, (u, k) -> Triple(i + 10, u, k) }, db.read("SELECT Id, UserId, IdempotencyKey FROM Orders ORDER BY Id") { Triple(it.getInt(1), it.getInt(2), it.getString(3)) })
        assertEquals(legacy.size, db.one("SELECT COUNT(*) FROM OrderLines") { it.getInt(1) })
        assertEquals(legacy.size, db.one("SELECT COUNT(*) FROM TrackingEvents") { it.getInt(1) })
        assertEquals(1, db.one("SELECT COUNT(*) FROM ReturnRequests") { it.getInt(1) })
        assertEquals(emptyList(), db.read("PRAGMA foreign_key_check") { it.getString(1) })
        assertEquals(1, db.one("PRAGMA foreign_keys") { it.getInt(1) }, "foreign keys are back on after the migration")
        assertEquals(2, db.one("SELECT COUNT(*) FROM SchemaMigrations") { it.getInt(1) })
        // New scope: the same key for another customer is allowed, a duplicate for one customer is not, and orphans are refused.
        val insert = "INSERT INTO Orders (UserId, IdempotencyKey, Status, SubtotalCents, DiscountCents, ShippingCents, TotalCents, PolicyVersion, PlacedAt, ShipTo, RefundedCents) VALUES (?, ?, 'Pending', 1, 0, 0, 1, 1, 't', 's', 0)"
        db.insert(insert, 8, "old-key")
        assertFailsWith<java.sql.SQLException> { db.insert(insert, 7, "old-key") }
        assertFailsWith<java.sql.SQLException> { db.insert("INSERT INTO OrderLines (OrderId, ProductId, ProductName, UnitPriceCents, Quantity, ReturnedQuantity) VALUES (999, 1, 'P', 1, 1, 0)") }
        // A second start applies nothing again.
        assertEquals(2, Db("jdbc:sqlite:${dir.resolve("store.db")}").one("SELECT COUNT(*) FROM SchemaMigrations") { it.getInt(1) })
    }

    // --- concurrency --------------------------------------------------------------------------

    private fun <T> parallel(tasks: List<() -> T>): List<Result<T>> {
        val pool = Executors.newFixedThreadPool(tasks.size)
        try {
            return pool.invokeAll(tasks.map { task -> Callable { runCatching(task) } }).map { it.get() }
        } finally {
            pool.shutdown()
        }
    }

    @Test
    fun `the last units sell exactly once under parallel checkouts`() = withApp { s ->
        val tent = s.id("compact-tent")
        val buyers = (1..6).map { s.accounts.register("Buyer $it", "buyer$it@example.com", "1000000$it") }
        val addresses = buyers.associate { b ->
            s.cart.add(b, tent, 1)
            s.accounts.addAddress(b.id, "1 Test Way", "Portville", "40100")
            b.id to s.accounts.addresses(b.id).first().id
        }
        val results = parallel(buyers.map { b -> { s.checkout.placeOrder(b.id, addresses.getValue(b.id), CARD, "race-${b.id}", null) } })
        assertEquals(2, results.count { it.isSuccess }, "stock was 2")
        assertEquals(0, s.stock("compact-tent"))
        assertTrue(results.filter { it.isFailure }.all { it.exceptionOrNull() is StoreException })
        s.assertStockMatchesMovements()
    }

    @Test
    fun `parallel retries with one key make one order and parallel adds keep every increment`() = withApp { s ->
        val bruno = s.user(BRUNO)
        val notebook = s.id("dot-grid-notebook")
        parallel((1..20).map { { s.cart.add(bruno, notebook, 1) } }).forEach { it.getOrThrow() }
        assertEquals(20, s.cart.lines(bruno.id).single().quantity)
        val address = s.accounts.addresses(bruno.id).first().id
        val before = s.count("Orders")
        val ids = parallel((1..5).map { { s.checkout.placeOrder(bruno.id, address, CARD, "same-key", null).id } }).map { it.getOrThrow() }
        assertEquals(1, ids.toSet().size)
        assertEquals(before + 1, s.count("Orders"))
        assertEquals(20, 40 - s.stock("dot-grid-notebook") - 1, "one order of 20 notebooks plus the 1 sold by the seed")
        s.assertStockMatchesMovements()
    }

    @Test
    fun `parallel cancellations release stock once`() = withApp { s ->
        val bruno = s.user(BRUNO)
        s.cart.add(bruno, s.id("fountain-pen"), 3)
        val order = s.checkout.placeOrder(bruno.id, s.accounts.addresses(bruno.id).first().id, CARD, "cancel-race", null)
        assertEquals(1, parallel((1..5).map { { s.orders.cancel(order.id) } }).count { it.isSuccess })
        assertEquals(12, s.stock("fountain-pen"))
        s.assertStockMatchesMovements()
    }
}
