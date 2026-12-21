using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Mvc;
using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;
using Storefront.Services;
using Storefront.Web;

namespace Storefront.Controllers;

[Authorize(Roles = "Support,Manager")]
public class AdminController(Accounts accounts, Orders orders, Returns returns, Catalog catalog, StoreDb db) : StoreController(accounts)
{
    [HttpGet("/admin/orders")]
    public IActionResult ListOrders(string? q, OrderStatus? status)
    {
        var found = orders.WithDetails();
        if (status is { } s) found = found.Where(o => o.Status == s);
        if (int.TryParse(q, out var id)) found = found.Where(o => o.Id == id);
        else if (!string.IsNullOrWhiteSpace(q)) found = found.Where(o => o.User!.Email.Contains(q.Trim()));
        ViewData["Q"] = q;
        ViewData["Status"] = status;
        return View("Orders", found.OrderByDescending(o => o.Id).ToList());
    }

    [HttpPost("/admin/orders/{id:int}/advance")]
    public IActionResult Advance(int id)
    {
        try { orders.Advance(id); }
        catch (StoreException e) { return Flash("Error", e.Message, "/admin/orders"); }
        return Flash("Status", $"Order {id} moved on.", "/admin/orders");
    }

    [Authorize(Roles = "Manager"), HttpGet("/admin/products")]
    public IActionResult ListProducts(string? q)
    {
        var products = db.Products.AsQueryable();
        if (!string.IsNullOrWhiteSpace(q)) products = products.Where(p => p.Name.ToLower().Contains(q.Trim().ToLower()));
        ViewData["Q"] = q;
        return View("Products", products.OrderBy(p => p.Name).ToList());
    }

    [Authorize(Roles = "Manager"), HttpPost("/admin/products/{id:int}/restock")]
    public IActionResult Restock(int id, int quantity)
    {
        try { catalog.Restock(id, quantity); }
        catch (StoreException e) { return Flash("Error", e.Message, "/admin/products"); }
        return Flash("Status", "Stock added.", "/admin/products");
    }

    [Authorize(Roles = "Manager"), HttpGet("/admin/returns")]
    public IActionResult ListReturns() => View("Returns", returns.Pending());

    [Authorize(Roles = "Manager"), HttpPost("/admin/returns/{id:int}/approve")]
    public IActionResult ApproveReturn(int id) => Decide(() => returns.Approve(id), "Return approved and refunded.");

    [Authorize(Roles = "Manager"), HttpPost("/admin/returns/{id:int}/reject")]
    public IActionResult RejectReturn(int id) => Decide(() => returns.Reject(id), "Return rejected.");

    [Authorize(Roles = "Manager"), HttpGet("/admin/promotions")]
    public IActionResult ListPromotions()
    {
        ViewData["Policies"] = db.ReturnPolicies.OrderBy(p => p.Version).ToList();
        return View("Promotions", db.Coupons.OrderBy(c => c.Code).ToList());
    }

    private IActionResult Decide(Action decision, string done)
    {
        try { decision(); }
        catch (StoreException e) { return Flash("Error", e.Message, "/admin/returns"); }
        return Flash("Status", done, "/admin/returns");
    }
}

public class ErrorController(Accounts accounts) : StoreController(accounts)
{
    [Route("/error/{code:int}")]
    public IActionResult Show(int code)
    {
        Response.StatusCode = code;
        return View(code is 403 or 404 ? code.ToString() : "500");
    }
}
