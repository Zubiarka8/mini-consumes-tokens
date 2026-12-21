package example.storefront.web;

import example.storefront.repository.MembershipPlanRepository;
import example.storefront.service.AccountService;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.validation.Valid;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.validation.BindingResult;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@Controller
@RequiredArgsConstructor
public class MembershipController {
    private final MembershipPlanRepository plans;
    private final AccountService accounts;
    private final CurrentUser currentUser;

    @GetMapping("/membership")
    public String index(Model model) {
        model.addAttribute("plans", plans.findAll());
        model.addAttribute("form", new Forms.Join("", ""));
        return "membership";
    }

    @PostMapping("/membership/join")
    public String join(@Valid @ModelAttribute("form") Forms.Join form, BindingResult errors, Model model, HttpServletResponse response, RedirectAttributes redirect) {
        if (!errors.hasErrors()) {
            try {
                accounts.join(currentUser.get(), form.planCode(), form.card());
                redirect.addFlashAttribute("status", "Welcome to the membership.");
                return "redirect:/membership";
            } catch (example.storefront.support.StoreException e) {
                errors.rejectValue(e.getField() == null ? "card" : e.getField(), "rejected", e.getMessage());
            }
        }
        model.addAttribute("plans", plans.findAll());
        response.setStatus(422);
        return "membership";
    }
}
