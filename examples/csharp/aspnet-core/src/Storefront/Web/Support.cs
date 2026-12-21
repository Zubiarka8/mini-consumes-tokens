using System.Security.Claims;
using Microsoft.AspNetCore.Mvc;
using Microsoft.AspNetCore.Mvc.Filters;
using Storefront.Models;
using Storefront.Services;

namespace Storefront.Web;

/// <summary>Puts the signed-in user and cart size where the shared layout reads them.</summary>
public class LayoutDataFilter(Accounts accounts, Cart cart) : IActionFilter
{
    public void OnActionExecuting(ActionExecutingContext context)
    {
        if (context.Controller is not Controller controller) return;
        var user = context.HttpContext.User.GetId() is { } id ? accounts.Find(id) : null;
        controller.ViewData["User"] = user;
        controller.ViewData["CartCount"] = cart.Count(user, context.HttpContext.Session);
    }

    public void OnActionExecuted(ActionExecutedContext context) { }
}

public static class PrincipalExtensions
{
    public static int? GetId(this ClaimsPrincipal principal) =>
        int.TryParse(principal.FindFirstValue(ClaimTypes.NameIdentifier), out var id) ? id : null;
}

/// <summary>Shared helpers: the signed-in user, flash messages and redirects that never leave the site.</summary>
public abstract class StoreController(Accounts accounts) : Controller
{
    protected int? UserId => User.GetId();
    protected User? CurrentUser => UserId is { } id ? accounts.Find(id) : null;
    protected bool IsStaff => User.IsInRole(nameof(Role.Support)) || User.IsInRole(nameof(Role.Manager));

    protected IActionResult Flash(string key, string message, string fallback)
    {
        TempData[key] = message;
        return LocalBack(fallback);
    }

    protected IActionResult LocalBack(string fallback)
    {
        var back = Request.Headers.Referer.ToString();
        if (Uri.TryCreate(back, UriKind.Absolute, out var uri) && uri.Host == Request.Host.Host) return LocalRedirect(uri.PathAndQuery);
        return LocalRedirect(fallback);
    }

    /// <summary>Turns a business rejection into a message on the field at fault, or on the whole form.</summary>
    protected void Reject(StoreException error) => ModelState.AddModelError(error.Field ?? "", error.Message);
}
