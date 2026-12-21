export type Role = "customer" | "support" | "manager";
export type ShipmentStatus =
  "pending" | "packed" | "in_transit" | "delivered" | "cancelled";
export type StockReason = "sale" | "cancellation" | "return" | "restock";
export type ReturnStatus = "requested" | "approved" | "rejected";
export type SortKey = "name" | "price_asc" | "price_desc" | "newest";

export interface User {
  id: number;
  email: string;
  name: string;
  role: Role;
}
export interface Address {
  id: number;
  label: string;
  line1: string;
  city: string;
  postalCode: string;
  country: string;
  isDefault: boolean;
}
export interface Category {
  id: number;
  slug: string;
  name: string;
}
export interface ProductImage {
  src: string;
  alt: string;
}
export interface Product {
  id: number;
  slug: string;
  name: string;
  description: string;
  priceCents: number;
  stock: number;
  membersOnly: boolean;
  category: Category;
  images: ProductImage[];
}
export interface CatalogQuery {
  search?: string;
  category?: string;
  inStock?: boolean;
  sort?: SortKey;
  page?: number;
}
export interface Page<T> {
  items: T[];
  page: number;
  pages: number;
  total: number;
}
export interface Plan {
  id: number;
  code: string;
  name: string;
  priceCents: number;
  discountPercent: number;
  freeShipping: boolean;
}
export interface Coupon {
  code: string;
  kind: "percent" | "fixed";
  amount: number;
  startsAt: string;
  endsAt: string;
  minSubtotalCents: number;
  membersOnly: boolean;
  usageLimit: number | null;
  usedCount: number;
}
export interface Quote {
  subtotalCents: number;
  memberDiscountCents: number;
  couponDiscountCents: number;
  shippingCents: number;
  totalCents: number;
}
export interface CartLine {
  productId: number;
  slug: string;
  name: string;
  unitPriceCents: number;
  quantity: number;
  stock: number;
  image: ProductImage;
}
export interface OrderLine {
  id: number;
  productId: number;
  name: string;
  unitPriceCents: number;
  quantity: number;
  returnedQuantity: number;
}
export interface ShipmentEvent {
  status: ShipmentStatus;
  note: string;
  createdAt: string;
}
export interface Order {
  id: number;
  userId: number;
  status: ShipmentStatus;
  address: string;
  subtotalCents: number;
  discountCents: number;
  shippingCents: number;
  totalCents: number;
  refundedCents: number;
  couponCode: string | null;
  policyVersion: number;
  trackingNumber: string | null;
  paymentRef: string;
  createdAt: string;
  deliveredAt: string | null;
  lines: OrderLine[];
  events: ShipmentEvent[];
}
export interface ReturnRequest {
  id: number;
  orderId: number;
  status: ReturnStatus;
  refundCents: number;
  createdAt: string;
  lines: { orderLineId: number; quantity: number }[];
}
