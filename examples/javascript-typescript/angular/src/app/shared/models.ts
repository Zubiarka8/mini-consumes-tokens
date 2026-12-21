export interface ProductImage {
  path: string;
  alt_text: string;
}

export interface Product {
  slug: string;
  name: string;
  description: string;
  category: string;
  price_cents: number;
  stock: number;
  members_only: boolean;
  favorite: boolean;
  images: ProductImage[];
}

export interface ProductPage {
  items: Product[];
  total: number;
  page: number;
  pages: number;
}

export interface Category {
  slug: string;
  name: string;
}
