package example.storefront.service

import example.storefront.data.Money
import example.storefront.data.StoreException
import java.nio.file.Files
import java.nio.file.Path

/** Simulated card processor: 4000 0000 0000 0002 is declined, any other 16-digit number succeeds. */
class PaymentGateway {
    fun charge(card: String, cents: Long) {
        val digits = card.replace(" ", "")
        if (digits.length != 16 || !digits.all { it in '0'..'9' }) throw StoreException("Enter a 16-digit card number.", "card")
        if (digits == "4000000000000002") throw StoreException("Your card was declined.", "card")
    }
}

/** Writes confirmation emails to a local folder; a real backend would speak SMTP. */
class OrderMailer(private val dataDir: Path) {
    fun confirm(email: String, orderId: Int, totalCents: Long) {
        val dir = Files.createDirectories(dataDir.resolve("mail"))
        Files.writeString(dir.resolve("order-$orderId.txt"), "To: $email\nSubject: Order $orderId confirmed\n\nTotal charged: ${Money.format(totalCents)}\n")
    }
}
