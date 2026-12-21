using System.ComponentModel.DataAnnotations;
using System.Security.Claims;
using Microsoft.AspNetCore.Authentication;
using Microsoft.AspNetCore.Authentication.Cookies;
using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Mvc;
using Storefront.Models;
using Storefront.Services;
using Storefront.Web;

namespace Storefront.Controllers;

public record RegisterForm(
    [Required(ErrorMessage = "Enter your name.")][StringLength(80)] string? Name,
    [Required(ErrorMessage = "Enter your email address.")][EmailAddress(ErrorMessage = "Enter a valid email address, like name@example.com.")][StringLength(254)] string? Email,
    [Required(ErrorMessage = "Enter a password.")] string? Password,
    string? Confirm);

public record LoginForm(
    [Required(ErrorMessage = "Enter your email address.")][EmailAddress(ErrorMessage = "Enter a valid email address, like name@example.com.")] string? Email,
    [Required(ErrorMessage = "Enter your password.")] string? Password,
    string? ReturnUrl);

public record AddressForm(
    [Required(ErrorMessage = "Enter the street address.")][StringLength(120)] string? Line1,
    [Required(ErrorMessage = "Enter the city.")][StringLength(80)] string? City,
    [Required(ErrorMessage = "Enter the postal code.")][StringLength(12)] string? PostalCode,
    bool MakeDefault);

public class AccountController(Accounts accounts, Cart cart, PaymentGateway payments) : StoreController(accounts)
{
    private readonly Accounts _accounts = accounts;

    [HttpGet("/register")]
    public IActionResult Register() => View(new RegisterForm(null, null, null, null));

    [HttpPost("/register")]
    public async Task<IActionResult> Register(RegisterForm form)
    {
        if (!string.IsNullOrEmpty(form.Password) && !Passwords.IsValid(form.Password)) ModelState.AddModelError("Password", Passwords.RuleMessage);
        else if (form.Password != form.Confirm) ModelState.AddModelError("Confirm", "The two passwords do not match.");
        if (!ModelState.IsValid) return View(form with { Password = null, Confirm = null });
        try
        {
            var user = _accounts.Register(form.Name!, form.Email!, form.Password!);
            await SignIn(user);
            return Redirect("/");
        }
        catch (StoreException e)
        {
            Reject(e);
            return View(form with { Password = null, Confirm = null });
        }
    }

    [HttpGet("/login")]
    public IActionResult Login(string? returnUrl) => View(new LoginForm(null, null, returnUrl));

    [HttpPost("/login")]
    public async Task<IActionResult> Login(LoginForm form)
    {
        if (!ModelState.IsValid) return View(form with { Password = null });
        try
        {
            var user = _accounts.Authenticate(form.Email!, form.Password!);
            await SignIn(user);
            cart.Merge(user, HttpContext.Session);
            return Url.IsLocalUrl(form.ReturnUrl) ? LocalRedirect(form.ReturnUrl!) : Redirect("/");
        }
        catch (StoreException e)
        {
            Reject(e);
            return View(form with { Password = null });
        }
    }

    [HttpPost("/logout")]
    public async Task<IActionResult> Logout()
    {
        await HttpContext.SignOutAsync(CookieAuthenticationDefaults.AuthenticationScheme);
        return Redirect("/");
    }

    [Authorize, HttpGet("/profile")]
    public IActionResult Profile() => ProfileView(new AddressForm(null, null, null, false));

    [Authorize, HttpPost("/profile/addresses")]
    public IActionResult AddAddress(AddressForm form)
    {
        if (ModelState.IsValid)
        {
            _accounts.AddAddress(UserId!.Value, form.Line1!, form.City!, form.PostalCode!, form.MakeDefault);
            TempData["Status"] = "Address saved.";
            return Redirect("/profile");
        }
        return ProfileView(form);
    }

    [Authorize, HttpPost("/profile/addresses/{id:int}/default")]
    public IActionResult MakeDefault(int id)
    {
        try { _accounts.MakeDefault(UserId!.Value, id); TempData["Status"] = "Default address changed."; }
        catch (StoreException) { return NotFound(); }
        return Redirect("/profile");
    }

    [HttpGet("/membership")]
    public IActionResult Membership() => View(_accounts.Plans());

    [Authorize, HttpPost("/membership/join")]
    public IActionResult Join(string plan, string card)
    {
        try { _accounts.Join(UserId!.Value, plan, card, payments); }
        catch (StoreException e) { return Flash("Error", e.Message, "/membership"); }
        return Flash("Status", "Welcome to the membership.", "/membership");
    }

    private IActionResult ProfileView(AddressForm form)
    {
        ViewData["Addresses"] = _accounts.Addresses(UserId!.Value);
        return View("Profile", form);
    }

    private Task SignIn(User user)
    {
        var identity = new ClaimsIdentity(
            [new Claim(ClaimTypes.NameIdentifier, user.Id.ToString()), new Claim(ClaimTypes.Name, user.Name), new Claim(ClaimTypes.Role, user.Role.ToString())],
            CookieAuthenticationDefaults.AuthenticationScheme);
        return HttpContext.SignInAsync(CookieAuthenticationDefaults.AuthenticationScheme, new ClaimsPrincipal(identity));
    }
}
