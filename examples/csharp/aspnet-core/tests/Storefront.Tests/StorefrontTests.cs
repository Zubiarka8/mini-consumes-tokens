using System.Net;
using System.Text.RegularExpressions;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Storefront.Data;
using Storefront.Models;
using Storefront.Services;
using Xunit;

namespace Storefront.Tests;

/// <summary>Each test gets its own seeded SQLite database in a temporary directory.</summary>
public sealed class StoreFixture : WebApplicationFactory<Program>
{
    public const string Password = "12345678";
    public readonly string Dir = Directory.CreateTempSubdirectory("storefront-test").FullName;
    private int _counter;

    public StoreFixture()
    {
        Environment.SetEnvironmentVariable("STORE_SEED_PASSWORD", Password);
        _ = Services; // starts the host: migrates and seeds
    }

    protected override void ConfigureWebHost(Microsoft.AspNetCore.Hosting.IWebHostBuilder builder)
    {
        builder.UseSetting("Store:DataDir", Dir);
        builder.UseSetting("Store:Seed", "true");
    }

    public T With<T>(Func<IServiceProvider, T> work)
    {
        using var scope = Services.CreateScope();
        return work(scope.ServiceProvider);
    }

    public void With(Action<IServiceProvider> work) => With<int>(s => { work(s); return 0; });

    public int Product(string slug) => With(s => s.GetRequiredService<StoreDb>().Products.First(p => p.Slug == slug).Id);
    public int Stock(string slug) => With(s => s.GetRequiredService<StoreDb>().Products.AsNoTracking().First(p => p.Slug == slug).Stock);

    /// <summary>A new customer with an address and the given cart, optionally a plus member.</summary>
    public (int User, int Address) Customer(string slug, int quantity, bool member = false)
    {
        var n = Interlocked.Increment(ref _counter);
        return With(s =>
        {
            var accounts = s.GetRequiredService<Accounts>();
            var user = accounts.Register("Buyer", $"buyer{n}-{Guid.NewGuid():N}@example.test", Password);
            var address = accounts.AddAddress(user.Id, "1 Test Road", "Testville", "10000");
            if (member) accounts.Join(user.Id, "plus", "4242 4242 4242 4242", s.GetRequiredService<PaymentGateway>());
            s.GetRequiredService<Cart>().Add(accounts.Find(user.Id), null!, Product(slug), quantity);
            return (user.Id, address.Id);
        });
    }

    public Order Buy(int user, int address, string? coupon = null, string? key = null, string card = "4242 4242 4242 4242") =>
        With(s => s.GetRequiredService<Checkout>().PlaceOrder(user, address, card, key ?? Guid.NewGuid().ToString("N"), coupon));

    public Order DeliveredOrder(string slug = "enamel-mug", int quantity = 3, string? coupon = null)
    {
        var (user, address) = Customer(slug, quantity);
        var order = Buy(user, address, coupon);
        for (var i = 0; i < 3; i++) With(s => s.GetRequiredService<Orders>().Advance(order.Id));
        return With(s => s.GetRequiredService<Orders>().Find(order.Id)!);
    }

    public HttpClient Browser() => CreateClient(new WebApplicationFactoryClientOptions { AllowAutoRedirect = false });

    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing);
        try { Directory.Delete(Dir, true); } catch (IOException) { }
    }
}

/// <summary>A dictionary-backed session so the cart can be exercised without a browser.</summary>
public sealed class FakeSession : ISession
{
    private readonly Dictionary<string, byte[]> _values = new();
    public bool IsAvailable => true;
    public string Id => "test";
    public IEnumerable<string> Keys => _values.Keys;
    public void Clear() => _values.Clear();
    public Task CommitAsync(CancellationToken cancellationToken = default) => Task.CompletedTask;
    public Task LoadAsync(CancellationToken cancellationToken = default) => Task.CompletedTask;
    public void Remove(string key) => _values.Remove(key);
    public void Set(string key, byte[] value) => _values[key] = value;
    public bool TryGetValue(string key, out byte[]? value) => _values.TryGetValue(key, out value);
}

public class StorefrontTests : IDisposable
{
    private readonly StoreFixture _store = new();
    public void Dispose() => _store.Dispose();

