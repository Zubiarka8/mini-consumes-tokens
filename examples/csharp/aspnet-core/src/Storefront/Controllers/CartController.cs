using Microsoft.AspNetCore.Mvc;
using Storefront.Services;
using Storefront.Web;

namespace Storefront.Controllers;

public class CartController(Accounts accounts, Cart cart, Pricing pricing) : StoreController(accounts)
{
    [HttpGet("/cart")]
    public IActionResult Index()
    {
        var user = CurrentUser;
        var lines = cart.Lines(user, HttpContext.Session);
        ViewData["Quote"] = pricing.Quote(user, lines, null);
        return View(lines);
    }

    [HttpPost("/cart/add")]
    public IActionResult Add(int productId, int quantity = 1) =>
        Act(() => cart.Add(CurrentUser, HttpContext.Session, productId, quantity), "Added to your cart.");

    [HttpPost("/cart/update")]
    public IActionResult Update(int productId, int quantity) =>
        Act(() => cart.Update(CurrentUser, HttpContext.Session, productId, quantity), "Cart updated.");

    [HttpPost("/cart/remove")]
    public IActionResult Remove(int productId) =>
        Act(() => cart.Update(CurrentUser, HttpContext.Session, productId, 0), "Item removed.");

    [HttpPost("/cart/clear")]
    public IActionResult Clear() => Act(() => cart.Clear(CurrentUser, HttpContext.Session), "Cart emptied.");

    private IActionResult Act(Action change, string done)
    {
        try { change(); }
        catch (StoreException e) { return Flash("Error", e.Message, "/cart"); }
        return Flash("Status", done, "/cart");
    }
}
