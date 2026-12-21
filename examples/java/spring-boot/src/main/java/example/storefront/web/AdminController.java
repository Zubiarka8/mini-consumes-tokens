package example.storefront.web;

import example.storefront.domain.OrderStatus;
import example.storefront.repository.CouponRepository;
import example.storefront.repository.ProductRepository;
import example.storefront.repository.ReturnPolicyRepository;
import example.storefront.service.InventoryService;
import example.storefront.service.OrderService;
import example.storefront.service.ReturnService;
import example.storefront.service.ShippingService;
import example.storefront.support.StoreException;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

/** Support sees orders and advances shipments; managers also get products, returns, coupons and policies. */
@Controller
@RequiredArgsConstructor
public class AdminController {
    private final OrderService orders;
    private final ShippingService shipping;
    private final ReturnService returns;
    private final InventoryService inventory;
    private final ProductRepository products;
    private final CouponRepository coupons;
    private final ReturnPolicyRepository policies;
    private final CurrentUser currentUser;

    @GetMapping("/admin")
    public String dashboard(@RequestParam(defaultValue = "") String q, @RequestParam(defaultValue = "") String status, Model model) {
        OrderStatus selected = status.isBlank() ? null : OrderStatus.valueOf(status);
        model.addAttribute("orders", orders.search(selected, q));
        model.addAttribute("statuses", OrderStatus.all());
        model.addAttribute("q", q);
        model.addAttribute("statusFilter", status);
        return "admin/orders";
    }

    @PostMapping("/admin/orders/{id}/advance")
    public String advance(@PathVariable Long id, RedirectAttributes redirect) {
        shipping.advance(orders.require(currentUser.get(), id));
        redirect.addFlashAttribute("status", "Shipment advanced.");
        return "redirect:/admin";
    }

    @GetMapping("/admin/products")
    public String products(@RequestParam(defaultValue = "") String q, Model model) {
        model.addAttribute("products", products.search("%" + q.trim().toLowerCase() + "%", "", false, org.springframework.data.domain.PageRequest.of(0, 50, org.springframework.data.domain.Sort.by("name"))).getContent());
        model.addAttribute("q", q);
        return "admin/products";
    }

    @PostMapping("/admin/products/{id}/restock")
    public String restock(@PathVariable Long id, @RequestParam int quantity, RedirectAttributes redirect) {
        if (quantity < 1 || quantity > 1000) {
            throw new StoreException("Enter a number from 1 to 1000.", "quantity");
        }
        inventory.adjust(products.findById(id).orElseThrow(() -> new StoreException("That product does not exist.")), quantity, "restock", "admin");
        redirect.addFlashAttribute("status", "Stock updated.");
        return "redirect:/admin/products";
    }

    @GetMapping("/admin/returns")
    public String returns(Model model) {
        model.addAttribute("requests", returns.pending());
        return "admin/returns";
    }

    @PostMapping("/admin/returns/{id}/approve")
    public String approve(@PathVariable Long id, RedirectAttributes redirect) {
        returns.approve(returns.require(id));
        redirect.addFlashAttribute("status", "Return approved, refund issued and stock restored.");
        return "redirect:/admin/returns";
    }

    @PostMapping("/admin/returns/{id}/reject")
    public String reject(@PathVariable Long id, RedirectAttributes redirect) {
        returns.reject(returns.require(id));
        redirect.addFlashAttribute("status", "Return rejected.");
        return "redirect:/admin/returns";
    }

    @GetMapping("/admin/promotions")
    public String promotions(Model model) {
        model.addAttribute("coupons", coupons.findAll());
        model.addAttribute("policies", policies.findAll());
        return "admin/promotions";
    }
}
