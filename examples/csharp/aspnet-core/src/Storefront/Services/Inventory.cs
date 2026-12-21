using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public class Inventory(StoreDb db)
{
    /// <summary>Changes stock and records the movement; call it inside <see cref="WriteGate.Run{T}"/>.</summary>
    public void Adjust(Product product, int delta, string reason, string? reference = null)
    {
        if (product.Stock + delta < 0)
            throw new StoreException($"Only {product.Stock} of {product.Name} left in stock.", "quantity");
        product.Stock += delta;
        db.StockMovements.Add(new StockMovement { ProductId = product.Id, Delta = delta, Reason = reason, Reference = reference, CreatedAt = DateTime.UtcNow });
    }
}
