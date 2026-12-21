package example.storefront.web;

import example.storefront.domain.Product;
import example.storefront.service.CatalogService;
import example.storefront.service.FavoriteService;
import lombok.RequiredArgsConstructor;
import org.springframework.http.HttpStatus;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.server.ResponseStatusException;

@Controller
@RequiredArgsConstructor
public class CatalogController {
    private final CatalogService catalog;
    private final FavoriteService favorites;
    private final example.storefront.repository.ProductRepository products;
    private final CurrentUser currentUser;

    @GetMapping("/")
    public String index(@RequestParam(defaultValue = "") String q, @RequestParam(defaultValue = "") String category,
            @RequestParam(defaultValue = "false") boolean inStock, @RequestParam(defaultValue = "name") String sort,
            @RequestParam(defaultValue = "0") int page, Model model) {
        model.addAttribute("page", catalog.search(q, category, inStock, sort, page));
        model.addAttribute("categories", catalog.categories());
        model.addAttribute("favoriteIds", favorites.ids(currentUser.get()));
        model.addAttribute("q", q);
        model.addAttribute("category", category);
        model.addAttribute("inStock", inStock);
        model.addAttribute("sort", sort);
        return "catalog/index";
    }

    @GetMapping("/products/{slug}")
    public String show(@PathVariable String slug, Model model) {
        Product product = products.findBySlug(slug).orElseThrow(() -> new ResponseStatusException(HttpStatus.NOT_FOUND));
        model.addAttribute("product", product);
        model.addAttribute("favoriteIds", favorites.ids(currentUser.get()));
        return "catalog/show";
    }
}
