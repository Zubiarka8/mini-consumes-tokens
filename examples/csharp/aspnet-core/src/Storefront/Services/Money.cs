using System.Globalization;

namespace Storefront.Services;

public static class Money
{
    public const string CurrencySymbol = "$";

    public static string Format(long cents) =>
        CurrencySymbol + (cents / 100m).ToString("0.00", CultureInfo.InvariantCulture);
}
