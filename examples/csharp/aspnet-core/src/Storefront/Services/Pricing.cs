using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public record CartLine(Product Product, int Quantity)
{
    public long Total => Product.PriceCents * Quantity;
}

public record Quote(long Subtotal, long MemberDiscount, long CouponDiscount, long Shipping, Coupon? Coupon)
{
    public long Discount => MemberDiscount + CouponDiscount;
    public long Total => Subtotal - Discount + Shipping;
}

public class Pricing(StoreDb db)
{
    public const long ShippingCents = 500;

    public Quote Quote(User? user, IReadOnlyList<CartLine> lines, string? couponCode)
    {
        var subtotal = lines.Sum(l => l.Total);
        var memberDiscount = user?.Plan is { } plan ? subtotal * plan.DiscountPercent / 100 : 0;
        Coupon? coupon = null;
        long couponDiscount = 0;
        if (!string.IsNullOrWhiteSpace(couponCode))
        {
            coupon = ValidateCoupon(user, couponCode.Trim(), subtotal);
            var basis = subtotal - memberDiscount;
            couponDiscount = coupon.Kind == CouponKind.Percent ? basis * coupon.Value / 100 : Math.Min(basis, coupon.Value * 100L);
        }
        var shipping = lines.Count == 0 || user?.Plan is { FreeShipping: true } ? 0 : ShippingCents;
        return new Quote(subtotal, memberDiscount, couponDiscount, shipping, coupon);
    }

    /// <summary>Each rejection has its own message, reported against the coupon field.</summary>
    public Coupon ValidateCoupon(User? user, string code, long subtotal)
    {
        if (user is null) throw new StoreException("Log in to use a coupon.", "couponCode");
        var coupon = db.Coupons.FirstOrDefault(c => c.Code == code)
            ?? throw new StoreException("That coupon code does not exist.", "couponCode");
        var now = DateTime.UtcNow;
        if (now < coupon.ValidFrom) throw new StoreException("That coupon is not active yet.", "couponCode");
        if (now > coupon.ValidUntil) throw new StoreException("That coupon has expired.", "couponCode");
        if (coupon.MembersOnly && !user.IsMember) throw new StoreException("That coupon is for members only.", "couponCode");
        if (subtotal < coupon.MinSubtotalCents)
            throw new StoreException($"Spend at least {Money.Format(coupon.MinSubtotalCents)} to use that coupon.", "couponCode");
        if (coupon.MaxRedemptions is { } max && coupon.Redemptions >= max)
            throw new StoreException("That coupon has reached its usage limit.", "couponCode");
        if (db.CouponUses.Any(u => u.CouponId == coupon.Id && u.UserId == user.Id))
            throw new StoreException("You have already used that coupon.", "couponCode");
        return coupon;
    }
}
