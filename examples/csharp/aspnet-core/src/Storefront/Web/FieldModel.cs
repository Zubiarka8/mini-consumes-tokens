namespace Storefront.Web;

public record FieldModel(string Name, string Label, string Type, string Rule, string Noun, string? Value = null, string? Mode = null, string? Match = null, string? Autocomplete = null);
