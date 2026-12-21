using System.Text.Json;
using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

/// <summary>Guests keep their cart in the session, signed-in users in the database.</summary>
public class Cart(StoreDb db, WriteGate gate)
{
    public const int MaxPerLine = 99;
    private const string SessionKey = "cart";

    private static Dictionary<int, int> Guest(ISession session) =>
        session.GetString(SessionKey) is { } json ? JsonSerializer.Deserialize<Dictionary<int, int>>(json)! : new();

    private static void SaveGuest(ISession session, Dictionary<int, int> cart) =>
        session.SetString(SessionKey, JsonSerializer.Serialize(cart));

    public List<CartLine> Lines(User? user, ISession? session)
    {
        var quantities = user is null ? Guest(session!) : db.CartItems.Where(c => c.UserId == user.Id).ToDictionary(c => c.ProductId, c => c.Quantity);
        var ids = quantities.Keys.ToList();
        return db.Products.Include(p => p.Images).Where(p => ids.Contains(p.Id)).OrderBy(p => p.Id).AsEnumerable()
            .Select(p => new CartLine(p, quantities[p.Id])).ToList();
    }

    public int Count(User? user, ISession session) => Lines(user, session).Sum(l => l.Quantity);

    public void Add(User? user, ISession session, int productId, int quantity)
    {
        var product = db.Products.Find(productId) ?? throw new StoreException("That product does not exist.");
        if (quantity < 1 || quantity > MaxPerLine) throw new StoreException($"Enter a quantity from 1 to {MaxPerLine}.", "quantity");
        if (product.MembersOnly && user?.IsMember != true) throw new StoreException($"{product.Name} is for members only.");
        if (product.Stock == 0) throw new StoreException($"{product.Name} is out of stock.");
        var current = Quantity(user, session, productId);
        Set(user, session, product, current + quantity);
    }

    public void Update(User? user, ISession session, int productId, int quantity)
    {
        var product = db.Products.Find(productId) ?? throw new StoreException("That product does not exist.");
        if (quantity < 0 || quantity > MaxPerLine) throw new StoreException($"Enter a quantity from 0 to {MaxPerLine}.", "quantity");
        Set(user, session, product, quantity);
    }

    public void Clear(User? user, ISession session)
    {
        if (user is null) session.Remove(SessionKey);
        else gate.Run(db, () => db.CartItems.RemoveRange(db.CartItems.Where(c => c.UserId == user.Id)));
    }

    /// <summary>Moves the guest cart into the account cart on login, capped at stock and the per-line limit.</summary>
    public void Merge(User user, ISession session)
    {
        var guest = Guest(session);
        session.Remove(SessionKey);
        foreach (var (productId, quantity) in guest)
        {
            var product = db.Products.Find(productId);
            if (product is null || (product.MembersOnly && !user.IsMember)) continue;
            var cap = Math.Min(product.Stock, MaxPerLine);
            var merged = Math.Min(cap, Quantity(user, session, productId) + quantity);
            if (merged > 0) Set(user, session, product, merged);
        }
    }

    private int Quantity(User? user, ISession session, int productId) =>
        user is null ? Guest(session).GetValueOrDefault(productId) : db.CartItems.Where(c => c.UserId == user.Id && c.ProductId == productId).Select(c => c.Quantity).FirstOrDefault();

    // The quantity is validated against stock here so every add, update and merge shares one rule.
    private void Set(User? user, ISession session, Product product, int quantity)
    {
        if (quantity > MaxPerLine) throw new StoreException($"You can have at most {MaxPerLine} of one item in the cart.", "quantity");
        if (quantity > product.Stock) throw new StoreException($"Only {product.Stock} of {product.Name} left in stock.", "quantity");
        if (user is null)
        {
            var guest = Guest(session);
            if (quantity == 0) guest.Remove(product.Id); else guest[product.Id] = quantity;
            SaveGuest(session, guest);
            return;
        }
        gate.Run(db, () =>
        {
            var item = db.CartItems.FirstOrDefault(c => c.UserId == user.Id && c.ProductId == product.Id);
            if (quantity == 0) { if (item != null) db.CartItems.Remove(item); }
            else if (item is null) db.CartItems.Add(new CartItem { UserId = user.Id, ProductId = product.Id, Quantity = quantity });
            else item.Quantity = quantity;
        });
    }
}
