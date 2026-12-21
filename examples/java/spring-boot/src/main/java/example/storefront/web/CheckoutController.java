package example.storefront.web;

import example.storefront.domain.StoreOrder;
import example.storefront.service.AccountService;
import example.storefront.service.CartService;
import example.storefront.service.CheckoutService;
import example.storefront.service.PricingService;
import example.storefront.support.StoreException;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.validation.Valid;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.validation.BindingResult;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@Controller
@RequiredArgsConstructor
public class CheckoutController {
    private final CheckoutService checkout;
    private final CartService cart;
    private final PricingService pricing;
    private final AccountService accounts;
    private final CurrentUser currentUser;

    @GetMapping("/checkout")
    public String show(@RequestParam(name = "couponCode", defaultValue = "") String coupon, Model model) {
        var user = currentUser.get();
        var defaultAddress = accounts.addresses(user).stream().filter(a -> a.isDefaultAddress()).findFirst();
        Forms.Checkout form = new Forms.Checkout(defaultAddress.map(a -> a.getId()).orElse(null), "", coupon, CheckoutService.newIdempotencyKey());
        return render(model, form, null);
    }

    @PostMapping("/checkout")
    public String place(@Valid @ModelAttribute("form") Forms.Checkout form, BindingResult errors, Model model, HttpServletResponse response, RedirectAttributes redirect) {
        if (!errors.hasErrors()) {
            try {
                StoreOrder order = checkout.placeOrder(currentUser.get(), form.addressId(), form.card(), form.key(), form.couponCode());
                redirect.addFlashAttribute("status", "Order #" + order.getId() + " is confirmed. A confirmation email was sent.");
                return "redirect:/orders/" + order.getId();
            } catch (StoreException e) {
                if (e.getField() != null && java.util.List.of("addressId", "card", "couponCode").contains(e.getField())) {
                    errors.rejectValue(e.getField(), "rejected", e.getMessage());
                } else {
                    errors.reject("rejected", e.getMessage());
                }
            }
        }
        response.setStatus(422);
        return render(model, form, errors);
    }

    private String render(Model model, Forms.Checkout form, BindingResult errors) {
        var user = currentUser.get();
        var lines = cart.lines(user);
        PricingService.Quote quote;
        try {
            quote = pricing.quote(user, lines, form.couponCode());
        } catch (StoreException e) {
            quote = pricing.quote(user, lines, null);
            model.addAttribute("couponError", e.getMessage());
        }
        model.addAttribute("form", form);
        model.addAttribute("lines", lines);
        model.addAttribute("quote", quote);
        model.addAttribute("addresses", accounts.addresses(user));
        return "checkout";
    }
}
