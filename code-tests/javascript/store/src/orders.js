export class PaymentGateway {
  charge(total) {
    return total > 0;
  }
  refund(total) {
    return total > 0;
  }
}

export class Store {
  constructor(catalog, gateway = new PaymentGateway()) {
    this.catalog = catalog;
    this.gateway = gateway;
    this.orders = [];
  }
  checkout(id, quantity) {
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
    const order = { product, quantity, total, status: "paid" };
    this.orders.push(order);
    return order;
  }
  cancel(order) {
    return this.close(order, "cancelled");
  }
  returnOrder(order) {
    return this.close(order, "returned");
  }
  close(order, status) {
    if (!this.orders.includes(order) || order.status !== "paid")
      throw new Error("Invalid order transition");
    if (!this.gateway.refund(order.total)) throw new Error("Refund declined");
    order.product.stock += order.quantity;
    order.status = status;
    return order;
  }
  revenue() {
    return this.orders
      .filter((order) => order.status === "paid")
      .reduce((sum, order) => sum + order.total, 0);
  }
}
