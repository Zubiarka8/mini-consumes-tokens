namespace Storefront.Services;

/// <summary>Simulated card processor: 4000 0000 0000 0002 is declined, any other 16-digit number succeeds.</summary>
public class PaymentGateway
{
    public void Charge(string card, long cents)
    {
        var digits = card.Replace(" ", "");
        if (digits.Length != 16 || !digits.All(char.IsAsciiDigit)) throw new StoreException("Enter a 16-digit card number.", "card");
        if (digits == "4000000000000002") throw new StoreException("Your card was declined.", "card");
    }
}

/// <summary>Writes confirmation emails to a local folder; the real backend would be SMTP.</summary>
public class OrderMailer(IConfiguration config)
{
    public void Confirm(string email, int orderId, long total)
    {
        var dir = Path.Combine(config["Store:DataDir"] ?? "data", "mail");
        Directory.CreateDirectory(dir);
        File.WriteAllText(Path.Combine(dir, $"order-{orderId}.txt"), $"To: {email}\nSubject: Order {orderId} confirmed\n\nTotal charged: {Money.Format(total)}\n");
    }
}