    private static StoreException Rejected(Action action) => Assert.Throws<StoreException>(action);

    private async Task<string> Token(HttpClient client, string path)
    {
        var html = await client.GetStringAsync(path);
        return Regex.Match(html, "name=\"__RequestVerificationToken\" type=\"hidden\" value=\"([^\"]+)\"").Groups[1].Value;
    }

    private async Task<HttpResponseMessage> Post(HttpClient client, string form, string path, params (string, string)[] fields)
    {
        var data = fields.Select(f => new KeyValuePair<string, string>(f.Item1, f.Item2)).Append(new("__RequestVerificationToken", await Token(client, form)));
        return await client.PostAsync(path, new FormUrlEncodedContent(data));
    }

    private async Task<HttpClient> LoginAs(string email)
    {
        var client = _store.Browser();
        var response = await Post(client, "/login", "/login", ("Email", email), ("Password", StoreFixture.Password));
        Assert.Equal(HttpStatusCode.Redirect, response.StatusCode);
        return client;
    }

    // ---- accounts and visible errors

    [Fact]
    public async Task Register_ShowsFieldErrorsInThePageAndKeepsTheInput()
    {
        var client = _store.Browser();
        var response = await Post(client, "/register", "/register", ("Name", "Zed"), ("Email", "not-an-email"), ("Password", "abc"), ("Confirm", "abc"));
        var html = await response.Content.ReadAsStringAsync();
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        Assert.Contains("Enter a valid email address, like name@example.com.", html);
        Assert.Contains("Use 8 to 64 digits (0-9) only", html);
        Assert.Contains("value=\"Zed\"", html);
        Assert.Contains("aria-invalid=\"true\"", html);
        Assert.Contains("role=\"alert\"", html);
        Assert.DoesNotContain("value=\"abc\"", html);
    }

    [Theory]
    [InlineData("1234567")]
    [InlineData("1234 5678")]
    [InlineData("12345678a")]
    [InlineData("١٢٣٤٥٦٧٨")]
    public void Passwords_RejectAnythingButAsciiDigits(string password) =>
        Rejected(() => _store.With(s => s.GetRequiredService<Accounts>().Register("A", "a@example.test", password)));

    [Fact]
    public void Register_RejectsADuplicateEmailIgnoringCase() =>
        Assert.Equal("email", Rejected(() => _store.With(s => s.GetRequiredService<Accounts>().Register("A", "ALICE@storefront.example", StoreFixture.Password))).Field);

    [Fact]
    public async Task Login_UsesOneMessageForUnknownAccountsAndWrongPasswords()
    {
        var messages = new List<string>();
        foreach (var (email, password) in new[] { ("nobody@example.test", "12345678"), ("alice@storefront.example", "00000000") })
        {
            var response = await Post(_store.Browser(), "/login", "/login", ("Email", email), ("Password", password));
            Assert.Equal(HttpStatusCode.OK, response.StatusCode);
            var html = await response.Content.ReadAsStringAsync();
            Assert.Contains(Accounts.BadLogin, html);
            messages.Add(Regex.Replace(html, "__RequestVerificationToken[^>]*", ""));
        }
        Assert.Equal(messages[0].Replace("nobody@example.test", "X"), messages[1].Replace("alice@storefront.example", "X"));
    }

    [Fact]
    public async Task Login_IgnoresAReturnUrlThatLeavesTheSite()
    {
        var response = await Post(_store.Browser(), "/login?returnUrl=https://evil.test", "/login", ("Email", "alice@storefront.example"), ("Password", StoreFixture.Password), ("ReturnUrl", "https://evil.test"));
        Assert.Equal("/", response.Headers.Location!.OriginalString);
    }

    [Fact]
    public void Addresses_KeepExactlyOneDefault() => _store.With(s =>
    {
        var accounts = s.GetRequiredService<Accounts>();
        var alice = s.GetRequiredService<StoreDb>().Users.First(u => u.Email == "alice@storefront.example");
        var second = accounts.AddAddress(alice.Id, "2 Other Road", "Portville", "40100", makeDefault: true);
        Assert.Equal([second.Id], accounts.Addresses(alice.Id).Where(a => a.IsDefault).Select(a => a.Id));
        Rejected(() => accounts.MakeDefault(alice.Id, 999_999));
    });

