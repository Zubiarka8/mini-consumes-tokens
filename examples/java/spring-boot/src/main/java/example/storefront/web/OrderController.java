package example.storefront.web;

import example.storefront.domain.StoreOrder;
import example.storefront.service.OrderService;
import example.storefront.service.ReturnService;
import example.storefront.service.ShippingService;
import example.storefront.support.StoreException;
import java.util.HashMap;
import java.util.Map;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@Controller
@RequiredArgsConstructor
public class OrderController {
    private final OrderService orders;
    private final ShippingService shipping;
    private final ReturnService returns;
    private final CurrentUser currentUser;

    @GetMapping("/orders")
    public String index(Model model) {
        model.addAttribute("orders", orders.forUser(currentUser.get()));
        return "orders/index";
    }

    @GetMapping("/orders/{id}")
    public String show(@PathVariable Long id, Model model) {
        StoreOrder order = orders.require(currentUser.get(), id);
        model.addAttribute("order", order);
        model.addAttribute("returnRequests", returns.forOrder(order));
        return "orders/show";
    }

    @PostMapping("/orders/{id}/cancel")
    public String cancel(@PathVariable Long id, RedirectAttributes redirect) {
        shipping.cancel(orders.require(currentUser.get(), id));
        redirect.addFlashAttribute("status", "Order cancelled and fully refunded.");
        return "redirect:/orders/" + id;
    }

    /** Quantities arrive as {@code qty-<lineId>} parameters, one per order line. */
    @PostMapping("/orders/{id}/returns")
    public String requestReturn(@PathVariable Long id, @RequestParam Map<String, String> params, RedirectAttributes redirect) {
        StoreOrder order = orders.require(currentUser.get(), id);
        Map<Long, Integer> quantities = new HashMap<>();
        params.forEach((key, value) -> {
            if (key.startsWith("qty-")) {
                try {
                    quantities.put(Long.valueOf(key.substring(4)), value.isBlank() ? 0 : Integer.parseInt(value.trim()));
                } catch (NumberFormatException e) {
                    throw new StoreException("Enter whole numbers for the quantities.", "quantities");
                }
            }
        });
        returns.request(order, quantities);
        redirect.addFlashAttribute("status", "Return requested. A manager will review it.");
        return "redirect:/orders/" + id;
    }
}
