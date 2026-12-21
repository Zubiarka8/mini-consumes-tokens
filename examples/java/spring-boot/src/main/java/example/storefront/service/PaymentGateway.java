package example.storefront.service;

import example.storefront.support.StoreException;
import org.springframework.stereotype.Component;

/** Simulated card processor: 4242 4242 4242 4242 succeeds, a number ending in 0002 is declined. */
@Component
public class PaymentGateway {
    public void charge(String card, long cents) {
        String digits = card == null ? "" : card.replace(" ", "");
        if (!digits.matches("[0-9]{16}")) {
            throw new StoreException("Enter a 16-digit card number.", "card");
        }
        if (digits.endsWith("0002")) {
            throw new StoreException("Your card was declined.", "card");
        }
    }
}
