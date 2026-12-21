package example.storefront.service;

import example.storefront.domain.*;
import example.storefront.repository.*;
import example.storefront.support.StoreException;
import java.util.List;
import java.util.UUID;
import lombok.RequiredArgsConstructor;
import org.springframework.context.ApplicationEventPublisher;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
@RequiredArgsConstructor
public class CheckoutService {
    /** Sent after the order commits; {@link OrderMailer} writes it to the local mail directory. */
    public record OrderPlaced(String to, String subject, String body) {}

    private final CartService cart;
    private final PricingService pricing;
    private final InventoryService inventory;
    private final PaymentGateway payments;
    private final ProductRepository products;
    private final AddressRepository addresses;
    private final CouponUseRepository couponUses;
    private final CouponRepository coupons;
    private final ReturnPolicyRepository policies;
    private final StoreOrderRepository orders;
    private final ApplicationEventPublisher events;
    private final Locks locks;

    public static String newIdempotencyKey() {
        return UUID.randomUUID().toString();
    }

    /** One transaction: reserve stock under row locks, charge last, and let a decline roll everything back. */
    @Transactional
    public StoreOrder placeOrder(User user, Long addressId, String card, String idempotencyKey, String couponCode) {
        var existing = orders.findByIdempotencyKey(idempotencyKey);
        if (existing.isPresent()) {
            return existing.get();
        }
        Address address = addresses.findById(addressId == null ? -1L : addressId).filter(a -> a.getUser().getId().equals(user.getId()))
                .orElseThrow(() -> new StoreException("Choose one of your saved addresses.", "addressId"));
        List<CartService.Line> lines = cart.lines(user);
        if (lines.isEmpty()) {
            throw new StoreException("Your cart is empty.");
        }
        List<Product> locked = products.lockAll(lines.stream().map(l -> l.product().getId()).toList());
        for (CartService.Line line : lines) {
            Product product = locked.stream().filter(p -> p.getId().equals(line.product().getId())).findFirst().orElseThrow();
            if (product.isMembersOnly() && !user.isMember()) {
                throw new StoreException(product.getName() + " is for members only.");
            }
        }
        // Locked after the products (see Locks): the limit and the once-per-customer rule are checked on the fresh row.
        locks.coupon(couponCode);
        PricingService.Quote quote = pricing.quote(user, lines, couponCode);

        StoreOrder order = new StoreOrder();
        order.setUser(user);
        order.setIdempotencyKey(idempotencyKey);
        order.setSubtotalCents(quote.subtotal());
        order.setDiscountCents(quote.discount());
        order.setShippingCents(quote.shipping());
        order.setTotalCents(quote.total());
        order.setCouponCode(quote.coupon() == null ? null : quote.coupon().getCode());
        order.setPolicyVersion(policies.findByActiveTrue().map(ReturnPolicy::getVersion).orElse(1));
        order.setShipTo(user.getName() + ", " + address.oneLine());
        for (CartService.Line line : lines) {
            OrderLine orderLine = new OrderLine();
            orderLine.setOrder(order);
            orderLine.setProduct(line.product());
            orderLine.setProductName(line.product().getName());
            orderLine.setUnitPriceCents(line.product().getPriceCents());
            orderLine.setQuantity(line.quantity());
            order.getLines().add(orderLine);
        }
        record(order, OrderStatus.PENDING, "Order placed.");
        orders.save(order);
        for (OrderLine line : order.getLines()) {
            inventory.adjust(locked.stream().filter(p -> p.getId().equals(line.getProduct().getId())).findFirst().orElseThrow(), -line.getQuantity(), "sale", "order " + order.getId());
        }
        if (quote.coupon() != null) {
            CouponUse use = new CouponUse();
            use.setCoupon(quote.coupon());
            use.setUser(user);
            couponUses.save(use);
            quote.coupon().setRedemptions(quote.coupon().getRedemptions() + 1);
            coupons.save(quote.coupon());
        }
        payments.charge(card, quote.total());
        cart.clear(user);
        events.publishEvent(new OrderPlaced(user.getEmail(), "Your order #" + order.getId(),
                "Thank you, " + user.getName() + ". Order #" + order.getId() + " totals " + quote.total() + " cents and ships to " + order.getShipTo() + "."));
        return order;
    }

    static void record(StoreOrder order, OrderStatus status, String note) {
        TrackingEvent event = new TrackingEvent();
        event.setOrder(order);
        event.setStatus(status);
        event.setNote(note);
        order.getEvents().add(event);
    }
}
