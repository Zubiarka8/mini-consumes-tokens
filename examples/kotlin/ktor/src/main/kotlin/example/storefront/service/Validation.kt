package example.storefront.service

import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec

/** Field rules; `static/js/store.js` applies the same rules, with the same messages, in the browser. */
object Rules {
    private val EMAIL = Regex("^[^@\\s]+@[^@\\s]+\\.[A-Za-z]{2,}$")
    const val QUANTITY_MESSAGE = "Enter a number from 1 to 99."

    fun required(value: String, noun: String): String? = if (value.isBlank()) "Enter $noun." else null

    fun email(value: String): String? = when {
        value.isBlank() -> "Enter your email address."
        value.length > 254 || !EMAIL.matches(value) -> "Enter a valid email address, like name@example.com."
        else -> null
    }

    fun password(value: String): String? = when {
        value.isEmpty() -> "Enter a password."
        !Passwords.isValid(value) -> Passwords.RULE
        else -> null
    }

    fun quantity(value: String, allowZero: Boolean = false): Int? =
        value.trim().takeIf { it.length in 1..3 && it.all { c -> c in '0'..'9' } }?.toInt()?.takeIf { it in (if (allowZero) 0 else 1)..99 }

    fun card(value: String): String? = if (Regex("^[0-9]{16}$").matches(value.replace(" ", ""))) null else "Enter a 16-digit card number."
}

/** Demo password policy: 8 to 64 ASCII digits, kept as a string so leading zeros survive. */
object Passwords {
    const val RULE = "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols."
    private val DIGITS = Regex("^[0-9]{8,64}$")
    private const val ITERATIONS = 60_000

    fun isValid(password: String): Boolean = DIGITS.matches(password)

    fun hash(password: String): String {
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
        return "${salt.toHex()}:${derive(password, salt).toHex()}"
    }

    fun verify(password: String, stored: String): Boolean {
        val (salt, hash) = stored.split(":").takeIf { it.size == 2 } ?: return false
        return MessageDigest.isEqual(derive(password, salt.fromHex()), hash.fromHex())
    }

    private fun derive(password: String, salt: ByteArray): ByteArray =
        SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(PBEKeySpec(password.toCharArray(), salt, ITERATIONS, 256)).encoded

    private fun ByteArray.toHex() = joinToString("") { "%02x".format(it) }
    private fun String.fromHex() = chunked(2).map { it.toInt(16).toByte() }.toByteArray()
}
