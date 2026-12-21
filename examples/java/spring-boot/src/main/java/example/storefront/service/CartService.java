package example.storefront.service;

import example.storefront.domain.CartItem;
import example.storefront.domain.Product;
import example.storefront.domain.User;
import example.storefront.repository.CartItemRepository;
import example.storefront.repository.ProductRepository;
import example.storefront.support.StoreException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** Guest carts live in the session; signed-in carts live in the database. A null user means a guest. */
@Service
@RequiredArgsConstructor
public class CartService {
    public static final int MAX_QUANTITY = 99;

    public record Line(Product product, int quantity) {
        public long total() {
            return product.getPriceCents() * quantity;
        }
    }

    private final CartItemRepository items;
    private final ProductRepository products;
    private final GuestCart guest;

    @Transactional(readOnly = true)
    public List<Line> lines(User user) {
        List<Line> lines = new ArrayList<>();
        if (user == null) {
            for (Map.Entry<Long, Integer> entry : guest.items().entrySet()) {
                products.findById(entry.getKey()).ifPresent(p -> lines.add(new Line(p, entry.getValue())));
            }
        } else {
            items.findByUserOrderById(user).forEach(i -> lines.add(new Line(i.getProduct(), i.getQuantity())));
        }
        return lines;
    }

    @Transactional(readOnly = true)
    public int count(User user) {
        return lines(user).stream().mapToInt(Line::quantity).sum();
    }

    @Transactional
    public void add(User user, Long productId, int quantity) {
        Product product = products.findById(productId).orElseThrow(() -> new StoreException("That product does not exist.", "product"));
        checkQuantity(quantity, 1);
        if (product.isMembersOnly() && (user == null || !user.isMember())) {
            throw new StoreException(product.getName() + " is for members only.", "product");
        }
        int total = quantityOf(user, product) + quantity;
        if (total > MAX_QUANTITY) {
            throw new StoreException("You can have at most " + MAX_QUANTITY + " of one item in your cart.", "quantity");
        }
        checkStock(product, total);
        set(user, product, total);
    }

    @Transactional
    public void update(User user, Long productId, int quantity) {
        Product product = products.findById(productId).orElseThrow(() -> new StoreException("That product does not exist.", "product"));
        checkQuantity(quantity, 0);
        if (quantity == 0) {
            remove(user, productId);
            return;
        }
        checkStock(product, quantity);
        set(user, product, quantity);
    }

    @Transactional
    public void remove(User user, Long productId) {
        if (user == null) {
            guest.items().remove(productId);
        } else {
            products.findById(productId).flatMap(p -> items.findByUserAndProduct(user, p)).ifPresent(items::delete);
        }
    }

    @Transactional
    public void clear(User user) {
        if (user == null) {
            guest.items().clear();
        } else {
            items.deleteByUser(user);
        }
    }

    /** On login the guest cart joins the account cart, capped at stock; members-only items stay out for non-members. */
    @Transactional
    public void merge(User user) {
        for (Map.Entry<Long, Integer> entry : Map.copyOf(guest.items()).entrySet()) {
            products.findById(entry.getKey()).filter(p -> !p.isMembersOnly() || user.isMember()).ifPresent(product -> {
                int merged = Math.min(quantityOf(user, product) + entry.getValue(), Math.min(product.getStock(), MAX_QUANTITY));
                if (merged > 0) {
                    set(user, product, merged);
                }
            });
        }
        guest.items().clear();
    }

    private int quantityOf(User user, Product product) {
        if (user == null) {
            return guest.items().getOrDefault(product.getId(), 0);
        }
        return items.findByUserAndProduct(user, product).map(CartItem::getQuantity).orElse(0);
    }

    private void set(User user, Product product, int quantity) {
        if (user == null) {
            guest.items().put(product.getId(), quantity);
            return;
        }
        CartItem item = items.findByUserAndProduct(user, product).orElseGet(CartItem::new);
        item.setUser(user);
        item.setProduct(product);
        item.setQuantity(quantity);
        items.save(item);
    }

    private static void checkQuantity(int quantity, int minimum) {
        if (quantity < minimum || quantity > MAX_QUANTITY) {
            throw new StoreException("Enter a number from " + minimum + " to " + MAX_QUANTITY + ".", "quantity");
        }
    }

    private static void checkStock(Product product, int wanted) {
        if (wanted > product.getStock()) {
            throw new StoreException(product.getStock() == 0 ? product.getName() + " is out of stock." : "Only " + product.getStock() + " of " + product.getName() + " in stock.", "quantity");
        }
    }
}
