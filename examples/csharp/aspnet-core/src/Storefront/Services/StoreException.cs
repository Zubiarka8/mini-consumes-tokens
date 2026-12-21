namespace Storefront.Services;

/// <summary>A business rule rejected the request; Field names the form field at fault, if any.</summary>
public class StoreException(string message, string? field = null) : Exception(message)
{
    public string? Field { get; } = field;
}
