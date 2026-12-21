using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public class Returns(StoreDb db, WriteGate gate, Inventory inventory)
{
    private IQueryable<ReturnRequest> WithDetails() =>
        db.ReturnRequests.Include(r => r.Lines).ThenInclude(l => l.OrderLine).Include(r => r.Order);

    public List<ReturnRequest> Pending() => WithDetails().Where(r => r.Status == ReturnStatus.Requested).OrderBy(r => r.Id).ToList();

    public List<ReturnRequest> ForOrder(int orderId) => WithDetails().Where(r => r.OrderId == orderId).OrderBy(r => r.Id).ToList();

    /// <summary>Partial return per line, after delivery and inside the window of the policy version stored on the order.</summary>
    public ReturnRequest Request(int orderId, Dictionary<int, int> quantities)
    {
        return gate.Run(db, () =>
        {
            var order = db.Orders.Include(o => o.Lines).First(o => o.Id == orderId);
            if (order.Status != OrderStatus.Delivered) throw new StoreException("Only delivered orders can be returned.");
            var policy = db.ReturnPolicies.First(p => p.Version == order.PolicyVersion);
            if (DateTime.UtcNow > order.DeliveredAt!.Value.AddDays(policy.WindowDays))
                throw new StoreException($"The {policy.WindowDays}-day return window has closed.");
            var request = new ReturnRequest { OrderId = order.Id, Status = ReturnStatus.Requested, CreatedAt = DateTime.UtcNow };
            long goods = 0;
            foreach (var line in order.Lines)
            {
                var quantity = quantities.GetValueOrDefault(line.Id);
                if (quantity < 0 || quantity > line.Returnable)
                    throw new StoreException($"You can return at most {line.Returnable} of {line.ProductName}.", "quantities");
                if (quantity == 0) continue;
                request.Lines.Add(new ReturnLine { OrderLineId = line.Id, Quantity = quantity });
                line.ReturnedQuantity += quantity;
                goods += line.UnitPriceCents * quantity;
            }
            if (request.Lines.Count == 0) throw new StoreException("Choose at least one item to return.", "quantities");
            // Pro rata to discounts: the share of what was actually paid for those goods, minus the restocking fee.
            var paidShare = goods * (order.SubtotalCents - order.DiscountCents) / order.SubtotalCents;
            request.RefundCents = paidShare - paidShare * policy.RestockingFeePercent / 100;
            db.ReturnRequests.Add(request);
            return request;
        });
    }

    public ReturnRequest Approve(int requestId)
    {
        return gate.Run(db, () =>
        {
            var request = Pending(requestId);
            var order = db.Orders.First(o => o.Id == request.OrderId);
            request.RefundCents = Math.Min(request.RefundCents, order.TotalCents - order.RefundedCents);
            order.RefundedCents += request.RefundCents;
            request.Status = ReturnStatus.Approved;
            foreach (var line in request.Lines.OrderBy(l => l.OrderLine!.ProductId))
                inventory.Adjust(db.Products.Find(line.OrderLine!.ProductId)!, line.Quantity, "return", $"return {request.Id}");
            return request;
        });
    }

    public ReturnRequest Reject(int requestId)
    {
        return gate.Run(db, () =>
        {
            var request = Pending(requestId);
            foreach (var line in request.Lines) line.OrderLine!.ReturnedQuantity -= line.Quantity;
            request.Status = ReturnStatus.Rejected;
            return request;
        });
    }

    private ReturnRequest Pending(int id)
    {
        var request = WithDetails().FirstOrDefault(r => r.Id == id) ?? throw new StoreException("That return request does not exist.");
        if (request.Status != ReturnStatus.Requested) throw new StoreException("That return has already been decided.");
        return request;
    }
}
