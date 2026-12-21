using System.Security.Cryptography;
using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public record SeedItem(string Name, long Price, int Stock, bool MembersOnly);

/// <summary>Deterministic fictional data. Safe to run repeatedly; it also resets the demo passwords.</summary>
public class Seed(StoreDb db, WriteGate gate, Accounts accounts, Cart cart, Checkout checkout, Orders orders)
{
    public static readonly DateTime Epoch = new(2026, 1, 1, 0, 0, 0, DateTimeKind.Utc);
    public static readonly DateTime FarFuture = new(2030, 1, 1, 0, 0, 0, DateTimeKind.Utc);

    public static readonly SortedDictionary<string, SeedItem[]> Items = new()
    {
        ["Stationery"] = [new("Dot Grid Notebook", 550, 40, false), new("Fountain Pen", 2800, 12, false), new("Brass Pencil Case", 1990, 0, false), new("Archival Ink Set", 3400, 6, true)],
        ["Kitchen"] = [new("Enamel Mug", 1200, 30, false), new("Pour-over Kettle", 4850, 8, false), new("Walnut Cutting Board", 3900, 5, false), new("Copper Saucepan", 12900, 3, true)],
        ["Outdoors"] = [new("Trail Water Bottle", 1600, 25, false), new("Wool Beanie", 2200, 18, false), new("Compact Tent", 18900, 2, false), new("Field Binoculars", 9500, 4, false)],
    };

    // Alt text per bundled photo in gallery order; credits are in wwwroot/img/photos/CREDITS.md.
    public static readonly Dictionary<string, string[]> Photos = new()
    {
        ["dot-grid-notebook"] = ["Close-up of a spiral notebook binding", "Hand writing in an open notebook"],
        ["fountain-pen"] = ["Close-up of a two-tone fountain pen nib", "Fountain pen writing on paper"],
        ["brass-pencil-case"] = ["Assorted school pencil cases", "Pencil case filled with pencils"],
        ["archival-ink-set"] = ["Old glass inkwell", "Decorative metal inkwell"],
        ["enamel-mug"] = ["White enamel mug", "Enamel mug on a table"],
        ["pour-over-kettle"] = ["Cast iron tea kettle", "Pour-over coffee setup with a kettle"],
        ["walnut-cutting-board"] = ["Wooden cutting board", "Chopping onions on a wooden cutting board"],
        ["trail-water-bottle"] = ["Several reusable water bottles"],
        ["wool-beanie"] = ["Knit cap with a matching loop scarf", "Knit cap with a neck warmer"],
        ["compact-tent"] = ["Dome tent at a lakeside campsite", "Tent pitched beside a mountain trail"],
        ["field-binoculars"] = ["Pair of binoculars", "Compact 8x30 binoculars"],
    };

    /// <summary>Seeds with the given password, or a generated all-digit one; returns the password in use.</summary>
    public string Run(string? password)
    {
        var effective = string.IsNullOrWhiteSpace(password) ? Generate() : password;
        if (!Passwords.IsValid(effective)) throw new StoreException(Passwords.RuleMessage, "password");
        gate.Run(db, () => { Catalog(); Promotions(); });
        User(Role.Manager, "maria.manager@storefront.example", "Maria", null, effective);
        User(Role.Support, "sam.support@storefront.example", "Sam", null, effective);
        User(Role.Customer, "alice@storefront.example", "Alice", null, effective);
        User(Role.Customer, "bruno@storefront.example", "Bruno", "plus", effective);
        SampleOrder();
        return effective;
    }

    public static string Slug(string name) => string.Join('-', name.ToLowerInvariant().Split(' ', StringSplitOptions.RemoveEmptyEntries));

    private static string Generate() => string.Concat(Enumerable.Range(0, 12).Select(_ => RandomNumberGenerator.GetInt32(10)));

