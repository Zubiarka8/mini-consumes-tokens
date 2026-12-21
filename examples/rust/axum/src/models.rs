use serde::Serialize;

pub struct Money;

impl Money {
    pub const CURRENCY_SYMBOL: &'static str = "$";

    pub fn format(cents: i64) -> String {
        format!(
            "{}{}.{:02}",
            Self::CURRENCY_SYMBOL,
            cents / 100,
            cents % 100
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub code: String,
    pub name: String,
    pub fee: String,
    pub discount_percent: i64,
    pub free_shipping: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub role: String,
    pub plan: Option<Plan>,
}

impl User {
    pub fn is_member(&self) -> bool {
        self.plan.is_some()
    }

    pub fn is_staff(&self) -> bool {
        self.role == roles::SUPPORT || self.role == roles::MANAGER
    }

    pub fn is_manager(&self) -> bool {
        self.role == roles::MANAGER
    }
}

pub mod roles {
    pub const CUSTOMER: &str = "customer";
    pub const SUPPORT: &str = "support";
    pub const MANAGER: &str = "manager";
}

#[derive(Debug, Clone, Serialize)]
pub struct Image {
    pub path: String,
    pub alt_text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Product {
    pub id: i64,
    pub category: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub short_description: String,
    pub price_cents: i64,
    pub price: String,
    pub stock: i64,
    pub members_only: bool,
    pub images: Vec<Image>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CartLine {
    pub product_id: i64,
    pub name: String,
    pub slug: String,
    pub unit_price_cents: i64,
    pub unit_price: String,
    pub quantity: i64,
    pub stock: i64,
    pub members_only: bool,
    pub total_cents: i64,
    pub total: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderLine {
    pub id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub unit_price_cents: i64,
    pub quantity: i64,
    pub returned_quantity: i64,
    pub returnable: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Order {
    pub id: i64,
    pub user_id: i64,
    pub status: String,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub total_cents: i64,
    pub refunded_cents: i64,
    pub total: String,
    pub refunded: String,
    pub policy_version: i64,
    pub delivered_at: Option<String>,
    pub tracking_number: Option<String>,
    pub created_at: String,
    pub lines: Vec<OrderLine>,
    pub events: Vec<TrackingEvent>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrackingEvent {
    pub status: String,
    pub note: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturnRequest {
    pub id: i64,
    pub order_id: i64,
    pub status: String,
    pub refund_cents: i64,
    pub refund: String,
    pub lines: Vec<ReturnLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturnLine {
    pub order_line_id: i64,
    pub product_id: i64,
    pub product_name: String,
    pub quantity: i64,
}

pub mod status {
    pub const PENDING: &str = "Pending";
    pub const PACKED: &str = "Packed";
    pub const IN_TRANSIT: &str = "In transit";
    pub const DELIVERED: &str = "Delivered";
    pub const CANCELLED: &str = "Cancelled";
    pub const REQUESTED: &str = "Requested";
    pub const APPROVED: &str = "Approved";
    pub const REJECTED: &str = "Rejected";
}
