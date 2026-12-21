package example.storefront.web

import example.storefront.data.OrderStatus
import example.storefront.data.StoreException
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post

private fun ApplicationCall.id(): Int = parameters["id"]?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)

/** Support sees and advances orders; everything else here is for managers. A rejected action re-renders its list with the message and status 422. */
fun Route.adminRoutes() {
    get("/admin/orders") {
        call.requireStaff()
        ordersPage(call)
    }

    post("/admin/orders/{id}/advance") {
        call.requireStaff()
        call.form()
        try {
            call.services.orders.advance(call.id())
            call.flash(status = "Shipment moved on.")
        } catch (e: StoreException) {
            return@post ordersPage(call, e.asErrors())
        }
        call.redirectTo("/admin/orders")
    }

    get("/admin/products") {
        call.requireManager()
        productsPage(call)
    }

    post("/admin/products/{id}/restock") {
        call.requireManager()
        val form = call.form()
        val id = call.id()
        val raw = form["quantity"].orEmpty()
        try {
            call.services.inventory.restock(id, raw.trim().toIntOrNull() ?: 0)
            call.flash(status = "Stock added.")
        } catch (e: StoreException) {
            return@post productsPage(call, e.asErrors(mapOf("quantity" to "restock-$id")), mapOf("restock-$id" to raw))
        }
        call.redirectTo("/admin/products")
    }

    get("/admin/returns") {
        call.requireManager()
        returnsPage(call)
    }

    post("/admin/returns/{id}/approve") { decide(call, approve = true) }
    post("/admin/returns/{id}/reject") { decide(call, approve = false) }

    get("/admin/promotions") {
        call.requireManager()
        call.render("admin-promotions.ftl", HttpStatusCode.OK, "coupons" to call.services.pricing.coupons(), "policies" to policies(call))
    }
}

private fun statusFor(errors: Map<String, String>) = if (errors.isEmpty()) HttpStatusCode.OK else HttpStatusCode.UnprocessableEntity

private suspend fun ordersPage(call: ApplicationCall, errors: Map<String, String> = emptyMap()) {
    val q = call.request.queryParameters["q"].orEmpty()
    val status = call.request.queryParameters["status"].orEmpty()
    call.reject(
        "admin-orders.ftl", errors, emptyMap(), statusFor(errors),
        "orders" to call.services.orders.search(q, status), "q" to q, "status" to status, "uri" to "/admin/orders",
        "statuses" to listOf(OrderStatus.PENDING, OrderStatus.PACKED, OrderStatus.IN_TRANSIT, OrderStatus.DELIVERED, OrderStatus.CANCELLED),
    )
}

private suspend fun productsPage(call: ApplicationCall, errors: Map<String, String> = emptyMap(), values: Map<String, String> = emptyMap()) {
    val q = call.request.queryParameters["q"].orEmpty()
    call.reject("admin-products.ftl", errors, values, statusFor(errors), "products" to call.services.catalog.all(q), "q" to q, "uri" to "/admin/products")
}

private suspend fun returnsPage(call: ApplicationCall, errors: Map<String, String> = emptyMap()) =
    call.reject("admin-returns.ftl", errors, emptyMap(), statusFor(errors), "returns" to call.services.returns.pending(), "uri" to "/admin/returns")

private suspend fun decide(call: ApplicationCall, approve: Boolean) {
    call.requireManager()
    call.form()
    try {
        if (approve) call.services.returns.approve(call.id()) else call.services.returns.reject(call.id())
        call.flash(status = if (approve) "Return approved and restocked." else "Return rejected.")
    } catch (e: StoreException) {
        return returnsPage(call, e.asErrors())
    }
    call.redirectTo("/admin/returns")
}

private fun policies(call: ApplicationCall) = call.services.db.read("SELECT Version, WindowDays, RestockingFeePercent, Active, Summary FROM ReturnPolicies ORDER BY Version") {
    mapOf("version" to it.getInt(1), "windowDays" to it.getInt(2), "fee" to it.getInt(3), "active" to (it.getInt(4) == 1), "summary" to it.getString(5))
}
