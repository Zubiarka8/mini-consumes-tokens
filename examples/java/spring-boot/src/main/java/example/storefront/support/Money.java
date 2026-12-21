package example.storefront.support;

import java.util.Locale;
import org.springframework.stereotype.Component;

/** Formats cent amounts for templates as {@code @money.format(cents)}. */
@Component("money")
public class Money {
    public static final String CURRENCY_SYMBOL = "$";

    public String format(long cents) {
        return String.format(Locale.US, "%s%d.%02d", cents < 0 ? "-" + CURRENCY_SYMBOL : CURRENCY_SYMBOL, Math.abs(cents) / 100, Math.abs(cents) % 100);
    }
}
