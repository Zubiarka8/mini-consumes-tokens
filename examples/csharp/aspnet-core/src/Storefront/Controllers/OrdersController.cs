using System.ComponentModel.DataAnnotations;
using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Mvc;
using Storefront.Models;
using Storefront.Services;
using Storefront.Web;

namespace Storefront.Controllers;

public record CheckoutForm(
    int AddressId,
    [Required(ErrorMessage = "Enter your card number.")] string? Card,
    string? CouponCode,
    string? Key);

[Authorize]
public class CheckoutController(Accounts accounts, Cart cart, Pricing pricing, Checkout checkout) : StoreController(accounts)
{
    private readonly Accounts _accounts = accounts;

    [HttpGet("/checkout")]
    public IActionResult Index(string? couponCode) => Page(new CheckoutForm(0, null, couponCode, Guid.NewGuid().ToString("N")), couponCode);

    [HttpPost("/checkout")]
    public IActionResult Place(CheckoutForm form)
    {
        if (ModelState.IsValid)
        {
            try
            {
                var order = checkout.PlaceOrder(UserId!.Value, form.AddressId, form.Card!, form.Key ?? "", form.CouponCode);
                TempData["Status"] = $"Order {order.Id} confirmed.";
                return Redirect($"/orders/{order.Id}");
            }
            catch (StoreException e) { Reject(e); }
        }
        // A rejected form keeps its idempotency key: retrying the same form must not create a second order.
        return Page(form with { Card = null }, form.CouponCode);
    }

    private IActionResult Page(CheckoutForm form, string? couponCode)
    {
        var user = CurrentUser;
        var lines = cart.Lines(user, null);
        try { ViewData["Quote"] = pricing.Quote(user, lines, couponCode); }
        catch (StoreException e) { Reject(e); ViewData["Quote"] = pricing.Quote(user, lines, null); }
        ViewData["Lines"] = lines;
        ViewData["Addresses"] = _accounts.Addresses(user!.Id);
        return View("Index", form);
    }
}

[Authorize]
public class OrdersController(Accounts accounts, Orders orders, Returns returns) : StoreController(accounts)
{
    [HttpGet("/orders")]
    public IActionResult Index() => View(orders.WithDetails().Where(o => o.UserId == UserId).OrderByDescending(o => o.Id).ToList());

    [HttpGet("/orders/{id:int}")]
    public IActionResult Show(int id)
    {
        var order = Visible(id);
        if (order is null) return NotFound();
        ViewData["Returns"] = returns.ForOrder(id);
        return View(order);
    }

    [HttpPost("/orders/{id:int}/cancel")]
    public IActionResult Cancel(int id)
    {
        if (Visible(id) is null) return NotFound();
        try { orders.Cancel(id); }
        catch (StoreException e) { return Flash("Error", e.Message, $"/orders/{id}"); }
        return Flash("Status", "Order cancelled and refunded.", $"/orders/{id}");
    }

    [HttpPost("/orders/{id:int}/return")]
    public IActionResult Return(int id, Dictionary<int, int> quantities)
    {
        if (Visible(id, ownOnly: true) is null) return NotFound();
        try { returns.Request(id, quantities); }
        catch (StoreException e) { return Flash("Error", e.Message, $"/orders/{id}"); }
        return Flash("Status", "Return requested.", $"/orders/{id}");
    }

    // Another customer's order is a 404 so its existence is not revealed.
    private Order? Visible(int id, bool ownOnly = false)
    {
        var order = orders.Find(id);
        return order is not null && (order.UserId == UserId || (IsStaff && !ownOnly)) ? order : null;
    }
}
