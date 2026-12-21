package example.storefront

import example.storefront.web.accountRoutes
import example.storefront.web.adminRoutes
import example.storefront.web.cartRoutes
import example.storefront.web.catalogRoutes
import example.storefront.web.installPlugins
import example.storefront.web.orderRoutes
import io.ktor.server.application.Application
import io.ktor.server.engine.embeddedServer
import io.ktor.server.http.content.staticResources
import io.ktor.server.netty.Netty
import io.ktor.server.routing.routing
import java.nio.file.Path

/** Installs plugins and every route group over [services]. */
fun Application.storefront(services: Services) {
    installPlugins(services)
    routing {
        for (folder in listOf("css", "js", "img", "vendor")) staticResources("/$folder", "static/$folder")
        catalogRoutes()
        accountRoutes()
        cartRoutes()
        orderRoutes()
        adminRoutes()
    }
}

/** `--seed` loads the demo data first (password from STORE_SEED_PASSWORD, else generated and printed once). */
fun main(args: Array<String>) {
    val options = args.filter { it.startsWith("--") }.associate { it.removePrefix("--").substringBefore("=") to it.substringAfter("=", "") }
    val services = Services(Path.of(options["data-dir"]?.ifEmpty { null } ?: "data"))
    if ("seed" in options) {
        val given = System.getenv("STORE_SEED_PASSWORD")
        val used = services.seed.run(given)
        if (given.isNullOrBlank()) println("Seeded demo users with the generated password: $used")
    }
    val port = options["port"]?.toIntOrNull() ?: 8080
    embeddedServer(Netty, port = port) { storefront(services) }.start(wait = true)
}
