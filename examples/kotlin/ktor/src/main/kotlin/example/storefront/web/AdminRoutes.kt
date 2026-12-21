package example.storefront.web

import example.storefront.data.OrderStatus
import example.storefront.data.StoreException
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post

private fun ApplicationCall.id(): Int = parameters["id"]?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)

/** Support sees and advances orders; everything else here is for managers. */
fun Route.adminRoutes() {
    get("/admin/orders") {
        call.requireStaff()
        val q = call.request.queryParameters["q"].orEmpty()
        val status = call.request.queryParameters["status"].orEmpty()
        call.render(
            "admin-orders.ftl", HttpStatusCode.OK,
            "orders" to call.services.orders.search(q, status), "q" to q, "status" to status,
            "statuses" to listOf(OrderStatus.PENDING, OrderStatus.PACKED, OrderStatus.IN_TRANSIT, OrderStatus.DELIVERED, OrderStatus.CANCELLED),
        )
    }

    post("/admin/orders/{id}/advance") {
        call.requireStaff()
        call.form()
        try {
            call.services.orders.advance(call.id())
            call.flash(status = "Shipment moved on.")
        } catch (e: StoreException) {
            call.flash(error = e.message.orEmpty())
        }
        call.redirectTo("/admin/orders")
    }

    get("/admin/products") {
        call.requireManager()
        val q = call.request.queryParameters["q"].orEmpty()
        call.render("admin-products.ftl", HttpStatusCode.OK, "products" to call.services.catalog.all(q), "q" to q)
    }

    post("/admin/products/{id}/restock") {
        call.requireManager()
        val form = call.form()
        try {
            call.services.inventory.restock(call.id(), form["quantity"]?.trim()?.toIntOrNull() ?: 0)
            call.flash(status = "Stock added.")
        } catch (e: StoreException) {
            call.flash(error = e.message.orEmpty())
        }
        call.redirectTo("/admin/products")
    }

    get("/admin/returns") {
        call.requireManager()
        call.render("admin-returns.ftl", HttpStatusCode.OK, "returns" to call.services.returns.pending())
    }

    post("/admin/returns/{id}/approve") { decide(call, approve = true) }
    post("/admin/returns/{id}/reject") { decide(call, approve = false) }

    get("/admin/promotions") {
        call.requireManager()
        call.render("admin-promotions.ftl", HttpStatusCode.OK, "coupons" to call.services.pricing.coupons(), "policies" to policies(call))
    }
}

private suspend fun decide(call: ApplicationCall, approve: Boolean) {
    call.requireManager()
    call.form()
    try {
        if (approve) call.services.returns.approve(call.id()) else call.services.returns.reject(call.id())
        call.flash(status = if (approve) "Return approved and restocked." else "Return rejected.")
    } catch (e: StoreException) {
        call.flash(error = e.message.orEmpty())
    }
    call.redirectTo("/admin/returns")
}

private fun policies(call: ApplicationCall) = call.services.db.read("SELECT Version, WindowDays, RestockingFeePercent, Active, Summary FROM ReturnPolicies ORDER BY Version") {
    mapOf("version" to it.getInt(1), "windowDays" to it.getInt(2), "fee" to it.getInt(3), "active" to (it.getInt(4) == 1), "summary" to it.getString(5))
}
