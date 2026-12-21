package example.storefront.service;

import example.storefront.domain.Favorite;
import example.storefront.domain.Product;
import example.storefront.domain.User;
import example.storefront.repository.FavoriteRepository;
import example.storefront.repository.ProductRepository;
import example.storefront.support.StoreException;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
@RequiredArgsConstructor
public class FavoriteService {
    private final FavoriteRepository favorites;
    private final ProductRepository products;

    public List<Product> forUser(User user) {
        return favorites.findByUserOrderById(user).stream().map(Favorite::getProduct).toList();
    }

    public Set<Long> ids(User user) {
        return user == null ? Set.of() : forUser(user).stream().map(Product::getId).collect(Collectors.toSet());
    }

    @Transactional
    public void add(User user, Long productId) {
        Product product = products.findById(productId).orElseThrow(() -> new StoreException("That product does not exist."));
        if (favorites.findByUserAndProduct(user, product).isEmpty()) {
            Favorite favorite = new Favorite();
            favorite.setUser(user);
            favorite.setProduct(product);
            favorites.save(favorite);
        }
    }

    @Transactional
    public void remove(User user, Long productId) {
        products.findById(productId).flatMap(p -> favorites.findByUserAndProduct(user, p)).ifPresent(favorites::delete);
    }
}