    // ---- authorization

    [Fact]
    public async Task Anonymous_IsSentToLogin_CustomerGets403_OtherOrdersAre404()
    {
        var anonymous = _store.Browser();
        var redirect = await anonymous.GetAsync("/orders/1");
        Assert.Equal(HttpStatusCode.Redirect, redirect.StatusCode);
        Assert.StartsWith("/login", redirect.Headers.Location!.OriginalString.Replace("http://localhost", ""));

        var bruno = await LoginAs("bruno@storefront.example");
        Assert.Equal(HttpStatusCode.Forbidden, (await bruno.GetAsync("/admin/orders")).StatusCode);
        var sampleOrder = _store.With(s => s.GetRequiredService<StoreDb>().Orders.First().Id);
        Assert.Equal(HttpStatusCode.NotFound, (await bruno.GetAsync($"/orders/{sampleOrder}")).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await bruno.GetAsync("/no-such-page")).StatusCode);

        var alice = await LoginAs("alice@storefront.example");
        Assert.Equal(HttpStatusCode.OK, (await alice.GetAsync($"/orders/{sampleOrder}")).StatusCode);
    }

    [Fact]
    public async Task Support_ViewsOrdersButOnlyManagersReachProductsReturnsAndCoupons()
    {
        var sam = await LoginAs("sam.support@storefront.example");
        Assert.Equal(HttpStatusCode.OK, (await sam.GetAsync("/admin/orders")).StatusCode);
        foreach (var path in new[] { "/admin/products", "/admin/returns", "/admin/promotions" })
            Assert.Equal(HttpStatusCode.Forbidden, (await sam.GetAsync(path)).StatusCode);
    }

    [Fact]
    public async Task Manager_AdminPagesRender()
    {
        var maria = await LoginAs("maria.manager@storefront.example");
        foreach (var path in new[] { "/admin/orders", "/admin/products", "/admin/returns", "/admin/promotions", "/profile", "/orders", "/favorites", "/membership" })
            Assert.Equal(HttpStatusCode.OK, (await maria.GetAsync(path)).StatusCode);
    }

    [Fact]
    public async Task Posts_WithoutAnAntiforgeryTokenAreRejected()
    {
        var alice = await LoginAs("alice@storefront.example");
        var response = await alice.PostAsync("/cart/clear", new FormUrlEncodedContent([]));
        Assert.Equal(HttpStatusCode.BadRequest, response.StatusCode);
    }

    // ---- catalog, favorites, cart

    [Fact]
    public void Catalog_SearchFiltersAndPaginates() => _store.With(s =>
    {
        var catalog = s.GetRequiredService<Catalog>();
        Assert.Equal(12, catalog.Search(new CatalogQuery(null, null, false, null, 1)).Items.Count + catalog.Search(new CatalogQuery(null, null, false, null, 2)).Items.Count);
        Assert.Equal(2, catalog.Search(new CatalogQuery(null, null, false, null, 1)).Pages);
        Assert.Equal(["Enamel Mug"], catalog.Search(new CatalogQuery("enamel", null, false, null, 1)).Items.Select(p => p.Name));
        Assert.DoesNotContain(catalog.Search(new CatalogQuery(null, "stationery", true, null, 1)).Items, p => p.Stock == 0);
        Assert.Equal("Dot Grid Notebook", catalog.Search(new CatalogQuery(null, null, false, "price-asc", 1)).Items[0].Name);
    });

    [Fact]
    public void Favorites_AreStoredPerAccount() => _store.With(s =>
    {
        var catalog = s.GetRequiredService<Catalog>();
        var users = s.GetRequiredService<StoreDb>().Users.ToList();
        var (alice, bruno) = (users.First(u => u.Email.StartsWith("alice")).Id, users.First(u => u.Email.StartsWith("bruno")).Id);
        catalog.SetFavorite(alice, _store.Product("enamel-mug"), true);
        catalog.SetFavorite(alice, _store.Product("enamel-mug"), true);
        Assert.Single(catalog.Favorites(alice));
        Assert.Empty(catalog.Favorites(bruno));
        catalog.SetFavorite(alice, _store.Product("enamel-mug"), false);
        Assert.Empty(catalog.Favorites(alice));
    });

    [Fact]
    public void Cart_RejectsOutOfStockMembersOnlyAndOverStockQuantities() => _store.With(s =>
    {
        var cart = s.GetRequiredService<Cart>();
        var alice = s.GetRequiredService<Accounts>().Find(s.GetRequiredService<StoreDb>().Users.First(u => u.Email.StartsWith("alice")).Id);
        Assert.Contains("out of stock", Rejected(() => cart.Add(alice, null!, _store.Product("brass-pencil-case"), 1)).Message);
        Assert.Contains("members only", Rejected(() => cart.Add(alice, null!, _store.Product("copper-saucepan"), 1)).Message);
        Assert.Contains("Only 2", Rejected(() => cart.Add(alice, null!, _store.Product("compact-tent"), 3)).Message);
        Rejected(() => cart.Add(alice, null!, _store.Product("dot-grid-notebook"), 100));
        cart.Add(alice, null!, _store.Product("dot-grid-notebook"), 30);
        Rejected(() => cart.Add(alice, null!, _store.Product("dot-grid-notebook"), 30)); // 60 would exceed the 40 in stock
    });

    [Fact]
    public void Cart_CapsAtNinetyNinePerLine() => _store.With(s =>
    {
        _store.With(t => { var db = t.GetRequiredService<StoreDb>(); db.Products.First(p => p.Slug == "dot-grid-notebook").Stock = 500; db.SaveChanges(); return 0; });
        var cart = s.GetRequiredService<Cart>();
        var user = s.GetRequiredService<Accounts>().Find(s.GetRequiredService<StoreDb>().Users.First(u => u.Email.StartsWith("alice")).Id);
        cart.Add(user, null!, _store.Product("dot-grid-notebook"), 90);
        Assert.Contains("at most 99", Rejected(() => cart.Add(user, null!, _store.Product("dot-grid-notebook"), 10)).Message);
    });

    [Fact]
    public async Task GuestCart_MergesIntoTheAccountOnLoginCappedAtStock()
    {
        var client = _store.Browser();
        var add = async (string slug, int quantity) => await Post(client, "/", "/cart/add", ("productId", _store.Product(slug).ToString()), ("quantity", quantity.ToString()));
        Assert.Equal(HttpStatusCode.Redirect, (await add("compact-tent", 2)).StatusCode);
        Assert.Contains("Cart (2)", await client.GetStringAsync("/cart"));
        _store.With(s => { var db = s.GetRequiredService<StoreDb>(); db.Products.First(p => p.Slug == "compact-tent").Stock = 1; db.SaveChanges(); return 0; });
        await Post(client, "/login", "/login", ("Email", "alice@storefront.example"), ("Password", StoreFixture.Password));
        Assert.Contains("Cart (1)", await client.GetStringAsync("/cart"));
    }

    // ---- coupons, checkout

    [Fact]
    public void Coupons_EachRejectionHasItsOwnMessage()
    {
        var (guestless, address) = _store.Customer("enamel-mug", 1);
        string Try(string code) => Rejected(() => _store.Buy(guestless, address, code)).Message;
        Assert.Contains("does not exist", Try("NOPE"));
        Assert.Contains("expired", Try("EXPIRED5"));
        Assert.Contains("members only", Try("PLUS15"));
        Assert.Contains("Spend at least $100.00", Try("BIG20"));
    }

    [Fact]
    public void Coupon_CanBeUsedOncePerCustomer()
    {
        var (user, address) = _store.Customer("enamel-mug", 1);
        Assert.Equal(120, _store.Buy(user, address, "WELCOME10").DiscountCents);
        _store.With(s => s.GetRequiredService<Cart>().Add(s.GetRequiredService<Accounts>().Find(user), null!, _store.Product("enamel-mug"), 1));
        Assert.Contains("already used", Rejected(() => _store.Buy(user, address, "welcome10")).Message);
    }

    [Fact]
    public void Checkout_PricesMemberDiscountCouponAndShipping()
    {
        var (user, address) = _store.Customer("fountain-pen", 2, member: true); // 2 x 28.00, plus member: 10% off, free shipping
        var order = _store.Buy(user, address, "PLUS15");
        Assert.Equal((5600, 560 + 756, 0, 4284), (order.SubtotalCents, order.DiscountCents, order.ShippingCents, order.TotalCents));
        Assert.Equal(2, _store.Product("fountain-pen") > 0 ? 12 - _store.Stock("fountain-pen") : 0);
    }

    [Fact]
    public void Checkout_RetryWithTheSameKeyReturnsTheFirstOrderWithoutASecondCharge()
    {
        var (user, address) = _store.Customer("fountain-pen", 1);
        var first = _store.Buy(user, address, key: "retry-key");
        var again = _store.Buy(user, address, key: "retry-key");
        Assert.Equal(first.Id, again.Id);
        Assert.Equal(1, _store.With(s => s.GetRequiredService<StoreDb>().Orders.Count(o => o.IdempotencyKey == "retry-key")));
        Assert.Equal(11, _store.Stock("fountain-pen"));
        Assert.True(File.Exists(Path.Combine(_store.Dir, "mail", $"order-{first.Id}.txt")));
    }

    [Fact]
    public void Checkout_DeclinedCardRollsBackStockCouponAndCart()
    {
        var (user, address) = _store.Customer("fountain-pen", 1);
        Assert.Contains("declined", Rejected(() => _store.Buy(user, address, "WELCOME10", card: "4000 0000 0000 0002")).Message);
        Assert.Equal(12, _store.Stock("fountain-pen"));
        _store.With(s =>
        {
            var db = s.GetRequiredService<StoreDb>();
            Assert.Equal(0, db.Coupons.First(c => c.Code == "WELCOME10").Redemptions);
            Assert.Equal(0, db.CouponUses.Count());
            Assert.Equal(1, db.CartItems.Count(c => c.UserId == user));
            Assert.Equal(1, db.Orders.Count()); // only the seeded sample order
        });
    }

    [Fact]
    public void Checkout_RejectsAnotherCustomersAddress()
    {
        var (user, _) = _store.Customer("fountain-pen", 1);
        var (_, foreign) = _store.Customer("fountain-pen", 1);
        Assert.Equal("addressId", Rejected(() => _store.Buy(user, foreign)).Field);
    }

    // ---- concurrency invariants

    private static void InParallel(int count, Action<int> work)
    {
        var outcomes = new List<Exception?>(new Exception?[count]);
        Parallel.For(0, count, new ParallelOptions { MaxDegreeOfParallelism = count }, i =>
        {
            try { work(i); } catch (StoreException) { outcomes[i] = null; } catch (Exception e) { outcomes[i] = e; }
        });
        Assert.All(outcomes, e => Assert.Null(e));
    }

    [Fact]
    public void ParallelCheckouts_NeverOversellTheLastUnitsAndMovementsMatchStock()
    {
        var buyers = Enumerable.Range(0, 6).Select(_ => _store.Customer("compact-tent", 1)).ToList(); // stock 2
        var placed = 0;
        InParallel(6, i => { _store.Buy(buyers[i].User, buyers[i].Address); Interlocked.Increment(ref placed); });
        Assert.Equal(2, placed);
        Assert.Equal(0, _store.Stock("compact-tent"));
        _store.With(s => Assert.Equal(_store.Stock("compact-tent"), s.GetRequiredService<StoreDb>().StockMovements.Where(m => m.ProductId == _store.Product("compact-tent")).Sum(m => m.Delta)));
    }

    [Fact]
    public void TheLastCouponRedemptionGoesToExactlyOneOfSeveralParallelCheckouts()
    {
        _store.With(s => { var db = s.GetRequiredService<StoreDb>(); db.Coupons.First(c => c.Code == "BIG20").Redemptions = 499; db.SaveChanges(); return 0; });
        var buyers = Enumerable.Range(0, 4).Select(_ => _store.Customer("walnut-cutting-board", 3)).ToList(); // 117.00, above the minimum
        var used = 0;
        InParallel(4, i => { _store.Buy(buyers[i].User, buyers[i].Address, "BIG20"); Interlocked.Increment(ref used); });
        Assert.Equal(1, used);
        Assert.Equal(500, _store.With(s => s.GetRequiredService<StoreDb>().Coupons.First(c => c.Code == "BIG20").Redemptions));
    }

    [Fact]
    public void ParallelRetriesOfOneKeyCreateOneOrder()
    {
        var (user, address) = _store.Customer("fountain-pen", 1);
        var ids = new int[5];
        InParallel(5, i => ids[i] = _store.Buy(user, address, key: "same").Id);
        Assert.Single(ids.Distinct());
        Assert.Equal(11, _store.Stock("fountain-pen"));
    }

    [Fact]
    public void ParallelCancelsRefundAndReleaseStockOnce()
    {
        var (user, address) = _store.Customer("fountain-pen", 2);
        var order = _store.Buy(user, address);
        var cancelled = 0;
        InParallel(4, _ => { _store.With(s => s.GetRequiredService<Orders>().Cancel(order.Id)); Interlocked.Increment(ref cancelled); });
        Assert.Equal(1, cancelled);
        Assert.Equal(12, _store.Stock("fountain-pen"));
        Assert.Equal(order.TotalCents, _store.With(s => s.GetRequiredService<Orders>().Find(order.Id)!.RefundedCents));
    }

    [Fact]
    public void ParallelRestocksAllLand()
    {
        var id = _store.Product("fountain-pen");
        InParallel(8, _ => _store.With(s => { s.GetRequiredService<Catalog>().Restock(id, 5); return 0; }));
        Assert.Equal(12 + 40, _store.Stock("fountain-pen"));
    }

    // ---- orders, shipping, returns

    [Fact]
    public void Shipping_MovesInOrderRecordsEventsAndRejectsInvalidMoves()
    {
        var (user, address) = _store.Customer("fountain-pen", 1);
        var order = _store.Buy(user, address);
        Assert.Null(order.TrackingNumber);
        var packed = _store.With(s => s.GetRequiredService<Orders>().Advance(order.Id));
        var transit = _store.With(s => s.GetRequiredService<Orders>().Advance(order.Id));
        Assert.Equal((OrderStatus.Packed, OrderStatus.InTransit), (packed.Status, transit.Status));
        Assert.NotNull(transit.TrackingNumber);
        Rejected(() => _store.With(s => s.GetRequiredService<Orders>().Cancel(order.Id)));
        _store.With(s => s.GetRequiredService<Orders>().Advance(order.Id));
        Rejected(() => _store.With(s => s.GetRequiredService<Orders>().Advance(order.Id)));
        Assert.Equal(4, _store.With(s => s.GetRequiredService<Orders>().Find(order.Id)!.Events.Count));
    }

    [Fact]
    public void Return_PartialRefundIsProRataMinusTheRestockingFee()
    {
        var order = _store.DeliveredOrder("enamel-mug", 3, coupon: "WELCOME10"); // subtotal 36.00, coupon 10% off: 3.60, shipping 5.00
        var line = order.Lines[0];
        var request = _store.With(s => s.GetRequiredService<Returns>().Request(order.Id, new() { [line.Id] = 2 }));
        // 2 x 12.00 = 24.00 of goods; paid share 24.00 * 32.40 / 36.00 = 21.60; policy v2 keeps 10%: 19.44
        Assert.Equal(1944, request.RefundCents);
        Assert.Contains("at most 1", Rejected(() => _store.With(s => s.GetRequiredService<Returns>().Request(order.Id, new() { [line.Id] = 2 }))).Message);
        Assert.Equal(25, _store.Stock("enamel-mug")); // 30, minus 2 for the seeded order and 3 bought here; a request reserves nothing
    }

    [Fact]
    public void Return_RequiresDeliveryAndAnOpenWindowOfTheStoredPolicy()
    {
        var (user, address) = _store.Customer("fountain-pen", 1);
        var pending = _store.Buy(user, address);
        Assert.Contains("delivered", Rejected(() => _store.With(s => s.GetRequiredService<Returns>().Request(pending.Id, new() { [1] = 1 }))).Message);
        var delivered = _store.DeliveredOrder("dot-grid-notebook", 1);
        _store.With(s => { var db = s.GetRequiredService<StoreDb>(); db.Orders.First(o => o.Id == delivered.Id).DeliveredAt = DateTime.UtcNow.AddDays(-31); db.SaveChanges(); return 0; });
        Assert.Contains("30-day", Rejected(() => _store.With(s => s.GetRequiredService<Returns>().Request(delivered.Id, new() { [delivered.Lines[0].Id] = 1 }))).Message);
    }

    [Fact]
    public void Return_ApproveRefundsAndRestocksOnce_RejectReleasesTheQuantity()
    {
        var order = _store.DeliveredOrder("enamel-mug", 2);
        var line = order.Lines[0];
        var request = _store.With(s => s.GetRequiredService<Returns>().Request(order.Id, new() { [line.Id] = 2 }));
        var wins = 0;
        InParallel(4, i => { _store.With(s => i % 2 == 0 ? s.GetRequiredService<Returns>().Approve(request.Id) : s.GetRequiredService<Returns>().Reject(request.Id)); Interlocked.Increment(ref wins); });
        Assert.Equal(1, wins);
        var final = _store.With(s => s.GetRequiredService<StoreDb>().ReturnRequests.Find(request.Id)!);
        var stock = _store.Stock("enamel-mug");
        Assert.Equal(final.Status == ReturnStatus.Approved ? 28 : 26, stock);
        var returned = _store.With(s => s.GetRequiredService<StoreDb>().OrderLines.Find(line.Id)!.ReturnedQuantity);
        Assert.Equal(final.Status == ReturnStatus.Approved ? 2 : 0, returned);
    }

    [Fact]
    public void Stock_AlwaysEqualsTheSumOfItsMovementsAfterAMixOfOperations()
    {
        var (u1, a1) = _store.Customer("enamel-mug", 2);
        var (u2, a2) = _store.Customer("enamel-mug", 3);
        var kept = _store.Buy(u1, a1);
        var cancelled = _store.Buy(u2, a2);
        _store.With(s => s.GetRequiredService<Orders>().Cancel(cancelled.Id));
        _store.With(s => s.GetRequiredService<Catalog>().Restock(_store.Product("enamel-mug"), 7));
        _store.With(s =>
        {
            var db = s.GetRequiredService<StoreDb>();
            foreach (var p in db.Products.AsNoTracking().ToList())
                Assert.Equal(p.Stock, db.StockMovements.Where(m => m.ProductId == p.Id).Sum(m => m.Delta));
            return 0;
        });
        Assert.NotEqual(kept.Id, cancelled.Id);
    }

    [Fact]
    public void Seed_IsRepeatableAndRefusesANonDigitPassword()
    {
        _store.With(s => s.GetRequiredService<Seed>().Run("87654321"));
        _store.With(s =>
        {
            var db = s.GetRequiredService<StoreDb>();
            Assert.Equal((3, 12, 2, 4, 2, 4, 1), (db.Categories.Count(), db.Products.Count(), db.Plans.Count(), db.Coupons.Count(), db.ReturnPolicies.Count(), db.Users.Count(), db.Orders.Count()));
            Assert.Equal(1, db.ReturnPolicies.Count(p => p.Active));
            Assert.Throws<StoreException>(() => s.GetRequiredService<Seed>().Run("abc12345"));
            Assert.Equal(11, db.Products.Count(p => p.Images.Any())); // the saucepan has no photo and shows the placeholder
            return 0;
        });
    }

    // ---- cart consistency

    private int CartQuantity(int user, string slug) => _store.With(s =>
        s.GetRequiredService<StoreDb>().CartItems.AsNoTracking().Where(c => c.UserId == user && c.ProductId == _store.Product(slug)).Select(c => c.Quantity).FirstOrDefault());

    [Fact]
    public void ParallelAddsToTheAccountCartAllCount()
    {
        var (user, _) = _store.Customer("dot-grid-notebook", 1);
        InParallel(20, _ => _store.With(s => s.GetRequiredService<Cart>().Add(s.GetRequiredService<Accounts>().Find(user), new FakeSession(), _store.Product("dot-grid-notebook"), 1)));
        Assert.Equal(21, CartQuantity(user, "dot-grid-notebook"));
    }

    [Fact]
    public void ParallelAddsNeverPassStockOrTheLineCap()
    {
        var (user, _) = _store.Customer("dot-grid-notebook", 1); // stock 40
        var accepted = 0;
        InParallel(8, _ => { _store.With(s => s.GetRequiredService<Cart>().Add(s.GetRequiredService<Accounts>().Find(user), new FakeSession(), _store.Product("dot-grid-notebook"), 10)); Interlocked.Increment(ref accepted); });
        Assert.Equal(3, accepted); // 1 + 3 x 10 fits in 40, a fourth would not
        Assert.Equal(31, CartQuantity(user, "dot-grid-notebook"));
    }

    private (int User, FakeSession Session) GuestWithTwoItems()
    {
        var (user, _) = _store.Customer("fountain-pen", 1);
        var session = new FakeSession();
        _store.With(s =>
        {
            var cart = s.GetRequiredService<Cart>();
            cart.Add(null, session, _store.Product("enamel-mug"), 2);
            cart.Add(null, session, _store.Product("wool-beanie"), 3);
        });
        return (user, session);
    }

    [Fact]
    public void Merge_AddsEveryGuestLineOnceAndClearsTheGuestCart()
    {
        var (user, session) = GuestWithTwoItems();
        _store.With(s => s.GetRequiredService<Cart>().Merge(s.GetRequiredService<Accounts>().Find(user)!, session));
        Assert.Equal((2, 3, 1), (CartQuantity(user, "enamel-mug"), CartQuantity(user, "wool-beanie"), CartQuantity(user, "fountain-pen")));
        Assert.Empty(_store.With(s => s.GetRequiredService<Cart>().Lines(null, session)));
    }

    [Fact]
    public void Merge_FailureWritesNothingKeepsTheGuestCartAndCanBeRetried()
    {
        var (user, session) = GuestWithTwoItems();
        var beanie = _store.Product("wool-beanie");
        void Sql(string sql) => _store.With(s => s.GetRequiredService<StoreDb>().Database.ExecuteSqlRaw(sql));
        Sql($"CREATE TRIGGER fail_merge BEFORE INSERT ON CartItems WHEN NEW.ProductId = {beanie} BEGIN SELECT RAISE(ABORT, 'boom'); END");
        Assert.ThrowsAny<Exception>(() => _store.With(s => s.GetRequiredService<Cart>().Merge(s.GetRequiredService<Accounts>().Find(user)!, session)));
        Assert.Equal((0, 0), (CartQuantity(user, "enamel-mug"), CartQuantity(user, "wool-beanie"))); // the first line was rolled back too
        Assert.Equal(2, _store.With(s => s.GetRequiredService<Cart>().Lines(null, session)).Count); // nothing lost
        Sql("DROP TRIGGER fail_merge");
        _store.With(s => s.GetRequiredService<Cart>().Merge(s.GetRequiredService<Accounts>().Find(user)!, session));
        Assert.Equal((2, 3), (CartQuantity(user, "enamel-mug"), CartQuantity(user, "wool-beanie")));
        Assert.Empty(_store.With(s => s.GetRequiredService<Cart>().Lines(null, session)));
    }

    [Fact]
    public void Merge_CapsAtStockAndSkipsMembersOnlyLines()
    {
        var (user, _) = _store.Customer("compact-tent", 1); // stock 2
        var session = new FakeSession();
        _store.With(s => s.GetRequiredService<Cart>().Add(null, session, _store.Product("compact-tent"), 2));
        _store.With(s => { var db = s.GetRequiredService<StoreDb>(); db.Products.First(p => p.Slug == "copper-saucepan").Stock = 3; db.SaveChanges(); });
        _store.With(s => { var db = s.GetRequiredService<StoreDb>(); session.Set("cart", System.Text.Encoding.UTF8.GetBytes($"{{\"{_store.Product("compact-tent")}\":2,\"{_store.Product("copper-saucepan")}\":1}}")); });
        _store.With(s => s.GetRequiredService<Cart>().Merge(s.GetRequiredService<Accounts>().Find(user)!, session));
        Assert.Equal((2, 0), (CartQuantity(user, "compact-tent"), CartQuantity(user, "copper-saucepan")));
    }
}
