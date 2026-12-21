package example.storefront.web;

import example.storefront.domain.Role;
import example.storefront.domain.User;
import example.storefront.service.AccountService;
import example.storefront.service.CartService;
import example.storefront.support.StoreException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.validation.Valid;
import java.util.List;
import lombok.RequiredArgsConstructor;
import org.springframework.security.authentication.UsernamePasswordAuthenticationToken;
import org.springframework.security.core.authority.AuthorityUtils;
import org.springframework.security.core.context.SecurityContext;
import org.springframework.security.core.context.SecurityContextHolder;
import org.springframework.security.web.context.HttpSessionSecurityContextRepository;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.validation.BindingResult;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.servlet.mvc.support.RedirectAttributes;

@Controller
@RequiredArgsConstructor
public class AuthController {
    private final AccountService accounts;
    private final CartService cart;
    private final HttpSessionSecurityContextRepository contexts = new HttpSessionSecurityContextRepository();

    @GetMapping("/login")
    public String loginForm(Model model) {
        model.addAttribute("form", new Forms.Login("", ""));
        return "login";
    }

    @PostMapping("/login")
    public String login(@Valid @ModelAttribute("form") Forms.Login form, BindingResult errors, HttpServletRequest request, HttpServletResponse response, RedirectAttributes redirect) {
        User user = errors.hasErrors() ? null : accounts.authenticate(form.email(), form.password());
        if (user == null) {
            if (!errors.hasErrors()) {
                // One generic message for an unknown account and a wrong password.
                errors.reject("credentials", "Email or password is incorrect.");
            }
            response.setStatus(422);
            return "login";
        }
        signIn(user, request, response);
        redirect.addFlashAttribute("status", "Welcome back, " + user.getName() + ".");
        return "redirect:/";
    }

    @GetMapping("/register")
    public String registerForm(Model model) {
        model.addAttribute("form", new Forms.Register("", "", "", ""));
        return "register";
    }

    @PostMapping("/register")
    public String register(@Valid @ModelAttribute("form") Forms.Register form, BindingResult errors, HttpServletRequest request, HttpServletResponse response, RedirectAttributes redirect) {
        if (!errors.hasFieldErrors("password") && !form.password().equals(form.confirm())) {
            errors.rejectValue("confirm", "mismatch", "The two passwords do not match.");
        }
        User user = null;
        if (!errors.hasErrors()) {
            try {
                user = accounts.register(form.name(), form.email(), form.password(), Role.CUSTOMER);
            } catch (StoreException e) {
                errors.rejectValue("email", "taken", e.getMessage());
            }
        }
        if (user == null) {
            response.setStatus(422);
            return "register";
        }
        signIn(user, request, response);
        redirect.addFlashAttribute("status", "Welcome, " + user.getName() + ". Your account is ready.");
        return "redirect:/";
    }

    private void signIn(User user, HttpServletRequest request, HttpServletResponse response) {
        request.getSession(true);
        request.changeSessionId();
        var token = UsernamePasswordAuthenticationToken.authenticated(user.getEmail(), null, AuthorityUtils.createAuthorityList("ROLE_" + user.getRole()));
        SecurityContext context = SecurityContextHolder.createEmptyContext();
        context.setAuthentication(token);
        SecurityContextHolder.setContext(context);
        contexts.saveContext(context, request, response);
        cart.merge(user);
    }
}
