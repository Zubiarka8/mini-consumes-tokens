using System.Security.Cryptography;
using System.Text.RegularExpressions;
using Microsoft.EntityFrameworkCore;
using Storefront.Data;
using Storefront.Models;

namespace Storefront.Services;

public static partial class Passwords
{
    [GeneratedRegex("^[0-9]{8,64}$", RegexOptions.None)]
    private static partial Regex DigitsOnly();

    public const string RuleMessage = "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.";

    // [0-9] with an explicit class: \d would also accept non-ASCII digits, which the demo policy rejects.
    public static bool IsValid(string? password) => password != null && DigitsOnly().IsMatch(password);

    public static string Hash(string password)
    {
        var salt = RandomNumberGenerator.GetBytes(16);
        return $"{Convert.ToBase64String(salt)}.{Convert.ToBase64String(Rfc2898DeriveBytes.Pbkdf2(password, salt, 100_000, HashAlgorithmName.SHA256, 32))}";
    }

    public static bool Verify(string password, string stored)
    {
        var parts = stored.Split('.');
        var expected = Convert.FromBase64String(parts[1]);
        var actual = Rfc2898DeriveBytes.Pbkdf2(password, Convert.FromBase64String(parts[0]), 100_000, HashAlgorithmName.SHA256, 32);
        return CryptographicOperations.FixedTimeEquals(expected, actual);
    }
}

public class Accounts(StoreDb db, WriteGate gate)
{
    public const string BadLogin = "Email or password is incorrect.";

    public User Register(string name, string email, string password, Role role = Role.Customer)
    {
        if (!Passwords.IsValid(password)) throw new StoreException(Passwords.RuleMessage, "password");
        return gate.Run(db, () =>
        {
            if (db.Users.Any(u => u.Email == email)) throw new StoreException("An account with that email already exists.", "email");
            var user = new User { Name = name.Trim(), Email = email.Trim(), PasswordHash = Passwords.Hash(password), Role = role };
            db.Users.Add(user);
            return user;
        });
    }

    /// <summary>Unknown email and wrong password give the same message so accounts cannot be probed.</summary>
    public User Authenticate(string email, string password)
    {
        var user = db.Users.Include(u => u.Plan).FirstOrDefault(u => u.Email == email.Trim());
        if (user is null || !Passwords.Verify(password, user.PasswordHash)) throw new StoreException(BadLogin);
        return user;
    }

    public List<Plan> Plans() => db.Plans.OrderBy(p => p.MonthlyFeeCents).ToList();

    public User? Find(int id) => db.Users.Include(u => u.Plan).FirstOrDefault(u => u.Id == id);

    public List<Address> Addresses(int userId) => db.Addresses.Where(a => a.UserId == userId).OrderByDescending(a => a.IsDefault).ThenBy(a => a.Id).ToList();

    /// <summary>The first address becomes the default; making another one default clears the rest, so exactly one stays.</summary>
    public Address AddAddress(int userId, string line1, string city, string postalCode, bool makeDefault = false)
    {
        return gate.Run(db, () =>
        {
            var mine = db.Addresses.Where(a => a.UserId == userId).ToList();
            var isDefault = makeDefault || mine.Count == 0;
            if (isDefault) mine.ForEach(a => a.IsDefault = false);
            var address = new Address { UserId = userId, Line1 = line1.Trim(), City = city.Trim(), PostalCode = postalCode.Trim(), IsDefault = isDefault };
            db.Addresses.Add(address);
            return address;
        });
    }

    public void MakeDefault(int userId, int addressId)
    {
        gate.Run(db, () =>
        {
            var mine = db.Addresses.Where(a => a.UserId == userId).ToList();
            var chosen = mine.FirstOrDefault(a => a.Id == addressId) ?? throw new StoreException("Choose one of your own addresses.");
            mine.ForEach(a => a.IsDefault = a == chosen);
        });
    }

    /// <summary>Joining is a simulated payment: the card rules are those of checkout.</summary>
    public void Join(int userId, string planCode, string card, PaymentGateway payments)
    {
        gate.Run(db, () =>
        {
            var plan = db.Plans.FirstOrDefault(p => p.Code == planCode) ?? throw new StoreException("Choose a membership plan.", "plan");
            payments.Charge(card, plan.MonthlyFeeCents);
            db.Users.First(u => u.Id == userId).PlanId = plan.Id;
        });
    }
}
