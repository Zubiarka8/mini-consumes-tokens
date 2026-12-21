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
        val next = safePath(form["next"], "/cart")
        changeCart(call, next, form["productId"], form["quantity"], allowZero = false, flashOk = "Added to your cart.") { user, productId, quantity ->
            if (user != null) call.services.cart.add(user, productId, quantity)
            else call.updateSession { it.copy(cart = GuestCart.format(call.services.cart.addGuest(GuestCart.parse(it.cart), productId, quantity))) }
        }
    }

    post("/cart/update") {
        val form = call.form()
        changeCart(call, "/cart", form["productId"], form["quantity"], allowZero = true, flashOk = "Cart updated.") { user, productId, quantity ->
            if (user != null) call.services.cart.set(user, productId, quantity)
            else call.updateSession { it.copy(cart = GuestCart.format(call.services.cart.setGuest(GuestCart.parse(it.cart), productId, quantity))) }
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

private suspend fun changeCart(
    call: ApplicationCall, next: String, productId: String?, quantity: String?, allowZero: Boolean, flashOk: String, apply: (example.storefront.data.User?, Int, Int) -> Unit,
) {
    val id = productId?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)
    try {
        val qty = Rules.quantity(quantity.orEmpty(), allowZero) ?: throw StoreException(if (allowZero) "Enter a whole number." else Rules.QUANTITY_MESSAGE, "quantity")
        apply(call.currentUser(), id, qty)
        call.flash(status = flashOk)
    } catch (e: StoreException) {
        call.flash(error = e.message.orEmpty())
    }
    call.redirectTo(next)
}

private suspend fun cartPage(call: ApplicationCall) {
    val user = call.currentUser()
    val lines = if (user != null) call.services.cart.lines(user.id) else call.services.cart.guestLines(GuestCart.parse(call.session().cart))
    call.render("cart.ftl", HttpStatusCode.OK, "lines" to lines, "quote" to call.services.pricing.quote(user, lines, null))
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
