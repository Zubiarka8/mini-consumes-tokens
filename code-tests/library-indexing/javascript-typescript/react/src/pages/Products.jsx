import { useState } from 'react';
import ProductCard from '../components/ProductCard';
import { useProducts } from '../hooks/useProducts';
import { addToCart, cartTotal } from '../utils/cart';

export default function Products() {
  const { products, query, setQuery } = useProducts();
  const [cart, setCart] = useState([]);
  function addProduct(product) { setCart(current => addToCart(current, product)); }
  return <main>
    <label>Search products <input value={query} onChange={event => setQuery(event.target.value)} /></label>
    <p>Cart total: {cartTotal(cart)}</p>
    {products.map(product => <ProductCard key={product.id} product={product} onAdd={addProduct} />)}
  </main>;
}
