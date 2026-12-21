package example.storefront.web

import example.storefront.data.Order
import example.storefront.data.StoreException
import example.storefront.data.User
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post

/** A customer sees and changes their own orders only; staff may view any order. */
private fun ApplicationCall.orderFor(user: User, mayView: Boolean): Order {
    val order = services.orders.find(parameters["id"]?.toIntOrNull() ?: 0) ?: throw HttpError(HttpStatusCode.NotFound)
    if (order.userId != user.id && !(mayView && user.staff)) throw HttpError(HttpStatusCode.Forbidden)
    return order
}

fun Route.orderRoutes() {
    get("/orders") {
        val user = call.requireUser()
        call.render("orders.ftl", HttpStatusCode.OK, "orders" to call.services.orders.forUser(user.id))
    }

    get("/orders/{id}") {
        val user = call.requireUser()
        orderPage(call, call.orderFor(user, mayView = true))
    }

    post("/orders/{id}/cancel") {
        val user = call.requireUser()
        val order = call.orderFor(user, mayView = false)
        call.form()
        try {
            call.services.orders.cancel(order.id)
            call.flash(status = "Order cancelled and refunded.")
        } catch (e: StoreException) {
            return@post orderPage(call, call.services.orders.find(order.id)!!, e.asErrors(), emptyMap(), HttpStatusCode.UnprocessableEntity)
        }
        call.redirectTo("/orders/${order.id}")
    }

    post("/orders/{id}/return") {
        val user = call.requireUser()
        val order = call.orderFor(user, mayView = false)
        val form = call.form()
        val quantities = order.lines.associate { it.id to (form["qty-${it.id}"]?.trim().orEmpty().ifEmpty { "0" }.toIntOrNull() ?: -1) }
        try {
            call.services.returns.request(order.id, quantities)
        } catch (e: StoreException) {
            return@post orderPage(call, order, e.asErrors(), form.names().associateWith { form[it].orEmpty() }.minus("_csrf"), HttpStatusCode.UnprocessableEntity)
        }
        call.flash(status = "Return requested. A manager will review it.")
        call.redirectTo("/orders/${order.id}")
    }
}

private suspend fun orderPage(call: ApplicationCall, order: Order, errors: Map<String, String> = emptyMap(), values: Map<String, String> = emptyMap(), status: HttpStatusCode = HttpStatusCode.OK) =
    call.reject("order.ftl", errors, values, status, "order" to order, "returns" to call.services.returns.forOrder(order.id))
