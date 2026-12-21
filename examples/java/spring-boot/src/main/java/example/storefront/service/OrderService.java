package example.storefront.service;

import example.storefront.domain.*;
import example.storefront.repository.StoreOrderRepository;
import java.util.List;
import lombok.RequiredArgsConstructor;
import org.springframework.http.HttpStatus;
import org.springframework.stereotype.Service;
import org.springframework.web.server.ResponseStatusException;

@Service
@RequiredArgsConstructor
public class OrderService {
    private final StoreOrderRepository orders;

    public List<StoreOrder> forUser(User user) {
        return orders.findByUserOrderByIdDesc(user);
    }

    /** Another customer's order is a 403; staff may view any order. */
    public StoreOrder require(User viewer, Long id) {
        StoreOrder order = orders.findById(id).orElseThrow(() -> new ResponseStatusException(HttpStatus.NOT_FOUND));
        if (!viewer.isStaff() && !order.getUser().getId().equals(viewer.getId())) {
            throw new ResponseStatusException(HttpStatus.FORBIDDEN);
        }
        return order;
    }

    public List<StoreOrder> search(OrderStatus status, String text) {
        String needle = text == null ? "" : text.trim().toLowerCase();
        return orders.findAllByOrderByIdDesc().stream()
                .filter(o -> status == null || o.getStatus() == status)
                .filter(o -> needle.isEmpty() || o.getUser().getEmail().toLowerCase().contains(needle) || String.valueOf(o.getId()).equals(needle))
                .toList();
    }
}
