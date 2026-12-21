package example.storefront.service;

import example.storefront.domain.Coupon;
import example.storefront.domain.Product;
import example.storefront.domain.ReturnRequest;
import example.storefront.domain.StoreOrder;
import example.storefront.repository.CouponRepository;
import example.storefront.repository.ProductRepository;
import example.storefront.repository.ReturnRequestRepository;
import example.storefront.repository.StoreOrderRepository;
import example.storefront.support.StoreException;
import jakarta.persistence.EntityManager;
import jakarta.persistence.PersistenceContext;
import java.util.List;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Component;

/**
 * Row locks for every multi-row mutation. Callers must run inside a transaction and always lock in this order:
 * return request, then order, then products by ascending id, then the coupon being redeemed. Each call flushes the surrounding transaction's pending
 * changes, takes the row lock with a repository {@code for update} query, and only then refreshes the entity, so a
 * stale entity handed in by a caller (or loaded earlier in the transaction) can never decide a check or a write.
 */
@Component
@RequiredArgsConstructor
public class Locks {
    private final ReturnRequestRepository requests;
    private final StoreOrderRepository orders;
    private final ProductRepository products;
    private final CouponRepository coupons;

    @PersistenceContext
    private EntityManager entityManager;

    public ReturnRequest request(Long id) {
        entityManager.flush();
        ReturnRequest request = requests.lockById(id).orElseThrow(() -> new StoreException("That return request does not exist."));
        entityManager.refresh(request);
        return request;
    }

    public StoreOrder order(Long id) {
        entityManager.flush();
        StoreOrder order = orders.lockById(id).orElseThrow(() -> new StoreException("That order does not exist."));
        entityManager.refresh(order);
        return order;
    }

    public Product product(Long id) {
        entityManager.flush();
        Product product = products.lockAll(List.of(id)).stream().findFirst().orElseThrow(() -> new StoreException("That product does not exist."));
        entityManager.refresh(product);
        return product;
    }

    /** Null when the code is blank or unknown; validation then reports the right message. */
    public Coupon coupon(String code) {
        if (code == null || code.isBlank()) {
            return null;
        }
        entityManager.flush();
        Coupon coupon = coupons.lockByCode(code.trim()).orElse(null);
        if (coupon != null) {
            entityManager.refresh(coupon);
        }
        return coupon;
    }
}
