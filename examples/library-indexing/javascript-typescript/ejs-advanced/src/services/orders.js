const orders = [
  { id: 1, customer: 'Ane', placed: '2026-12-01', lines: [{ name: 'Tea', price: 450, quantity: 2 }] },
  { id: 2, customer: 'Iker', placed: '2026-12-03', lines: [{ name: 'Mug', price: 1200, quantity: 1 }] },
];

export async function listOrders() {
  return orders;
}

export async function findOrder(id) {
  return orders.find((order) => order.id === id);
}

export function orderTotal(order) {
  return order.lines.reduce((sum, line) => sum + line.price * line.quantity, 0);
}

export function formatDate(iso) {
  return new Date(`${iso}T00:00:00Z`).toLocaleDateString('en-GB', { timeZone: 'UTC' });
}
