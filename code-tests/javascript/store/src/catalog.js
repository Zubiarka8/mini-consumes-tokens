export const products = [
  { id: "book", name: "Book", price: 12, stock: 3 },
  { id: "pen", name: "Pen", price: 3, stock: 5 },
];

export class Catalog {
  constructor(items = products) {
    this.items = items.map((item) => ({ ...item }));
  }
  search(query) {
    return this.items.filter((item) =>
      item.name.toLowerCase().includes(query.toLowerCase()),
    );
  }
  find(id) {
    return this.items.find((item) => item.id === id);
  }
}
