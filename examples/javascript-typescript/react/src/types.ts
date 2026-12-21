export type Role = "customer" | "support" | "manager";
export interface User {
  id: number;
  email: string;
  name: string;
  role: Role;
}
export interface Membership {
  plan_code: string;
  name: string;
  discount_percent: number;
  free_shipping: number;
  expires_at: string;
}
export interface Session {
  user: User | null;
  membership: Membership | null;
  cartCount: number;
}
export interface Image {
  path: string;
  alt: string;
  credit: string;
}
export interface Product {
  id: number;
  slug: string;
  name: string;
  description: string;
  category: string;
  priceCents: number;
  stock: number;
  membersOnly: boolean;
  images: Image[];
  favorite: boolean;
}
export interface ProductPage {
  items: Product[];
  page: number;
  pages: number;
  total: number;
}
export interface Category {
  slug: string;
  name: string;
}
export interface CartLine {
  productId: number;
  slug: string;
  name: string;
  priceCents: number;
  stock: number;
  quantity: number;
}
export interface Quote {
  subtotalCents: number;
  memberDiscountCents: number;
  couponDiscountCents: number;
  discountCents: number;
  shippingCents: number;
  totalCents: number;
  couponCode: string | null;
}
export interface Cart {
  lines: CartLine[];
  quote: Quote;
  couponError: string | null;
  count: number;
}
export interface Address {
  id: number;
  label: string;
  full_name: string;
  line1: string;
  city: string;
  postal_code: string;
  country: string;
  is_default: number;
}
export interface Plan {
  code: string;
  name: string;
  fee_cents: number;
  discount_percent: number;
  free_shipping: number;
}
export type ShipmentStatus =
  "pending" | "packed" | "in_transit" | "delivered" | "cancelled";
export interface OrderSummary {
  number: string;
  status: string;
  total_cents: number;
  created_at: string;
  email: string;
  shipment_status: ShipmentStatus;
}
export interface OrderLine {
  id: number;
  product_name: string;
  unit_price_cents: number;
  quantity: number;
  returned_quantity: number;
}
export interface ReturnRequest {
  id: number;
  number?: string;
  reason: string;
  status: string;
  refund_cents: number | null;
  policy_version: number;
}
export interface Order extends OrderSummary {
  id: number;
  subtotal_cents: number;
  discount_cents: number;
  shipping_cents: number;
  refunded_cents: number;
  coupon_code: string | null;
  policy_version: number;
  address: string;
  tracking_number: string | null;
  lines: OrderLine[];
  events: { status: string; note: string; created_at: string }[];
  returns: ReturnRequest[];
  returnDeadline: string | null;
}
