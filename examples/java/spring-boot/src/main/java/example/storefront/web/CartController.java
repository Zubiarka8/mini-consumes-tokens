package example.storefront.web;

import example.storefront.service.CartService;
import example.storefront.service.PricingService;
import jakarta.servlet.http.HttpServletRequest;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@Controller
@RequiredArgsConstructor
public class CartController {
    private final CartService cart;
    private final PricingService pricing;
    private final CurrentUser currentUser;

    @GetMapping("/cart")
    public String show(Model model) {
        var lines = cart.lines(currentUser.get());
        model.addAttribute("lines", lines);
        model.addAttribute("quote", pricing.quote(currentUser.get(), lines, null));
        return "cart";
    }

    @PostMapping("/cart/add")
    public String add(@RequestParam Long productId, @RequestParam(defaultValue = "1") int quantity, HttpServletRequest request, RedirectAttributes redirect) {
        cart.add(currentUser.get(), productId, quantity);
        redirect.addFlashAttribute("status", "Added to your cart.");
        return Redirects.back(request, "/cart");
    }

    @PostMapping("/cart/update")
    public String update(@RequestParam Long productId, @RequestParam int quantity, RedirectAttributes redirect) {
        cart.update(currentUser.get(), productId, quantity);
        redirect.addFlashAttribute("status", "Cart updated.");
        return "redirect:/cart";
    }

    @PostMapping("/cart/remove")
    public String remove(@RequestParam Long productId, RedirectAttributes redirect) {
        cart.remove(currentUser.get(), productId);
        redirect.addFlashAttribute("status", "Item removed.");
        return "redirect:/cart";
    }

    @PostMapping("/cart/clear")
    public String clear(RedirectAttributes redirect) {
        cart.clear(currentUser.get());
        redirect.addFlashAttribute("status", "Your cart is empty.");
        return "redirect:/cart";
    }
}
