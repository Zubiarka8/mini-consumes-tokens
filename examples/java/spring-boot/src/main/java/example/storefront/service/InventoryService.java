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

    @Transactional
    public void adjust(Product product, int delta, String reason, String reference) {
        int updated = product.getStock() + delta;
        if (updated < 0) {
            throw new StoreException("Only " + product.getStock() + " of " + product.getName() + " in stock.", "quantity");
        }
        product.setStock(updated);
        products.save(product);
        StockMovement movement = new StockMovement();
        movement.setProduct(product);
        movement.setDelta(delta);
        movement.setReason(reason);
        movement.setReference(reference);
        movements.save(movement);
    }
}
