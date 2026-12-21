using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Mvc;
using Storefront.Services;
using Storefront.Web;

namespace Storefront.Controllers;

public class CatalogController(Accounts accounts, Catalog catalog) : StoreController(accounts)
{
    [HttpGet("/")]
    [HttpGet("/products")]
    public IActionResult Index(string? q, string? category, bool inStock, string? sort, int page = 1)
    {
        ViewData["Categories"] = catalog.Categories();
        ViewData["FavoriteIds"] = catalog.FavoriteIds(UserId);
        ViewData["Query"] = new CatalogQuery(q, category, inStock, sort, page);
        return View(catalog.Search(new CatalogQuery(q, category, inStock, sort, page)));
    }

    [HttpGet("/products/{slug}")]
    public IActionResult Show(string slug)
    {
        var product = catalog.Find(slug);
        if (product is null) return NotFound();
        ViewData["FavoriteIds"] = catalog.FavoriteIds(UserId);
        return View(product);
    }
}

[Authorize]
public class FavoritesController(Accounts accounts, Catalog catalog) : StoreController(accounts)
{
    [HttpGet("/favorites")]
    public IActionResult Index()
    {
        ViewData["FavoriteIds"] = catalog.FavoriteIds(UserId);
        return View(catalog.Favorites(UserId!.Value));
    }

    [HttpPost("/favorites/{id:int}")]
    public IActionResult Add(int id) => Set(id, true);

    [HttpPost("/favorites/{id:int}/remove")]
    public IActionResult Remove(int id) => Set(id, false);

    private IActionResult Set(int id, bool on)
    {
        try { catalog.SetFavorite(UserId!.Value, id, on); }
        catch (StoreException e) { return Flash("Error", e.Message, "/"); }
        return Flash("Status", on ? "Added to your favorites." : "Removed from your favorites.", "/favorites");
    }
}
