namespace Storefront.Models;

public enum Role { Customer, Support, Manager }
public enum CouponKind { Percent, Fixed }
public enum OrderStatus { Pending, Packed, InTransit, Delivered, Cancelled }
public enum ReturnStatus { Requested, Approved, Rejected }

public class Plan
{
    public int Id { get; set; }
    public string Code { get; set; } = "";
    public string Name { get; set; } = "";
    public long MonthlyFeeCents { get; set; }
    public int DiscountPercent { get; set; }
    public bool FreeShipping { get; set; }
}

public class User
{
    public int Id { get; set; }
    public string Email { get; set; } = "";
    public string Name { get; set; } = "";
    public string PasswordHash { get; set; } = "";
    public Role Role { get; set; }
    public int? PlanId { get; set; }
    public Plan? Plan { get; set; }
    public bool IsMember => Plan != null;
    public bool IsStaff => Role != Role.Customer;
}

public class Address
{
    public int Id { get; set; }
    public int UserId { get; set; }
    public string Line1 { get; set; } = "";
    public string City { get; set; } = "";
    public string PostalCode { get; set; } = "";
    public bool IsDefault { get; set; }
    public string OneLine => $"{Line1}, {PostalCode} {City}";
}

public class Category
{
    public int Id { get; set; }
    public string Name { get; set; } = "";
    public string Slug { get; set; } = "";
}

public class Product
{
    public int Id { get; set; }
    public int CategoryId { get; set; }
    public Category? Category { get; set; }
    public string Name { get; set; } = "";
    public string Slug { get; set; } = "";
    public string Description { get; set; } = "";
    public string ShortDescription { get; set; } = "";
    public long PriceCents { get; set; }
    public int Stock { get; set; }
    public bool MembersOnly { get; set; }
    public List<ProductImage> Images { get; set; } = new();
    public ProductImage? Primary => Images.OrderBy(i => i.Position).FirstOrDefault();
}

public class ProductImage
{
    public int Id { get; set; }
    public int ProductId { get; set; }
    public int Position { get; set; }
    public string Path { get; set; } = "";
    public string AltText { get; set; } = "";
}

public class StockMovement
{
    public int Id { get; set; }
    public int ProductId { get; set; }
    public int Delta { get; set; }
    public string Reason { get; set; } = "";
    public string? Reference { get; set; }
    public DateTime CreatedAt { get; set; }
}

public class CartItem
{
    public int Id { get; set; }
    public int UserId { get; set; }
    public int ProductId { get; set; }
    public int Quantity { get; set; }
}

public class Favorite
{
    public int Id { get; set; }
    public int UserId { get; set; }
    public int ProductId { get; set; }
    public Product? Product { get; set; }
}

public class Coupon
{
    public int Id { get; set; }
    public string Code { get; set; } = "";
    public CouponKind Kind { get; set; }
    public int Value { get; set; }
    public long MinSubtotalCents { get; set; }
    public bool MembersOnly { get; set; }
    public DateTime ValidFrom { get; set; }
    public DateTime ValidUntil { get; set; }
    public int? MaxRedemptions { get; set; }
    public int Redemptions { get; set; }
}

public class CouponUse
{
    public int Id { get; set; }
    public int CouponId { get; set; }
    public int UserId { get; set; }
}

public class ReturnPolicy
{
    public int Id { get; set; }
    public int Version { get; set; }
    public int WindowDays { get; set; }
    public int RestockingFeePercent { get; set; }
    public bool Active { get; set; }
    public string Summary { get; set; } = "";
}

public class Order
{
    public int Id { get; set; }
    public int UserId { get; set; }
    public User? User { get; set; }
    public string IdempotencyKey { get; set; } = "";
    public OrderStatus Status { get; set; }
    public long SubtotalCents { get; set; }
    public long DiscountCents { get; set; }
    public long ShippingCents { get; set; }
    public long TotalCents { get; set; }
    public string? CouponCode { get; set; }
    public int PolicyVersion { get; set; }
    public DateTime PlacedAt { get; set; }
    public DateTime? DeliveredAt { get; set; }
    public string ShipTo { get; set; } = "";
    public string? TrackingNumber { get; set; }
    public long RefundedCents { get; set; }
    public List<OrderLine> Lines { get; set; } = new();
    public List<TrackingEvent> Events { get; set; } = new();
}

public class OrderLine
{
    public int Id { get; set; }
    public int OrderId { get; set; }
    public int ProductId { get; set; }
    public string ProductName { get; set; } = "";
    public long UnitPriceCents { get; set; }
    public int Quantity { get; set; }
    public int ReturnedQuantity { get; set; }
    public int Returnable => Quantity - ReturnedQuantity;
}

public class TrackingEvent
{
    public int Id { get; set; }
    public int OrderId { get; set; }
    public OrderStatus Status { get; set; }
    public string Note { get; set; } = "";
    public DateTime OccurredAt { get; set; }
}

public class ReturnRequest
{
    public int Id { get; set; }
    public int OrderId { get; set; }
    public Order? Order { get; set; }
    public ReturnStatus Status { get; set; }
    public long RefundCents { get; set; }
    public DateTime CreatedAt { get; set; }
    public List<ReturnLine> Lines { get; set; } = new();
}

public class ReturnLine
{
    public int Id { get; set; }
    public int ReturnRequestId { get; set; }
    public int OrderLineId { get; set; }
    public OrderLine? OrderLine { get; set; }
    public int Quantity { get; set; }
}