    private void Catalog()
    {
        var inventory = new Inventory(db);
        foreach (var (categoryName, items) in Items)
        {
            var category = db.Categories.FirstOrDefault(c => c.Slug == Slug(categoryName)) ?? db.Categories.Add(new Category { Slug = Slug(categoryName) }).Entity;
            category.Name = categoryName;
            foreach (var item in items)
            {
                var slug = Slug(item.Name);
                var product = db.Products.Include(p => p.Images).FirstOrDefault(p => p.Slug == slug);
                var created = product is null;
                product ??= db.Products.Add(new Product { Slug = slug }).Entity;
                product.Category = category;
                product.Name = item.Name;
                product.PriceCents = item.Price;
                product.MembersOnly = item.MembersOnly;
                product.Description = $"{item.Name}, part of our {categoryName.ToLower()} range.";
                product.ShortDescription = $"{item.Name} from the {categoryName.ToLower()} range.";
                db.ProductImages.RemoveRange(product.Images);
                product.Images = Photos.GetValueOrDefault(slug, []).Select((alt, i) => new ProductImage { Position = i, Path = $"/img/photos/{slug}-{i + 1}.jpg", AltText = alt }).ToList();
                if (created && item.Stock > 0) { db.SaveChanges(); inventory.Adjust(product, item.Stock, "restock", "seed"); }
            }
        }
    }

    private void Promotions()
    {
        Plan("basic", "Basic", 399, 5, false);
        Plan("plus", "Plus", 799, 10, true);
        // Value is a percent for percent coupons and whole currency units for fixed ones.
        Coupon("WELCOME10", CouponKind.Percent, 10, 0, false, FarFuture, null);
        Coupon("PLUS15", CouponKind.Percent, 15, 0, true, FarFuture, null);
        Coupon("BIG20", CouponKind.Fixed, 20, 10000, false, FarFuture, 500);
        Coupon("EXPIRED5", CouponKind.Fixed, 5, 0, false, new DateTime(2026, 1, 31, 0, 0, 0, DateTimeKind.Utc), null);
        Policy(1, 14, 0, false, "Unused items can be returned within 14 days of delivery.");
        Policy(2, 30, 10, true, "Return within 30 days of delivery; a 10% restocking fee applies.");
    }

    private void Plan(string code, string name, long fee, int percent, bool freeShipping)
    {
        var plan = db.Plans.FirstOrDefault(p => p.Code == code) ?? db.Plans.Add(new Plan { Code = code }).Entity;
        (plan.Name, plan.MonthlyFeeCents, plan.DiscountPercent, plan.FreeShipping) = (name, fee, percent, freeShipping);
    }

    private void Coupon(string code, CouponKind kind, int value, long minimum, bool membersOnly, DateTime until, int? limit)
    {
        var coupon = db.Coupons.FirstOrDefault(c => c.Code == code) ?? db.Coupons.Add(new Coupon { Code = code }).Entity;
        (coupon.Kind, coupon.Value, coupon.MinSubtotalCents, coupon.MembersOnly, coupon.ValidFrom, coupon.ValidUntil, coupon.MaxRedemptions) =
            (kind, value, minimum, membersOnly, Epoch, until, limit);
    }

    private void Policy(int version, int days, int fee, bool active, string summary)
    {
        var policy = db.ReturnPolicies.FirstOrDefault(p => p.Version == version) ?? db.ReturnPolicies.Add(new ReturnPolicy { Version = version }).Entity;
        (policy.WindowDays, policy.RestockingFeePercent, policy.Active, policy.Summary) = (days, fee, active, summary);
    }

    private void User(Role role, string email, string name, string? planCode, string password)
    {
        var user = db.Users.AsNoTracking().FirstOrDefault(u => u.Email == email) ?? accounts.Register(name, email, password, role);
        gate.Run(db, () =>
        {
            var tracked = db.Users.First(u => u.Id == user.Id);
            tracked.Role = role;
            tracked.PasswordHash = Passwords.Hash(password);
            tracked.PlanId = planCode is null ? null : db.Plans.First(p => p.Code == planCode).Id;
        });
        if (accounts.Addresses(user.Id).Count == 0) accounts.AddAddress(user.Id, "12 Harbour Street", "Portville", "40100");
    }

    /// <summary>One delivered order for alice, so returns can be tried straight away.</summary>
    private void SampleOrder()
    {
        var alice = accounts.Find(db.Users.First(u => u.Email == "alice@storefront.example").Id)!;
        if (db.Orders.Any(o => o.UserId == alice.Id)) return;
        cart.Add(alice, null!, db.Products.First(p => p.Slug == "enamel-mug").Id, 2);
        cart.Add(alice, null!, db.Products.First(p => p.Slug == "dot-grid-notebook").Id, 1);
        var order = checkout.PlaceOrder(alice.Id, accounts.Addresses(alice.Id)[0].Id, "4242 4242 4242 4242", "seed-sample-order", null);
        for (var i = 0; i < 3; i++) orders.Advance(order.Id);
    }
}
