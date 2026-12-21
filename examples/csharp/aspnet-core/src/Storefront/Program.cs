using Microsoft.AspNetCore.Authentication.Cookies;
using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Services;
using Storefront.Web;

var builder = WebApplication.CreateBuilder(args);
var dataDir = builder.Configuration["Store:DataDir"] ?? "data";
Directory.CreateDirectory(dataDir);

builder.Services.AddDbContext<StoreDb>(o => o.UseSqlite($"Data Source={Path.Combine(dataDir, "store.db")};Default Timeout=30"));
builder.Services.AddSingleton<WriteGate>();
builder.Services.AddSingleton<PaymentGateway>();
builder.Services.AddScoped<Inventory>();
builder.Services.AddScoped<Pricing>();
builder.Services.AddScoped<Cart>();
builder.Services.AddScoped<Checkout>();
builder.Services.AddScoped<Orders>();
builder.Services.AddScoped<Returns>();
builder.Services.AddScoped<Accounts>();
builder.Services.AddScoped<Catalog>();
builder.Services.AddScoped<Seed>();
builder.Services.AddScoped<OrderMailer>();
builder.Services.AddDistributedMemoryCache();
builder.Services.AddSession(o => o.Cookie.HttpOnly = true);
builder.Services.AddControllersWithViews(o =>
{
    o.Filters.Add<LayoutDataFilter>();
    o.Filters.Add(new Microsoft.AspNetCore.Mvc.AutoValidateAntiforgeryTokenAttribute());
});
builder.Services.AddAuthentication(CookieAuthenticationDefaults.AuthenticationScheme).AddCookie(o =>
{
    o.LoginPath = "/login";
    // A signed-in user without the role gets a real 403 page, not a redirect to the login form.
    o.Events.OnRedirectToAccessDenied = ctx => { ctx.Response.StatusCode = StatusCodes.Status403Forbidden; return Task.CompletedTask; };
});
builder.Services.AddAuthorization();

var app = builder.Build();

using (var scope = app.Services.CreateScope())
{
    Migrator.Apply(scope.ServiceProvider.GetRequiredService<StoreDb>());
    if (app.Configuration.GetValue<bool>("Store:Seed"))
    {
        var given = Environment.GetEnvironmentVariable("STORE_SEED_PASSWORD");
        var password = scope.ServiceProvider.GetRequiredService<Seed>().Run(given);
        if (string.IsNullOrWhiteSpace(given)) Console.WriteLine($"Generated demo password (shown once): {password}");
    }
}

app.UseExceptionHandler("/error/500");
app.UseStatusCodePagesWithReExecute("/error/{0}");
app.UseStaticFiles();
app.UseRouting();
app.UseSession();
app.UseAuthentication();
app.UseAuthorization();
app.MapControllers();
app.Run();

public partial class Program;
