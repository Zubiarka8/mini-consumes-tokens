package example.storefront.web

import io.ktor.http.HttpStatusCode
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post

fun Route.catalogRoutes() {
    get("/") {
        val q = call.request.queryParameters["q"].orEmpty()
        val category = call.request.queryParameters["category"].orEmpty()
        val inStock = call.request.queryParameters["inStock"] == "1"
        val sort = call.request.queryParameters["sort"].orEmpty()
        val page = call.services.catalog.search(q, category, inStock, sort, call.request.queryParameters["page"]?.toIntOrNull() ?: 1)
        val user = call.currentUser()
        // Keep the filters in every page link; the template appends only the page number.
        val base = listOf("q" to q, "category" to category, "sort" to sort, "inStock" to if (inStock) "1" else "")
            .filter { it.second.isNotEmpty() }.joinToString("") { "&${it.first}=" + java.net.URLEncoder.encode(it.second, "UTF-8") }
        call.render(
            "catalog.ftl", HttpStatusCode.OK,
            "page" to page, "categories" to call.services.catalog.categories(), "q" to q, "category" to category, "inStock" to inStock, "sort" to sort,
            "favorites" to (user?.let { call.services.catalog.favoriteIds(it.id).toList() } ?: emptyList()), "filterQuery" to base,
        )
    }

    get("/products/{slug}") {
        val product = call.services.catalog.bySlug(call.parameters["slug"].orEmpty()) ?: throw HttpError(HttpStatusCode.NotFound)
        val user = call.currentUser()
        call.render("product.ftl", HttpStatusCode.OK, "product" to product, "favorites" to (user?.let { call.services.catalog.favoriteIds(it.id).toList() } ?: emptyList()))
    }

    get("/favorites") {
        val user = call.requireUser()
        call.render("favorites.ftl", HttpStatusCode.OK, "products" to call.services.catalog.favorites(user.id), "favorites" to call.services.catalog.favoriteIds(user.id).toList())
    }

    post("/favorites/{id}") { favorite(add = true) }
    post("/favorites/{id}/remove") { favorite(add = false) }
}

private suspend fun io.ktor.server.routing.RoutingContext.favorite(add: Boolean) {
    val user = call.requireUser()
    val form = call.form()
    val id = call.parameters["id"]?.toIntOrNull() ?: throw HttpError(HttpStatusCode.NotFound)
    if (add) call.services.catalog.addFavorite(user.id, id) else call.services.catalog.removeFavorite(user.id, id)
    call.flash(status = if (add) "Added to favorites." else "Removed from favorites.")
    call.redirectTo(safePath(form["next"], "/favorites"))
}
