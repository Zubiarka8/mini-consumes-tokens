package example.storefront.service;

import example.storefront.domain.*;
import example.storefront.repository.StoreOrderRepository;
import example.storefront.support.StoreException;
import java.time.LocalDateTime;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
@RequiredArgsConstructor
public class ShippingService {
    private final StoreOrderRepository orders;
    private final InventoryService inventory;
    private final Locks locks;

    /** pending, packed, in transit, delivered: one step at a time, each a tracking event. */
    @Transactional
    public StoreOrder advance(StoreOrder snapshot) {
        StoreOrder order = locks.order(snapshot.getId());
        OrderStatus next = order.getStatus().next();
        if (next == null) {
            throw new StoreException("A " + order.getStatus().getLabel().toLowerCase() + " order cannot move on.");
        }
        order.setStatus(next);
        if (next == OrderStatus.IN_TRANSIT) {
            order.setTrackingNumber(String.format("TRK%08d", order.getId()));
        }
        if (next == OrderStatus.DELIVERED) {
            order.setDeliveredAt(LocalDateTime.now());
        }
        CheckoutService.record(order, next, "Shipment is now " + next.getLabel().toLowerCase() + ".");
        return orders.save(order);
    }

    /** Only before dispatch: stock is released and the full amount refunded. */
    @Transactional
    public StoreOrder cancel(StoreOrder snapshot) {
        StoreOrder order = locks.order(snapshot.getId());
        if (!order.getStatus().cancellable()) {
            throw new StoreException("Only orders that have not been dispatched can be cancelled.");
        }
        order.getLines().stream().sorted(java.util.Comparator.comparing(l -> l.getProduct().getId()))
                .forEach(l -> inventory.adjust(l.getProduct(), l.getQuantity(), "cancellation", "order " + order.getId()));
        order.setStatus(OrderStatus.CANCELLED);
        order.setRefundedCents(order.getTotalCents());
        CheckoutService.record(order, OrderStatus.CANCELLED, "Order cancelled and fully refunded.");
        return orders.save(order);
    }
}
