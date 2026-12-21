package example.storefront.web

import example.storefront.data.StoreException
import example.storefront.service.GuestCart
import example.storefront.service.Rules
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import java.util.UUID

fun Route.cartRoutes() {
    get("/cart") { cartPage(call) }

    post("/cart/add") {
        val form = call.form()
        val id = form["productId"]?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)
        val raw = form["quantity"].orEmpty()
        try {
            val quantity = Rules.quantity(raw) ?: throw StoreException(Rules.QUANTITY_MESSAGE, "quantity")
            val user = call.currentUser()
            if (user != null) call.services.cart.add(user, id, quantity)
            else call.updateSession { it.copy(cart = GuestCart.format(call.services.cart.addGuest(GuestCart.parse(it.cart), id, quantity))) }
            call.flash(status = "Added to your cart.")
            call.redirectTo(safePath(form["next"], "/cart"))
        } catch (e: StoreException) {
            // A rejection re-renders the product's own page with the field message and the submitted quantity, and writes nothing.
            val product = call.services.catalog.byId(id) ?: throw HttpError(HttpStatusCode.NotFound)
            val favorites = call.currentUser()?.let { call.services.catalog.favoriteIds(it.id).toList() } ?: emptyList()
            call.reject(
                "product.ftl", e.asErrors(mapOf("quantity" to "qty-$id")), mapOf("productId" to "$id", "qty-$id" to raw), HttpStatusCode.UnprocessableEntity,
                "product" to product, "favorites" to favorites, "uri" to "/products/${product.slug}",
            )
        }
    }

    post("/cart/update") {
        val form = call.form()
        val id = form["productId"]?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)
        val raw = form["quantity"].orEmpty()
        try {
            val quantity = Rules.quantity(raw, allowZero = true) ?: throw StoreException("Enter a whole number.", "quantity")
            val user = call.currentUser()
            if (user != null) call.services.cart.set(user, id, quantity)
            else call.updateSession { it.copy(cart = GuestCart.format(call.services.cart.setGuest(GuestCart.parse(it.cart), id, quantity))) }
            call.flash(status = "Cart updated.")
            call.redirectTo("/cart")
        } catch (e: StoreException) {
            cartPage(call, e.asErrors(mapOf("quantity" to "quantity-$id")), mapOf("quantity-$id" to raw))
        }
    }

    post("/cart/remove") {
        val form = call.form()
        val productId = form["productId"]?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)
        val user = call.currentUser()
        if (user != null) call.services.cart.remove(user.id, productId)
        else call.updateSession { it.copy(cart = GuestCart.format(GuestCart.parse(it.cart) - productId)) }
        call.flash(status = "Item removed.")
        call.redirectTo("/cart")
    }

    post("/cart/empty") {
        call.form()
        val user = call.currentUser()
        if (user != null) call.services.cart.empty(user.id) else call.updateSession { it.copy(cart = "") }
        call.flash(status = "Your cart is empty.")
        call.redirectTo("/cart")
    }

    get("/checkout") {
        val user = call.requireUser()
        if (call.services.cart.lines(user.id).isEmpty()) return@get call.redirectTo("/cart")
        checkoutPage(call, call.request.queryParameters["couponCode"].orEmpty().trim())
    }

    post("/checkout") {
        val user = call.requireUser()
        val form = call.form()
        val coupon = form["couponCode"].orEmpty().trim()
        val values = mapOf("couponCode" to coupon, "addressId" to form["addressId"].orEmpty(), "key" to form["key"].orEmpty())
        val order = try {
            val card = form["card"].orEmpty()
            Rules.card(card)?.let { throw StoreException(it, "card") }
            call.services.checkout.placeOrder(user.id, form["addressId"]?.toIntOrNull() ?: 0, card, form["key"].orEmpty(), coupon)
        } catch (e: StoreException) {
            return@post checkoutPage(call, coupon, e.asErrors(), values, HttpStatusCode.UnprocessableEntity)
        }
        call.flash(status = "Thank you, your order is placed.")
        call.redirectTo("/orders/${order.id}")
    }
}

private suspend fun cartPage(call: ApplicationCall, errors: Map<String, String> = emptyMap(), values: Map<String, String> = emptyMap()) {
    val user = call.currentUser()
    val lines = if (user != null) call.services.cart.lines(user.id) else call.services.cart.guestLines(GuestCart.parse(call.session().cart))
    call.reject(
        "cart.ftl", errors, values, if (errors.isEmpty()) HttpStatusCode.OK else HttpStatusCode.UnprocessableEntity,
        "lines" to lines, "quote" to call.services.pricing.quote(user, lines, null), "uri" to "/cart",
    )
}

private suspend fun checkoutPage(
    call: ApplicationCall, coupon: String, errors: Map<String, String> = emptyMap(), values: Map<String, String> = emptyMap(), status: HttpStatusCode = HttpStatusCode.OK,
) {
    val user = call.requireUser()
    val lines = call.services.cart.lines(user.id)
    var couponError = errors
    // Preview the totals; an invalid coupon shows its own message and the totals without it.
    val quote = try {
        call.services.pricing.quote(user, lines, coupon)
    } catch (e: StoreException) {
        couponError = errors + e.asErrors()
        call.services.pricing.quote(user, lines, null)
    }
    val key = values["key"]?.takeIf { it.isNotEmpty() } ?: UUID.randomUUID().toString()
    val code = if (couponError.isNotEmpty() && status == HttpStatusCode.OK) HttpStatusCode.UnprocessableEntity else status
    call.reject(
        "checkout.ftl", couponError, values + mapOf("couponCode" to coupon, "key" to key), if (couponError.isEmpty()) status else code,
        "lines" to lines, "quote" to quote, "addresses" to call.services.accounts.addresses(user.id),
    )
}
