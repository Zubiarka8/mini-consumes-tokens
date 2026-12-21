package example.storefront.service;

import java.io.Serializable;
import java.util.LinkedHashMap;
import java.util.Map;
import org.springframework.stereotype.Component;
import org.springframework.web.context.annotation.SessionScope;

/** A signed-out visitor's cart: product id to quantity, kept in the HTTP session. */
@Component
@SessionScope
public class GuestCart implements Serializable {
    private final Map<Long, Integer> items = new LinkedHashMap<>();

    public Map<Long, Integer> items() {
        return items;
    }
}
