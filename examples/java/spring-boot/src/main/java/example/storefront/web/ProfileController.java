package example.storefront.web;

import example.storefront.service.AccountService;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.validation.Valid;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.validation.BindingResult;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@Controller
@RequiredArgsConstructor
public class ProfileController {
    private final AccountService accounts;
    private final CurrentUser currentUser;

    @GetMapping("/profile")
    public String show(Model model) {
        model.addAttribute("addresses", accounts.addresses(currentUser.get()));
        model.addAttribute("form", new Forms.Address("", "", ""));
        return "profile";
    }

    @PostMapping("/profile/addresses")
    public String addAddress(@Valid @ModelAttribute("form") Forms.Address form, BindingResult errors, Model model, HttpServletResponse response, RedirectAttributes redirect) {
        if (errors.hasErrors()) {
            model.addAttribute("addresses", accounts.addresses(currentUser.get()));
            response.setStatus(422);
            return "profile";
        }
        accounts.addAddress(currentUser.get(), form.line1(), form.city(), form.postalCode());
        redirect.addFlashAttribute("status", "Address saved.");
        return "redirect:/profile";
    }

    @PostMapping("/profile/addresses/{id}/default")
    public String makeDefault(@PathVariable Long id, RedirectAttributes redirect) {
        accounts.makeDefault(currentUser.get(), id);
        redirect.addFlashAttribute("status", "Default address updated.");
        return "redirect:/profile";
    }
}
