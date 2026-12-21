package example.storefront.service;

import example.storefront.domain.Product;
import example.storefront.domain.StockMovement;
import example.storefront.repository.ProductRepository;
import example.storefront.repository.StockMovementRepository;
import example.storefront.support.StoreException;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** The only place stock changes: every change is a movement with a reason, and stock never goes negative. */
@Service
@RequiredArgsConstructor
public class InventoryService {
    private final ProductRepository products;
    private final StockMovementRepository movements;
    private final Locks locks;

    @Transactional
    public void adjust(Product product, int delta, String reason, String reference) {
        // Read and write the quantity under the product lock: the caller's entity may be a stale snapshot.
        Product current = locks.product(product.getId());
        int updated = current.getStock() + delta;
        if (updated < 0) {
            throw new StoreException("Only " + current.getStock() + " of " + current.getName() + " in stock.", "quantity");
        }
        current.setStock(updated);
        product.setStock(updated);
        products.save(current);
        StockMovement movement = new StockMovement();
        movement.setProduct(current);
        movement.setDelta(delta);
        movement.setReason(reason);
        movement.setReference(reference);
        movements.save(movement);
    }
}
