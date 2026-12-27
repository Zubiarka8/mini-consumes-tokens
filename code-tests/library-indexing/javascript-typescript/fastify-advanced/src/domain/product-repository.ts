import type { NewProduct, Product, Repository } from './types.ts';

export class ProductRepository implements Repository<Product, NewProduct> {
  #rows = new Map<string, Product>();
  #nextId = 1;

  all(): Product[] {
    return [...this.#rows.values()];
  }

  byId(id: string): Product | undefined {
    return this.#rows.get(id);
  }

  insert(fields: NewProduct): Product {
    const product: Product = { id: String(this.#nextId++), ...fields };
    this.#rows.set(product.id, product);
    return product;
  }

  remove(id: string): boolean {
    return this.#rows.delete(id);
  }
}
