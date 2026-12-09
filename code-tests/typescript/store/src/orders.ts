import { Catalog } from "./catalog.ts";
import type { Product } from "./catalog.ts";

export type OrderStatus = "paid" | "cancelled" | "returned";
export interface Order {
  product: Product;
  quantity: number;
  total: number;
  status: OrderStatus;
}
export class PaymentGateway {
  charge(total: number): boolean {
    return total > 0;
  }
  refund(total: number): boolean {
    return total > 0;
  }
}

export class Store {
  catalog: Catalog;
  gateway: PaymentGateway;
  orders: Order[] = [];
  constructor(
    catalog: Catalog,
    gateway: PaymentGateway = new PaymentGateway(),
  ) {
    this.catalog = catalog;
    this.gateway = gateway;
  }
  checkout(id: string, quantity: number): Order {
    const product = this.catalog.find(id);
    if (
      !product ||
      !Number.isInteger(quantity) ||
      quantity <= 0 ||
      product.stock < quantity
    )
      throw new Error("Invalid order or insufficient stock");
    const total = product.price * quantity;
    if (!this.gateway.charge(total)) throw new Error("Payment declined");
    product.stock -= quantity;
    const order: Order = { product, quantity, total, status: "paid" };
    this.orders.push(order);
    return order;
  }
  cancel(order: Order): Order {
    return this.close(order, "cancelled");
  }
  returnOrder(order: Order): Order {
    return this.close(order, "returned");
  }
  close(order: Order, status: "cancelled" | "returned"): Order {
    if (!this.orders.includes(order) || order.status !== "paid")
      throw new Error("Invalid order transition");
    if (!this.gateway.refund(order.total)) throw new Error("Refund declined");
    order.product.stock += order.quantity;
    order.status = status;
    return order;
  }
  revenue(): number {
    return this.orders
      .filter((order) => order.status === "paid")
      .reduce((sum, order) => sum + order.total, 0);
  }
}
