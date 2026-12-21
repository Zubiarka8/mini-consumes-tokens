package example.storefront.service;

import example.storefront.domain.*;
import example.storefront.repository.ReturnPolicyRepository;
import example.storefront.repository.ReturnRequestRepository;
import example.storefront.repository.StoreOrderRepository;
import example.storefront.support.StoreException;
import jakarta.persistence.EntityManager;
import jakarta.persistence.LockModeType;
import jakarta.persistence.PersistenceContext;
import java.time.LocalDateTime;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
@RequiredArgsConstructor
public class ReturnService {
    private final ReturnRequestRepository returns;
    private final ReturnPolicyRepository policies;
    private final StoreOrderRepository orders;
    private final InventoryService inventory;

    @PersistenceContext
    private EntityManager entityManager;

    /** Partial return per line, after delivery and inside the window of the policy version stored on the order. */
    @Transactional
    public ReturnRequest request(StoreOrder snapshot, Map<Long, Integer> quantities) {
        // Lock order is always return request, then order, then products by id. The caller's entity may be stale, so
        // the order row is locked and reloaded: the returnable quantity is checked and reserved under that lock.
        StoreOrder order = lockOrder(snapshot.getId());
        if (order.getStatus() != OrderStatus.DELIVERED) {
            throw new StoreException("Only delivered orders can be returned.");
        }
        ReturnPolicy policy = policies.findByVersion(order.getPolicyVersion()).orElseThrow();
        if (LocalDateTime.now().isAfter(order.getDeliveredAt().plusDays(policy.getWindowDays()))) {
            throw new StoreException("The " + policy.getWindowDays() + "-day return window has closed.");
        }
        ReturnRequest request = new ReturnRequest();
        request.setOrder(order);
        long goods = 0;
        for (OrderLine line : order.getLines()) {
            int quantity = quantities.getOrDefault(line.getId(), 0);
            if (quantity < 0 || quantity > line.getReturnable()) {
                throw new StoreException("You can return at most " + line.getReturnable() + " of " + line.getProductName() + ".", "quantities");
            }
            if (quantity > 0) {
                ReturnLine returnLine = new ReturnLine();
                returnLine.setRequest(request);
                returnLine.setOrderLine(line);
                returnLine.setQuantity(quantity);
                request.getLines().add(returnLine);
                line.setReturnedQuantity(line.getReturnedQuantity() + quantity);
                goods += line.getUnitPriceCents() * quantity;
            }
        }
        if (request.getLines().isEmpty()) {
            throw new StoreException("Choose at least one item to return.", "quantities");
        }
        // Pro rata to discounts: the refund share is what was actually paid for the goods, minus the restocking fee.
        long paidShare = goods * (order.getSubtotalCents() - order.getDiscountCents()) / order.getSubtotalCents();
        request.setRefundCents(paidShare - paidShare * policy.getRestockingFeePercent() / 100);
        return returns.save(request);
    }

    @Transactional
    public ReturnRequest approve(ReturnRequest snapshot) {
        ReturnRequest request = lockRequest(snapshot.getId());
        requirePending(request);
        StoreOrder order = lockOrder(request.getOrder().getId());
        request.getLines().stream().map(l -> l.getOrderLine().getProduct()).distinct().sorted(Comparator.comparing(Product::getId))
                .forEach(p -> entityManager.refresh(p, LockModeType.PESSIMISTIC_WRITE));
        long refund = Math.min(request.getRefundCents(), order.getTotalCents() - order.getRefundedCents());
        request.setRefundCents(refund);
        order.setRefundedCents(order.getRefundedCents() + refund);
        request.setStatus(ReturnStatus.APPROVED);
        request.getLines().forEach(l -> inventory.adjust(l.getOrderLine().getProduct(), l.getQuantity(), "return", "return " + request.getId()));
        orders.save(order);
        return returns.save(request);
    }

    @Transactional
    public ReturnRequest reject(ReturnRequest snapshot) {
        ReturnRequest request = lockRequest(snapshot.getId());
        requirePending(request);
        lockOrder(request.getOrder().getId());
        request.getLines().forEach(l -> l.getOrderLine().setReturnedQuantity(l.getOrderLine().getReturnedQuantity() - l.getQuantity()));
        request.setStatus(ReturnStatus.REJECTED);
        orders.save(request.getOrder());
        return returns.save(request);
    }

    public List<ReturnRequest> pending() {
        return returns.findByStatusOrderById(ReturnStatus.REQUESTED);
    }

    public List<ReturnRequest> forOrder(StoreOrder order) {
        return returns.findByOrderOrderById(order);
    }

    public ReturnRequest require(Long id) {
        return returns.findById(id).orElseThrow(() -> new StoreException("That return request does not exist."));
    }

    /** Reloads the row under a write lock; the refresh also replaces any stale copy in the persistence context. */
    private StoreOrder lockOrder(Long id) {
        StoreOrder order = entityManager.find(StoreOrder.class, id);
        if (order == null) {
            throw new StoreException("That order does not exist.");
        }
        entityManager.refresh(order, LockModeType.PESSIMISTIC_WRITE);
        // The cascaded refresh above reads the lines before the lock is granted, so read them again under the lock.
        order.getLines().forEach(entityManager::refresh);
        return order;
    }

    private ReturnRequest lockRequest(Long id) {
        ReturnRequest request = entityManager.find(ReturnRequest.class, id);
        if (request == null) {
            throw new StoreException("That return request does not exist.");
        }
        entityManager.refresh(request, LockModeType.PESSIMISTIC_WRITE);
        return request;
    }

    private static void requirePending(ReturnRequest request) {
        if (request.getStatus() != ReturnStatus.REQUESTED) {
            throw new StoreException("That return has already been decided.");
        }
    }
}
