package example.storefront.service;

import example.storefront.domain.Coupon;
import example.storefront.domain.CouponKind;
import example.storefront.domain.User;
import example.storefront.repository.CouponRepository;
import example.storefront.repository.CouponUseRepository;
import example.storefront.support.Money;
import example.storefront.support.StoreException;
import java.time.LocalDateTime;
import java.util.List;
import lombok.RequiredArgsConstructor;
import org.springframework.stereotype.Service;

@Service
@RequiredArgsConstructor
public class PricingService {
    public static final long SHIPPING_CENTS = 500;

    public record Quote(long subtotal, long memberDiscount, long couponDiscount, long shipping, long total, Coupon coupon) {
        public long discount() {
            return memberDiscount + couponDiscount;
        }
    }

    private final CouponRepository coupons;
    private final CouponUseRepository couponUses;
    private final Money money;

    public Quote quote(User user, List<CartService.Line> lines, String couponCode) {
        long subtotal = lines.stream().mapToLong(CartService.Line::total).sum();
        long memberDiscount = user != null && user.isMember() ? subtotal * user.getPlan().getDiscountPercent() / 100 : 0;
        Coupon coupon = null;
        long couponDiscount = 0;
        if (couponCode != null && !couponCode.isBlank()) {
            coupon = validateCoupon(user, couponCode.trim(), subtotal);
            long base = subtotal - memberDiscount;
            couponDiscount = coupon.getKind() == CouponKind.PERCENT ? base * coupon.getValue() / 100 : Math.min(base, coupon.getValue() * 100L);
        }
        boolean freeShipping = user != null && user.isMember() && user.getPlan().isFreeShipping();
        long shipping = lines.isEmpty() || freeShipping ? 0 : SHIPPING_CENTS;
        return new Quote(subtotal, memberDiscount, couponDiscount, shipping, subtotal - memberDiscount - couponDiscount + shipping, coupon);
    }

    /** Each rejection has its own message, reported against the coupon field. */
    public Coupon validateCoupon(User user, String code, long subtotal) {
        if (user == null) {
            throw new StoreException("Log in to use a coupon.", "couponCode");
        }
        Coupon coupon = coupons.findByCodeIgnoreCase(code).orElseThrow(() -> new StoreException("That coupon code does not exist.", "couponCode"));
        LocalDateTime now = LocalDateTime.now();
        if (now.isBefore(coupon.getValidFrom())) {
            throw new StoreException("That coupon is not active yet.", "couponCode");
        }
        if (now.isAfter(coupon.getValidUntil())) {
            throw new StoreException("That coupon has expired.", "couponCode");
        }
        if (coupon.isMembersOnly() && !user.isMember()) {
            throw new StoreException("That coupon is for members only.", "couponCode");
        }
        if (subtotal < coupon.getMinSubtotalCents()) {
            throw new StoreException("Spend at least " + money.format(coupon.getMinSubtotalCents()) + " to use that coupon.", "couponCode");
        }
        if (coupon.getMaxRedemptions() != null && coupon.getRedemptions() >= coupon.getMaxRedemptions()) {
            throw new StoreException("That coupon has reached its usage limit.", "couponCode");
        }
        if (couponUses.existsByCouponAndUser(coupon, user)) {
            throw new StoreException("You have already used that coupon.", "couponCode");
        }
        return coupon;
    }
}
