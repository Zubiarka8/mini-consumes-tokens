export interface Product {
  id: string;
  name: string;
  price: number;
  stock: number;
}
export const products: Product[] = [
  { id: "book", name: "Book", price: 12, stock: 3 },
  { id: "pen", name: "Pen", price: 3, stock: 5 },
];

export class Catalog {
  items: Product[];
  constructor(items: Product[] = products) {
    this.items = items.map((item) => ({ ...item }));
  }
  search(query: string): Product[] {
    return this.items.filter((item) =>
      item.name.toLowerCase().includes(query.toLowerCase()),
    );
  }
  find(id: string): Product | undefined {
    return this.items.find((item) => item.id === id);
  }
}
