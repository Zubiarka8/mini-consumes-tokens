using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public class Checkout(StoreDb db, WriteGate gate, Cart cart, Pricing pricing, Inventory inventory, PaymentGateway payments, OrderMailer mailer)
{
    /// <summary>
    /// One transaction: reserve stock in product-id order, charge last, so a decline rolls everything back.
    /// A repeated idempotency key returns the first order without charging again.
    /// </summary>
    public Order PlaceOrder(int userId, int addressId, string card, string idempotencyKey, string? couponCode)
    {
        if (string.IsNullOrWhiteSpace(idempotencyKey)) throw new StoreException("This form has expired. Reload the page and try again.");
        var placed = false;
        var order = gate.Run(db, () =>
        {
            var existing = db.Orders.Include(o => o.Lines).FirstOrDefault(o => o.IdempotencyKey == idempotencyKey);
            if (existing != null) return existing;
            var user = db.Users.Include(u => u.Plan).First(u => u.Id == userId);
            var address = db.Addresses.FirstOrDefault(a => a.Id == addressId && a.UserId == userId)
                ?? throw new StoreException("Choose one of your own addresses.", "addressId");
            var lines = cart.Lines(user, null);
            if (lines.Count == 0) throw new StoreException("Your cart is empty.");
            var quote = pricing.Quote(user, lines, couponCode);
            var order = new Order
            {
                UserId = userId, IdempotencyKey = idempotencyKey, Status = OrderStatus.Pending, SubtotalCents = quote.Subtotal,
                DiscountCents = quote.Discount, ShippingCents = quote.Shipping, TotalCents = quote.Total, CouponCode = quote.Coupon?.Code,
                PolicyVersion = db.ReturnPolicies.First(p => p.Active).Version, PlacedAt = DateTime.UtcNow, ShipTo = address.OneLine,
            };
            foreach (var line in lines.OrderBy(l => l.Product.Id))
            {
                if (line.Product.MembersOnly && !user.IsMember) throw new StoreException($"{line.Product.Name} is for members only.");
                inventory.Adjust(line.Product, -line.Quantity, "sale", $"user {userId}");
                order.Lines.Add(new OrderLine { ProductId = line.Product.Id, ProductName = line.Product.Name, UnitPriceCents = line.Product.PriceCents, Quantity = line.Quantity });
            }
            order.Events.Add(new TrackingEvent { Status = OrderStatus.Pending, Note = "Order placed", OccurredAt = order.PlacedAt });
            if (quote.Coupon != null)
            {
                quote.Coupon.Redemptions++;
                db.CouponUses.Add(new CouponUse { CouponId = quote.Coupon.Id, UserId = userId });
            }
            db.CartItems.RemoveRange(db.CartItems.Where(c => c.UserId == userId));
            db.Orders.Add(order);
            payments.Charge(card, order.TotalCents);
            placed = true;
            return order;
        });
        if (placed) mailer.Confirm(db.Users.Find(userId)!.Email, order.Id, order.TotalCents);
        return order;
    }
}
