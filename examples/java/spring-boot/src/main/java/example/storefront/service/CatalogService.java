package example.storefront.service;

import example.storefront.domain.Category;
import example.storefront.domain.Product;
import example.storefront.repository.CategoryRepository;
import example.storefront.repository.ProductRepository;
import java.util.List;
import lombok.RequiredArgsConstructor;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Sort;
import org.springframework.stereotype.Service;

@Service
@RequiredArgsConstructor
public class CatalogService {
    public static final int PAGE_SIZE = 6;

    private final ProductRepository products;
    private final CategoryRepository categories;

    public Page<Product> search(String text, String category, boolean inStock, String sort, int page) {
        Sort order = switch (sort == null ? "" : sort) {
            case "price_asc" -> Sort.by("priceCents", "id");
            case "price_desc" -> Sort.by(Sort.Order.desc("priceCents"), Sort.Order.asc("id"));
            default -> Sort.by("name");
        };
        String like = "%" + (text == null ? "" : text.trim().toLowerCase()) + "%";
        return products.search(like, category == null ? "" : category, inStock, PageRequest.of(Math.max(page, 0), PAGE_SIZE, order));
    }

    public List<Category> categories() {
        return categories.findAll(Sort.by("name"));
    }
}
