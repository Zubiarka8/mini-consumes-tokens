export interface Product {
  id: string;
  name: string;
  priceCents: number;
}

export type NewProduct = Omit<Product, 'id'>;

export interface Repository<T, New> {
  all(): T[];
  byId(id: string): T | undefined;
  insert(fields: New): T;
  remove(id: string): boolean;
}
