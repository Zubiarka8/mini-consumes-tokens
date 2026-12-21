using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public record CatalogQuery(string? Q, string? Category, bool InStock, string? Sort, int Page);

public record CatalogPage(List<Product> Items, int Page, int Pages);

public class Catalog(StoreDb db, WriteGate gate)
{
    public const int PageSize = 6;

    public CatalogPage Search(CatalogQuery query)
    {
        var products = db.Products.Include(p => p.Images).Include(p => p.Category).AsQueryable();
        if (!string.IsNullOrWhiteSpace(query.Q))
        {
            var term = query.Q.Trim().ToLower();
            products = products.Where(p => p.Name.ToLower().Contains(term) || p.Description.ToLower().Contains(term));
        }
        if (!string.IsNullOrEmpty(query.Category)) products = products.Where(p => p.Category!.Slug == query.Category);
        if (query.InStock) products = products.Where(p => p.Stock > 0);
        products = query.Sort switch
        {
            "price-asc" => products.OrderBy(p => p.PriceCents).ThenBy(p => p.Id),
            "price-desc" => products.OrderByDescending(p => p.PriceCents).ThenBy(p => p.Id),
            _ => products.OrderBy(p => p.Name),
        };
        var total = products.Count();
        var pages = Math.Max(1, (total + PageSize - 1) / PageSize);
        var page = Math.Clamp(query.Page, 1, pages);
        return new CatalogPage(products.Skip((page - 1) * PageSize).Take(PageSize).ToList(), page, pages);
    }

    public List<Category> Categories() => db.Categories.OrderBy(c => c.Name).ToList();

    public Product? Find(string slug) => db.Products.Include(p => p.Images).Include(p => p.Category).FirstOrDefault(p => p.Slug == slug);

    public void Restock(int productId, int quantity)
    {
        if (quantity < 1 || quantity > 10_000) throw new StoreException("Enter a quantity from 1 to 10000.", "quantity");
        gate.Run(db, () =>
        {
            var product = db.Products.Find(productId) ?? throw new StoreException("That product does not exist.");
            new Inventory(db).Adjust(product, quantity, "restock", "admin");
        });
    }

    public HashSet<int> FavoriteIds(int? userId) =>
        userId is null ? new() : db.Favorites.Where(f => f.UserId == userId).Select(f => f.ProductId).ToHashSet();

    public List<Product> Favorites(int userId) =>
        db.Products.Include(p => p.Images).Where(p => db.Favorites.Any(f => f.UserId == userId && f.ProductId == p.Id)).OrderBy(p => p.Name).ToList();

    public void SetFavorite(int userId, int productId, bool on)
    {
        gate.Run(db, () =>
        {
            if (db.Products.Find(productId) is null) throw new StoreException("That product does not exist.");
            var existing = db.Favorites.FirstOrDefault(f => f.UserId == userId && f.ProductId == productId);
            if (on && existing is null) db.Favorites.Add(new Favorite { UserId = userId, ProductId = productId });
            if (!on && existing != null) db.Favorites.Remove(existing);
        });
    }
}
