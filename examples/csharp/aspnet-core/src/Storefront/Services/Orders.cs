using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public class Orders(StoreDb db, WriteGate gate, Inventory inventory)
{
    public IQueryable<Order> WithDetails() => db.Orders.Include(o => o.Lines).Include(o => o.Events).Include(o => o.User);

    public Order? Find(int id) => WithDetails().FirstOrDefault(o => o.Id == id);

    /// <summary>Cancels before dispatch only, releases stock and refunds in full, exactly once.</summary>
    public Order Cancel(int orderId)
    {
        return gate.Run(db, () =>
        {
            var order = WithDetails().First(o => o.Id == orderId);
            if (order.Status is not (OrderStatus.Pending or OrderStatus.Packed))
                throw new StoreException("This order can no longer be cancelled.");
            foreach (var line in order.Lines.OrderBy(l => l.ProductId))
                inventory.Adjust(db.Products.Find(line.ProductId)!, line.Quantity, "cancellation", $"order {order.Id}");
            order.RefundedCents = order.TotalCents;
            Move(order, OrderStatus.Cancelled, "Order cancelled and refunded");
            return order;
        });
    }

    /// <summary>Advances along pending, packed, in transit, delivered; anything else is rejected.</summary>
    public Order Advance(int orderId)
    {
        return gate.Run(db, () =>
        {
            var order = WithDetails().First(o => o.Id == orderId);
            var next = order.Status switch
            {
                OrderStatus.Pending => OrderStatus.Packed,
                OrderStatus.Packed => OrderStatus.InTransit,
                OrderStatus.InTransit => OrderStatus.Delivered,
                _ => throw new StoreException($"A {order.Status} order cannot move on."),
            };
            if (next == OrderStatus.InTransit) order.TrackingNumber = $"TRK{order.Id:D8}";
            if (next == OrderStatus.Delivered) order.DeliveredAt = DateTime.UtcNow;
            Move(order, next, $"Order {next}");
            return order;
        });
    }

    private static void Move(Order order, OrderStatus status, string note)
    {
        order.Status = status;
        order.Events.Add(new TrackingEvent { Status = status, Note = note, OccurredAt = DateTime.UtcNow });
    }
}
