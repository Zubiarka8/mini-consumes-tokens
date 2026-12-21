package example.storefront.web

import example.storefront.data.StoreException
import example.storefront.service.GuestCart
import example.storefront.service.Rules
import io.ktor.http.HttpStatusCode
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.sessions.clear
import io.ktor.server.sessions.sessions

fun Route.accountRoutes() {
    get("/login") { call.render("login.ftl", HttpStatusCode.OK, "values" to mapOf("returnUrl" to safePath(call.request.queryParameters["returnUrl"], "/"))) }

    post("/login") {
        val form = call.form()
        val email = form["email"].orEmpty().trim()
        val password = form["password"].orEmpty()
        val returnUrl = safePath(form["returnUrl"], "/")
        val kept = mapOf("email" to email, "returnUrl" to returnUrl)
        val errors = listOfNotNull(Rules.email(email)?.let { "email" to it }, if (password.isEmpty()) "password" to "Enter your password." else null).toMap()
        if (errors.isNotEmpty()) return@post call.reject("login.ftl", errors, kept)
        // One generic message for an unknown account and a wrong password, with the same status.
        val user = call.services.accounts.authenticate(email, password)
            ?: return@post call.reject("login.ftl", mapOf("form" to "Email or password is incorrect."), kept, HttpStatusCode.Unauthorized)
        val guest = call.session().cart
        val merged = runCatching { call.services.cart.merge(user, GuestCart.parse(guest)) }.isSuccess
        call.signIn(user, if (merged) "" else guest)
        if (!merged) call.flash(error = "We could not merge your guest cart. It stays here; log in again to retry.")
        call.redirectTo(returnUrl)
    }

    get("/register") { call.render("register.ftl") }

    post("/register") {
        val form = call.form()
        val values = mapOf("name" to form["name"].orEmpty().trim(), "email" to form["email"].orEmpty().trim())
        val password = form["password"].orEmpty()
        val errors = listOfNotNull(
            Rules.required(values.getValue("name"), "your name")?.let { "name" to it },
            Rules.email(values.getValue("email"))?.let { "email" to it },
            Rules.password(password)?.let { "password" to it },
            if (password != form["confirm"].orEmpty()) "confirm" to "The two passwords do not match." else null,
        ).toMap()
        if (errors.isNotEmpty()) return@post call.reject("register.ftl", errors, values)
        val user = try {
            call.services.accounts.register(values.getValue("name"), values.getValue("email"), password)
        } catch (e: StoreException) {
            return@post call.reject("register.ftl", e.asErrors(), values)
        }
        call.signIn(user, call.session().cart)
        call.flash(status = "Welcome, ${user.name}.")
        call.redirectTo("/")
    }

    post("/logout") {
        call.form()
        call.sessions.clear<Sess>()
        call.redirectTo("/")
    }

    get("/profile") { profile(call) }

    post("/profile/addresses") {
        val user = call.requireUser()
        val form = call.form()
        val values = listOf("line1", "city", "postalCode").associateWith { form[it].orEmpty().trim() }
        try {
            call.services.accounts.addAddress(user.id, values.getValue("line1"), values.getValue("city"), values.getValue("postalCode"))
        } catch (e: StoreException) {
            return@post profile(call, e.asErrors(), values)
        }
        call.flash(status = "Address added.")
        call.redirectTo("/profile")
    }

    post("/profile/addresses/{id}/default") {
        val user = call.requireUser()
        call.form()
        call.services.accounts.setDefault(user.id, call.parameters["id"]?.toIntOrNull() ?: 0)
        call.flash(status = "Default address updated.")
        call.redirectTo("/profile")
    }

    get("/membership") { call.render("membership.ftl", HttpStatusCode.OK, "plans" to call.services.accounts.plans()) }

    post("/membership/join") {
        val user = call.requireUser()
        val form = call.form()
        val card = form["card"].orEmpty()
        val plans = call.services.accounts.plans()
        try {
            Rules.card(card)?.let { throw StoreException(it, "card") }
            call.services.accounts.join(user.id, form["plan"].orEmpty(), card)
        } catch (e: StoreException) {
            return@post call.reject("membership.ftl", e.asErrors(), mapOf("plan" to form["plan"].orEmpty()), HttpStatusCode.UnprocessableEntity, "plans" to plans)
        }
        call.flash(status = "You are now a member.")
        call.redirectTo("/membership")
    }
}

private suspend fun profile(call: io.ktor.server.application.ApplicationCall, errors: Map<String, String> = emptyMap(), values: Map<String, String> = emptyMap()) {
    val user = call.requireUser()
    call.reject("profile.ftl", errors, values, if (errors.isEmpty()) HttpStatusCode.OK else HttpStatusCode.UnprocessableEntity, "addresses" to call.services.accounts.addresses(user.id))
}
