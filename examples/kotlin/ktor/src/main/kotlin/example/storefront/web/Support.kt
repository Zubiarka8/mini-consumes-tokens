package example.storefront.web

import example.storefront.Services
import example.storefront.data.StoreException
import example.storefront.data.User
import example.storefront.service.GuestCart
import freemarker.core.HTMLOutputFormat
import freemarker.cache.ClassTemplateLoader
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.install
import io.ktor.server.freemarker.FreeMarker
import io.ktor.server.freemarker.FreeMarkerContent
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.request.receiveParameters
import io.ktor.server.request.uri
import io.ktor.server.response.respond
import io.ktor.server.response.respondRedirect
import io.ktor.server.sessions.SessionStorageMemory
import io.ktor.server.sessions.Sessions
import io.ktor.server.sessions.cookie
import io.ktor.server.sessions.clear
import io.ktor.server.sessions.get
import io.ktor.server.sessions.sessions
import io.ktor.server.sessions.set
import io.ktor.util.AttributeKey
import kotlinx.serialization.Serializable
import io.ktor.http.Parameters
import java.security.SecureRandom
import java.util.Base64

/** Session data stays plain strings and ints: userId 0 means signed out, an empty string means unset. */
@Serializable
data class Sess(val userId: Int = 0, val csrf: String = "", val cart: String = "", val status: String = "", val error: String = "")

class HttpError(val status: HttpStatusCode) : RuntimeException(status.description)
class LoginRequired(val returnUrl: String) : RuntimeException("Login required")

private val ServicesKey = AttributeKey<Services>("storefront.services")
private val UserKey = AttributeKey<User>("storefront.user")
private val RANDOM = SecureRandom()

val ApplicationCall.services: Services get() = application.attributes[ServicesKey]

fun newToken(): String = ByteArray(24).also { RANDOM.nextBytes(it) }.let { Base64.getUrlEncoder().withoutPadding().encodeToString(it) }

fun Application.installPlugins(services: Services) {
    attributes.put(ServicesKey, services)
    install(Sessions) {
        cookie<Sess>("STORE_SESSION", SessionStorageMemory()) {
            cookie.path = "/"
            cookie.httpOnly = true
            cookie.extensions["SameSite"] = "Lax"
        }
    }
    install(FreeMarker) {
        templateLoader = ClassTemplateLoader(Application::class.java.classLoader, "templates")
        outputFormat = HTMLOutputFormat.INSTANCE
        numberFormat = "computer"
    }
    install(StatusPages) {
        exception<LoginRequired> { call, e -> call.respondRedirect("/login?returnUrl=" + java.net.URLEncoder.encode(e.returnUrl, "UTF-8")) }
        exception<HttpError> { call, e -> call.errorPage(e.status) }
        exception<StoreException> { call, e -> call.errorPage(HttpStatusCode.UnprocessableEntity, e.message) }
        exception<Throwable> { call, _ -> call.errorPage(HttpStatusCode.InternalServerError, "Something went wrong. Please try again.") }
        status(HttpStatusCode.NotFound) { call, _ -> call.errorPage(HttpStatusCode.NotFound) }
    }
}

// --- session and identity -------------------------------------------------------------------------

fun ApplicationCall.session(): Sess = sessions.get<Sess>() ?: Sess(csrf = newToken()).also { sessions.set(it) }

fun ApplicationCall.updateSession(change: (Sess) -> Sess) = sessions.set(change(session()))

fun ApplicationCall.currentUser(): User? {
    if (attributes.contains(UserKey)) return attributes[UserKey]
    val user = session().userId.takeIf { it > 0 }?.let { services.accounts.find(it) }
    if (user != null) attributes.put(UserKey, user)
    return user
}

fun ApplicationCall.requireUser(): User = currentUser() ?: throw LoginRequired(request.uri)

fun ApplicationCall.requireStaff(): User = requireUser().also { if (!it.staff) throw HttpError(HttpStatusCode.Forbidden) }

fun ApplicationCall.requireManager(): User = requireUser().also { if (!it.manager) throw HttpError(HttpStatusCode.Forbidden) }

fun ApplicationCall.flash(status: String = "", error: String = "") = updateSession { it.copy(status = status, error = error) }

/** Signs in with a fresh session id and token, so a token seen before login is useless after it. */
fun ApplicationCall.signIn(user: User, guestCart: String) {
    sessions.clear<Sess>()
    sessions.set(Sess(userId = user.id, csrf = newToken(), cart = guestCart))
    attributes.put(UserKey, user)
}

// --- rendering ------------------------------------------------------------------------------------

/** The model every page shares; reading it consumes the one-shot flash messages. */
fun ApplicationCall.baseModel(): MutableMap<String, Any?> {
    val s = session()
    val user = currentUser()
    if (s.status.isNotEmpty() || s.error.isNotEmpty()) flash()
    val count = if (user != null) services.cart.lines(user.id).sumOf { it.quantity } else GuestCart.parse(s.cart).values.sum()
    return mutableMapOf(
        "user" to user, "cartCount" to count, "csrfToken" to s.csrf, "status" to s.status, "error" to s.error,
        "errors" to emptyMap<String, String>(), "values" to emptyMap<String, String>(), "uri" to request.uri,
    )
}

suspend fun ApplicationCall.render(template: String, status: HttpStatusCode = HttpStatusCode.OK, vararg model: Pair<String, Any?>) {
    respond(status, FreeMarkerContent(template, baseModel().apply { putAll(model) }))
}

/** Re-renders a rejected form with per-field messages and the non-sensitive input kept. */
suspend fun ApplicationCall.reject(
    template: String, errors: Map<String, String>, values: Map<String, String>, status: HttpStatusCode = HttpStatusCode.UnprocessableEntity, vararg model: Pair<String, Any?>,
) = render(template, status, "errors" to errors, "values" to values, *model)

suspend fun ApplicationCall.errorPage(status: HttpStatusCode, message: String? = null) {
    val text = message ?: when (status) {
        HttpStatusCode.Forbidden -> "You do not have access to that page."
        HttpStatusCode.NotFound -> "We could not find that page."
        else -> "That request could not be completed."
    }
    render("error.ftl", status, "code" to status.value, "message" to text)
}

/** Reads a POST body and checks its token; a missing or wrong token is a 403 and nothing is written. */
suspend fun ApplicationCall.form(): Parameters {
    val params = receiveParameters()
    if (params["_csrf"].isNullOrEmpty() || params["_csrf"] != session().csrf) throw HttpError(HttpStatusCode.Forbidden)
    return params
}

/** Only same-site paths are valid redirect targets. */
fun safePath(candidate: String?, fallback: String): String =
    candidate?.takeIf { it.startsWith("/") && !it.startsWith("//") && !it.contains("\\") } ?: fallback

/** A rejection with a field maps to that field; one without maps to the form summary. */
fun StoreException.asErrors(renames: Map<String, String> = emptyMap()): Map<String, String> =
    mapOf((field?.let { renames[it] ?: it } ?: "form") to (message ?: "That request could not be completed."))

suspend fun ApplicationCall.redirectTo(path: String) = respondRedirect(path)
