package example.storefront.web;

import example.storefront.service.FavoriteService;
import jakarta.servlet.http.HttpServletRequest;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;

@Controller
@RequiredArgsConstructor
public class FavoriteController {
    private final FavoriteService favorites;
    private final CurrentUser currentUser;

    @GetMapping("/favorites")
    public String index(Model model) {
        model.addAttribute("products", favorites.forUser(currentUser.get()));
        return "favorites";
    }

    @PostMapping("/favorites/{productId}")
    public String add(@PathVariable Long productId, HttpServletRequest request) {
        favorites.add(currentUser.get(), productId);
        return Redirects.back(request, "/favorites");
    }

    @PostMapping("/favorites/{productId}/remove")
    public String remove(@PathVariable Long productId, HttpServletRequest request) {
        favorites.remove(currentUser.get(), productId);
        return Redirects.back(request, "/favorites");
    }
}
